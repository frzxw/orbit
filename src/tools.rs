//! Auth stays in the provider's console. A detected executable or a successful
//! launch is never evidence of a paid plan, a signed-in account or live quota.
use std::{env, path::PathBuf, process::Command};

pub struct Tool {
    pub name: &'static str,
    pub bin: &'static str,
    pub args: &'static [&'static str],
    pub steps: &'static str,
    pub check: &'static str,
}
macro_rules! tool {
    ($name:literal,$bin:literal,[$($arg:literal),*],$steps:literal,$check:literal) => {
        Tool{name:$name,bin:$bin,args:&[$($arg),*],steps:$steps,check:$check}
    }
}
pub const TOOLS: &[Tool] = &[
    tool!(
        "GitHub Copilot",
        "copilot",
        ["login"],
        "Follow the GitHub device or browser prompt in the terminal.",
        "In Copilot, run /user show to confirm the account."
    ),
    tool!(
        "Gemini",
        "gemini",
        [],
        "Choose Sign in with Google. In an existing session, open /auth.",
        "Check the selected Google account in Gemini CLI."
    ),
    tool!(
        "Cursor",
        "cursor-agent",
        ["login"],
        "Approve the request in your browser.",
        "Run cursor-agent status to check the account."
    ),
    tool!(
        "OpenCode",
        "opencode",
        ["auth", "login"],
        "Choose a provider and complete its authorization steps.",
        "Run opencode auth list to check configured providers."
    ),
    tool!(
        "Kiro",
        "kiro-cli",
        ["login"],
        "Select an identity provider and follow the browser or device prompt.",
        "Run kiro-cli whoami to check the active identity."
    ),
    tool!(
        "Qwen Code",
        "qwen",
        [],
        "Enter /auth and choose the provider for your account.",
        "Review the active method in Qwen Code."
    ),
    tool!(
        "Mistral Vibe",
        "vibe",
        ["--setup"],
        "Complete the setup wizard in the Vibe terminal.",
        "Use /whoami in Vibe to check the account and workspace."
    ),
    tool!(
        "Factory",
        "droid",
        [],
        "Sign in through the browser when Droid prompts you.",
        "Confirm the active organization in Droid."
    ),
    tool!(
        "Cline",
        "cline",
        ["auth"],
        "Select a provider and complete its sign-in steps.",
        "Check the selected provider and model in Cline."
    ),
    tool!(
        "Continue",
        "cn",
        ["login"],
        "Approve the Continue sign-in request in the browser.",
        "Check your account in Continue."
    ),
    tool!(
        "Amp",
        "amp",
        ["login"],
        "Complete the browser sign-in for your Amp account.",
        "Confirm the active account in Amp."
    ),
    tool!(
        "Ollama",
        "ollama",
        ["signin"],
        "Use the terminal link to sign in for cloud models.",
        "Review the connected device in your Ollama account."
    ),
    tool!(
        "Hugging Face",
        "hf",
        ["auth", "login"],
        "Use the Hugging Face token prompt in the terminal only.",
        "Run hf auth whoami to check the active identity."
    ),
    tool!(
        "Grok",
        "grok",
        ["login"],
        "Complete the browser sign-in from the Grok terminal.",
        "Confirm the active account in Grok."
    ),
];
pub fn executable(bin: &str) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = env::var_os("USERPROFILE") {
        dirs.push(PathBuf::from(home).join(".local/bin"));
    }
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        if bin == "agy" {
            dirs.push(local.join("agy/bin"));
        }
        if bin == "codex" {
            dirs.push(local.join("Programs/Codex"));
        }
        if bin == "ollama" {
            dirs.push(local.join("Programs/Ollama"));
        }
    }
    if let Some(paths) = env::var_os("PATH") {
        dirs.extend(env::split_paths(&paths));
    }
    if let Some(root) = env::var_os("APPDATA") {
        dirs.push(PathBuf::from(root).join("npm"));
    }
    let extensions: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd"]
    } else {
        &[""]
    };
    dirs.into_iter()
        .filter(|p| p.is_absolute())
        .find_map(|dir| {
            extensions
                .iter()
                .map(|ext| dir.join(format!("{bin}{ext}")))
                .find(|p| p.is_file())
        })
}
impl Tool {
    pub fn launch(&self) -> Result<(), &'static str> {
        let path = executable(self.bin)
            .ok_or("Install this CLI for Windows and add it to PATH. Then reopen Orbit.")?;
        let mut cmd = Command::new(path);
        cmd.args(self.args);
        if let Some(home) = env::var_os("USERPROFILE") {
            cmd.current_dir(home);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x10);
        }
        cmd.spawn()
            .map_err(|_| "Could not start the provider CLI. Check its installation.")?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_tools_have_unique_catalog_entries() {
        let mut ids = std::collections::HashSet::new();
        for tool in TOOLS {
            assert!(ids.insert(tool.bin));
            assert!(
                crate::catalog::CATALOG
                    .iter()
                    .any(|(name, _)| *name == tool.name)
            );
            assert!(!tool.steps.is_empty() && !tool.check.is_empty());
        }
    }
}
