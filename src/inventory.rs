//! Provider model discovery never sends a prompt. A cache is not proof of access.
use crate::profiles;
use serde_json::Value;
use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, &'static str>;
fn identity(id: &str) -> Result<String> {
    let dir = profiles::folder("agy", id)?
        .or_else(|| {
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
        })
        .ok_or("No home.")?;
    let data = fs::read(dir.join(".gemini/antigravity-cli/antigravity-oauth-token"))
        .map_err(|_| "Sign in to this agy profile.")?;
    let value: Value = serde_json::from_slice(&data).map_err(|_| "Unreadable login.")?;
    value["id_token_email"]
        .as_str()
        .filter(|s| s.contains('@'))
        .map(str::to_ascii_lowercase)
        .ok_or("Account identity unknown.")
}
pub fn models(id: &str) -> Result<(String, Vec<String>)> {
    let who = identity(id)?;
    let mut cmd = profiles::command("agy", id, false)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let ids = command_models(cmd.arg("models"))?;
    if identity(id)? != who {
        return Err("Account changed during discovery.");
    }
    Ok((who, ids))
}
pub fn command_models(cmd: &mut std::process::Command) -> Result<Vec<String>> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "Could not start model discovery.")?;
    let stdout = child.stdout.take().ok_or("Missing output.")?;
    let reader = std::thread::spawn(move || {
        let mut data = Vec::new();
        stdout
            .take(1024 * 1024)
            .read_to_end(&mut data)
            .map(|_| data)
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => break,
            Ok(None) if start.elapsed() < Duration::from_secs(30) => {
                std::thread::sleep(Duration::from_millis(60))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Model discovery failed or timed out.");
            }
        }
    }
    let output = reader
        .join()
        .ok()
        .and_then(|r| r.ok())
        .ok_or("No model response.")?;
    let ids = parse_models(&String::from_utf8_lossy(&output));
    if ids.is_empty() {
        return Err("No supported model list returned.");
    }
    Ok(ids)
}
pub fn parse_models(text: &str) -> Vec<String> {
    let mut ids: Vec<_> = text
        .lines()
        .filter_map(|l| l.split_once('\t').map(|p| p.0))
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-/:[]".contains(&b))
        })
        .map(str::to_string)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

pub fn local_list(kind: &str, id: &str) -> Result<(Vec<String>, Option<String>)> {
    let dir = profiles::folder(kind, id)?
        .or_else(|| {
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|v| PathBuf::from(v).join(if kind == "codex" { ".codex" } else { ".claude" }))
        })
        .ok_or("No home.")?;
    read_list(kind, &dir)
}
pub fn read_list(kind: &str, dir: &Path) -> Result<(Vec<String>, Option<String>)> {
    let (file, error) = match kind {
        "codex" => (
            "models_cache.json",
            "Open Codex in this profile to populate its cache.",
        ),
        "claude" => (
            "settings.json",
            "Use /model in Claude Code to check access.",
        ),
        _ => return Err("Unknown provider."),
    };
    let mut bytes = Vec::new();
    fs::File::open(dir.join(file))
        .and_then(|f| f.take(4 * 1024 * 1024).read_to_end(&mut bytes))
        .map_err(|_| error)?;
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| "Unreadable model cache.")?;
    let mut list = Vec::new();
    let values = if kind == "codex" {
        &data["models"]
    } else {
        &data["availableModels"]
    };
    for value in values.as_array().ok_or(error)? {
        let id = if kind == "codex" {
            if value["visibility"] != "list" {
                continue;
            }
            value["slug"].as_str()
        } else {
            value.as_str()
        };
        if let Some(id) = id
            && !id.is_empty()
            && id.len() <= 128
            && !id.chars().any(char::is_control)
            && !list.iter().any(|s| s == id)
        {
            list.push(id.to_owned());
        }
    }
    if list.is_empty() {
        return Err(error);
    }
    Ok((list, data["fetched_at"].as_str().map(str::to_owned)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalogs_are_scoped_to_the_requested_directory() {
        let dir = std::env::temp_dir().join(format!("orbit-inventory-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("models_cache.json"),r#"{"models":[{"slug":"visible","visibility":"list"},{"slug":"hidden","visibility":"hide"}]}"#).unwrap();
        assert_eq!(read_list("codex", &dir).unwrap().0, ["visible"]);
        assert!(read_list("claude", &dir).is_err());
        fs::write(
            dir.join("settings.json"),
            r#"{"availableModels":["sonnet","sonnet","haiku"],"other":"private"}"#,
        )
        .unwrap();
        assert_eq!(read_list("claude", &dir).unwrap().0, ["sonnet", "haiku"]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
