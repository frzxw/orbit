//! Cross-platform HTTPS requests for quota checks and Claude OAuth token exchange/refresh.
//! Uses WinHTTP on Windows and system `curl` (reading headers via stdin config so tokens
//! never appear in process arguments) on Linux and macOS.
use serde_json::Value;

#[cfg(windows)]
pub fn usage(provider: &str, profile: &Value) -> Result<Value, &'static str> {
    crate::native::usage(provider, profile)
}

#[cfg(windows)]
pub fn exchange_claude_code(
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<Value, &'static str> {
    crate::native::exchange_claude_code(code, verifier, redirect_uri)
}

#[cfg(not(windows))]
fn curl_request(
    method: &str,
    url: &str,
    headers: &[String],
    body: Option<&[u8]>,
    account: Option<&str>,
) -> Result<Vec<u8>, &'static str> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut cfg = String::new();
    for h in headers {
        if h.contains(['\r', '\n', '\0']) {
            return Err("Invalid session");
        }
        let escaped = h.replace('\\', "\\\\").replace('"', "\\\"");
        cfg.push_str(&format!("header = \"{escaped}\"\n"));
    }
    let mut cmd = Command::new("curl");
    cmd.args([
        "--silent",
        "--show-error",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-redirs",
        "0",
        "--max-time",
        "20",
        "-X",
        method,
        "--config",
        "-",
        "-w",
        "\n%{http_code}",
    ]);
    let mut tmp_body = None;
    if let Some(payload) = body {
        let path = std::env::temp_dir().join(format!(
            "orbit-req-{}-{}.json",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::write(&path, payload).map_err(|_| "Unable to refresh")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        cmd.arg("--data-binary").arg(format!("@{}", path.display()));
        tmp_body = Some(path);
    }
    cmd.arg(url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|_| "Network unavailable")?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes());
    }
    let output = child.wait_with_output().map_err(|_| "Unable to refresh")?;
    if let Some(path) = tmp_body {
        let _ = std::fs::remove_file(path);
    }
    if !output.status.success() {
        return Err("Unable to refresh");
    }
    let out = output.stdout;
    let split = out
        .iter()
        .rposition(|&b| b == b'\n')
        .ok_or("Invalid response")?;
    let status: u32 = std::str::from_utf8(&out[split + 1..])
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .ok_or("Invalid response")?;
    match status {
        200 => Ok(out[..split].to_vec()),
        400 | 401 | 403 => Err("Sign in required"),
        429 => {
            if let Some(name) = account {
                crate::cooldown::record(name, "3600");
            }
            Err("Rate limited")
        }
        _ => Err("Unable to refresh"),
    }
}

#[cfg(not(windows))]
pub fn exchange_claude_code(
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<Value, &'static str> {
    let body = serde_json::json!({
        "grant_type": "authorization_code",
        "code": code,
        "redirect_uri": redirect_uri,
        "client_id": crate::oauth::CLAUDE_CLIENT_ID,
        "code_verifier": verifier,
    });
    let payload = serde_json::to_vec(&body).map_err(|_| "Invalid session")?;
    let bytes = curl_request(
        "POST",
        "https://platform.claude.com/v1/oauth/token",
        &[
            "Content-Type: application/json".into(),
            "Accept: application/json".into(),
        ],
        Some(&payload),
        None,
    )?;
    serde_json::from_slice(&bytes).map_err(|_| "Invalid response")
}

#[cfg(not(windows))]
fn refresh_claude(refresh_token: &str) -> Result<(String, Option<String>, i64), &'static str> {
    let body = serde_json::json!({
        "grant_type": "refresh_token",
        "refresh_token": refresh_token,
        "client_id": crate::oauth::CLAUDE_CLIENT_ID,
    });
    let payload = serde_json::to_vec(&body).map_err(|_| "Invalid session")?;
    let bytes = curl_request(
        "POST",
        "https://platform.claude.com/v1/oauth/token",
        &[
            "Content-Type: application/json".into(),
            "Accept: application/json".into(),
        ],
        Some(&payload),
        None,
    )?;
    let parsed: Value = serde_json::from_slice(&bytes).map_err(|_| "Invalid response")?;
    let access = parsed["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("Sign in required")?
        .to_string();
    let next_refresh = parsed["refresh_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let expires_in = parsed["expires_in"].as_i64().unwrap_or(28800).max(60);
    let expires_at = chrono::Utc::now().timestamp_millis() + expires_in * 1000;
    Ok((access, next_refresh, expires_at))
}

#[cfg(not(windows))]
pub fn usage(provider: &str, profile: &Value) -> Result<Value, &'static str> {
    let name = format!(
        "{} {}",
        provider,
        profile["email"].as_str().ok_or("No account email")?
    );
    if crate::cooldown::remaining(&name) > 0 {
        return Err("Rate limited");
    }
    if provider == "Claude" {
        let refresh = profile["refresh"].as_str().filter(|s| !s.is_empty());
        let now_ms = chrono::Utc::now().timestamp_millis();
        let expiring = profile["expires_at"]
            .as_i64()
            .is_some_and(|exp| exp <= now_ms + 60_000);
        if !expiring && let Some(access) = profile["access"].as_str().filter(|s| !s.is_empty()) {
            match curl_request(
                "GET",
                "https://api.anthropic.com/api/oauth/usage",
                &[
                    format!("Authorization: Bearer {access}"),
                    "anthropic-beta: oauth-2025-04-20".into(),
                    "Accept: application/json".into(),
                ],
                None,
                Some(&name),
            ) {
                Ok(bytes) => {
                    return serde_json::from_slice(&bytes).map_err(|_| "Invalid response");
                }
                Err("Sign in required") if refresh.is_some() => {}
                Err(err) => return Err(err),
            }
        }
        let token = refresh.ok_or("Sign in required")?;
        let (access, next_refresh, expires_at) = refresh_claude(token)?;
        crate::accounts::update_claude_tokens(
            profile,
            &access,
            next_refresh.as_deref(),
            expires_at,
        );
        let bytes = curl_request(
            "GET",
            "https://api.anthropic.com/api/oauth/usage",
            &[
                format!("Authorization: Bearer {access}"),
                "anthropic-beta: oauth-2025-04-20".into(),
                "Accept: application/json".into(),
            ],
            None,
            Some(&name),
        )?;
        return serde_json::from_slice(&bytes).map_err(|_| "Invalid response");
    }
    let access = profile["access"].as_str().ok_or("Sign in required")?;
    let id = profile["account"].as_str().ok_or("No account ID")?;
    let bytes = curl_request(
        "GET",
        "https://chatgpt.com/backend-api/wham/usage",
        &[
            format!("Authorization: Bearer {access}"),
            format!("ChatGPT-Account-Id: {id}"),
            "Accept: application/json".into(),
        ],
        None,
        Some(&name),
    )?;
    serde_json::from_slice(&bytes).map_err(|_| "Invalid response")
}
