//! A login belongs to one provider on one host. Never persist SSH or provider secrets.
use crate::{local, profiles, terminal};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, &'static str>;
const SCRIPT: &str = include_str!("remote.sh");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub target: String,
    pub host: String,
    pub provider: String,
    pub name: String,
}

impl Profile {
    pub fn new(target: &str, host: &str, provider: &str, name: &str) -> Result<Self> {
        let host = if target == "wsl" && host.trim().is_empty() {
            "default"
        } else {
            host.trim()
        };
        let name = name.trim();
        terminal::arguments(target, host)?;
        if !matches!(provider, "codex" | "claude" | "agy") {
            return Err("Unknown provider.");
        }
        if !profiles::valid(name) {
            return Err(
                "Use lowercase letters, digits, underscores or hyphens for the profile name.",
            );
        }
        Ok(Self {
            target: target.into(),
            host: host.into(),
            provider: provider.into(),
            name: name.into(),
        })
    }

    pub fn models(&self) -> Result<Vec<String>> {
        crate::inventory::command_models(&mut self.command("models")?)
    }
    pub(crate) fn command(&self, action: &str) -> Result<Command> {
        if !matches!(
            action,
            "setup"
                | "login"
                | "pair"
                | "check"
                | "open"
                | "models"
                | "identity"
                | "quota"
                | "browser"
                | "provision"
                | "challenge"
        ) {
            return Err("Unknown remote action.");
        }
        if action == "pair" && self.provider == "claude" {
            return Err("Use browser sign-in for Claude.");
        }
        if &Self::new(&self.target, &self.host, &self.provider, &self.name)? != self {
            return Err("Invalid profile");
        }
        let (exe, mut args) = terminal::arguments(&self.target, &self.host)?;
        let interactive = matches!(action, "setup" | "login" | "pair" | "open");
        let script = if matches!(action, "identity" | "quota") {
            SCRIPT.replace("# READ_SESSION", include_str!("remote_session.py"))
        } else {
            SCRIPT.to_string()
        }
        .replace("\r\n", "\n");
        if self.target == "ssh" {
            // SSH joins command arguments before the server shell parses them.
            // The script is fixed and all three arguments are single allowlisted words.
            args.splice(
                ..0,
                [
                    if interactive { "-t" } else { "-T" },
                    "-o",
                    "ConnectTimeout=15",
                    "-o",
                    "ServerAliveInterval=15",
                    "-o",
                    "ServerAliveCountMax=3",
                ]
                .map(String::from),
            );
            if !interactive {
                args.splice(
                    ..0,
                    [
                        "-o".into(),
                        "BatchMode=yes".into(),
                        "-o".into(),
                        "StrictHostKeyChecking=yes".into(),
                    ],
                );
            }
            let quoted = script.replace('\'', "'\\''");
            args.push(format!(
                "sh -c '{quoted}' ssh {action} {} {}",
                self.provider, self.name
            ));
        } else {
            args.extend(
                [
                    "--exec",
                    "sh",
                    "-c",
                    &script,
                    "wsl",
                    action,
                    &self.provider,
                    &self.name,
                ]
                .map(String::from),
            );
        }
        #[cfg(windows)]
        let mut cmd = {
            use std::os::windows::process::CommandExt;
            let root = std::path::PathBuf::from(
                std::env::var_os("SystemRoot").ok_or("Windows profile unavailable.")?,
            );
            let mut cmd = Command::new(root.join("System32").join(exe));
            cmd.creation_flags(if interactive { 0x10 } else { 0x08000000 });
            cmd
        };
        #[cfg(not(windows))]
        let mut cmd = {
            let _ = exe;
            if self.target != "ssh" {
                return Err("WSL requires Windows.");
            }
            Command::new("ssh")
        };
        cmd.args(args);
        if !interactive {
            cmd.stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
        }
        Ok(cmd)
    }
    #[cfg(windows)]
    pub fn open_terminal(&self) -> Result<()> {
        self.command("open")?
            .spawn()
            .map(|_| ())
            .map_err(|_| "Cannot start SSH or WSL.")
    }
    fn run(&self, action: &str) -> Result<()> {
        let mut child = self
            .command(action)?
            .spawn()
            .map_err(|_| "Cannot start SSH or WSL.")?;
        let started = std::time::Instant::now();
        let status = loop {
            if let Some(status) = child
                .try_wait()
                .map_err(|_| "Could not check the session.")?
            {
                break status;
            }
            if action != "open"
                && started.elapsed().as_secs() >= if action == "check" { 40 } else { 900 }
            {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Connection timed out.");
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        };
        match status.code() {
            Some(46) if action != "open" => Ok(()),
            Some(0) if action == "open" => Ok(()),
            Some(41) => Err("CLI missing on this host. Choose Set up."),
            Some(42) => Err("Sign-in required. Choose Sign in again."),
            Some(43) => Err("Install curl and Bash on this host first."),
            Some(44) => Err("Installation failed. Check network access and disk space."),
            Some(45) => Err("Cannot create the profile directory."),
            Some(255) => Err("SSH failed. Check the host, key and fingerprint in a terminal."),
            _ => Err("Could not verify the remote profile."),
        }
    }
}

const STORAGE: &str = "Cannot read or save remote profiles.";

fn path() -> Result<std::path::PathBuf> {
    Ok(local::data()
        .ok_or(STORAGE)?
        .join("Orbit/remote-profiles.json"))
}
pub fn saved() -> Result<Vec<Profile>> {
    let bytes = match fs::read(path()?) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(_) => return Err(STORAGE),
    };
    let items: Vec<Profile> = serde_json::from_slice(&bytes).map_err(|_| STORAGE)?;
    for item in &items {
        if &Profile::new(&item.target, &item.host, &item.provider, &item.name)? != item {
            return Err(STORAGE);
        }
    }
    Ok(items)
}
impl Profile {
    pub fn apply(&self, action: &str) -> Result<()> {
        if !matches!(
            action,
            "check" | "setup" | "login" | "pair" | "forget" | "open"
        ) {
            return Err("Unknown remote action.");
        }
        #[cfg(windows)]
        if action == "open" {
            return self.open_terminal();
        }
        if action != "forget" {
            self.run(action)?;
        }
        if !matches!(action, "forget" | "setup" | "login" | "pair") {
            return Ok(());
        }
        self.store(action != "forget")
    }
    pub(crate) fn store(&self, save: bool) -> Result<()> {
        let path = path()?;
        fs::create_dir_all(path.parent().ok_or(STORAGE)?).map_err(|_| STORAGE)?;
        let lock = fs::File::create(path.with_extension("lock")).map_err(|_| STORAGE)?;
        lock.try_lock().map_err(|_| STORAGE)?;
        let mut items = saved()?;
        items.retain(|p| p != self);
        if save {
            items.insert(0, self.clone());
        }
        let tmp = path.with_extension("tmp");
        fs::write(
            &tmp,
            serde_json::to_vec_pretty(&items).map_err(|_| STORAGE)?,
        )
        .map_err(|_| STORAGE)?;
        fs::rename(tmp, path).map_err(|_| STORAGE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_command_inputs() {
        for (host, kind, name) in [
            ("-Fbad", "codex", "a"),
            ("box", "codex;id", "a"),
            ("box", "codex", "$(id)"),
            ("box", "claude", "../a"),
            ("box", "desktop", "a"),
        ] {
            assert!(Profile::new("ssh", host, kind, name).is_err());
        }
        let p = Profile::new("ssh", "dev@box", "codex", "team_2").unwrap();
        assert!(p.command("id").is_err());
        let cmd = p.command("check").unwrap();
        let args = cmd
            .get_args()
            .map(|x| x.to_str().unwrap())
            .collect::<Vec<_>>();
        assert!(args.contains(&"BatchMode=yes"));
        assert!(args.contains(&"StrictHostKeyChecking=yes"));
        assert!(args.last().unwrap().ends_with(" ssh check codex team_2"));
        assert_eq!(
            Profile::new("wsl", "", "agy", "default").unwrap().host,
            "default"
        );
    }

    #[cfg(unix)]
    #[test]
    fn remote_script_checks_login_and_reuses_isolated_profile() {
        use std::os::unix::fs::PermissionsExt;
        let home = std::env::temp_dir().join(format!("orbit-remote-{}", std::process::id()));
        fs::create_dir(&home).unwrap();
        let bin = home.join(".local/bin");
        fs::create_dir_all(&bin).unwrap();
        // Do not use a developer's installed provider or network tools in this test.
        for tool in ["sh", "mktemp", "rm", "mkdir", "chmod", "touch", "cat"] {
            let source = [format!("/bin/{tool}"), format!("/usr/bin/{tool}")]
                .into_iter()
                .find(|p| std::path::Path::new(p).is_file())
                .unwrap();
            std::os::unix::fs::symlink(source, bin.join(tool)).unwrap();
        }
        let run = |action: &str, kind: &str, name: &str| {
            let profile = Profile::new("ssh", "dev", kind, name).unwrap();
            let command = profile.command(action).unwrap();
            Command::new("/bin/sh")
                .args(["-c", command.get_args().last().unwrap().to_str().unwrap()])
                .env_clear()
                .env("HOME", &home)
                .env("PATH", &bin)
                .env("OPENAI_API_KEY", "test")
                .status()
                .unwrap()
                .code()
                .unwrap()
        };
        assert_eq!(run("check", "agy", "default"), 41);
        let curl = bin.join("curl");
        fs::write(
            &curl,
            r#"#!/bin/sh
while [ "$1" != -o ]; do shift; done
cat > "$2" <<'END'
#!/bin/sh
cat > "$HOME/.local/bin/codex" <<'TOOL'
#!/bin/sh
test -z "$OPENAI_API_KEY" || exit 1
case "$*" in
  *"login status") test -f "$CODEX_HOME/ready" ;;
  *"login --device-auth") echo fresh > "$CODEX_HOME/ready" ;;
  *) test -f "$CODEX_HOME/ready" ;;
esac
TOOL
chmod 700 "$HOME/.local/bin/codex"
END
"#,
        )
        .unwrap();
        fs::set_permissions(curl, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(run("setup", "codex", "work"), 46);
        assert_eq!(run("check", "codex", "work"), 46);
        let ready = home.join(".local/share/Orbit/profiles/codex/profile-work/ready");
        fs::write(&ready, "stale").unwrap();
        assert_eq!(run("login", "codex", "work"), 46);
        assert_eq!(fs::read_to_string(ready).unwrap(), "fresh\n");
        assert_eq!(run("check", "codex", "personal"), 42);
        assert_eq!(run("open", "codex", "work"), 0);
        // A login process returning zero still needs a positive status check.
        for (kind, status) in [("claude", "auth status"), ("agy", "login --status")] {
            let path = bin.join(kind);
            fs::write(&path, format!("#!/bin/sh\ntest \"$*\" != \"{status}\"\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            assert_eq!(run("setup", kind, "work"), 42);
        }
        for (kind, login, status) in [
            ("claude", "auth login", "auth status"),
            ("agy", "login --no-browser", "login --status"),
        ] {
            let path = bin.join(kind);
            fs::write(
                &path,
                format!(
                    r#"#!/bin/sh
case "$*" in
    "{status}") exit 0 ;;
    "{login}") echo fresh > "$HOME/{kind}-login" ;;
    *) exit 1 ;;
esac
"#
                ),
            )
            .unwrap();
            assert_eq!(run("login", kind, "default"), 46);
            assert!(home.join(format!("{kind}-login")).exists());
        }
        // The UI uses callback login locally and device pairing across SSH.
        for (kind, native, paired) in [
            ("codex", "login", "login --device-auth"),
            ("claude", "auth login", "auth login"),
            ("agy", "login", "login --no-browser"),
        ] {
            fs::write(
                bin.join(kind),
                r#"#!/bin/sh
test "$BROWSER" = /bin/true || exit 1
echo "$*"
"#,
            )
            .unwrap();
            for (target, action, expected) in [
                ("wsl", "browser", native),
                ("ssh", "browser", paired),
                ("wsl", "challenge", paired),
            ] {
                let out = Command::new("/bin/sh")
                    .args(["-c", SCRIPT, target, action, kind, "default"])
                    .env_clear()
                    .env("HOME", &home)
                    .env("PATH", &bin)
                    .output()
                    .unwrap();
                assert!(out.status.success());
                assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), expected);
            }
        }
        fs::remove_dir_all(home).unwrap();
    }
}
