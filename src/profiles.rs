//! Launch provider-owned logins in a child-only environment. No token copying.
use std::{env, fs, path::PathBuf, process::Command};

type Result<T> = std::result::Result<T, &'static str>;
pub const TYPES: [&str; 7] = [
    "codex", "claude", "agy", "desktop", "grok", "cursor", "copilot",
];
fn known(kind: &str) -> bool {
    TYPES.contains(&kind) || crate::tools::find(kind).is_some()
}
/// Credentials from the shell that would override the login of a profile.
pub const SECRETS: &[&str] = &[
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
    "GROK_HOME",
    "XAI_API_KEY",
    "CURSOR_API_KEY",
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_HOST",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "COPILOT_GITHUB_TOKEN",
    "HF_TOKEN",
    "HF_TOKEN_PATH",
    "HF_PROFILE",
    "HUGGING_FACE_HUB_TOKEN",
    "CLINE_API_KEY",
    "AUGMENT_SESSION_AUTH",
    "CONTINUE_API_KEY",
    "KIMI_MODEL_NAME",
    "KIMI_MODEL_API_KEY",
    "DASHSCOPE_API_KEY",
    "BAILIAN_CODING_PLAN_API_KEY",
    "BAILIAN_TOKEN_PLAN_API_KEY",
    "QWENCLOUD_API_KEY",
    "QWENCLOUD_TOKEN_PLAN_API_KEY",
];
fn local() -> Result<PathBuf> {
    crate::local::data()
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
    if !known(kind) {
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
    // Accounts linked by earlier versions store the Codex directory itself.
    if kind == "codex" && std::path::Path::new(id).is_absolute() {
        return Ok(Some(id.into()));
    }
    if !known(kind) || !valid(id) {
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
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("No Windows home.")?;
    let exe = match kind {
        "desktop" => base.join("Programs/antigravity/Antigravity.exe"),
        "agy" | "claude" | "codex" | "grok" | "amp" | "muse" => crate::executable::executable(kind)
            .ok_or("Install the provider CLI and add it to PATH.")?,
        "cursor" => crate::executable::executable("cursor-agent")
            .ok_or("Install the Cursor CLI and add it to PATH.")?,
        "copilot" => {
            crate::executable::executable("gh").ok_or("Install GitHub CLI and add it to PATH.")?
        }
        _ => return Err("Unknown provider."),
    };
    if !exe.is_file() {
        return Err("Install the selected application first.");
    }
    let mut cmd = Command::new(exe);
    cmd.current_dir(home);
    for key in SECRETS {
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
            "grok" => {
                cmd.env("GROK_HOME", dir);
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
/// Open the profile's app or CLI in its own window. Only the desktop app may create a profile.
pub fn launch(kind: &str, id: &str) -> Result<()> {
    let mut cmd = command(kind, id, kind == "desktop")?;
    if kind == "agy" && id != "default" {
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
