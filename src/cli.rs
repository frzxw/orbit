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
    crate::executable::executable("codex").ok_or(err)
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
pub fn login(folder: &str) -> Result<std::process::Child> {
    let private = Path::new(folder);
    let exe = codex_exe()?;
    let parent = env("LOCALAPPDATA")?.join("Orbit");
    if private.parent() != Some(parent.as_path()) {
        return Err("Invalid login folder.");
    }
    fs::create_dir_all(parent)
        .and_then(|_| fs::create_dir(private))
        .map_err(|_| "Cannot create a new CLI profile.")?;
    command(&exe, private)?
        .arg("login")
        .creation_flags(NEW_CONSOLE)
        .spawn()
        .map_err(|_| "Cannot start Codex login.")
}
pub fn open(slot: usize, check_only: bool) -> Result<()> {
    let profiles = native::profiles().ok_or("Link this account first.")?;
    let expected = profiles.get(slot).ok_or("Link this account first.")?;
    if let Some(host) = crate::host_session::linked(expected)? {
        crate::host_session::verify(expected, &crate::host_session::identity(&host)?)?;
        return if check_only {
            host.apply("check")
        } else {
            host.open_terminal()
        };
    }
    if expected["provider"] != "Codex" {
        let kind = match expected["provider"].as_str() {
            Some("Claude") => "claude",
            Some("Antigravity") => "agy",
            _ => return Err("Unsupported provider."),
        };
        if accounts::current_session(expected).is_none() {
            return Err("The active session no longer matches. Check the account again.");
        }
        let id = expected["home"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("default");
        return if check_only {
            crate::profiles::command(kind, id, false).map(|_| ())
        } else {
            crate::profiles::launch(kind, id, false)
        };
    }
    for home in codex_homes(expected, slot)? {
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

pub fn codex_homes(expected: &serde_json::Value, slot: usize) -> Result<Vec<PathBuf>> {
    let index = expected["cache_index"]
        .as_u64()
        .unwrap_or(slot as u64)
        .saturating_add(1);
    let private = env("LOCALAPPDATA")?
        .join("Orbit")
        .join(format!("codex-{index}"));
    let mut homes = vec![
        private,
        env("USERPROFILE")?.join(".codex"),
        env("APPDATA")?.join("orca/codex-runtime-home/home"),
    ];
    if let Some(path) = expected["home"].as_str() {
        homes.insert(0, path.into());
    }
    homes.retain(|home| {
        accounts::session("Codex", &home.to_string_lossy()).is_ok_and(|candidate| {
            candidate["email"] == expected["email"] && candidate["account"] == expected["account"]
        })
    });
    Ok(homes)
}

pub fn linked_models(slot: usize, name: &str) -> Result<Vec<String>> {
    let profiles = native::profiles().ok_or("Link this account first.")?;
    let p = profiles.get(slot).ok_or("Link this account first.")?;
    let (provider, email) = name.split_once(' ').ok_or("Account changed")?;
    if p["provider"] != provider || p["email"] != email {
        return Err("Account changed");
    }
    if let Some(host) = crate::host_session::linked(p)? {
        crate::host_session::verify(p, &crate::host_session::identity(&host)?)?;
        return host.models();
    }
    let id = p["home"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("default");
    match provider {
        "Antigravity" => {
            let (who, ids) = crate::inventory::models(id)?;
            if !who.eq_ignore_ascii_case(email) {
                return Err("Account changed");
            }
            Ok(ids)
        }
        "Codex" => codex_homes(p, slot)?
            .iter()
            .find_map(|dir| crate::inventory::read_list("codex", dir).ok().map(|v| v.0))
            .ok_or("Open the matching Codex profile to refresh its model cache."),
        "Claude" => {
            if accounts::current_session(p).is_none() {
                return Err("Use /model in Claude Code to check access.");
            }
            crate::inventory::local_list("claude", id).map(|v| v.0)
        }
        _ => Err("Unknown provider."),
    }
}
