//! Every way to link an account, how to read its identity and how to read its quota.
//! Provider CLIs own login and token refresh. Orbit reads their files and never writes them.
use crate::data::{Limits, Reading};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use std::{fs, io::Read, path::PathBuf, process::Stdio, sync::mpsc, thread, time::Duration};

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Sign-in belongs to a provider CLI.
    Cli,
    /// The user pastes an API key.
    Key,
}

pub struct Method {
    pub id: &'static str,
    pub provider: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    /// Executable name, empty for API keys.
    pub bin: &'static str,
    pub login: &'static [&'static str],
    /// The CLI keeps a separate login per home directory, so several accounts can coexist.
    pub isolated: bool,
    /// Where to install the CLI or create the key.
    pub guide: &'static str,
}

macro_rules! method {
    ($id:literal,$provider:literal,$label:literal,$kind:ident,$bin:literal,$login:expr,$isolated:literal,$guide:literal) => {
        Method {
            id: $id,
            provider: $provider,
            label: $label,
            kind: Kind::$kind,
            bin: $bin,
            login: $login,
            isolated: $isolated,
            guide: $guide,
        }
    };
}

pub const METHODS: &[Method] = &[
    method!(
        "codex",
        "Codex",
        "Codex CLI",
        Cli,
        "codex",
        &["login"],
        true,
        "https://developers.openai.com/codex/cli"
    ),
    method!(
        "claude",
        "Claude",
        "Claude Code",
        Cli,
        "claude",
        &["auth", "login"],
        true,
        "https://code.claude.com/docs/en/setup"
    ),
    method!(
        "agy",
        "Antigravity",
        "Antigravity CLI",
        Cli,
        "agy",
        &["login"],
        true,
        "https://antigravity.google/docs/cli/install"
    ),
    method!(
        "cursor",
        "Grok Build",
        "Cursor account",
        Cli,
        "cursor-agent",
        &["login"],
        false,
        "https://cursor.com/docs/cli/installation"
    ),
    method!(
        "grok",
        "Grok Build",
        "xAI account",
        Cli,
        "grok",
        &["login"],
        true,
        "https://x.ai/cli"
    ),
    method!(
        "copilot",
        "GitHub Copilot",
        "GitHub CLI",
        Cli,
        "gh",
        &[
            "auth",
            "login",
            "--web",
            "--hostname",
            "github.com",
            "--git-protocol",
            "https"
        ],
        false,
        "https://cli.github.com"
    ),
    method!(
        "opencode",
        "OpenCode",
        "OpenCode Go API key",
        Key,
        "",
        &[],
        true,
        "https://opencode.ai/docs/go"
    ),
    method!(
        "openrouter",
        "OpenRouter",
        "API key",
        Key,
        "",
        &[],
        true,
        "https://openrouter.ai/settings/keys"
    ),
    method!(
        "zai",
        "Z.ai",
        "Coding Plan API key",
        Key,
        "",
        &[],
        true,
        "https://z.ai/manage-apikey/apikey-list"
    ),
    method!(
        "kimi",
        "Kimi",
        "Kimi Code API key",
        Key,
        "",
        &[],
        true,
        "https://www.kimi.com/code/console"
    ),
    method!(
        "elevenlabs",
        "ElevenLabs",
        "API key",
        Key,
        "",
        &[],
        true,
        "https://elevenlabs.io/app/settings/api-keys"
    ),
];

pub fn method(id: &str) -> Option<&'static Method> {
    METHODS.iter().find(|m| m.id == id)
}

/// Records saved before `via` existed are identified by their provider.
pub fn method_of(record: &Value) -> Option<&'static Method> {
    match record["via"].as_str() {
        Some(id) => method(id),
        None => METHODS
            .iter()
            .find(|m| record["provider"].as_str() == Some(m.provider)),
    }
}

pub struct Identity {
    pub email: String,
    pub account: Option<String>,
    pub plan: Option<String>,
}

fn user_home() -> Result<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or("No home directory.")
}

/// Directory chosen for this login: `None` means the CLI's own default.
fn profile(method: &Method, home: &str) -> Result<Option<PathBuf>> {
    let home = home.trim().trim_matches('"');
    if home.is_empty() || home == "default" || !method.isolated {
        return Ok(None);
    }
    let raw = PathBuf::from(home);
    if raw.is_absolute() {
        return Ok(Some(raw));
    }
    crate::profiles::folder(method.id, home)
}

fn read_json(path: PathBuf) -> Result<Value> {
    let data = fs::read(path).map_err(|_| "Session not found. Sign in first.")?;
    serde_json::from_slice(&data).map_err(|_| "Unreadable CLI session.")
}

fn jwt(token: &str) -> Option<Value> {
    let body = token.split('.').nth(1)?;
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(body.trim_end_matches('=')).ok()?).ok()
}

struct Session {
    identity: Identity,
    /// Held only for the duration of one quota request.
    token: String,
    user: Option<String>,
}

fn text(v: &Value) -> Result<String> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or("Sign in required")
}

fn email(v: &Value) -> Result<String> {
    v.as_str()
        .filter(|s| s.contains('@') && !s.contains(char::is_whitespace))
        .map(str::to_owned)
        .ok_or("No account email in this session.")
}

/// The xAI login wins over one issued by Cursor, which the xAI billing API rejects.
fn grok_entry(auth: &Value) -> Option<(bool, &Value)> {
    let entries = auth.as_object()?;
    let usable = |v: &Value| v["key"].as_str().is_some_and(|s| !s.is_empty());
    entries
        .iter()
        .find(|(k, v)| k.starts_with("https://auth.x.ai") && usable(v))
        .map(|(_, v)| (false, v))
        .or_else(|| {
            entries
                .iter()
                .find(|(_, v)| usable(v))
                .map(|(k, v)| (k.starts_with("cursor"), v))
        })
}

fn cursor_files() -> Result<(PathBuf, PathBuf)> {
    let home = user_home()?;
    let auth = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA").ok_or("No application data directory.")?)
            .join("Cursor/auth.json")
    } else if cfg!(target_os = "macos") {
        home.join(".cursor/auth.json")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"))
            .join("cursor/auth.json")
    };
    Ok((auth, home.join(".cursor/cli-config.json")))
}

/// macOS keeps the login in the Keychain and writes the file only when that fails.
fn claude_auth(dir: Option<&std::path::Path>, base: &std::path::Path) -> Result<Value> {
    #[cfg(target_os = "macos")]
    if let Some(auth) = keychain(dir) {
        return Ok(auth);
    }
    let folder = dir.map_or_else(|| base.join(".claude"), PathBuf::from);
    read_json(folder.join(".credentials.json"))
}

/// Item name used by Claude Code: a custom config directory adds 8 hex digits of its SHA-256.
#[cfg(target_os = "macos")]
fn keychain(dir: Option<&std::path::Path>) -> Option<Value> {
    use std::{io::Write, process::Command};
    let mut service = "Claude Code-credentials".to_string();
    if let Some(dir) = dir {
        let mut hash = Command::new("shasum")
            .args(["-a", "256"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        hash.stdin
            .take()?
            .write_all(dir.to_str()?.as_bytes())
            .ok()?;
        let out = hash.wait_with_output().ok()?;
        let suffix = std::str::from_utf8(out.stdout.get(..8)?).ok()?;
        service = format!("{service}-{suffix}");
    }
    let out = Command::new("security")
        .args(["find-generic-password", "-s", &service, "-w"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    serde_json::from_slice(&out.stdout).ok()
}

/// Newer `agy` releases renamed the token file.
fn agy_auth(dir: PathBuf) -> Result<Value> {
    read_json(dir.join("antigravity-oauth-token-unified"))
        .or_else(|_| read_json(dir.join("antigravity-oauth-token")))
}

/// A Grok login issued by Cursor stores no email, only the Cursor user id.
fn cursor_email(user: &str) -> Result<String> {
    let info = read_json(cursor_files()?.1)?;
    let info = &info["authInfo"];
    if info["authId"].as_str() != Some(user) {
        return Err("No account email in this session.");
    }
    email(&info["email"])
}

fn session(method: &Method, home: &str) -> Result<Session> {
    let dir = profile(method, home)?;
    let base = user_home()?;
    let plain = |identity: Identity, token: String| Session {
        identity,
        token,
        user: None,
    };
    match method.id {
        "codex" => {
            let auth = read_json(dir.unwrap_or_else(|| base.join(".codex")).join("auth.json"))?;
            let tokens = &auth["tokens"];
            let info = tokens["id_token"]
                .as_str()
                .and_then(jwt)
                .ok_or("Sign in required")?;
            let identity = Identity {
                email: email(&info["email"])?,
                account: Some(text(&tokens["account_id"])?),
                plan: None,
            };
            Ok(plain(identity, text(&tokens["access_token"])?))
        }
        "claude" => {
            let config = read_json(dir.as_ref().unwrap_or(&base).join(".claude.json"))?;
            let auth = claude_auth(dir.as_deref(), &base)?;
            let oauth = &auth["claudeAiOauth"];
            let identity = Identity {
                email: email(&config["oauthAccount"]["emailAddress"])?,
                account: None,
                plan: plan_name(&oauth["subscriptionType"]),
            };
            Ok(plain(identity, text(&oauth["accessToken"])?))
        }
        "agy" => {
            let auth = agy_auth(dir.unwrap_or(base).join(".gemini/antigravity-cli"))?;
            let identity = Identity {
                email: email(&auth["id_token_email"])?,
                account: None,
                plan: None,
            };
            Ok(plain(identity, String::new()))
        }
        "grok" => {
            let auth = read_json(dir.unwrap_or_else(|| base.join(".grok")).join("auth.json"))?;
            let (cursor, entry) = grok_entry(&auth).ok_or("Sign in required")?;
            let address = if entry["email"].is_string() {
                email(&entry["email"])?
            } else {
                cursor_email(entry["user_id"].as_str().ok_or("Sign in required")?)?
            };
            let identity = Identity {
                email: address,
                account: None,
                plan: None,
            };
            Ok(Session {
                identity,
                // A Cursor-issued token is only usable through the Grok CLI itself.
                token: if cursor {
                    String::new()
                } else {
                    text(&entry["key"])?
                },
                user: entry["user_id"].as_str().map(str::to_owned),
            })
        }
        "cursor" => {
            let (auth, config) = cursor_files()?;
            let token = read_json(auth)
                .ok()
                .and_then(|v| text(&v["accessToken"]).ok())
                .ok_or("Cursor sign-in not readable. Run cursor-agent login.")?;
            let subject = jwt(&token)
                .and_then(|v| v["sub"].as_str().map(str::to_owned))
                .ok_or("Sign in required")?;
            let identity = Identity {
                email: email(&read_json(config)?["authInfo"]["email"])?,
                account: None,
                plan: None,
            };
            Ok(Session {
                identity,
                token,
                user: Some(subject),
            })
        }
        "copilot" => {
            let data = copilot()?;
            let identity = Identity {
                email: format!("{}@github", text(&data["login"])?),
                account: None,
                plan: plan_name(&data["copilot_plan"]),
            };
            Ok(plain(identity, String::new()))
        }
        _ => Err("Unsupported provider."),
    }
}

/// Who is signed in for this method, without any quota request.
pub fn identity(method: &Method, home: &str) -> Result<Identity> {
    session(method, home).map(|s| s.identity)
}

/// Run a short CLI command. The child is always reaped.
fn run(method: &Method, home: &str, args: &[&str]) -> Result<Value> {
    // Stops at the end of the JSON value: a helper process may hold the pipe open.
    output(method, home, args, |out| {
        serde_json::from_reader(out.take(1024 * 1024)).ok()
    })
}

fn output<T: Send + 'static>(
    method: &Method,
    home: &str,
    args: &[&str],
    read: fn(std::process::ChildStdout) -> Option<T>,
) -> Result<T> {
    let id = home.trim();
    let id = if id.is_empty() || !method.isolated {
        "default"
    } else {
        id
    };
    let mut cmd = crate::profiles::command(method.id, id, false)?;
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.spawn().map_err(|_| "CLI failed to start")?;
    let stdout = child.stdout.take().ok_or("CLI failed to start")?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(read(stdout));
    });
    let result = rx.recv_timeout(Duration::from_secs(35));
    let _ = child.kill();
    let _ = child.wait();
    result.map_err(|_| "Timed out")?.ok_or("Check CLI login")
}

/// The login in use still belongs to the linked account.
fn same_account(record: &Value, found: &Identity) -> Result<()> {
    let email = record["email"].as_str().unwrap_or_default();
    if !found.email.eq_ignore_ascii_case(email)
        || (record["account"].is_string() && record["account"].as_str() != found.account.as_deref())
    {
        return Err("Account changed");
    }
    Ok(())
}

/// Open the account's own CLI in a new window, after checking who is signed in there.
pub fn open(record: &Value) -> Result<()> {
    let m = method_of(record).ok_or("Unsupported provider.")?;
    if let Some(host) = crate::remote::linked(record)? {
        same_account(record, &host.identity()?)?;
        return host.open();
    }
    let home = record["home"].as_str().unwrap_or_default().trim();
    same_account(record, &identity(m, home)?)?;
    let id = if home.is_empty() || !m.isolated {
        "default"
    } else {
        home
    };
    crate::profiles::launch(m.id, id)
}

/// Models the account's CLI lists or has cached.
pub fn models(record: &Value) -> Result<Vec<String>> {
    let m = method_of(record).ok_or("Unsupported provider.")?;
    if let Some(host) = crate::remote::linked(record)? {
        same_account(record, &host.identity()?)?;
        return host.models();
    }
    let home = record["home"].as_str().unwrap_or_default();
    same_account(record, &identity(m, home)?)?;
    let cache = |folder: &str| -> Result<PathBuf> {
        match profile(m, home)? {
            Some(dir) => Ok(dir),
            None => Ok(user_home()?.join(folder)),
        }
    };
    match m.id {
        "agy" => {
            let text = output(m, home, &["models"], |out| {
                let mut text = String::new();
                out.take(1024 * 1024).read_to_string(&mut text).ok()?;
                Some(text)
            })?;
            crate::inventory::listed(&text)
        }
        "codex" => crate::inventory::cached(true, &cache(".codex")?),
        "claude" => crate::inventory::cached(false, &cache(".claude")?),
        _ => Err("No supported model list returned."),
    }
}

fn copilot() -> Result<Value> {
    let m = method("copilot").ok_or("Unsupported provider.")?;
    run(
        m,
        "default",
        &["api", "--hostname", "github.com", "copilot_internal/user"],
    )
}

fn get(host: &str, path: &str, headers: &[String], name: &str) -> Result<Value> {
    if headers.iter().any(|h| h.contains(['\r', '\n', '\0'])) {
        return Err("Invalid session");
    }
    let mut bytes = crate::http::get(host, path, headers, name)?;
    let parsed = serde_json::from_slice(&bytes).map_err(|_| "Invalid response");
    for b in &mut bytes {
        // SAFETY: volatile write to an owned live buffer.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    parsed
}

/// One quota reading plus the plan name when the provider states it.
pub fn usage(record: &Value) -> Result<(Limits, Option<String>)> {
    let m = method_of(record).ok_or("Unsupported provider.")?;
    let home = record["home"].as_str().unwrap_or_default();
    let saved = record["email"].as_str().ok_or("Not linked")?;
    let name = format!("{} {saved}", m.provider);
    if crate::cooldown::remaining(&name) > 0 {
        return Err("Rate limited");
    }
    if let Some(host) = crate::remote::linked(record)? {
        let raw = host.quota(&name)?;
        let found = Identity {
            email: raw["email"].as_str().unwrap_or_default().into(),
            account: raw["account"].as_str().map(str::to_owned),
            plan: plan_name(&raw["plan"]),
        };
        same_account(record, &found)?;
        let (reading, reported) = parse(m.id, &raw["usage"]);
        return reading.map(|limits| (limits, found.plan.or(reported)));
    }
    let accept = "Accept: application/json".to_string();
    let bearer = |token: &str| format!("Authorization: Bearer {token}");
    let (raw, plan) = if m.kind == Kind::Key {
        let key = text(&record["key"])?;
        let auth = vec![bearer(&key), accept];
        let raw = match m.id {
            "opencode" => get("opencode.ai", "/inference/go/v1/usage", &auth, &name)?,
            "openrouter" => get("openrouter.ai", "/api/v1/key", &auth, &name)?,
            // Z.ai takes the key without a scheme.
            "zai" => get(
                "api.z.ai",
                "/api/monitor/usage/quota/limit",
                &[format!("Authorization: {key}"), accept_json()],
                &name,
            )?,
            "kimi" => get("api.kimi.com", "/coding/v1/usages", &auth, &name)?,
            "elevenlabs" => get(
                "api.elevenlabs.io",
                "/v1/user/subscription",
                &[format!("xi-api-key: {key}"), accept_json()],
                &name,
            )?,
            _ => return Err("Unsupported provider."),
        };
        (raw, None)
    } else if m.id == "copilot" {
        let raw = copilot()?;
        if format!("{}@github", raw["login"].as_str().unwrap_or_default()) != saved {
            return Err("Account changed");
        }
        let plan = plan_name(&raw["copilot_plan"]);
        (raw, plan)
    } else {
        let s = session(m, home)?;
        same_account(record, &s.identity)?;
        let plan = s.identity.plan.clone();
        let raw = match m.id {
            "codex" => {
                let account = s.identity.account.ok_or("No account ID")?;
                get(
                    "chatgpt.com",
                    "/backend-api/wham/usage",
                    &[
                        bearer(&s.token),
                        format!("ChatGPT-Account-Id: {account}"),
                        accept,
                    ],
                    &name,
                )?
            }
            "claude" => get(
                "api.anthropic.com",
                "/api/oauth/usage",
                &[
                    bearer(&s.token),
                    "anthropic-beta: oauth-2025-04-20".into(),
                    accept,
                ],
                &name,
            )?,
            "agy" => run(m, home, &["usage", "--json"])?,
            "grok" if s.token.is_empty() => run(m, home, &["usage", "--json"])?,
            "grok" => {
                let mut headers = vec![
                    bearer(&s.token),
                    "X-XAI-Token-Auth: xai-grok-cli".into(),
                    accept,
                ];
                if let Some(user) = &s.user {
                    headers.push(format!("x-userid: {user}"));
                }
                get(
                    "cli-chat-proxy.grok.com",
                    "/v1/billing?format=credits",
                    &headers,
                    &name,
                )?
            }
            "cursor" => {
                let subject = s.user.ok_or("Sign in required")?;
                get(
                    "cursor.com",
                    "/api/usage-summary",
                    &[
                        format!(
                            "Cookie: WorkosCursorSessionToken={}%3A%3A{}",
                            crate::oauth::url_encode(&subject),
                            s.token
                        ),
                        "Origin: https://cursor.com".into(),
                        "Referer: https://cursor.com/dashboard".into(),
                        accept,
                    ],
                    &name,
                )?
            }
            _ => return Err("Unsupported provider."),
        };
        (raw, plan)
    };
    let (reading, reported) = parse(m.id, &raw);
    reading.map(|limits| (limits, plan.or(reported)))
}

fn accept_json() -> String {
    "Accept: application/json".into()
}

pub fn plan_name(v: &Value) -> Option<String> {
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
    let words: Vec<String> = label
        .split([' ', '_', '-'])
        .filter(|s| !s.is_empty())
        .map(|part| part[..1].to_uppercase() + &part[1..])
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// A number that some APIs send as a string.
fn number(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str()?.trim().parse().ok())
        .filter(|n| n.is_finite())
}

/// Seconds since the epoch from RFC 3339, seconds or milliseconds.
fn epoch(v: &Value) -> Option<i64> {
    if let Some(n) = number(v) {
        let n = n as i64;
        return Some(if n > 100_000_000_000 { n / 1000 } else { n });
    }
    chrono::DateTime::parse_from_rfc3339(v.as_str()?)
        .ok()
        .map(|d| d.timestamp())
}

fn window(used: Option<f64>, reset: &Value, minutes: u64) -> Option<crate::data::Limit> {
    crate::data::window(&json!({
        "usedPercent": used?.clamp(0., 100.),
        "resetsAt": epoch(reset),
        "window_minutes": minutes,
    }))
}

fn share(used: Option<f64>, limit: Option<f64>) -> Option<f64> {
    let limit = limit.filter(|l| *l > 0.)?;
    Some(100. * used? / limit)
}

const HOURS_5: u64 = 300;
const WEEK: u64 = 10_080;
const MONTH: u64 = 43_200;

/// Map a provider response to at most two windows. Missing data is never shown as 0%.
pub fn parse(method: &str, raw: &Value) -> (Reading, Option<String>) {
    let mut plan = None;
    let pair: Limits = match method {
        "codex" => {
            plan = plan_name(&raw["plan_type"]);
            [0, 1].map(|k| {
                let item = &raw["rate_limit"][["primary_window", "secondary_window"][k]];
                let used = number(&item["used_percent"]);
                if used.is_some_and(|u| u > 100.) {
                    return None;
                }
                let minutes = item["limit_window_seconds"]
                    .as_u64()
                    .map_or([HOURS_5, WEEK][k], |s| s / 60);
                window(used, &item["reset_at"], minutes)
            })
        }
        "claude" => [("five_hour", HOURS_5), ("seven_day", WEEK)].map(|(key, minutes)| {
            let item = &raw[key];
            let used = number(&item["utilization"]).or_else(|| number(&item["used_percentage"]));
            window(used.filter(|u| *u <= 100.), &item["resets_at"], minutes)
        }),
        "agy" => {
            plan = plan_name(&raw["command"]["data"]["plan"]);
            let buckets: Vec<&Value> = raw["command"]["data"]["groups"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|g| g["buckets"].as_array())
                .flatten()
                .collect();
            [("gemini-5h", HOURS_5), ("gemini-weekly", WEEK)].map(|(id, minutes)| {
                let item = buckets
                    .iter()
                    .find(|b| b["id"] == id && b["disabled"] != true)?;
                let left = number(&item["remaining_fraction"])?;
                window(Some(100. * (1. - left)), &item["reset_time"], minutes)
            })
        }
        // `grok usage --json`
        "grok" if raw.get("usedPercent").is_some() => {
            plan = plan_name(&raw["plan"]);
            let minutes = if raw["period"]
                .as_str()
                .is_some_and(|p| p.to_ascii_lowercase().contains("month"))
            {
                MONTH
            } else {
                WEEK
            };
            [
                window(number(&raw["usedPercent"]), &raw["resetsAt"], minutes),
                None,
            ]
        }
        "grok" => {
            let config = raw.get("config").unwrap_or(raw);
            let end = config["currentPeriod"]
                .get("end")
                .unwrap_or(&config["billingPeriodEnd"]);
            let weekly = window(number(&config["creditUsagePercent"]), end, WEEK);
            let monthly = window(
                share(
                    number(&config["used"]["val"]),
                    number(&config["monthlyLimit"]["val"]),
                ),
                end,
                MONTH,
            );
            [weekly, monthly]
        }
        "cursor" => {
            plan = plan_name(&raw["membershipType"]);
            let pool = &raw["individualUsage"]["plan"];
            let end = &raw["billingCycleEnd"];
            let total = number(&pool["totalPercentUsed"])
                .or_else(|| share(number(&pool["used"]), number(&pool["limit"])));
            [
                window(total, end, MONTH),
                window(number(&pool["apiPercentUsed"]), end, MONTH),
            ]
        }
        "copilot" => {
            let reset = raw
                .get("quota_reset_date_utc")
                .unwrap_or(&raw["quota_reset_date"]);
            // The plain reset date has no time of day.
            let reset = match reset.as_str() {
                Some(day) if day.len() == 10 => json!(format!("{day}T00:00:00Z")),
                _ => reset.clone(),
            };
            ["premium_interactions", "chat"].map(|key| {
                let item = &raw["quota_snapshots"][key];
                if item["unlimited"] == true {
                    return None;
                }
                let left = number(&item["percent_remaining"])?;
                window(Some(100. - left), &reset, MONTH)
            })
        }
        "opencode" => {
            let read = |key: &str, minutes| {
                let item = &raw["usage"][key];
                window(number(&item["percent"]), &item["resetsAt"], minutes)
            };
            // Two slots: the short window and whichever long one is closer to empty.
            let long = [read("weekly", WEEK), read("monthly", MONTH)]
                .into_iter()
                .flatten()
                .min_by_key(|l| l.left);
            [read("rolling", HOURS_5), long]
        }
        "openrouter" => {
            let data = &raw["data"];
            let limit = number(&data["limit"]);
            let used = number(&data["limit_remaining"])
                .zip(limit)
                .map(|(left, limit)| limit - left);
            let minutes = match data["limit_reset"].as_str() {
                Some("daily") => 1_440,
                Some("weekly") => WEEK,
                _ => MONTH,
            };
            [window(share(used, limit), &Value::Null, minutes), None]
        }
        "zai" => {
            let mut limits: Vec<(u64, crate::data::Limit)> = raw["data"]["limits"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| l["type"] != "TIME_LIMIT")
                .filter_map(|l| {
                    // Units used by the API: 3 = hours, 6 = weeks, 5 = months.
                    let unit = match l["unit"].as_u64()? {
                        3 => 60,
                        6 => WEEK,
                        5 => MONTH,
                        1 => 1_440,
                        _ => return None,
                    };
                    let minutes = unit * l["number"].as_u64()?;
                    let limit = window(number(&l["percentage"]), &l["nextResetTime"], minutes)?;
                    Some((minutes, limit))
                })
                .collect();
            limits.sort_by_key(|(minutes, _)| *minutes);
            [0, 1].map(|k| limits.get(k).map(|(_, l)| *l))
        }
        "kimi" => {
            let read = |d: &Value, minutes| {
                let limit = number(&d["limit"]);
                let used = number(&d["used"]).or_else(|| Some(limit? - number(&d["remaining"])?));
                let reset = d.get("resetTime").unwrap_or(&d["resetAt"]);
                window(share(used, limit), reset, minutes)
            };
            [
                read(&raw["limits"][0]["detail"], HOURS_5),
                read(&raw["usage"], WEEK),
            ]
        }
        "elevenlabs" => {
            plan = plan_name(&raw["tier"]);
            [
                window(
                    share(
                        number(&raw["character_count"]),
                        number(&raw["character_limit"]),
                    ),
                    &raw["next_character_count_reset_unix"],
                    MONTH,
                ),
                None,
            ]
        }
        _ => [None, None],
    };
    if pair.iter().all(Option::is_none) {
        (Err("No quota reported"), plan)
    } else {
        (Ok(pair), plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left(method: &str, raw: Value) -> [Option<u8>; 2] {
        parse(method, &raw).0.unwrap().map(|l| l.map(|l| l.left))
    }

    #[test]
    fn each_response_shape_maps_to_remaining_percent() {
        assert_eq!(
            left(
                "codex",
                json!({"rate_limit":{"primary_window":{"used_percent":16,"reset_at":123,"limit_window_seconds":18000},"secondary_window":{"used_percent":100}}})
            ),
            [Some(84), Some(0)]
        );
        assert_eq!(
            left(
                "claude",
                json!({"five_hour":{"utilization":4.5,"resets_at":"2026-01-01T00:00:00Z"}})
            ),
            [Some(96), None]
        );
        assert_eq!(
            left(
                "agy",
                json!({"command":{"data":{"groups":[{"buckets":[{"id":"gemini-5h","remaining_fraction":0.52},{"id":"gemini-weekly","disabled":true,"remaining_fraction":1}]}]}}})
            ),
            [Some(52), None]
        );
        assert_eq!(
            left("grok", json!({"usedPercent":30,"period":"weekly"})),
            [Some(70), None]
        );
        assert_eq!(
            left(
                "grok",
                json!({"config":{"creditUsagePercent":10,"used":{"val":"25"},"monthlyLimit":{"val":100}}})
            ),
            [Some(90), Some(75)]
        );
        assert_eq!(
            left(
                "cursor",
                json!({"individualUsage":{"plan":{"totalPercentUsed":40,"apiPercentUsed":10}}})
            ),
            [Some(60), Some(90)]
        );
        assert_eq!(
            left(
                "copilot",
                json!({"quota_snapshots":{"premium_interactions":{"percent_remaining":25},"chat":{"unlimited":true}}})
            ),
            [Some(25), None]
        );
        assert_eq!(
            left(
                "opencode",
                json!({"usage":{"rolling":{"percent":1},"weekly":{"percent":2}}})
            ),
            [Some(99), Some(98)]
        );
        assert_eq!(
            left(
                "openrouter",
                json!({"data":{"limit":10,"limit_remaining":4}})
            ),
            [Some(40), None]
        );
        assert_eq!(
            left(
                "zai",
                json!({"data":{"limits":[{"type":"TOKENS_LIMIT","unit":6,"number":1,"percentage":30},{"type":"TOKENS_LIMIT","unit":3,"number":5,"percentage":20},{"type":"TIME_LIMIT","unit":5,"number":1,"percentage":99}]}})
            ),
            [Some(80), Some(70)]
        );
        assert_eq!(
            left(
                "kimi",
                json!({"usage":{"limit":"100","remaining":"75"},"limits":[{"detail":{"limit":"50","used":"5"}}]})
            ),
            [Some(90), Some(75)]
        );
        assert_eq!(
            left(
                "elevenlabs",
                json!({"character_count":1,"character_limit":4})
            ),
            [Some(75), None]
        );
    }

    #[test]
    fn an_exhausted_month_is_not_hidden_by_a_fresh_week() {
        let raw = json!({"usage":{"rolling":{"percent":0},"weekly":{"percent":0},"monthly":{"percent":100}}});
        assert_eq!(left("opencode", raw), [Some(100), Some(0)]);
    }

    #[test]
    fn missing_or_unlimited_quota_is_never_zero_percent() {
        for (method, raw) in [
            ("openrouter", json!({"data":{"limit":null,"usage":3}})),
            ("claude", json!({"five_hour":{"utilization":103}})),
            (
                "copilot",
                json!({"quota_snapshots":{"chat":{"unlimited":true}}}),
            ),
            ("grok", json!({})),
        ] {
            assert_eq!(parse(method, &raw).0, Err("No quota reported"), "{method}");
        }
    }

    #[test]
    fn grok_prefers_the_xai_login_and_flags_cursor_issued_ones() {
        let both = json!({"cursor::a":{"key":"c"},"https://auth.x.ai::b":{"key":"x"}});
        assert!(!grok_entry(&both).unwrap().0);
        assert!(grok_entry(&json!({"cursor::a":{"key":"c"}})).unwrap().0);
        assert!(grok_entry(&json!({})).is_none());
    }

    #[test]
    fn methods_are_unique_and_legacy_records_resolve() {
        let mut ids = std::collections::HashSet::new();
        for m in METHODS {
            assert!(ids.insert(m.id));
            assert!(m.guide.starts_with("https://"));
            assert_eq!(m.kind == Kind::Cli, !m.bin.is_empty());
        }
        assert_eq!(
            method_of(&json!({"provider":"Antigravity"})).unwrap().id,
            "agy"
        );
        assert_eq!(
            method_of(&json!({"provider":"Grok Build","via":"grok"}))
                .unwrap()
                .id,
            "grok"
        );
        assert!(method_of(&json!({"provider":"Nope"})).is_none());
    }
}

#[cfg(test)]
mod live {
    use super::*;
    // Real accounts on this machine. Prints no identity or token.
    #[test]
    #[ignore]
    fn smoke() {
        for m in METHODS.iter().filter(|m| m.kind == Kind::Cli) {
            match identity(m, "default") {
                Err(e) => println!("{:8} identity: {e}", m.id),
                Ok(i) => {
                    let record = json!({"provider":m.provider,"via":m.id,"email":i.email,"account":i.account});
                    match usage(&record) {
                        Ok((l, plan)) => println!(
                            "{:8} ok {:?} plan={plan:?}",
                            m.id,
                            l.map(|l| l.map(|l| l.left))
                        ),
                        Err(e) => println!("{:8} usage: {e}", m.id),
                    }
                }
            }
        }
    }
}
