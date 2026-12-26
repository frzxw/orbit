//! Run a provider CLI sign-in and surface its link, device code and code prompt.
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prompt {
    Link(String),
    Device(String),
    /// The missing CLI is in place and sign-in comes next.
    Installed,
}

pub enum Request {
    Code(String),
    Cancel,
}

pub struct Flow {
    pub prompts: mpsc::Receiver<Prompt>,
    pub requests: mpsc::Sender<Request>,
    pub link: Option<String>,
    pub device: Option<String>,
    /// Where the CLI being installed comes from.
    pub installing: Option<&'static str>,
}

pub struct Worker {
    prompts: mpsc::Sender<Prompt>,
    requests: mpsc::Receiver<Request>,
}

pub fn channel() -> (Flow, Worker) {
    let (tx, prompts) = mpsc::channel();
    let (requests, rx) = mpsc::channel();
    (
        Flow {
            prompts,
            requests,
            link: None,
            device: None,
            installing: None,
        },
        Worker {
            prompts: tx,
            requests: rx,
        },
    )
}

/// Only links on the hosts a sign-in is expected to use are opened or shown.
pub fn valid_auth_url(provider: &str, link: &str) -> bool {
    if link.len() > 8192 || !link.is_ascii() || link.contains(['"', '\\', '<', '>']) {
        return false;
    }
    let Some(rest) = link.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let allowed: &[&str] = match provider {
        "Codex" => &["auth.openai.com"],
        "Claude" => &["claude.ai", "claude.com", "platform.claude.com"],
        "Antigravity" => &["accounts.google.com"],
        "Grok Build" => &[
            "auth.x.ai",
            "accounts.x.ai",
            "cursor.com",
            "authenticator.cursor.sh",
        ],
        "GitHub Copilot" => &["github.com"],
        "Amp" => &["ampcode.com"],
        "Muse Code" => &["dev.meta.ai"],
        _ => return false,
    };
    allowed.contains(&host)
}

pub fn open_browser(provider: &str, url: &str) -> bool {
    if !valid_auth_url(provider, url) {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let Some(root) = std::env::var_os("SystemRoot") else {
            return false;
        };
        Command::new(std::path::PathBuf::from(root).join("System32/rundll32.exe"))
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(0x08000000)
            .spawn()
            .is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(url).spawn().is_ok()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(url).spawn().is_ok()
    }
}

pub fn parse_prompt(provider: &str, line: &str) -> Option<Prompt> {
    for word in line.split(|c: char| c.is_ascii_whitespace() || c.is_control()) {
        let Some(start) = word.find("https://") else {
            continue;
        };
        let link = &word[start..];
        if valid_auth_url(provider, link) {
            return Some(Prompt::Link(link.into()));
        }
    }
    if matches!(provider, "Codex" | "GitHub Copilot" | "Grok Build") {
        for word in line.split(|c: char| !c.is_ascii_uppercase() && !c.is_ascii_digit() && c != '-')
        {
            let Some((left, right)) = word.split_once('-') else {
                continue;
            };
            if (3..=6).contains(&left.len())
                && (3..=6).contains(&right.len())
                && !right.contains('-')
            {
                return Some(Prompt::Device(word.into()));
            }
        }
    }
    None
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

impl Worker {
    /// Wait up to `time` for the user to stop the attempt.
    pub fn cancelled(&self, time: Duration) -> bool {
        !matches!(
            self.requests.recv_timeout(time),
            Err(mpsc::RecvTimeoutError::Timeout)
        )
    }

    pub fn installed(&self) {
        let _ = self.prompts.send(Prompt::Installed);
    }

    /// Run a local provider CLI login command, capturing its OAuth URL (auto-opening browser
    /// + enabling Copy link and optional manual code submission).
    pub fn run_cli(self, mut command: Command, provider: &str) -> Result<(), &'static str> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        command
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .map_err(|_| "Could not start sign-in CLI.")?;
        for stream in [
            child
                .stdout
                .take()
                .map(|s| Box::new(s) as Box<dyn Read + Send>),
            child
                .stderr
                .take()
                .map(|s| Box::new(s) as Box<dyn Read + Send>),
        ]
        .into_iter()
        .flatten()
        {
            let tx = self.prompts.clone();
            let prov = provider.to_string();
            std::thread::spawn(move || {
                let mut sent_link = false;
                let mut sent_dev = false;
                for line in BufReader::new(stream.take(128 * 1024))
                    .lines()
                    .map_while(Result::ok)
                {
                    let Some(prompt) = parse_prompt(&prov, &line) else {
                        continue;
                    };
                    match &prompt {
                        Prompt::Link(url) if !sent_link => {
                            sent_link = true;
                            let _ = open_browser(&prov, url);
                            if tx.send(prompt).is_err() {
                                break;
                            }
                        }
                        Prompt::Device(_) if !sent_dev => {
                            sent_dev = true;
                            if tx.send(prompt).is_err() {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            });
        }
        let started = Instant::now();
        let error = loop {
            match child.try_wait() {
                Ok(Some(s)) if s.success() => return Ok(()),
                Ok(Some(_)) => {
                    return Err("Sign-in did not finish. Try again or use an existing session.");
                }
                Err(_) => break "Could not check the session.",
                Ok(None) => {}
            }
            if started.elapsed() >= Duration::from_secs(600) {
                break "Sign-in timed out. Start again for a new link.";
            }
            match self.requests.recv_timeout(Duration::from_millis(120)) {
                Ok(Request::Code(code)) => {
                    if code.is_empty()
                        || code.len() > 4096
                        || code.contains(char::is_control)
                        || !child
                            .stdin
                            .as_mut()
                            .is_some_and(|s| writeln!(s, "{code}").is_ok())
                    {
                        break "Could not submit the code. Start again.";
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                _ => break "Sign-in cancelled. No account was linked.",
            }
        };
        let _ = child.kill();
        let _ = child.wait();
        Err(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_only_expected_sign_in_hosts() {
        assert!(valid_auth_url(
            "Claude",
            "https://claude.ai/oauth/authorize?x=1"
        ));
        assert!(!valid_auth_url(
            "Claude",
            "https://claude.ai.evil.example/authorize"
        ));
        assert!(!valid_auth_url("Claude", "http://claude.ai/authorize"));
        assert!(valid_auth_url(
            "GitHub Copilot",
            "https://github.com/login/device"
        ));
        assert!(!valid_auth_url("Nope", "https://github.com/login/device"));
        assert_eq!(
            parse_prompt("GitHub Copilot", "one-time code: AB12-CD34"),
            Some(Prompt::Device("AB12-CD34".into()))
        );
    }
}
