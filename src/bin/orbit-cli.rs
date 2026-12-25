//! Local JSON CLI for Orbit: realtime hooks, multi-CLI quota reporting, catalog, and billing.
#[path = "../catalog.rs"]
mod catalog;
#[allow(dead_code)]
#[path = "../data.rs"]
mod data;
#[path = "orbit-cli/estimate.rs"]
mod estimate;
#[path = "../executable.rs"]
mod executable;
#[path = "../local.rs"]
mod local;
#[allow(dead_code)]
#[path = "../profiles.rs"]
mod profiles;
#[allow(dead_code)]
#[path = "../telemetry.rs"]
mod telemetry;
#[allow(dead_code)]
#[path = "../tools.rs"]
mod tools;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
};
type Result<T> = std::result::Result<T, &'static str>;

fn write_live(file: &str, payload: &Value) -> Result<PathBuf> {
    if file.is_empty()
        || file.len() > 64
        || !file
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err("Invalid telemetry file identifier.");
    }
    let dir = telemetry::Telemetry::live_dir().ok_or("No local data directory.")?;
    fs::create_dir_all(&dir).map_err(|_| "Cannot create live telemetry directory.")?;
    let path = dir.join(format!("{file}.json"));
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("Refusing to write to a symlinked telemetry file.");
    }
    let tmp = dir.join(format!("{file}.json.tmp"));
    let bytes = serde_json::to_vec(payload).map_err(|_| "Cannot encode telemetry snapshot.")?;
    fs::write(&tmp, bytes).map_err(|_| "Cannot write telemetry snapshot.")?;
    fs::rename(&tmp, &path).map_err(|_| "Cannot finalize telemetry snapshot.")?;
    Ok(path)
}

fn hook_claude(wrap: Option<&str>) -> Result<Value> {
    let mut raw = Vec::new();
    std::io::stdin()
        .take(256 * 1024)
        .read_to_end(&mut raw)
        .map_err(|_| "Cannot read statusLine stdin.")?;
    if let Ok(mut val) = serde_json::from_slice::<Value>(&raw) {
        if let Some(obj) = val.as_object_mut() {
            obj.entry("provider").or_insert_with(|| json!("Claude"));
            obj.insert("updated_at".into(), json!(chrono::Utc::now().timestamp()));
        }
        let _ = write_live("claude", &val);
    }
    if let Some(cmd) = wrap
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 2048 && !s.contains(['\r', '\n', '\0']))
    {
        let mut child = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args(["/C", cmd]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", cmd]);
            c
        };
        if let Ok(mut proc) = child
            .stdin(Stdio::piped())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
        {
            if let Some(mut stdin) = proc.stdin.take() {
                let _ = stdin.write_all(&raw);
            }
            let _ = proc.wait();
        }
        return Ok(Value::Null);
    }
    Ok(Value::Null)
}

fn report_quota(provider: &str, used_pct: f64, reset: Option<i64>) -> Result<Value> {
    if !(0.0..=100.0).contains(&used_pct) {
        return Err("used_percent must be between 0 and 100.");
    }
    let canonical = catalog::canonical(provider);
    let slug: String = canonical
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(48)
        .collect();
    if slug.is_empty() || slug.bytes().all(|b| b == b'-') {
        return Err("Invalid provider name.");
    }
    let payload = json!({
        "provider": canonical,
        "updated_at": chrono::Utc::now().timestamp(),
        "five_hour": {
            "used_percentage": used_pct,
            "resets_at": reset,
        }
    });
    let path = write_live(&slug, &payload)?;
    Ok(json!({"saved": true, "provider": canonical, "path": path}))
}

fn run(args: &[&str]) -> Result<Value> {
    match args {
        [] | ["--help"] => Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "providers": catalog::MONITORED,
            "commands": [
                "hook claude [--wrap CMD]",
                "install-hook",
                "report PROVIDER USED_PCT [RESET_EPOCH]",
                "live",
                "connections",
                "tools",
                "signin BIN",
                "catalog [coding|featured|live]",
                "subscriptions",
                "estimate"
            ]
        })),
        ["--version"] => Ok(json!({"version": env!("CARGO_PKG_VERSION")})),
        ["hook", "claude"] => hook_claude(None),
        ["hook", "claude", "--wrap", cmd] => hook_claude(Some(cmd)),
        ["hook", "claude", "--wrap-b64", encoded] => {
            use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
            let decoded = URL_SAFE_NO_PAD
                .decode(encoded.as_bytes())
                .ok()
                .and_then(|b| String::from_utf8(b).ok());
            hook_claude(decoded.as_deref())
        }
        ["install-hook"] => {
            let home = env::var_os("USERPROFILE")
                .or_else(|| env::var_os("HOME"))
                .map(PathBuf::from)
                .ok_or("No home directory.")?;
            let exe = env::current_exe()
                .ok()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "orbit-cli".into());
            let settings = home.join(".claude/settings.json");
            telemetry::install_claude_hook(&settings, &exe)?;
            Ok(json!({"installed": true, "settings": settings}))
        }
        ["report", provider, pct] => {
            let used: f64 = pct.parse().map_err(|_| "Invalid percentage.")?;
            report_quota(provider, used, None)
        }
        ["report", provider, pct, reset] => {
            let used: f64 = pct.parse().map_err(|_| "Invalid percentage.")?;
            let ts: i64 = reset.parse().map_err(|_| "Invalid reset timestamp.")?;
            report_quota(provider, used, Some(ts))
        }
        ["live"] => {
            let now = chrono::Utc::now().timestamp();
            let mut tel = telemetry::Telemetry::default();
            let mut items = tel.poll_live(now);
            if let Some(codex) = tel.poll_codex(now) {
                items.push(codex);
            }
            Ok(Value::Array(
                items
                    .into_iter()
                    .map(|s| {
                        let windows = s.reading.unwrap_or_default();
                        json!({
                            "provider": s.provider,
                            "source": s.source,
                            "updated_at": s.updated_at,
                            "primary_left": windows[0].map(|l| l.left),
                            "primary_reset": windows[0].and_then(|l| l.reset),
                            "weekly_left": windows[1].map(|l| l.left),
                            "weekly_reset": windows[1].and_then(|l| l.reset),
                        })
                    })
                    .collect(),
            ))
        }
        ["connections"] => Ok(Value::Array(
            [
                ("Codex", "codex", "codex"),
                ("Claude", "claude", "claude"),
                ("Antigravity", "agy", "agy"),
                ("Grok Build", "cursor", "cursor-agent"),
                ("Grok Build", "grok", "grok"),
                ("GitHub Copilot", "copilot", "gh"),
                ("Amp", "amp", "amp"),
                ("Muse Code", "muse", "muse"),
            ]
            .iter()
            .map(|(provider, kind, bin)| {
                json!({
                    "provider": provider,
                    "kind": kind,
                    "installed": executable::executable(bin).is_some(),
                })
            })
            .collect(),
        )),
        ["tools"] => Ok(Value::Array(
            tools::TOOLS
                .iter()
                .map(|t| {
                    json!({
                        "provider": t.name,
                        "bin": t.bin,
                        "installed": tools::executable(t.bin).is_some(),
                        "guide": t.guide,
                        "login_args": t.args,
                        "steps": t.steps,
                        "check": t.check
                    })
                })
                .collect(),
        )),
        ["signin", bin] => {
            let tool = tools::TOOLS
                .iter()
                .find(|t| t.bin == *bin)
                .ok_or("Unknown tool. See orbit-cli tools.")?;
            tool.launch()?;
            Ok(json!({"started": true, "provider": tool.name, "check": tool.check}))
        }
        ["estimate"] => {
            let mut data = Vec::new();
            std::io::stdin()
                .take(8193)
                .read_to_end(&mut data)
                .map_err(|_| "Cannot read stdin.")?;
            if data.len() > 8192 {
                return Err("Input exceeds 8 KiB.");
            }
            estimate::estimate(&data)
        }
        ["catalog", "coding"] => Ok(json!(
            catalog::MONITORED
                .iter()
                .chain(catalog::BILLING)
                .collect::<Vec<_>>()
        )),
        ["catalog", "featured"] => Ok(json!(
            catalog::MONITORED
                .iter()
                .chain(catalog::BILLING)
                .chain(catalog::MORE_BILLING)
                .collect::<Vec<_>>()
        )),
        ["catalog", "live"] => Ok(json!(catalog::MONITORED)),
        ["catalog"] => Ok(Value::Array(
            catalog::CATALOG
                .iter()
                .flat_map(|(name, tiers)| {
                    tiers.iter().map(move |tier| {
                        json!({
                            "provider": name,
                            "plan": tier,
                            "monthly_usd_cents": catalog::usd(name, tier, false),
                            "annual_usd_cents": catalog::usd(name, tier, true)
                        })
                    })
                })
                .collect(),
        )),
        ["subscriptions"] => {
            let path = local::data()
                .ok_or("No data directory.")?
                .join("Orbit/subscriptions.json");
            let value: Value = match fs::read(path) {
                Ok(data) => serde_json::from_slice(&data).map_err(|_| "Invalid billing file.")?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(json!([])),
                _ => return Err("Could not read billing file."),
            };
            let rows = value["subscriptions"]
                .as_array()
                .ok_or("Unknown billing format.")?;
            Ok(Value::Array(
                rows.iter()
                    .map(|r| {
                        json!({
                            "provider": r["provider"],
                            "plan": r["plan"],
                            "cycle": r["cycle"],
                            "status": r["status"],
                            "ends": r["ends"],
                            "currency": r["currency"],
                            "cents": r["cents"],
                        })
                    })
                    .collect(),
            ))
        }
        _ => Err("Unknown command. Run orbit-cli --help."),
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(Value::Null) => {}
        Ok(value) => println!("{value}"),
        Err(e) => {
            eprintln!("{}", json!({"error": e}));
            std::process::exit(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_rejects_out_of_range_percentages() {
        assert!(run(&["report", "Claude", "105"]).is_err());
        assert!(run(&["report", "Claude", "-1"]).is_err());
    }
}
