//! Launch provider-owned logins in a child-only environment. No token copying.
use std::{env, fs, path::PathBuf, process::Command};

type Result<T> = std::result::Result<T, &'static str>;
pub const TYPES: [&str; 4] = ["codex", "claude", "agy", "desktop"];
fn local() -> Result<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Windows profile unavailable.")
}
fn root() -> Result<PathBuf> {
    Ok(local()?.join("Orbit/profiles"))
}
pub fn valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}
pub fn list(kind: &str) -> Result<Vec<String>> {
    if !TYPES.contains(&kind) {
        return Err("Unknown profile type.");
    }
    let mut names = vec!["default".to_string()];
    match fs::read_dir(root()?.join(kind)) {
        Ok(files) => {
            for file in files.flatten() {
                let name = file.file_name();
                if let Some(id) = name.to_str().and_then(|s| s.strip_prefix("profile-"))
                    && valid(id)
                    && id != "default"
                    && file.file_type().is_ok_and(|t| t.is_dir())
                {
                    names.push(id.into())
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err("Cannot read profiles."),
    }
    names[1..].sort_unstable();
    Ok(names)
}
pub fn folder(kind: &str, id: &str) -> Result<Option<PathBuf>> {
    if !TYPES.contains(&kind) || !valid(id) {
        return Err("Use lowercase letters, digits, underscores or hyphens for the profile name.");
    }
    if id == "default" {
        return Ok(None);
    }
    Ok(Some(root()?.join(kind).join(format!("profile-{id}"))))
}
pub fn command(kind: &str, id: &str, create: bool) -> Result<Command> {
    let folder = folder(kind, id)?;
    let base = local()?;
    let home = env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("No Windows home.")?;
    let exe = match kind {
        "agy" => base.join("agy/bin/agy.exe"),
        "desktop" => base.join("Programs/antigravity/Antigravity.exe"),
        "claude" | "codex" => {
            let name = format!("{kind}.exe");
            let mut candidates = vec![
                home.join(".local/bin").join(&name),
                base.join("Programs/Codex").join(&name),
            ];
            if let Some(paths) = env::var_os("PATH") {
                candidates.extend(
                    env::split_paths(&paths)
                        .filter(|d| d.is_absolute())
                        .map(|d| d.join(&name)),
                )
            }
            candidates
                .into_iter()
                .find(|p| p.is_file())
                .ok_or("Install the provider CLI for Windows and add it to PATH.")?
        }
        _ => return Err("Unknown provider."),
    };
    if !exe.is_file() {
        return Err("Install the selected application first.");
    }
    let mut cmd = Command::new(exe);
    for key in [
        "CODEX_HOME",
        "OPENAI_API_KEY",
        "CODEX_API_KEY",
        "CODEX_ACCESS_TOKEN",
        "CLAUDE_CONFIG_DIR",
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "GEMINI_API_KEY",
        "GOOGLE_API_KEY",
        "GOOGLE_APPLICATION_CREDENTIALS",
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CODE_USE_VERTEX",
        "CLAUDE_CODE_USE_FOUNDRY",
    ] {
        cmd.env_remove(key);
    }
    if let Some(dir) = folder {
        if create {
            fs::create_dir_all(&dir).map_err(|_| "Cannot create the profile directory.")?
        }
        if !dir.is_dir() {
            return Err("Profile not found. Sign in first.");
        }
        match kind {
            "codex" => {
                cmd.env("CODEX_HOME", dir)
                    .args(["-c", "cli_auth_credentials_store=\"file\""]);
            }
            "claude" => {
                cmd.env("CLAUDE_CONFIG_DIR", dir);
            }
            "agy" => {
                cmd.env("USERPROFILE", &dir).env("HOME", &dir);
            }
            "desktop" => {
                cmd.arg(format!("--user-data-dir={}", dir.join("browser").display()))
                    .env("HOME", &dir)
                    .env("USERPROFILE", &dir)
                    .env("APPDATA", dir.join("Roaming"));
            }
            _ => unreachable!(),
        }
    }
    Ok(cmd)
}
pub fn launch(kind: &str, id: &str, login: bool) -> Result<()> {
    let mut cmd = command(kind, id, login || kind == "desktop")?;
    if login {
        match kind {
            "claude" => {
                cmd.args(["auth", "login"]);
            }
            "codex" | "agy" => {
                cmd.arg("login");
            }
            _ => {}
        }
    } else if kind == "agy" && id != "default" {
        cmd.arg("--no-server");
    }
    #[cfg(windows)]
    if kind != "desktop" {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x10);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|_| "Could not start the selected profile.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn path_components() {
        for bad in ["", "..", "a/b", "x\\y", "A", "x:y", "foo.bar", "foo bar"] {
            assert!(!valid(bad))
        }
        assert!(valid("hydrogen-2"));
        assert!(folder("../", "a").is_err());
    }
}
