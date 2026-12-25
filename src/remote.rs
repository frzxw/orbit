//! Accounts whose CLI login lives in WSL or on an SSH host. The host reads its own session
//! and returns identity and quota. No credential crosses over and nothing is installed unasked.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::Read,
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, &'static str>;
const SCRIPT: &str = include_str!("remote.sh");
const SESSION: &str = include_str!("remote_session.py");
/// Shown instead of booting a stopped distribution for a background check.
pub const STOPPED: &str = "WSL is not running";

/// Where a login lives. `provider` is the link method id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Host {
    pub target: String,
    pub host: String,
    pub provider: String,
    pub name: String,
}

pub fn supports(method: &str) -> bool {
    matches!(method, "codex" | "claude" | "agy" | "grok" | "cursor")
}

fn system(exe: &str) -> Result<Command> {
    if !cfg!(windows) {
        return if exe == "wsl.exe" {
            Err("WSL requires Windows.")
        } else {
            Ok(Command::new("ssh"))
        };
    }
    let root = std::env::var_os("SystemRoot").ok_or("Windows profile unavailable.")?;
    Ok(Command::new(
        std::path::PathBuf::from(root).join("System32").join(exe),
    ))
}

fn hide(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.stdin(Stdio::null()).stderr(Stdio::null());
}

/// `wsl.exe` prints its own messages in UTF-16.
fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    String::from_utf16_lossy(&units)
}

/// The default distribution is the only row of the verbose list that starts with an asterisk.
fn starred(list: &str) -> Option<String> {
    list.lines()
        .find_map(|l| l.trim_start_matches('\u{feff}').trim().strip_prefix('*'))
        .and_then(|l| l.split_whitespace().next())
        .map(str::to_string)
}

fn default_distro() -> Option<String> {
    let mut cmd = system("wsl.exe").ok()?;
    hide(&mut cmd);
    let out = cmd.args(["--list", "--verbose"]).output().ok()?;
    starred(&utf16(&out.stdout))
}

fn distro_names(bytes: &[u8]) -> Vec<String> {
    utf16(bytes)
        .lines()
        .map(|l| l.trim_matches(['\u{feff}', ' ', '\0']).to_string())
        // Docker's own distributions have no user login.
        .filter(|l| !l.is_empty() && !l.starts_with("docker-desktop"))
        .collect()
}

pub fn distros(running: bool) -> Vec<String> {
    let Ok(mut cmd) = system("wsl.exe") else {
        return Vec::new();
    };
    hide(&mut cmd);
    cmd.args(["--list", "--quiet"]);
    if running {
        cmd.arg("--running");
    }
    // With nothing running, `wsl.exe` prints a sentence and reports failure.
    cmd.output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| distro_names(&o.stdout))
        .unwrap_or_default()
}

fn valid_host(target: &str, host: &str) -> bool {
    let word = |s: &str| {
        !s.is_empty()
            && !s.starts_with(['-', '.'])
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
    };
    host.len() <= 128
        && match target {
            "wsl" => word(host),
            "ssh" => host.split('@').count() <= 2 && host.split('@').all(word),
            _ => false,
        }
}

impl Host {
    pub fn new(target: &str, host: &str, provider: &str, name: &str) -> Result<Self> {
        let or_default = |s: &str| {
            let s = s.trim();
            if s.is_empty() { "default" } else { s }.to_string()
        };
        let host = if target == "wsl" {
            or_default(host)
        } else {
            host.trim().to_string()
        };
        let name = or_default(name);
        if !valid_host(target, &host) {
            return Err("Use a WSL distribution name or SSH host alias.");
        }
        if !supports(provider) {
            return Err("Unsupported provider.");
        }
        if !crate::profiles::valid(&name) {
            return Err(
                "Use lowercase letters, digits, underscores or hyphens for the profile name.",
            );
        }
        Ok(Self {
            target: target.into(),
            host,
            provider: provider.into(),
            name,
        })
    }

    pub fn label(&self) -> String {
        let place = match (self.target.as_str(), self.host.as_str()) {
            ("wsl", "default") => "WSL".to_string(),
            ("wsl", host) => format!("WSL {host}"),
            (_, host) => format!("SSH {host}"),
        };
        if self.name == "default" {
            place
        } else {
            format!("{place} · {}", self.name)
        }
    }

    /// Every argument is an allowlisted word. Only the fixed script contains shell syntax.
    pub fn command(&self, action: &str) -> Result<Command> {
        if &Self::new(&self.target, &self.host, &self.provider, &self.name)? != self {
            return Err("Invalid profile");
        }
        let script = SCRIPT
            .replace("# READ_SESSION", SESSION)
            .replace("\r\n", "\n");
        let words = [action, &self.provider, &self.name];
        if self.target == "wsl" {
            let mut cmd = system("wsl.exe")?;
            if self.host != "default" {
                cmd.args(["--distribution", &self.host]);
            }
            cmd.args(["--cd", "~", "--exec", "sh", "-c", &script, "wsl"])
                .args(words);
            return Ok(cmd);
        }
        let mut cmd = system("OpenSSH/ssh.exe")?;
        for option in [
            "ClearAllForwardings=yes",
            "ConnectTimeout=15",
            "ServerAliveInterval=15",
            "ServerAliveCountMax=3",
        ] {
            cmd.args(["-o", option]);
        }
        if action == "open" {
            cmd.arg("-t");
        } else {
            // No console is attached, so SSH must never wait for a password or a new host key.
            cmd.args([
                "-T",
                "-o",
                "BatchMode=yes",
                "-o",
                "StrictHostKeyChecking=yes",
            ]);
        }
        // SSH joins its arguments before the server shell parses them.
        let quoted = script.replace('\'', "'\\''");
        cmd.args(["-a", "--", &self.host])
            .arg(format!("sh -c '{quoted}' ssh {}", words.join(" ")));
        Ok(cmd)
    }

    fn output(&self, action: &str) -> Result<Vec<u8>> {
        let mut cmd = self.command(action)?;
        hide(&mut cmd);
        let mut child = cmd
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| "Cannot start SSH or WSL.")?;
        let stdout = child.stdout.take().ok_or("Cannot start SSH or WSL.")?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut data = Vec::new();
            let _ = tx.send(
                stdout
                    .take(1024 * 1024)
                    .read_to_end(&mut data)
                    .map(|_| data),
            );
        });
        let deadline = Instant::now() + Duration::from_secs(45);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(60));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Connection timed out.");
                }
            }
        };
        if !status.success() {
            return Err(self.failure(status.code()));
        }
        rx.recv_timeout(Duration::from_secs(5))
            .ok()
            .and_then(std::io::Result::ok)
            .ok_or("Could not verify the remote profile.")
    }

    fn failure(&self, code: Option<i32>) -> &'static str {
        match code {
            Some(41) => "CLI missing on this host.",
            Some(42) => "Sign in required",
            Some(43) => "Install curl and Bash on this host first.",
            Some(44) => "Installation failed. Check network access and disk space.",
            Some(45) => "Cannot create the profile directory.",
            Some(47) => "Install Python 3 on this host.",
            Some(48) => "Unable to refresh",
            Some(255) if self.target == "ssh" => {
                "SSH failed. Check the host, key and fingerprint in a terminal."
            }
            _ => "Could not verify the remote profile.",
        }
    }

    fn read(&self, action: &str) -> Result<Value> {
        serde_json::from_slice(&self.output(action)?)
            .map_err(|_| "Could not verify the remote profile.")
    }

    pub fn identity(&self) -> Result<crate::link::Identity> {
        let raw = self.read("identity")?;
        let clean = |v: &Value| {
            v.as_str()
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 320
                        && !s.contains(|c: char| c.is_whitespace() || c.is_control())
                })
                .map(str::to_owned)
        };
        let account = clean(&raw["account"]);
        if self.provider == "codex" && account.is_none() {
            return Err("No account ID");
        }
        Ok(crate::link::Identity {
            email: clean(&raw["email"])
                .filter(|e| e.contains('@'))
                .ok_or("No account email in this session.")?,
            account,
            plan: crate::link::plan_name(&raw["plan"]),
        })
    }

    /// `account` is the cooldown key shared with local readings of the same account.
    pub fn quota(&self, account: &str) -> Result<Value> {
        if self.target == "wsl" {
            let name = if self.host == "default" {
                default_distro().ok_or(STOPPED)?
            } else {
                self.host.clone()
            };
            if !distros(true).iter().any(|d| d.eq_ignore_ascii_case(&name)) {
                return Err(STOPPED);
            }
        }
        let raw = self.read("quota")?;
        if let Some(header) = raw["retry"].as_str() {
            crate::cooldown::record(account, header);
            return Err("Rate limited");
        }
        Ok(raw)
    }

    pub fn models(&self) -> Result<Vec<String>> {
        let out = self.output("models")?;
        crate::inventory::listed(&String::from_utf8_lossy(&out))
    }

    /// Start the CLI in its own console window.
    pub fn open(&self) -> Result<()> {
        let mut cmd = self.command("open")?;
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x10);
        }
        cmd.spawn()
            .map(|_| ())
            .map_err(|_| "Cannot start SSH or WSL.")
    }
}

/// The host stored in an account record, checked against its link method.
pub fn linked(record: &Value) -> Result<Option<Host>> {
    let Some(value) = record.get("remote") else {
        return Ok(None);
    };
    let host: Host = serde_json::from_value(value.clone()).map_err(|_| "Invalid profile")?;
    if crate::link::method_of(record).map(|m| m.id) != Some(host.provider.as_str()) {
        return Err("Invalid profile");
    }
    Ok(Some(host))
}

/// Same shape as a local record, plus the host.
pub fn record(provider: &str, host: &Host, email: &str) -> Value {
    json!({"provider": provider, "via": host.provider, "email": email, "remote": host})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_anything_that_is_not_a_plain_word() {
        for (target, host, method, name) in [
            ("ssh", "-oProxyCommand=evil", "codex", "a"),
            ("ssh", "host;cmd", "codex", "a"),
            ("ssh", "host whoami", "codex", "a"),
            ("ssh", "a@b@c", "codex", "a"),
            ("ssh", "user@-x", "codex", "a"),
            ("ssh", "", "codex", "a"),
            ("wsl", "a@b", "codex", "a"),
            ("ssh", "box", "codex;id", "a"),
            ("ssh", "box", "copilot", "a"),
            ("ssh", "box", "codex", "$(id)"),
            ("ssh", "box", "claude", "../a"),
            ("ftp", "box", "codex", "a"),
        ] {
            assert!(Host::new(target, host, method, name).is_err(), "{host}");
        }
        assert_eq!(Host::new("wsl", "", "agy", "").unwrap().label(), "WSL");
        let ssh = Host::new("ssh", "dev@box", "codex", "team_2").unwrap();
        assert_eq!(ssh.label(), "SSH dev@box · team_2");
        let cmd = ssh.command("quota").unwrap();
        let args: Vec<_> = cmd.get_args().map(|a| a.to_str().unwrap()).collect();
        assert!(args.contains(&"BatchMode=yes") && args.contains(&"StrictHostKeyChecking=yes"));
        assert!(args.last().unwrap().ends_with(" ssh quota codex team_2"));
    }

    #[test]
    fn records_from_0_5_1_still_resolve() {
        let old = json!({"provider":"Codex","email":"a@b","account":"1",
            "remote":{"target":"wsl","host":"Ubuntu","provider":"codex","name":"default"}});
        assert_eq!(linked(&old).unwrap().unwrap().label(), "WSL Ubuntu");
        assert!(linked(&json!({"provider":"Codex"})).unwrap().is_none());
        let mut wrong = old.clone();
        wrong["provider"] = json!("Claude");
        assert!(linked(&wrong).is_err());
    }

    #[test]
    fn distribution_names_are_utf16() {
        let bytes: Vec<u8> = "Ubuntu\r\ndocker-desktop\r\nDebian\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(distro_names(&bytes), ["Ubuntu", "Debian"]);
        let list = "\u{feff}  NAME      STATE           VERSION\r\n  Debian    Running         2\r\n* Ubuntu    Stopped         2\r\n";
        assert_eq!(starred(list).as_deref(), Some("Ubuntu"));
        assert_eq!(starred("no distributions"), None);
    }

    #[cfg(unix)]
    #[test]
    fn host_script_signs_in_only_when_needed_and_isolates_profiles() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let home = std::env::temp_dir().join(format!("orbit-host-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let bin = home.join(".local/bin");
        fs::create_dir_all(&bin).unwrap();
        // Keep the developer's own CLIs and network tools out of the test.
        for tool in ["sh", "mkdir", "tail", "cat", "python3"] {
            let found = std::env::split_paths(&std::env::var_os("PATH").unwrap())
                .map(|d| d.join(tool))
                .find(|p| p.is_file())
                .unwrap();
            std::os::unix::fs::symlink(found, bin.join(tool)).unwrap();
        }
        let run = |target: &str, action: &str, kind: &str, name: &str| {
            let script = SCRIPT.replace("# READ_SESSION", SESSION);
            let out = Command::new("/bin/sh")
                .args(["-c", &script, target, action, kind, name])
                .env_clear()
                .env("HOME", &home)
                .env("SHELL", "/bin/sh")
                .env("PATH", &bin)
                .env("OPENAI_API_KEY", "test")
                .output()
                .unwrap();
            (
                out.status.code().unwrap(),
                String::from_utf8_lossy(&out.stdout).trim().to_string(),
            )
        };
        assert_eq!(run("wsl", "open", "codex", "default").0, 41);
        assert_eq!(run("wsl", "quota", "codex", "default").0, 42);
        assert_eq!(run("wsl", "provision", "grok", "default").0, 41);
        let fake = |name: &str| {
            let path = bin.join(name);
            fs::write(
                &path,
                "#!/bin/sh\ntest -z \"$OPENAI_API_KEY\" && echo \"$* ${CODEX_HOME##*/}\"\n",
            )
            .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        };
        for name in ["codex", "claude", "agy", "grok", "cursor-agent"] {
            fake(name);
        }
        for (target, kind, expected) in [
            ("wsl", "codex", "login"),
            ("ssh", "codex", "login --device-auth"),
            ("ssh", "claude", "auth login"),
            ("wsl", "agy", "login"),
            ("ssh", "agy", "login --no-browser"),
            ("ssh", "grok", "login --device-auth"),
            ("ssh", "cursor", "login"),
        ] {
            assert_eq!(
                run(target, "browser", kind, "default"),
                (0, expected.into())
            );
        }
        // A missing profile is never created by reading it.
        assert_eq!(run("ssh", "quota", "codex", "work").0, 42);
        assert!(!home.join(".local/share/Orbit").exists());
        assert!(
            run("ssh", "provision", "codex", "work")
                .1
                .ends_with("login --device-auth profile-work")
        );
        assert_eq!(run("ssh", "browser", "cursor", "work").0, 45);
        // An existing login is kept by provision and replaced only by browser.
        fs::create_dir_all(home.join(".grok")).unwrap();
        fs::write(
            home.join(".grok/auth.json"),
            r#"{"https://auth.x.ai::a":{"key":"SECRET","email":"a@example.org"}}"#,
        )
        .unwrap();
        assert_eq!(
            run("ssh", "provision", "grok", "default"),
            (0, String::new())
        );
        let identity = run("ssh", "identity", "grok", "default");
        assert_eq!(identity, (0, r#"{"email": "a@example.org"}"#.into()));
        // Without Python the account could not be linked, so nothing is signed in first.
        fs::remove_file(bin.join("python3")).unwrap();
        for action in ["browser", "provision"] {
            assert_eq!(run("ssh", action, "codex", "default").0, 47);
        }
        fs::remove_dir_all(home).unwrap();
    }
}
