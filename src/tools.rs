//! Auth stays in the provider's console. A detected executable or a successful
//! launch is never evidence of a paid plan, a signed-in account or live quota.
use std::{env, path::PathBuf, process::Command};

/// How a CLI keeps a second login apart, as documented by its provider.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Home {
    /// One login per user. Setup in another directory would still reach the same credentials.
    Shared,
    Env(&'static str),
    Flag(&'static str),
}

pub struct Tool {
    pub name: &'static str,
    pub bin: &'static str,
    pub args: &'static [&'static str],
    pub guide: &'static str,
    pub steps: &'static str,
    pub check: &'static str,
    pub home: Home,
}
macro_rules! tool {
    ($name:literal,$bin:literal,[$($arg:literal),*],$guide:literal,$steps:literal,$check:literal,$home:expr) => {
        Tool{name:$name,bin:$bin,args:&[$($arg),*],guide:$guide,steps:$steps,check:$check,home:$home}
    }
}
pub const TOOLS: &[Tool] = &[
    tool!(
        "GitHub Copilot",
        "copilot",
        ["login"],
        "https://docs.github.com/en/copilot/reference/cli-command-reference",
        "Follow the GitHub device or browser prompt in the terminal.",
        "In Copilot, run /user show to confirm the account.",
        Home::Env("COPILOT_HOME")
    ),
    tool!(
        "Gemini",
        "gemini",
        [],
        "https://geminicli.com/docs/get-started/authentication/",
        "Choose Sign in with Google. In an existing session, open /auth.",
        "Check the selected Google account in Gemini CLI.",
        Home::Env("GEMINI_CLI_HOME")
    ),
    tool!(
        "OpenCode",
        "opencode",
        ["auth", "login"],
        "https://opencode.ai/docs/cli/providers/",
        "Choose a provider and complete its authorization steps.",
        "Run opencode auth list to check configured providers.",
        Home::Shared
    ),
    tool!(
        "Kiro",
        "kiro-cli",
        ["login"],
        "https://kiro.dev/docs/cli/authentication/",
        "Select an identity provider and follow the browser or device prompt.",
        "Run kiro-cli whoami to check the active identity.",
        Home::Shared
    ),
    tool!(
        "Qwen Code",
        "qwen",
        [],
        "https://qwenlm.github.io/qwen-code-docs/en/users/configuration/auth/",
        "Enter /auth and choose the provider for your account.",
        "Review the active method in Qwen Code.",
        Home::Env("QWEN_HOME")
    ),
    tool!(
        "Mistral Vibe",
        "vibe",
        ["--setup"],
        "https://docs.mistral.ai/vibe/",
        "Complete the setup wizard in the Vibe terminal.",
        "Use /whoami in Vibe to check the account and workspace.",
        Home::Shared
    ),
    tool!(
        "Factory",
        "droid",
        [],
        "https://docs.factory.ai/cli/getting-started/quickstart",
        "Sign in through the browser when Droid prompts you.",
        "Confirm the active organization in Droid.",
        Home::Shared
    ),
    tool!(
        "Cline",
        "cline",
        ["auth"],
        "https://docs.cline.bot/cline-cli/overview",
        "Select a provider and complete its sign-in steps.",
        "Check the selected provider and model in Cline.",
        Home::Env("CLINE_DATA_DIR")
    ),
    tool!(
        "Continue",
        "cn",
        ["login"],
        "https://docs.continue.dev/cli/quickstart",
        "Approve the Continue sign-in request in the browser.",
        "Check your account in Continue.",
        Home::Env("CONTINUE_GLOBAL_DIR")
    ),
    tool!(
        "Amp",
        "amp",
        ["login"],
        "https://ampcode.com/docs/apps/windows",
        "Complete the browser sign-in for your Amp account.",
        "Confirm the active account in Amp.",
        Home::Shared
    ),
    tool!(
        "Ollama",
        "ollama",
        ["signin"],
        "https://docs.ollama.com/faq",
        "Use the terminal link to sign in for cloud models.",
        "Review the connected device in your Ollama account.",
        Home::Shared
    ),
    tool!(
        "Hugging Face",
        "hf",
        ["auth", "login"],
        "https://huggingface.co/docs/huggingface_hub/guides/cli",
        "Use the Hugging Face token prompt in the terminal only.",
        "Run hf auth whoami to check the active identity.",
        Home::Env("HF_HOME")
    ),
    tool!(
        "Grok Build",
        "grok",
        ["login"],
        "https://cursor.com/docs/cli/reference/authentication",
        "Complete the browser sign-in from the Grok Build terminal.",
        "Confirm the active account in Grok Build.",
        Home::Env("GROK_HOME")
    ),
    tool!(
        "Pi",
        "pi",
        [],
        "https://docs.pi.dev/latest/cli",
        "Enter /login, choose your provider and follow its prompts.",
        "Check the selected provider in Pi before starting a task.",
        Home::Env("PI_CODING_AGENT_DIR")
    ),
    tool!(
        "Hermes Agent",
        "hermes",
        ["model"],
        "https://github.com/NousResearch/hermes-agent#readme",
        "Select a provider and follow its authentication prompts.",
        "Confirm your provider and model in Hermes.",
        Home::Env("HERMES_HOME")
    ),
    tool!(
        "Muse Code",
        "muse",
        ["login"],
        "https://github.com/pingdotgg/t3code/blob/main/docs/user/providers-muse.md",
        "Follow the sign-in instructions in the Muse terminal.",
        "Confirm the active account in Muse Code.",
        Home::Shared
    ),
    tool!(
        "Kilo Code",
        "kilo",
        ["auth", "login"],
        "https://kilo.ai/docs/code-with-ai/platforms/cli-reference",
        "Choose a provider and complete its login.",
        "Check your provider in Kilo Code.",
        Home::Shared
    ),
    tool!(
        "Kimi",
        "kimi",
        ["login"],
        "https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-command",
        "Complete the Kimi Code sign-in in your browser.",
        "Confirm the active account in Kimi Code.",
        Home::Env("KIMI_CODE_HOME")
    ),
    tool!(
        "Devin",
        "devin",
        ["auth", "login"],
        "https://docs.devin.ai/get-started/devin-intro",
        "Follow the Devin authorization prompt.",
        "Check your account and team in Devin.",
        Home::Shared
    ),
    tool!(
        "Augment Code",
        "auggie",
        ["auth", "login"],
        "https://docs.augmentcode.com/cli/setup-auggie/authentication",
        "Follow the Auggie browser prompt.",
        "Confirm your Augment account in the terminal.",
        Home::Flag("--augment-cache-dir")
    ),
    tool!(
        "LM Studio",
        "lms",
        ["login"],
        "https://lmstudio.ai/docs/cli/develop-and-publish/login",
        "Sign in to LM Studio when prompted.",
        "Check your LM Studio account before publishing.",
        Home::Shared
    ),
    tool!(
        "DeepSeek",
        "dsh",
        ["--profile", "tui"],
        "https://github.com/deepseek-ai/deepseek-harness/blob/master/apps/cli/README.md",
        "Configure the provider in DeepSeek Harness.",
        "Confirm the selected provider and model in the terminal.",
        Home::Env("DSH_HOME")
    ),
    tool!(
        "Grok Build",
        "cursor-agent",
        ["login"],
        "https://cursor.com/docs/cli/reference/authentication",
        "Complete the browser sign-in from the Grok Build terminal.",
        "Confirm the active account in Grok Build.",
        Home::Shared
    ),
];
pub use crate::executable::executable;

pub fn find(bin: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.bin == bin)
}

impl Tool {
    /// These only run single commands, so there is no session to open.
    pub fn interactive(&self) -> bool {
        !matches!(self.bin, "hf" | "lms")
    }

    /// `dir` holds the login of a named profile; `None` is the usual one.
    fn build(
        &self,
        path: PathBuf,
        dir: Option<PathBuf>,
        sign_in: bool,
    ) -> Result<Command, &'static str> {
        let mut cmd = Command::new(path);
        if let Some(dir) = dir {
            // A key inherited from the shell would win over the profile's own login.
            for key in crate::profiles::SECRETS {
                cmd.env_remove(key);
            }
            match self.home {
                Home::Shared => return Err("This CLI keeps one login per user."),
                Home::Env(name) => cmd.env(name, &dir),
                Home::Flag(name) => cmd.arg(name).arg(&dir),
            };
            std::fs::create_dir_all(&dir).map_err(|_| "Cannot create the profile directory.")?;
        }
        // The DeepSeek launcher always needs to know which app to boot.
        if sign_in || self.bin == "dsh" {
            cmd.args(self.args);
        }
        Ok(cmd)
    }

    pub fn open(&self, profile: &str, sign_in: bool) -> Result<(), &'static str> {
        let path = executable(self.bin)
            .ok_or("Install this CLI for Windows and add it to PATH. Then reopen Orbit.")?;
        let dir = crate::profiles::folder(self.bin, profile)?;
        let mut cmd = self.build(path, dir, sign_in)?;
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

    pub fn launch(&self) -> Result<(), &'static str> {
        self.open("default", true)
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
            assert!(tool.guide.starts_with("https://"));
            assert!(
                crate::catalog::CATALOG
                    .iter()
                    .any(|(name, _)| *name == tool.name)
            );
            assert!(!tool.steps.is_empty() && !tool.check.is_empty());
        }
    }
    #[cfg(unix)]
    #[test]
    fn a_profile_moves_the_login_and_drops_inherited_keys() {
        use std::os::unix::fs::PermissionsExt;
        let tool = find("kimi").unwrap();
        let shared = find("amp").unwrap();
        assert!(tool.home == Home::Env("KIMI_CODE_HOME") && shared.home == Home::Shared);
        // Checked against a stand-in, so no installed CLI is needed or started.
        let dir = std::env::temp_dir().join(format!("orbit-tool-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("kimi");
        std::fs::write(&bin, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o700)).unwrap();
        let home = dir.join("work");
        let cmd = tool.build(bin.clone(), Some(home.clone()), true).unwrap();
        assert!(cmd.get_args().eq(["login"]));
        let mut vars = cmd.get_envs();
        assert!(vars.any(|(k, v)| k == "KIMI_CODE_HOME" && v == Some(home.as_os_str())));
        assert!(
            cmd.get_envs()
                .any(|(k, v)| k == "OPENAI_API_KEY" && v.is_none())
        );
        assert!(shared.build(bin.clone(), Some(home), true).is_err());
        let usual = tool.build(bin, None, false).unwrap();
        assert!(usual.get_args().next().is_none() && usual.get_envs().next().is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
