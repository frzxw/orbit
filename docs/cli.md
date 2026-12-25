# Orbit CLI

The installer places `orbit-cli.exe` beside Orbit in `%LOCALAPPDATA%\Programs\Orbit`. The portable package includes the same commands. Run the following examples from that directory in PowerShell. The installer leaves PATH unchanged.

```powershell
.\orbit-cli.exe --help
.\orbit-cli.exe connections
.\orbit-cli.exe live
.\orbit-cli.exe tools
.\orbit-cli.exe subscriptions
.\orbit-cli.exe catalog
```

Commands return JSON on stdout. Failures return a nonzero exit status and a JSON error on stderr. The subscriptions command exports manual billing fields without account emails or notes.

## Check local availability

Run `orbit-cli connections` to see which provider CLIs are installed. This command never verifies a session or reads quota. `orbit-cli live` prints the latest local telemetry.

## Named profiles

On Windows, open **Accounts → Profiles**. Pick any supported CLI from the menu. A profile is a separate login for that CLI. Names accept 1–48 lowercase ASCII letters, digits, underscores and hyphens. `default` is your usual login. Orbit does not offer to sign in over it for Codex, Claude, Antigravity or Grok Build.

- **Sign in** creates or renews the profile through the provider CLI and then offers to track its quota.
- **Track quota** links an existing profile as an account.
- **Open** starts the CLI or app with that login in a new window. Check the account there before working.

Orbit stores profiles in `%LOCALAPPDATA%\Orbit\profiles`. Codex uses CODEX_HOME and file-backed login, Claude uses CLAUDE_CONFIG_DIR, Grok uses GROK_HOME and Antigravity uses a separate home. The desktop launcher requests a separate user-data directory and is experimental: some versions reuse a running instance or OS credentials. Profile directories can contain secrets. Sign out through the provider before deleting them.

Orbit verifies the account behind Codex, Claude, Antigravity and Grok Build profiles. For every other CLI it only starts the program, so check the account there. A named profile also ignores API keys inherited from your shell.

| CLI | Separate logins through |
| --- | --- |
| GitHub Copilot | `COPILOT_HOME` |
| Gemini | `GEMINI_CLI_HOME` |
| Qwen Code | `QWEN_HOME` |
| Cline | `CLINE_DATA_DIR` |
| Continue | `CONTINUE_GLOBAL_DIR` |
| Hugging Face | `HF_HOME` (also moves the model cache) |
| Pi | `PI_CODING_AGENT_DIR` |
| Hermes Agent | `HERMES_HOME` |
| Kimi | `KIMI_CODE_HOME` |
| DeepSeek | `DSH_HOME` |
| Augment Code | `--augment-cache-dir` |
| OpenCode, Kiro, Mistral Vibe, Factory, Amp, Ollama, Muse Code, Kilo Code, Devin, LM Studio, Cursor CLI | One login per user |

## Which CLIs report quota

| Source | Providers |
| --- | --- |
| Session of the CLI | Codex, Claude, Antigravity, Grok Build, GitHub Copilot, Amp, Muse Code |
| API key | OpenCode Go, OpenRouter, Z.ai, Kimi, ElevenLabs, Mistral Vibe, Factory, ClinePass, Kilo Pass, Ollama Cloud |
| None | Gemini, Kiro, Qwen Code, Devin, Augment Code, Hermes Agent, Continue, Pi, Hugging Face, LM Studio, DeepSeek |

The last group has no quota source that works without a browser session, a token refresh Orbit would have to perform, or a new chat session. Track their bills in **Plans**, or push a reading with `orbit-cli report`.

- **Mistral:** the key needs the `see_org_inference_usage` permission for the [Billing API](https://docs.mistral.ai/api/endpoint/beta/billing).
- **Ollama:** documented in the [balance endpoint](https://docs.ollama.com/api/balance).
- **Factory, Cline, Kilo and Muse:** the endpoints are not documented for third parties. The response formats come from [CodexBar](https://github.com/steipete/CodexBar) and are tested against fixtures, not live accounts.
- **Muse Code:** its CLI reports no account name, so Orbit shows `this-device@muse` and cannot detect a changed login.

## Estimate metered costs

Pipe one JSON object to `estimate`. Enter token counts **per attempt per agent**. Exclude cached tokens from `uncached_input`. Rates are microdollars per million tokens. One US dollar is 1,000,000 microdollars. The budget is in microdollars for the entire batch. Include the first attempt in `attempts`.

```powershell
'{"agents":20,"attempts":2,"uncached_input":1000,"cached_input":500,"output":100,"input_rate":1000000,"cached_rate":200000,"output_rate":3000000,"budget":55000}' | .\orbit-cli.exe estimate
```

These illustrative rates yield 40 runs and $0.056, above the $0.055 budget. Use your own rate card. The estimate excludes tools, tier changes, taxes and subscription fees. It cannot enforce a provider budget. The command reads at most 8 KiB and makes no network requests.

## Additional provider CLIs

On Windows, **Settings → CLI profiles → More CLIs** shows installed commands first. Select a tool to review the command and verification steps. **Track billing** opens a subscription form with the provider filled in. The directory includes 23 commands for 22 providers because Grok Build also supports the legacy Cursor command.

Run `orbit-cli tools` to list supported launchers, local detection results and provider-specific verification instructions. For example, `orbit-cli signin copilot` starts the installed Copilot CLI login. The result reports `started: true` and `verified: false`. Confirm the account in the terminal. These launchers can change the CLI's current login. Orbit never treats their exit status as a quota reading.

| Tool | Sign-in reference |
| --- | --- |
| Copilot | [GitHub OAuth and account commands](https://docs.github.com/en/copilot/reference/cli-command-reference) |
| Gemini | [Google sign-in](https://geminicli.com/docs/get-started/authentication/) |
| OpenCode | [Provider selection](https://opencode.ai/docs/cli/providers/) |
| Kiro | [Identity and device flow](https://kiro.dev/docs/cli/authentication/) |
| Qwen | [Auth menu](https://qwenlm.github.io/qwen-code-docs/en/users/configuration/auth/) |
| Vibe | [Mistral documentation](https://docs.mistral.ai/vibe/) |
| Droid | [Factory quickstart](https://docs.factory.ai/cli/getting-started/quickstart) |
| Cline | [Provider setup](https://docs.cline.bot/cline-cli/overview) |
| Continue | [CLI quickstart](https://docs.continue.dev/cli/quickstart) |
| Amp | [Windows sign-in](https://ampcode.com/docs/apps/windows) |
| Ollama | [Cloud sign-in](https://docs.ollama.com/faq) |
| Hugging Face | [CLI authentication](https://huggingface.co/docs/huggingface_hub/guides/cli) |
| Grok Build | [CLI authentication](https://cursor.com/docs/cli/reference/authentication) |
| Pi | [Sign in from the CLI](https://docs.pi.dev/latest/cli) |
| Hermes Agent | [Select a provider](https://github.com/NousResearch/hermes-agent#readme) |
| Muse Code | [Host sign-in](https://github.com/pingdotgg/t3code/blob/main/docs/user/providers-muse.md) |
| Kilo Code | [Provider login](https://kilo.ai/docs/code-with-ai/platforms/cli-reference) |
| Kimi | [Kimi CLI](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-command) |
| Augment Code | [Auggie login](https://docs.augmentcode.com/cli/setup-auggie/authentication) |
| LM Studio | [Hub login](https://lmstudio.ai/docs/cli/develop-and-publish/login) |
| DeepSeek | [Harness interactive setup](https://github.com/deepseek-ai/deepseek-harness/blob/master/apps/cli/README.md) |
| Grok Build via cursor-agent | [Browser login](https://forum.cursor.com/t/new-permission-based-user-api-keys-cant-run-cli-sdk-agents-service-unavailable-http-503-older-key-works/174583) |
| Devin | [Authentication](https://docs.devin.ai/get-started/devin-intro) |

Use `orbit-cli catalog coding` for the coding providers in the desktop picker. Use `orbit-cli catalog featured` for all curated suggestions. Use `orbit-cli catalog live` for providers with a live quota connection. The existing `catalog` command still returns all billing suggestions.

## WSL and SSH accounts

Choose **Accounts → Add account**, pick Codex, Claude, Antigravity or Grok Build, then switch **This device** to **WSL** (Windows only) or **SSH**. Choose a WSL distribution or enter an OpenSSH alias such as `user@server`, and a profile name if you keep several logins there.

- **Use existing login → Connect** reads the session already on that machine. It installs and changes nothing.
- **New sign-in → Sign in** starts the provider's sign-in there and shows its link or code in Orbit. If the Codex, Claude or Antigravity CLI is missing, it first runs the provider's official installer as your user on that machine. The host needs Python 3 before either step. An existing login is kept unless you choose **Sign in again** on the account.

The host needs Python 3 for quota and a POSIX shell. SSH runs without prompts, so the host key must already be trusted and the key must work without a password. Use your OpenSSH configuration for ports and jump hosts. Agent and port forwarding are disabled.

The host reads its own session, asks the provider for quota and returns only identity, plan and usage. Credentials stay there. Orbit checks these accounts at most every five minutes, plus once after a known reset, and never starts a stopped WSL distribution for a background check: the account keeps its last reading instead.

Named profiles use `~/.local/share/Orbit/profiles/<provider>/profile-<name>` on that machine. Use different OS users for separate trust boundaries.

On Windows, **Open CLI** on a linked account checks who is signed in and starts that account's CLI in a new window, on the machine where the login lives.

## Models

Open a subscription and choose **Models** to record which models it includes. For a linked account, Orbit suggests models from `agy models`, the Codex model cache or the Claude Code settings, locally or on the account's host. A cache is not proof of access. Check `/model` in the CLI. No prompt is sent.
