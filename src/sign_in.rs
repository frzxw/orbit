//! The provider owns the terminal, browser and authorization code. Only the
//! public identity crosses the worker boundary before the user confirms.
use crate::{accounts, cli, profiles};
use std::{
    os::windows::process::CommandExt,
    sync::mpsc,
    time::{Duration, Instant},
};

pub type Identity = (String, Option<String>);
type Result<T> = std::result::Result<T, &'static str>;

pub fn inspect(provider: &str, folder: &str) -> Result<Identity> {
    let profile = accounts::session(provider, folder)?;
    let email = profile["email"]
        .as_str()
        .filter(|v| v.contains('@') && !v.contains(char::is_whitespace))
        .ok_or("No email found. Sign in to a personal or work account first.")?;
    Ok((email.into(), profile["account"].as_str().map(str::to_owned)))
}

pub fn login(
    provider: &str,
    folder: &str,
    pairing: bool,
    stop: mpsc::Receiver<()>,
) -> Result<Identity> {
    let mut child = match provider {
        "Codex" => cli::login(folder)?,
        "Claude" | "Antigravity" => {
            let kind = if provider == "Claude" {
                "claude"
            } else {
                "agy"
            };
            if profiles::folder(kind, folder)?.is_none_or(|p| p.exists()) {
                return Err("Choose a new profile for sign-in.");
            }
            let mut command = profiles::command(kind, folder, true)?;
            if kind == "claude" {
                command.args(["auth", "login"]);
            } else {
                command.arg("login");
                if pairing {
                    command.arg("--no-browser");
                }
            }
            command
                .creation_flags(0x10)
                .spawn()
                .map_err(|_| "Could not open the provider terminal.")?
        }
        _ => return Err("Unsupported provider."),
    };
    let started = Instant::now();
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                return Err("Sign-in did not finish. Try again or use an existing session.");
            }
            return inspect(provider, folder);
        }
        let expired = started.elapsed() >= Duration::from_secs(600);
        if expired
            || !matches!(
                stop.recv_timeout(Duration::from_millis(200)),
                Err(mpsc::RecvTimeoutError::Timeout)
            )
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(if expired {
                "Sign-in timed out. Start again for a new link."
            } else {
                "Sign-in cancelled. No account was linked."
            });
        }
    }
}
