//! Sign in with a provider-owned helper running without a terminal window.
use crate::{accounts, browser::Worker, cli, profiles};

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

pub fn local_command(kind: &str, folder: &str, pair: bool) -> Result<std::process::Command> {
    let mut command = profiles::command(kind, folder, true)?;
    match kind {
        "claude" => {
            command.args(["auth", "login"]);
        }
        "agy" => {
            command.arg("login");
            if pair {
                command.arg("--no-browser");
            }
        }
        "codex" => {
            command.arg("login");
        }
        _ => return Err("Unsupported provider."),
    }
    Ok(command)
}

pub fn login(provider: &str, folder: &str, pair: bool, worker: Worker) -> Result<Identity> {
    let command = if provider == "Codex" {
        cli::login(folder)?
    } else {
        let kind = crate::host_session::kind(provider)?;
        if profiles::folder(kind, folder)?.is_none_or(|p| p.exists()) {
            return Err("Choose a new profile for sign-in.");
        }
        local_command(kind, folder, pair)?
    };
    worker.run(command, provider)?;
    inspect(provider, folder)
}

pub fn host_login(
    host: &crate::remote::Profile,
    action: &str,
    provider: &str,
    worker: Worker,
) -> Result<Identity> {
    let cmd = host.command(match action {
        "setup" => "provision",
        "pair" => "challenge",
        _ => "browser",
    })?;
    worker.run(cmd, provider)?;
    let data = crate::host_session::identity(host)?;
    host.store(true)?;
    Ok((
        data["email"]
            .as_str()
            .ok_or("No account email in this session.")?
            .into(),
        data["account"].as_str().map(str::to_owned),
    ))
}
