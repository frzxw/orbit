//! Cross-platform browser OAuth sign-in with auto-redirect localhost callback,
//! copyable authorize URL, and manual code/callback paste fallback.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

pub const CLAUDE_CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prompt {
    Link(String),
    Device(String),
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
    pub code: String,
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
            code: String::new(),
        },
        Worker {
            prompts: tx,
            requests: rx,
        },
    )
}

/// Validate provider authorize URLs before opening or displaying them.
pub fn valid_auth_url(provider: &str, link: &str) -> bool {
    if link.len() > 8192 || !link.is_ascii() || link.contains(['"', '\\', '<', '>']) {
        return false;
    }
    let path = link.split_once('?').map_or(link, |v| v.0);
    match provider {
        "Codex" => {
            link == "https://auth.openai.com/codex/device"
                || (path == "https://auth.openai.com/oauth/authorize" && link.contains('?'))
        }
        "Claude" => {
            link.contains('?')
                && matches!(
                    path,
                    "https://claude.ai/oauth/authorize"
                        | "https://claude.com/cai/oauth/authorize"
                        | "https://platform.claude.com/oauth/authorize"
                )
        }
        "Antigravity" => {
            link.contains('?')
                && matches!(
                    path,
                    "https://accounts.google.com/o/oauth2/auth"
                        | "https://accounts.google.com/o/oauth2/v2/auth"
                )
        }
        _ => false,
    }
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

/// Extract OAuth `code` and optional `state` from either a full callback URL, `code#state`, or raw code.
pub fn parse_callback_input(raw: &str) -> Option<(String, Option<String>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 4096 || trimmed.contains(char::is_control) {
        return None;
    }
    if let Some((_, query)) = trimmed.split_once('?') {
        let mut code = None;
        let mut state = None;
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let v = v.split('#').next().unwrap_or(v);
                if k == "code" && !v.is_empty() {
                    code = Some(percent_decode(v));
                } else if k == "state" && !v.is_empty() {
                    state = Some(percent_decode(v));
                }
            }
        }
        return code.map(|c| (c, state));
    }
    if let Some((c, s)) = trimmed.split_once('#')
        && !c.is_empty()
    {
        return Some((c.to_string(), (!s.is_empty()).then(|| s.to_string())));
    }
    Some((trimmed.to_string(), None))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(val) = u8::from_str_radix(hex, 16)
        {
            out.push(val);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn url_encode(s: &str) -> String {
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

/// FIPS 180-4 SHA-256 for PKCE S256 challenge without extra dependencies.
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, b) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, val) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(val);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn random_bytes() -> [u8; 32] {
    let mut buf = [0u8; 32];
    #[cfg(unix)]
    if let Ok(mut f) = std::fs::File::open("/dev/urandom")
        && f.read_exact(&mut buf).is_ok()
    {
        return buf;
    }
    #[cfg(windows)]
    {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hasher};
        for chunk in buf.chunks_exact_mut(8) {
            let mut h = RandomState::new().build_hasher();
            h.write_u64(chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default() as u64);
            h.write_u32(std::process::id());
            chunk.copy_from_slice(&h.finish().to_ne_bytes());
        }
        return buf;
    }
    #[cfg(not(windows))]
    {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hasher};
        for chunk in buf.chunks_exact_mut(8) {
            let h = RandomState::new().build_hasher().finish();
            chunk.copy_from_slice(&h.to_ne_bytes());
        }
        buf
    }
}

impl Worker {
    /// Native browser OAuth2 PKCE flow for Claude (works without Claude CLI installed).
    /// Supports both automatic localhost redirect and copy-link + manual code paste.
    pub fn claude_pkce(self) -> Result<Value, &'static str> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|_| "Could not start local callback.")?;
        let port = listener
            .local_addr()
            .map_err(|_| "Could not start local callback.")?
            .port();
        let _ = listener.set_nonblocking(true);

        let verifier = URL_SAFE_NO_PAD.encode(random_bytes());
        let state = URL_SAFE_NO_PAD.encode(random_bytes());
        let challenge = URL_SAFE_NO_PAD.encode(sha256(verifier.as_bytes()));
        let redirect_uri = format!("http://localhost:{port}/callback");
        let auth_url = format!(
            "https://claude.ai/oauth/authorize?code=true&client_id={CLAUDE_CLIENT_ID}&response_type=code&redirect_uri={}&scope={}&code_challenge={challenge}&code_challenge_method=S256&state={state}",
            url_encode(&redirect_uri),
            url_encode("org:create_api_key user:profile user:inference")
        );
        let _ = self.prompts.send(Prompt::Link(auth_url.clone()));
        let _ = open_browser("Claude", &auth_url);

        let started = Instant::now();
        let code = loop {
            if started.elapsed() >= Duration::from_secs(600) {
                return Err("Sign-in timed out. Start again for a new link.");
            }
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 4096];
                if let Ok(n) = stream.read(&mut buf) {
                    let req = String::from_utf8_lossy(&buf[..n]);
                    if let Some(first) = req.lines().next()
                        && let Some(path) = first.split_whitespace().nth(1)
                        && let Some((code, got_state)) = parse_callback_input(path)
                        && got_state.as_deref() == Some(state.as_str())
                    {
                        let html = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n<html><body style='background:#15171a;color:#f4f3ef;font-family:sans-serif;text-align:center;padding:48px'><h2>Signed in to Orbit</h2><p>You can close this tab and return to Orbit.</p></body></html>";
                        let _ = stream.write_all(html.as_bytes());
                        break code;
                    }
                    let _ = stream.write_all(
                        b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\nInvalid state.",
                    );
                }
            }
            match self.requests.recv_timeout(Duration::from_millis(100)) {
                Ok(Request::Code(input)) => {
                    let Some((code, got_state)) = parse_callback_input(&input) else {
                        return Err("Invalid authorization code.");
                    };
                    if let Some(s) = got_state
                        && s != state
                    {
                        return Err("Authorization state mismatch. Start again.");
                    }
                    break code;
                }
                Ok(Request::Cancel) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("Sign-in cancelled. No account was linked.");
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        };

        let token_res = crate::http::exchange_claude_code(&code, &verifier, &redirect_uri)?;
        let access = token_res["access_token"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("Sign-in did not return an access token.")?;
        let refresh = token_res["refresh_token"]
            .as_str()
            .filter(|s| !s.is_empty());
        let expires_in = token_res["expires_in"].as_i64().unwrap_or(28800).max(60);
        let expires_at = chrono::Utc::now().timestamp_millis() + expires_in * 1000;
        let email = token_res
            .pointer("/account/email_address")
            .or_else(|| token_res.get("email"))
            .and_then(Value::as_str)
            .filter(|e| e.contains('@'))
            .unwrap_or("claude@account.local");
        let mut record = json!({
            "provider": "Claude",
            "email": email,
            "access": access,
            "expires_at": expires_at,
        });
        if let Some(rt) = refresh {
            record["refresh"] = json!(rt);
        }
        Ok(record)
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
    fn sha256_matches_standard_vector() {
        let digest = sha256(b"abc");
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn parses_callback_urls_and_code_state_pairs() {
        assert_eq!(
            parse_callback_input("http://localhost:8080/callback?code=abc%201&state=xyz"),
            Some(("abc 1".into(), Some("xyz".into())))
        );
        assert_eq!(
            parse_callback_input("mycode#mystate"),
            Some(("mycode".into(), Some("mystate".into())))
        );
        assert_eq!(
            parse_callback_input("rawcode"),
            Some(("rawcode".into(), None))
        );
    }

    #[test]
    fn validates_provider_auth_urls() {
        assert!(valid_auth_url(
            "Claude",
            "https://claude.ai/oauth/authorize?client_id=123"
        ));
        assert!(!valid_auth_url(
            "Claude",
            "https://evil.example/oauth/authorize?client_id=123"
        ));
        assert!(valid_auth_url(
            "Codex",
            "https://auth.openai.com/codex/device"
        ));
    }
}
