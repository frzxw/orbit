//! Start an interactive terminal on the selected host. The destination owns
//! authentication and CLI profiles. No remote command or provider data is sent.
pub fn arguments(target: &str, name: &str) -> Result<(&'static str, Vec<String>), &'static str> {
    let invalid = "Use a WSL distribution name or SSH host alias.";
    let name = name.trim();
    if name.len() > 128
        || name.starts_with(['-', '.'])
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.@".contains(&c))
    {
        return Err(invalid);
    }
    match target {
        "wsl" if name.is_empty() || name == "default" => {
            Ok(("wsl.exe", vec!["--cd".into(), "~".into()]))
        }
        "wsl" if !name.contains('@') => Ok((
            "wsl.exe",
            vec![
                "--distribution".into(),
                name.into(),
                "--cd".into(),
                "~".into(),
            ],
        )),
        "ssh"
            if !name.is_empty()
                && name.split('@').count() <= 2
                && name
                    .split('@')
                    .all(|s| !s.is_empty() && !s.starts_with('-')) =>
        {
            Ok((
                "OpenSSH/ssh.exe",
                vec![
                    "-a".into(),
                    "-o".into(),
                    "ClearAllForwardings=yes".into(),
                    "--".into(),
                    name.into(),
                ],
            ))
        }
        _ => Err(invalid),
    }
}

pub fn launch(target: &str, name: &str) -> Result<(), &'static str> {
    let (exe, args) = arguments(target, name)?;
    #[cfg(windows)]
    {
        use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};
        let root =
            PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows profile unavailable.")?);
        Command::new(root.join("System32").join(exe))
            .args(args)
            .creation_flags(0x10)
            .spawn()
            .map(|_| ())
            .map_err(|_| "Cannot start this terminal. Check the Windows installation.")
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, args);
        Err("Terminal launch requires Windows.")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminal_uses_a_single_destination() {
        for x in [
            "-oProxyCommand=evil",
            "host;cmd",
            "host whoami",
            "a@b@c",
            "../host",
            "user@-x",
            "",
        ] {
            assert!(arguments("ssh", x).is_err());
        }
        assert_eq!(
            arguments("ssh", "user@dev").unwrap().1.last().unwrap(),
            "user@dev"
        );
        assert_eq!(
            arguments("wsl", "Ubuntu-24.04").unwrap().1,
            ["--distribution", "Ubuntu-24.04", "--cd", "~"]
        );
    }
}
