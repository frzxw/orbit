use crate::data::Reading;
#[cfg(any(windows, test))]
use serde_json::Value;
#[cfg(any(windows, test))]
use serde_json::json;
use std::sync::mpsc;
#[cfg(windows)]
use std::{
    io::BufReader,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

#[cfg(windows)]
fn run(mut cmd: Command) -> Result<Value, &'static str> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "CLI failed to start")?;

    let reader = BufReader::new(child.stdout.take().expect("piped stdout"));
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = serde_json::from_reader(reader).ok();
        let _ = tx.send(result);
    });
    let result = rx.recv_timeout(Duration::from_secs(35));
    let _ = child.kill();
    let _ = child.wait();
    result.map_err(|_| "Timed out")?.ok_or("Check CLI login")
}
pub fn names(demo: bool) -> Vec<String> {
    if demo {
        return [
            "Codex alex@work.example",
            "Codex sam@work.example",
            "Codex alex@home.example",
            "Codex dev@studio.example",
            "Claude alex@home.example",
            "Antigravity sam@work.example",
        ]
        .into_iter()
        .map(String::from)
        .collect();
    }
    #[cfg(windows)]
    {
        crate::native::profiles()
            .unwrap_or_default()
            .iter()
            .map(|p| {
                format!(
                    "{} {}",
                    p["provider"].as_str().unwrap_or_default(),
                    p["email"].as_str().unwrap_or_default()
                )
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}
pub fn detect() -> Vec<&'static str> {
    let mut found = Vec::new();
    for (env, path, name) in [
        ("USERPROFILE", ".codex/auth.json", "Codex"),
        ("USERPROFILE", ".claude/.credentials.json", "Claude"),
        (
            "USERPROFILE",
            ".gemini/antigravity-cli/antigravity-oauth-token",
            "Antigravity",
        ),
    ] {
        if std::env::var_os(env).is_some_and(|d| std::path::PathBuf::from(d).join(path).exists()) {
            found.push(name);
        }
    }
    found
}

pub type Update = (usize, Reading, Option<String>);
pub fn refresh_native(
    tx: mpsc::Sender<Update>,
    expected: Option<Vec<String>>,
    due: Option<Vec<bool>>,
) {
    #[cfg(windows)]
    {
        let profiles = crate::native::profiles().unwrap_or_default();
        if let Some(names) = expected
            && (profiles.len() != names.len()
                || profiles.iter().zip(&names).any(|(p, n)| {
                    n.split_once(' ').is_none_or(|(provider, email)| {
                        p["provider"] != provider || p["email"] != email
                    })
                }))
        {
            for i in 0..names.len() {
                let _ = tx.send((i, Err("Accounts changed. Restart Orbit."), None));
            }
            return;
        }
        // Limit concurrent HTTP requests and CLI processes, even for large workspaces.
        let next = std::sync::atomic::AtomicUsize::new(0);
        let count = due
            .as_ref()
            .map_or(profiles.len(), |v| v.iter().filter(|x| **x).count());
        thread::scope(|scope| {
            for _ in 0..count.min(3) {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(profile) = profiles.get(i) else {
                            break;
                        };
                        if due.as_ref().is_some_and(|mask| mask.get(i) != Some(&true)) {
                            continue;
                        }
                        let refreshed = profile
                            .get("remote")
                            .is_none()
                            .then(|| crate::accounts::current_session(profile))
                            .flatten();
                        if tx
                            .send(probe(i, refreshed.as_ref().unwrap_or(profile)))
                            .is_err()
                        {
                            break;
                        }
                    }
                });
            }
        });
    }
    #[cfg(not(windows))]
    drop((tx, expected, due));
}

#[cfg(windows)]
pub fn probe(i: usize, profile: &Value) -> Update {
    if profile["email"].as_str().is_none_or(str::is_empty) {
        return (i, Err("Not linked"), None);
    }
    let provider = profile["provider"].as_str().unwrap_or_default();
    if profile.get("remote").is_some() {
        return match crate::host_session::usage(profile) {
            Ok(raw) => (
                i,
                native_windows(&raw["usage"], provider),
                plan_name(&raw["plan"]),
            ),
            Err(e) => (i, Err(e), None),
        };
    }
    let raw = if provider == "Antigravity" {
        antigravity(profile)
    } else {
        crate::native::usage(provider, profile)
    };
    let plan = match provider {
        "Claude" => claude_plan(profile),
        "Antigravity" => raw
            .as_ref()
            .ok()
            .and_then(|r| plan_name(&r["command"]["data"]["plan"])),
        _ => raw.as_ref().ok().and_then(|r| plan_name(&r["plan_type"])),
    };
    (i, raw.and_then(|v| native_windows(&v, provider)), plan)
}

#[cfg(windows)]
fn antigravity(profile: &Value) -> Result<Value, &'static str> {
    use std::os::windows::process::CommandExt;

    let home = PathBuf::from(std::env::var_os("USERPROFILE").ok_or("Missing home")?);
    let id = profile["home"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("default");
    let home = crate::profiles::folder("agy", id)?.unwrap_or(home);
    let login: Value = serde_json::from_slice(
        &std::fs::read(home.join(".gemini/antigravity-cli/antigravity-oauth-token"))
            .map_err(|_| "Sign in to agy")?,
    )
    .map_err(|_| "Check agy login")?;
    if login["id_token_email"].as_str() != profile["email"].as_str() {
        return Err("Account changed");
    }
    let mut cmd = crate::profiles::command("agy", id, false)?;
    cmd.current_dir(home)
        .args(["usage", "--json"])
        .creation_flags(0x08000000);
    run(cmd)
}

#[cfg(any(test, windows))]
fn native_windows(raw: &Value, provider: &str) -> Reading {
    let pair = [0, 1].map(|k| {
        let minutes = [300, 10080][k];
        let normalized = match provider {
            "Claude" => {
                let item = &raw[["five_hour", "seven_day"][k]];
                json!({
                    "usedPercent": item.get("utilization").unwrap_or(&item["used_percentage"]),
                    "resets_at": item["resets_at"],
                    "window_minutes": minutes
                })
            }
            "Antigravity" => {
                let key = ["gemini-5h", "gemini-weekly"][k];
                let item = raw["command"]["data"]["groups"].as_array()?.iter()
                    .filter_map(|g| g["buckets"].as_array())
                    .flatten()
                    .find(|b| b["id"] == key && b["disabled"] != true)?;
                json!({
                    "usedPercent": 100. * (1. - item["remaining_fraction"].as_f64()?),
                    "resets_at": item["reset_time"],
                    "window_minutes": minutes
                })
            }
            _ => {
                let item = &raw["rate_limit"][["primary_window","secondary_window"][k]];
                json!({
                    "usedPercent": item["used_percent"],
                    "resetsAt": item["reset_at"],
                    "window_minutes": item["limit_window_seconds"].as_u64().map(|s| s / 60).unwrap_or(minutes)
                })
            }
        };
        crate::data::window(&normalized)
    });
    if pair.iter().all(Option::is_none) {
        Err("No usage data")
    } else {
        Ok(pair)
    }
}

#[cfg(any(windows, test))]
fn plan_name(v: &Value) -> Option<String> {
    let label = v.as_str()?.trim();
    if label.eq_ignore_ascii_case("team") {
        return Some("Business".into());
    }
    if label.is_empty()
        || label.len() > 48
        || !label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " _+-".contains(c))
    {
        return None;
    }
    let mut result = String::new();
    for part in label.split([' ', '_', '-']).filter(|s| !s.is_empty()) {
        if !result.is_empty() {
            result.push(' ')
        }
        result.push_str(&part[..1].to_uppercase());
        result.push_str(&part[1..]);
    }
    (!result.is_empty()).then_some(result)
}

#[cfg(windows)]
fn claude_plan(profile: &Value) -> Option<String> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    let named = crate::profiles::folder(
        "claude",
        profile["home"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("default"),
    )
    .ok()?;
    let info: Value = serde_json::from_slice(
        &std::fs::read(named.as_ref().unwrap_or(&home).join(".claude.json")).ok()?,
    )
    .ok()?;

    if !info["oauthAccount"]["emailAddress"]
        .as_str()?
        .eq_ignore_ascii_case(profile["email"].as_str()?)
    {
        return None;
    }
    let session: Value = serde_json::from_slice(
        &std::fs::read(
            named
                .unwrap_or_else(|| home.join(".claude"))
                .join(".credentials.json"),
        )
        .ok()?,
    )
    .ok()?;
    plan_name(&session["claudeAiOauth"]["subscriptionType"])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plan_requires_explicit_name() {
        assert_eq!(plan_name(&json!("team")).as_deref(), Some("Business"));
        assert_eq!(plan_name(&json!("business")).as_deref(), Some("Business"));
        assert!(plan_name(&Value::Null).is_none());
        assert!(plan_name(&json!({"allowedTiers":["pro"]})).is_none());
    }
    #[test]
    fn codex() {
        let data = json!({"rate_limit":{"primary_window":{"used_percent":16,"reset_at":123,"limit_window_seconds":18000},"secondary_window":{"used_percent":100}}});
        let p = native_windows(&data, "Codex").unwrap();
        assert_eq!(p[0].unwrap().left, 84);
        assert_eq!(p[0].unwrap().reset, Some(123));
        assert_eq!(p[1].unwrap().left, 0);
    }
    #[test]
    fn claude() {
        let p = native_windows(
            &json!({"five_hour":{"utilization":4.5,"resets_at":"2026-01-01T00:00:00Z"}}),
            "Claude",
        )
        .unwrap();
        assert_eq!(p[0].unwrap().left, 96);
        assert!(p[0].unwrap().reset.is_some());
        assert!(p[1].is_none());
    }
    #[test]
    fn agy() {
        let data = json!({"command":{"data":{"groups":[{"buckets":[{"id":"gemini-5h","remaining_fraction":0.52},{"id":"gemini-weekly","disabled":true,"remaining_fraction":1}]}]}}});
        let pair = native_windows(&data, "Antigravity").unwrap();
        assert_eq!(pair[0].unwrap().left, 52);
        assert!(pair[1].is_none());
    }
    #[test]
    fn invalid() {
        assert!(native_windows(&json!({"five_hour":{"utilization":103}}), "Claude").is_err());
    }
    #[test]
    fn demo_labels() {
        let labels = names(true);
        assert!(labels[5].starts_with("Antigravity "));
        assert!(labels.iter().all(|s| s.contains('@') && !s.contains('·')));
    }
}
