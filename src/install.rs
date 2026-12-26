//! Install a missing CLI with its provider's own installer. Runs only when the user asks.
use crate::{executable::executable, oauth::Worker};
use std::{
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, &'static str>;

const FAILED: &str = "Installation failed. Check network access and disk space.";

/// Executable, Windows script, Linux and macOS script, and the shell that one is written for.
const SCRIPTS: [(&str, &str, &str, &str); 6] = [
    (
        "codex",
        "https://chatgpt.com/codex/install.ps1",
        "https://chatgpt.com/codex/install.sh",
        "sh",
    ),
    (
        "claude",
        "https://claude.ai/install.ps1",
        "https://claude.ai/install.sh",
        "bash",
    ),
    (
        "agy",
        "https://antigravity.google/cli/install.ps1",
        "https://antigravity.google/cli/install.sh",
        "bash",
    ),
    (
        "grok",
        "https://x.ai/cli/install.ps1",
        "https://x.ai/cli/install.sh",
        "bash",
    ),
    (
        "cursor-agent",
        "https://cursor.com/install?win32=true",
        "https://cursor.com/install",
        "bash",
    ),
    (
        "amp",
        "https://ampcode.com/install.ps1",
        "https://ampcode.com/install.sh",
        "bash",
    ),
];

/// Where the installer for this system comes from, `None` when there is only a guide.
pub fn source(bin: &str) -> Option<&'static str> {
    if bin == "gh" {
        return cfg!(windows).then_some("winget");
    }
    let (_, windows, unix, _) = SCRIPTS.iter().find(|s| s.0 == bin)?;
    let url = if cfg!(windows) { windows } else { unix };
    url.strip_prefix("https://")?.split('/').next()
}

#[cfg(windows)]
fn command(bin: &str) -> Option<Command> {
    use std::{env::var_os, os::windows::process::CommandExt, path::PathBuf};
    let mut cmd;
    if bin == "gh" {
        let local = PathBuf::from(var_os("LOCALAPPDATA")?);
        cmd = Command::new(local.join("Microsoft/WindowsApps/winget.exe"));
        cmd.args(["install", "--id", "GitHub.cli", "--exact"]);
        cmd.args(["--source", "winget", "--silent", "--disable-interactivity"]);
    } else {
        let url = SCRIPTS.iter().find(|s| s.0 == bin)?.1;
        let root = PathBuf::from(var_os("SystemRoot")?);
        cmd = Command::new(root.join("System32/WindowsPowerShell/v1.0/powershell.exe"));
        // The command the providers document. Drawing progress slows Windows PowerShell downloads.
        let script = format!("$ProgressPreference='SilentlyContinue'; irm '{url}' | iex");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        // Modules of a newer PowerShell do not load in this one.
        cmd.env_remove("PSModulePath");
        // The scripts expect the tar of Windows. The one from Git reads `C:` as a host name.
        let path = var_os("PATH").unwrap_or_default();
        let system = std::iter::once(root.join("System32")).chain(std::env::split_paths(&path));
        cmd.env("PATH", std::env::join_paths(system).ok()?);
    }
    cmd.creation_flags(0x08000000);
    Some(cmd)
}

#[cfg(unix)]
fn command(bin: &str) -> Option<Command> {
    use std::os::unix::process::CommandExt;
    let (_, _, url, shell) = SCRIPTS.iter().find(|s| s.0 == bin)?;
    let mut cmd = Command::new("sh");
    // Downloaded in full first, so a broken connection never runs half a script.
    cmd.args([
        "-c",
        r#"s=$(curl --proto '=https' --proto-redir '=https' -fsSL --max-time 120 "$1") && printf '%s\n' "$s" | "$2""#,
        "sh",
        url,
        shell,
    ]);
    cmd.process_group(0);
    Some(cmd)
}

/// Stop the installer and everything it started.
fn stop(child: &mut Child) {
    let id = child.id().to_string();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Some(root) = std::env::var_os("SystemRoot") {
            let _ = Command::new(std::path::PathBuf::from(root).join("System32/taskkill.exe"))
                .args(["/T", "/F", "/PID", &id])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(0x08000000)
                .status();
        }
    }
    #[cfg(unix)]
    let _ = Command::new("sh")
        .args(["-c", r#"kill -s KILL -- "-$1""#, "sh", &id])
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

fn finish(mut cmd: Command, limit: Duration, worker: &Worker) -> Result<()> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not start the installer. Use the install guide.")?;
    let started = Instant::now();
    let error = loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success().then_some(()).ok_or(FAILED),
            Ok(None) => {}
            Err(_) => break FAILED,
        }
        if started.elapsed() >= limit {
            break "Installation timed out. Try again or use the install guide.";
        }
        if worker.cancelled(Duration::from_millis(120)) {
            break "Installation cancelled.";
        }
    };
    stop(&mut child);
    Err(error)
}

/// Install `bin` unless it is already there, and make sure Orbit can find it afterwards.
pub fn run(bin: &str, worker: &Worker) -> Result<()> {
    if executable(bin).is_none() {
        let mut cmd = command(bin).ok_or("Use the install guide for this CLI.")?;
        for key in crate::profiles::SECRETS {
            cmd.env_remove(key);
        }
        cmd.env("CODEX_NON_INTERACTIVE", "1").env("NO_COLOR", "1");
        let result = finish(cmd, Duration::from_secs(20 * 60), worker);
        if result.is_err()
            && bin == "amp"
            && let Some(partial) = executable(bin)
        {
            // Its Windows installer downloads straight to the final name.
            let _ = std::fs::remove_file(partial);
        }
        result?;
        if executable(bin).is_none() {
            return Err(FAILED);
        }
    }
    worker.installed();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::{Prompt, channel};

    #[test]
    fn installers_come_from_the_provider_over_https() {
        for (bin, windows, unix, _) in SCRIPTS {
            assert!(windows.starts_with("https://") && unix.starts_with("https://"));
            assert!(!windows.contains('\'') && command(bin).is_some());
            assert!(crate::tools::find(bin).is_some() || crate::link::method(bin).is_some());
        }
        assert_eq!(source("claude"), Some("claude.ai"));
        assert_eq!(source("cursor-agent"), Some("cursor.com"));
        assert_eq!(source("gh").is_some(), cfg!(windows));
        assert_eq!(source("muse"), None);
    }

    #[cfg(unix)]
    #[test]
    fn cancelling_stops_everything_the_installer_started() {
        use crate::oauth::Request;
        use std::os::unix::process::CommandExt;
        let file = std::env::temp_dir().join(format!("orbit-install-{}", std::process::id()));
        let start = |script: &str| {
            let mut cmd = Command::new("sh");
            cmd.args(["-c", script, "sh"]).arg(&file).process_group(0);
            cmd
        };
        let limit = Duration::from_secs(5);
        let (flow, worker) = channel();
        assert_eq!(finish(start("exit 0"), limit, &worker), Ok(()));
        assert_eq!(finish(start("exit 3"), limit, &worker), Err(FAILED));
        flow.requests.send(Request::Cancel).unwrap();
        let late = start(r#"(sleep 1; touch "$1") & wait"#);
        assert_eq!(finish(late, limit, &worker), Err("Installation cancelled."));
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!file.exists());
    }

    /// Changes this user's PATH and programs, so it runs on disposable machines only:
    /// `ORBIT_INSTALL=claude cargo test --bin orbit -- --ignored installs_for_real`
    #[test]
    #[ignore = "installs a real CLI"]
    fn installs_for_real() {
        let bin = std::env::var("ORBIT_INSTALL").expect("ORBIT_INSTALL");
        assert!(executable(&bin).is_none(), "{bin} is already installed");
        let (flow, worker) = channel();
        assert_eq!(run(&bin, &worker), Ok(()));
        assert_eq!(flow.prompts.try_recv(), Ok(Prompt::Installed));
        let exe = executable(&bin).unwrap();
        println!("{}", exe.display());
        assert!(
            Command::new(exe)
                .arg("--version")
                .status()
                .unwrap()
                .success()
        );
    }
}
