//! HTTPS GET: WinHTTP on Windows, system `curl` elsewhere (headers go through stdin so
//! tokens never appear in process arguments).
#[cfg(windows)]
pub fn get(
    host: &str,
    path: &str,
    headers: &[String],
    account: &str,
) -> Result<Vec<u8>, &'static str> {
    crate::native::get_text(host, path, headers, account)
}

#[cfg(not(windows))]
pub fn get(
    host: &str,
    path: &str,
    headers: &[String],
    account: &str,
) -> Result<Vec<u8>, &'static str> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut cfg = String::new();
    for h in headers {
        let escaped = h.replace('\\', "\\\\").replace('"', "\\\"");
        cfg.push_str(&format!("header = \"{escaped}\"\n"));
    }
    let mut child = Command::new("curl")
        .args([
            "--silent",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--max-time",
            "20",
            "--max-filesize",
            "1048576",
            "--config",
            "-",
            "-w",
            "\n%{http_code}",
        ])
        .arg(format!("https://{host}{path}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Network unavailable")?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes());
    }
    let output = child.wait_with_output().map_err(|_| "Unable to refresh")?;
    if !output.status.success() {
        return Err("Unable to refresh");
    }
    let mut out = output.stdout;
    let split = out
        .iter()
        .rposition(|&b| b == b'\n')
        .ok_or("Invalid response")?;
    let status: u32 = std::str::from_utf8(&out[split + 1..])
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .ok_or("Invalid response")?;
    out.truncate(split);
    match status {
        200 => Ok(out),
        401 | 403 => Err("Sign in required"),
        429 => {
            crate::cooldown::record(account, "3600");
            Err("Rate limited")
        }
        _ => Err("Unable to refresh"),
    }
}
