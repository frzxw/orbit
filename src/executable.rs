use std::{env, path::PathBuf};
pub fn executable(bin: &str) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME")) {
        dirs.push(PathBuf::from(home).join(".local/bin"));
    }
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        if bin == "agy" {
            dirs.push(local.join("agy/bin"));
        }
        if bin == "codex" {
            dirs.push(local.join("Programs/Codex"));
        }
        if bin == "cursor-agent" {
            dirs.push(local.join("cursor-agent"));
        }
        if bin == "gh" {
            dirs.push(local.join("Programs/GitHub CLI"));
        }
        if bin == "ollama" {
            dirs.push(local.join("Programs/Ollama"));
        }
    }
    if let Some(paths) = env::var_os("PATH") {
        dirs.extend(env::split_paths(&paths));
    }
    if let Some(root) = env::var_os("APPDATA") {
        dirs.push(PathBuf::from(root).join("npm"));
    }
    let extensions: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd"]
    } else {
        &[""]
    };
    let found = dirs
        .into_iter()
        .filter(|p| p.is_absolute())
        .find_map(|dir| {
            extensions
                .iter()
                .map(|ext| dir.join(format!("{bin}{ext}")))
                .find(|p| p.is_file())
        });
    #[cfg(windows)]
    if bin == "codex" && found.is_none() {
        return store_codex();
    }
    found
}

#[cfg(windows)]
fn store_codex() -> Option<PathBuf> {
    use std::{os::windows::process::CommandExt, process::Command, sync::OnceLock};
    static CACHED: OnceLock<PathBuf> = OnceLock::new();
    if let Some(path) = CACHED.get().filter(|path| path.is_file()) {
        return Some(path.clone());
    }
    let root = PathBuf::from(env::var_os("SystemRoot")?);
    if !root.is_absolute() {
        return None;
    }
    let output=Command::new(root.join("System32/WindowsPowerShell/v1.0/powershell.exe"))
        .args(["-NoProfile","-NonInteractive","-Command","[Console]::OutputEncoding=[Text.Encoding]::UTF8; (Get-AppxPackage OpenAI.Codex).InstallLocation"])
        .creation_flags(0x08000000).output().ok()?;
    let exe = PathBuf::from(String::from_utf8(output.stdout).ok()?.trim())
        .join("app/resources/codex.exe");
    if !output.status.success() || !exe.is_absolute() || !exe.is_file() {
        return None;
    }
    let _ = CACHED.set(exe.clone());
    Some(exe)
}
