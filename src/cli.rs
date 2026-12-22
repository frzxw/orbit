//! Start a separate console without changing any running CLI's login or environment.
use crate::{accounts, native};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
const NO_WINDOW: u32 = 0x08000000;
const NEW_CONSOLE: u32 = 0x10;
type Result<T> = std::result::Result<T, &'static str>;
fn env(name: &str) -> Result<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .ok_or("Windows profile unavailable.")
}
fn codex_exe() -> Result<PathBuf> {
    let err = "Install Codex for Windows or the Codex CLI.";
    let local = env("LOCALAPPDATA")?;
    for path in [
        env("USERPROFILE")?.join(".local/bin/codex.exe"),
        local.join("Programs/Codex/codex.exe"),
    ] {
        if path.is_file() {
            return Ok(path);
        }
    }
    let output=Command::new(env("SystemRoot")?.join("System32/WindowsPowerShell/v1.0/powershell.exe"))
        .args(["-NoProfile","-NonInteractive","-Command","[Console]::OutputEncoding=[Text.Encoding]::UTF8; (Get-AppxPackage OpenAI.Codex).InstallLocation"])
        .creation_flags(NO_WINDOW).output().map_err(|_|err)?;
    let root = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    let exe = root.join("app/resources/codex.exe");
    if !root.is_absolute() || !exe.is_file() {
        return Err(err);
    }
    Ok(exe)
}
fn command(exe: &Path, home: &Path) -> Result<Command> {
    let mut cmd = Command::new(exe);
    cmd.env("CODEX_HOME", home)
        .env_remove("OPENAI_API_KEY")
        .env_remove("CODEX_API_KEY")
        .env_remove("CODEX_ACCESS_TOKEN")
        .current_dir(env("USERPROFILE")?)
        .args(["-c", "cli_auth_credentials_store=\"file\""]);
    Ok(cmd)
}
pub fn open(slot: usize, login: bool, check_only: bool) -> Result<()> {
    let local = env("LOCALAPPDATA")?;
    let private = local.join("Orbit").join(format!("codex-{}", slot + 1));

    if login {
        if private.join("auth.json").exists() {
            return Err(
                "This slot already has a CLI profile. Link its folder or use another slot.",
            );
        }
        fs::create_dir_all(&private).map_err(|_| "Cannot create a CLI profile.")?;
        command(&codex_exe()?, &private)?
            .arg("login")
            .creation_flags(NEW_CONSOLE)
            .spawn()
            .map_err(|_| "Cannot start Codex login.")?;
        return Ok(());
    }
    let profiles = native::profiles().ok_or("Link this account first.")?;
    let expected = &profiles[slot];
    let mut homes = vec![
        private,
        env("USERPROFILE")?.join(".codex"),
        env("APPDATA")?.join("orca/codex-runtime-home/home"),
    ];
    if let Some(path) = expected["home"].as_str() {
        homes.insert(0, path.into());
    }
    for home in homes {
        let Ok(candidate) = accounts::session(slot, &home.to_string_lossy()) else {
            continue;
        };
        if candidate["email"] != expected["email"] || candidate["account"] != expected["account"] {
            continue;
        }
        let exe = codex_exe()?;
        let status = command(&exe, &home)?
            .args(["login", "status"])
            .creation_flags(NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !status.is_ok_and(|s| s.success()) {
            continue;
        }
        if !check_only {
            command(&exe, &home)?
                .creation_flags(NEW_CONSOLE)
                .spawn()
                .map_err(|_| "Could not open Codex.")?;
        }
        return Ok(());
    }
    Err("No matching CLI session. Link a profile folder or choose Sign in once.")
}
