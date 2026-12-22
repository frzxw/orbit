//! Auth stays in the provider's console. A detected executable or a successful
//! launch is never evidence of a paid plan, a signed-in account or live quota.
use std::{env, process::Command};

pub struct Tool {
    pub name: &'static str,
    pub bin: &'static str,
    pub args: &'static [&'static str],
    pub guide: &'static str,
    pub steps: &'static str,
    pub check: &'static str,
}
macro_rules! tool {
    ($name:literal,$bin:literal,[$($arg:literal),*],$guide:literal,$steps:literal,$check:literal) => {
        Tool{name:$name,bin:$bin,args:&[$($arg),*],guide:$guide,steps:$steps,check:$check}
    }
}
pub const TOOLS: &[Tool] = &[
    tool!(
        "GitHub Copilot",
        "copilot",
        ["login"],
        "https://docs.github.com/en/copilot/reference/cli-command-reference",
        "Follow the GitHub device or browser prompt in the terminal.",
        "In Copilot, run /user show to confirm the account."
    ),
    tool!(
        "Gemini",
        "gemini",
        [],
        "https://geminicli.com/docs/get-started/authentication/",
        "Choose Sign in with Google. In an existing session, open /auth.",
        "Check the selected Google account in Gemini CLI."
    ),
    tool!(
        "OpenCode",
        "opencode",
        ["auth", "login"],
        "https://opencode.ai/docs/cli/providers/",
        "Choose a provider and complete its authorization steps.",
        "Run opencode auth list to check configured providers."
    ),
    tool!(
        "Kiro",
        "kiro-cli",
        ["login"],
        "https://kiro.dev/docs/cli/authentication/",
        "Select an identity provider and follow the browser or device prompt.",
        "Run kiro-cli whoami to check the active identity."
    ),
    tool!(
        "Qwen Code",
        "qwen",
        [],
        "https://qwenlm.github.io/qwen-code-docs/en/users/configuration/auth/",
        "Enter /auth and choose the provider for your account.",
        "Review the active method in Qwen Code."
    ),
    tool!(
        "Mistral Vibe",
        "vibe",
        ["--setup"],
        "https://docs.mistral.ai/vibe/",
        "Complete the setup wizard in the Vibe terminal.",
        "Use /whoami in Vibe to check the account and workspace."
    ),
    tool!(
        "Factory",
        "droid",
        [],
        "https://docs.factory.ai/cli/getting-started/quickstart",
        "Sign in through the browser when Droid prompts you.",
        "Confirm the active organization in Droid."
    ),
    tool!(
        "Cline",
        "cline",
        ["auth"],
        "https://docs.cline.bot/cline-cli/overview",
        "Select a provider and complete its sign-in steps.",
        "Check the selected provider and model in Cline."
    ),
    tool!(
        "Continue",
        "cn",
        ["login"],
        "https://docs.continue.dev/cli/quickstart",
        "Approve the Continue sign-in request in the browser.",
        "Check your account in Continue."
    ),
    tool!(
        "Amp",
        "amp",
        ["login"],
        "https://ampcode.com/docs/apps/windows",
        "Complete the browser sign-in for your Amp account.",
        "Confirm the active account in Amp."
    ),
    tool!(
        "Ollama",
        "ollama",
        ["signin"],
        "https://docs.ollama.com/faq",
        "Use the terminal link to sign in for cloud models.",
        "Review the connected device in your Ollama account."
    ),
    tool!(
        "Hugging Face",
        "hf",
        ["auth", "login"],
        "https://huggingface.co/docs/huggingface_hub/guides/cli",
        "Use the Hugging Face token prompt in the terminal only.",
        "Run hf auth whoami to check the active identity."
    ),
    tool!(
        "Grok Build",
        "grok",
        ["login"],
        "https://cursor.com/docs/cli/reference/authentication",
        "Complete the browser sign-in from the Grok Build terminal.",
        "Confirm the active account in Grok Build."
    ),
    tool!(
        "Pi",
        "pi",
        [],
        "https://docs.pi.dev/latest/cli",
        "Enter /login, choose your provider and follow its prompts.",
        "Check the selected provider in Pi before starting a task."
    ),
    tool!(
        "Hermes Agent",
        "hermes",
        ["model"],
        "https://github.com/NousResearch/hermes-agent#readme",
        "Select a provider and follow its authentication prompts.",
        "Confirm your provider and model in Hermes."
    ),
    tool!(
        "Muse Code",
        "muse",
        ["login"],
        "https://github.com/pingdotgg/t3code/blob/main/docs/user/providers-muse.md",
        "Follow the sign-in instructions in the Muse terminal.",
        "Confirm the active account in Muse Code."
    ),
    tool!(
        "Kilo Code",
        "kilo",
        ["auth", "login"],
        "https://kilo.ai/docs/code-with-ai/platforms/cli-reference",
        "Choose a provider and complete its login.",
        "Check your provider in Kilo Code."
    ),
    tool!(
        "Kimi",
        "kimi",
        ["login"],
        "https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-command",
        "Complete the Kimi Code sign-in in your browser.",
        "Confirm the active account in Kimi Code."
    ),
    tool!(
        "Devin",
        "devin",
        ["auth", "login"],
        "https://docs.devin.ai/get-started/devin-intro",
        "Follow the Devin authorization prompt.",
        "Check your account and team in Devin."
    ),
    tool!(
        "Augment Code",
        "auggie",
        ["login"],
        "https://docs.augmentcode.com/cli/setup-auggie/authentication",
        "Follow the Auggie browser prompt.",
        "Confirm your Augment account in the terminal."
    ),
    tool!(
        "LM Studio",
        "lms",
        ["login"],
        "https://lmstudio.ai/docs/cli/develop-and-publish/login",
        "Sign in to LM Studio when prompted.",
        "Check your LM Studio account before publishing."
    ),
    tool!(
        "DeepSeek",
        "dsh",
        ["--profile", "tui"],
        "https://github.com/deepseek-ai/deepseek-harness/blob/master/apps/cli/README.md",
        "Configure the provider in DeepSeek Harness.",
        "Confirm the selected provider and model in the terminal."
    ),
    tool!(
        "Grok Build",
        "cursor-agent",
        ["login"],
        "https://cursor.com/docs/cli/reference/authentication",
        "Complete the browser sign-in from the Grok Build terminal.",
        "Confirm the active account in Grok Build."
    ),
];
pub use crate::executable::executable;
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
            assert!(tool.guide.starts_with("https://"));
            assert!(
                crate::catalog::CATALOG
                    .iter()
                    .any(|(name, _)| *name == tool.name)
            );
            assert!(!tool.steps.is_empty() && !tool.check.is_empty());
        }
    }
}
