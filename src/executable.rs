use std::{env, path::PathBuf};
pub fn executable(bin: &str) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    // Where the official installers put a CLI. Orbit's own PATH is older than a fresh install.
    let mut installed = Vec::new();
    if let Some(home) = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME")) {
        let home = PathBuf::from(home);
        dirs.push(home.join(".local/bin"));
        match bin {
            "grok" => installed.push(home.join(".grok/bin")),
            "amp" => installed.push(home.join(".amp/bin")),
            _ => {}
        }
    }
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        if bin == "agy" {
            dirs.push(local.join("agy/bin"));
        }
        if bin == "codex" {
            dirs.push(local.join("Programs/Codex"));
            installed.push(local.join("Programs/OpenAI/Codex/bin"));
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
    if let ("gh", Some(root)) = (bin, env::var_os("ProgramFiles")) {
        installed.push(PathBuf::from(root).join("GitHub CLI"));
    }
    dirs.extend(installed);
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
