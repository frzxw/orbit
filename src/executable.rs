use std::{env, path::PathBuf};
pub fn executable(bin: &str) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = env::var_os("USERPROFILE") {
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
    dirs.into_iter()
        .filter(|p| p.is_absolute())
        .find_map(|dir| {
            extensions
                .iter()
                .map(|ext| dir.join(format!("{bin}{ext}")))
                .find(|p| p.is_file())
        })
}
