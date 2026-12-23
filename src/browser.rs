//! Accept only provider sign-in links from the login process. Never log its output.
#[derive(PartialEq, Eq, Debug)]
pub enum Prompt {
    Link(String),
    Device(String),
    Compare(String),
}

fn parse(provider: &str, line: &str) -> Option<Prompt> {
    // CLIs use both ANSI colors and OSC 8 hyperlinks.
    for word in line.split(|c: char| c.is_ascii_whitespace() || c.is_control()) {
        let Some(start) = word.find("https://") else {
            continue;
        };
        let link = &word[start..];
        if link.len() > 8192 || !link.is_ascii() || link.contains(['"', '\\', '<', '>']) {
            continue;
        }
        let path = link.split_once('?').map_or(link, |v| v.0);
        let valid = match provider {
            "Codex" => {
                link == "https://auth.openai.com/codex/device"
                    || (path == "https://auth.openai.com/oauth/authorize" && link.contains('?'))
            }
            "Claude" => matches!(
                path,
                "https://claude.ai/oauth/authorize"
                    | "https://claude.com/cai/oauth/authorize"
                    | "https://platform.claude.com/oauth/authorize"
            ),
            "Antigravity" => matches!(
                path,
                "https://accounts.google.com/o/oauth2/auth"
                    | "https://accounts.google.com/o/oauth2/v2/auth"
            ),
            _ => false,
        };
        if valid && (provider == "Codex" || link.contains('?')) {
            return Some(Prompt::Link(link.into()));
        }
    }
    if provider == "Antigravity" {
        let line = line.trim();
        if let Some((label, value)) = line.split_once(':')
            && matches!(
                label.to_ascii_lowercase().as_str(),
                "verification code" | "matching code" | "pairing code"
            )
        {
            let code = value.trim();
            if (2..=16).contains(&code.len())
                && code.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            {
                return Some(Prompt::Compare(code.into()));
            }
        }
    }
    if provider == "Codex" {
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

#[cfg(windows)]
pub use windows::*;
#[cfg(windows)]
mod windows {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        sync::mpsc,
        time::{Duration, Instant},
    };

    pub enum Request {
        Code(String),
        Cancel,
    }
    pub struct Worker {
        prompts: mpsc::Sender<Prompt>,
        requests: mpsc::Receiver<Request>,
    }
    pub struct Flow {
        pub prompts: mpsc::Receiver<Prompt>,
        pub requests: mpsc::Sender<Request>,
        pub link: Option<String>,
        pub device: Option<String>,
        pub code: String,
        pub manual: bool,
        pub compare: bool,
        pub submitted: bool,
        pub failed: bool,
    }
    pub fn channel(manual: bool) -> (Flow, Worker) {
        let (tx, prompts) = mpsc::channel();
        let (requests, rx) = mpsc::channel();
        (
            Flow {
                prompts,
                requests,
                link: None,
                device: None,
                code: String::new(),
                manual,
                compare: false,
                submitted: false,
                failed: false,
            },
            Worker {
                prompts: tx,
                requests: rx,
            },
        )
    }
    impl Worker {
        fn listen(&self, stream: impl Read + Send + 'static, provider: String) {
            let tx = self.prompts.clone();
            std::thread::spawn(move || {
                let mut linked = false;
                let mut device = false;
                for line in BufReader::new(stream.take(128 * 1024))
                    .lines()
                    .map_while(Result::ok)
                {
                    let Some(prompt) = parse(&provider, &line) else {
                        continue;
                    };
                    let seen = match prompt {
                        Prompt::Link(_) => &mut linked,
                        Prompt::Device(_) | Prompt::Compare(_) => &mut device,
                    };
                    if !*seen && tx.send(prompt).is_err() {
                        break;
                    }
                    *seen = true;
                }
            });
        }
        pub fn run(self, mut command: Command, provider: &str) -> Result<(), &'static str> {
            let mut child = command
                .creation_flags(0x08000000)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|_| "Could not start sign-in.")?;
            self.listen(child.stdout.take().expect("piped stdout"), provider.into());
            self.listen(child.stderr.take().expect("piped stderr"), provider.into());
            let started = Instant::now();
            let error = loop {
                match child.try_wait() {
                    Ok(Some(s)) if s.success() => return Ok(()),
                    Ok(Some(s)) => {
                        return Err(match s.code() {
                            Some(43) => "Install curl and Bash on this host first.",
                            Some(44) => "Installation failed. Check network access and disk space.",
                            Some(45) => "Cannot create the profile directory.",
                            Some(41) => "CLI missing on this host. Choose Set up.",
                            Some(255) => {
                                "SSH failed. Check the host, key and fingerprint in a terminal."
                            }
                            _ => "Sign-in did not finish. Try again or use an existing session.",
                        });
                    }
                    Err(_) => break "Could not check the session.",
                    _ => (),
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
                    Err(mpsc::RecvTimeoutError::Timeout) => (),
                    _ => break "Sign-in cancelled. No account was linked.",
                }
            };
            let _ = child.kill();
            let _ = child.wait();
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_provider_links_and_colored_codes_only() {
        assert_eq!(
            parse("Antigravity", "Verification code: 527"),
            Some(Prompt::Compare("527".into()))
        );
        assert_eq!(parse("Antigravity", "Paste the authorization code:"), None);
        assert_eq!(
            parse("Codex", "https://auth.openai.com/oauth/authorize?state=x"),
            Some(Prompt::Link(
                "https://auth.openai.com/oauth/authorize?state=x".into()
            ))
        );
        let url = "https://claude.com/cai/oauth/authorize?state=example";
        assert_eq!(
            parse("Claude", &format!("\x1b]8;;{url}\x07")),
            Some(Prompt::Link(url.into()))
        );
        assert_eq!(
            parse("Codex", "\x1b[94mABCD-1234\x1b[0m"),
            Some(Prompt::Device("ABCD-1234".into()))
        );
        assert!(matches!(
            parse(
                "Antigravity",
                "  https://accounts.google.com/o/oauth2/auth?x=y"
            ),
            Some(Prompt::Link(_))
        ));
        for bad in [
            "https://claude.ai.evil/oauth/authorize?x",
            "https://claude.ai@evil/oauth/authorize?x",
            "file:///tmp/authorize",
            "https://claude.ai/oauth/authorize?x=\"bad",
            "https://claude.ai/settings?x",
        ] {
            assert_eq!(parse("Claude", bad), None);
        }
        assert_eq!(parse("Antigravity", url), None);
        assert_eq!(
            parse("Codex", "https://auth.openai.com/codex/device?other"),
            None
        );
    }
}
