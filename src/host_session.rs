//! A linked account stores the destination and identity, never a host access token.
use crate::remote::Profile;
use serde_json::{Value, json};
use std::{
    io::Read,
    process::Stdio,
    sync::mpsc,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, &'static str>;

pub fn linked(record: &Value) -> Result<Option<Profile>> {
    let Some(value) = record.get("remote") else {
        return Ok(None);
    };
    let host: Profile = serde_json::from_value(value.clone()).map_err(|_| "Invalid profile")?;
    if kind(record["provider"].as_str().unwrap_or_default())? != host.provider {
        return Err("Invalid profile");
    }
    Ok(Some(host))
}

pub fn kind(provider: &str) -> Result<&'static str> {
    match provider {
        "Claude" => Ok("claude"),
        "Codex" => Ok("codex"),
        "Antigravity" => Ok("agy"),
        _ => Err("Unsupported provider."),
    }
}

fn read(host: &Profile, action: &str) -> Result<Value> {
    let mut child = host
        .command(action)?
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "Cannot start SSH or WSL.")?;
    let mut stdout = child.stdout.take().expect("piped stdout").take(65537);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut data = Vec::new();
        let _ = tx.send(stdout.read_to_end(&mut data).map(|_| data));
    });
    // Closing stdout alone is not proof that a remote command exited.
    let deadline = Instant::now() + Duration::from_secs(45);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(60)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Connection timed out.");
            }
        }
    };
    let data = rx
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .ok()
        .and_then(|result| result.ok())
        .filter(|bytes| bytes.len() <= 65536)
        .ok_or("Could not verify the remote profile.")?;
    match status.code() {
        Some(0) => {
            serde_json::from_slice(&data).map_err(|_| "Could not verify the remote profile.")
        }
        Some(41) => Err("CLI missing on this host. Choose Set up."),
        Some(42) => Err("Sign in required"),
        Some(47) => Err("Install Python 3 on this host."),
        Some(255) => Err("SSH failed. Check the host, key and fingerprint in a terminal."),
        _ => Err("Could not verify the remote profile."),
    }
}

pub fn identity(host: &Profile) -> Result<Value> {
    let raw = read(host, "identity")?;
    let email = raw["email"]
        .as_str()
        .filter(|e| {
            e.contains('@')
                && e.len() <= 320
                && !e.contains(char::is_whitespace)
                && !e.contains(char::is_control)
        })
        .ok_or("No account email in this session.")?;
    let mut record = json!({"email":email,"remote":host});
    if host.provider == "codex" {
        record["account"] = json!(
            raw["account"]
                .as_str()
                .filter(|id| !id.is_empty() && id.len() <= 128 && !id.contains(char::is_control))
                .ok_or("No account ID")?
        );
    }
    Ok(record)
}

pub fn verify(record: &Value, raw: &Value) -> Result<()> {
    if raw["email"] != record["email"] || raw["account"] != record["account"] {
        return Err("Account changed");
    }
    Ok(())
}

pub fn usage(record: &Value) -> Result<Value> {
    let host = linked(record)?.ok_or("Invalid profile")?;
    let name = format!(
        "{} {}",
        record["provider"].as_str().ok_or("Invalid profile")?,
        record["email"].as_str().ok_or("No account email")?
    );
    if crate::cooldown::remaining(&name) > 0 {
        return Err("Rate limited");
    }
    let raw = read(&host, "quota")?;
    if let Some(header) = raw["retry"].as_str() {
        crate::cooldown::record(&name, header);
        return Err("Rate limited");
    }
    verify(record, &raw)?;
    Ok(raw)
}
