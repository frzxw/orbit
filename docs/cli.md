# Orbit CLI

The installer places `orbit-cli.exe` beside Orbit in `%LOCALAPPDATA%\Programs\Orbit`. The portable package includes the same commands. Run the following examples from that directory in PowerShell. The installer leaves PATH unchanged.

```powershell
.\orbit-cli.exe --help
.\orbit-cli.exe connections
.\orbit-cli.exe profiles agy
.\orbit-cli.exe models agy default
.\orbit-cli.exe models codex default
.\orbit-cli.exe plan gemini-4-hydrogen-high 20
.\orbit-cli.exe subscriptions
.\orbit-cli.exe catalog
```

Commands return JSON on stdout. Failures return a nonzero exit status and a JSON error on stderr. Profile names may identify a person. Avoid sending output to public logs. The subscriptions command exports manual billing fields without account emails or notes.

## Check local availability

Run `orbit-cli connections` to see installation status and profile counts for the three native providers. Counts include the default profile slot even before login. This command never verifies a session. On Windows, `orbit.exe --check-cli` checks linked identities and CLI availability. Codex also checks local login status. Claude and Antigravity require matching local files. This check does not verify remote quota.

## Select a profile

Use **Accounts → Open a profile** or select a provider with the CLI. Valid types are `codex`, `claude`, `agy` and `desktop` (Antigravity app). Names accept 1–48 lowercase ASCII letters, digits, underscores and hyphens. The reserved name `default` opens the provider's normal Windows profile. Opening a named profile leaves existing links unchanged. Use **Accounts → Add account** to verify and link it separately.

```powershell
.\orbit-cli.exe login claude work
.\orbit-cli.exe open claude work
.\orbit-cli.exe login desktop project-a
.\orbit-cli.exe open desktop project-a
.\orbit-cli.exe login agy project-a
.\orbit-cli.exe models agy project-a
.\orbit-cli.exe open agy project-a gemini-4-hydrogen-high
```

Install each provider first. Codex and Claude require native executables in the Windows user bin directory or PATH. Antigravity uses the standard per-user install paths. Complete sign-in in the provider. A successful launch only confirms process startup. Check the account in the new window before working.

Orbit stores named profiles in `%LOCALAPPDATA%\Orbit\profiles`. Codex uses CODEX_HOME and file-backed login. Claude uses CLAUDE_CONFIG_DIR. Antigravity CLI uses a separate home and launches named interactive sessions without a shared server. The desktop launcher requests a separate user-data directory and home. This is an experimental launch option. Some versions can reuse a running instance or OS credentials. The CLI and desktop use separate sign-ins even for matching profile names. Orbit does not replace credentials in a running app. Profile directories can contain secrets. Sign out through the provider before deleting them.

## Plan agent sessions

`plan MODEL COUNT` checks at most four profiles concurrently, deduplicates signed-in email addresses and selects profiles that list the exact Antigravity model ID. It returns the selected aliases, remaining shortfall and unreadable profiles. Only inspected profiles are reported. Counts range from 1 to 100. No sessions are launched, no prompt is sent and no capacity is reserved. Review the result before starting sessions. Respect workspace authorization and provider limits.

`models codex ID` reports visible cached models and the fetch timestamp, when available. `models claude ID` reads the configured model list when available. Check `/model` in Claude Code to verify access. Use `orbit-cli.exe remote models wsl Ubuntu agy default` or `orbit-cli.exe remote models ssh dev@build codex default` for a remote session. Remote Codex and Claude discovery requires Python 3. These checks send no model prompts. See [plan sources](plans.md).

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

Use `orbit-cli catalog coding` for the first 12 suggestions in the desktop picker. Use `orbit-cli catalog featured` for all four curated pages. Use `orbit-cli catalog live` for providers that support a Windows quota connection. The existing `catalog` command still returns all billing suggestions.

## WSL and SSH terminals

In **Accounts → Open a profile**, select Windows, WSL2 or SSH. For WSL, enter a distribution name or leave it blank for the default. For SSH, enter a configured OpenSSH alias or a destination such as `user@server`. Use Windows OpenSSH configuration for custom ports. The terminal handles host verification and authentication.

```powershell
.\orbit-cli.exe terminal wsl Ubuntu
.\orbit-cli.exe terminal ssh dev-server
```

These commands open interactive terminals. Launch your preferred AI tool there with its own account. Orbit does not copy Windows credentials, link remote quota or send an AI request. A successful launch only confirms that the local terminal process started. Use **Open CLI** beside a linked Windows account to launch a matching local session. Use **Manage → Use profile** to inspect an existing named profile before confirming the link.

## Remote profiles

A remote profile identifies the transport, destination, provider and profile name. Use a trusted Linux host with a POSIX shell, outbound HTTPS access, curl, mktemp and Bash. Windows needs OpenSSH for SSH or WSL2 for a distribution. On Linux and macOS the CLI supports SSH. Use an OpenSSH alias for a custom port or jump host.

```sh
orbit-cli remote check ssh dev-server codex default
orbit-cli remote setup ssh dev-server codex work
orbit-cli remote setup wsl Ubuntu claude personal
orbit-cli remote login wsl Ubuntu claude default
orbit-cli remote pair wsl Ubuntu codex work
orbit-cli remote setup ssh build-box agy work
orbit-cli remote list
orbit-cli remote open ssh dev-server codex work
orbit-cli remote forget ssh dev-server codex work
```

- **Check** runs a provider status command without installing or signing in. SSH uses batch mode and requires a trusted host key. If a key is missing, open an interactive terminal and verify the host fingerprint with the server administrator.
- **Login** explicitly starts provider sign-in, even if a stale session still passes the provider status check. It never installs a CLI. WSL2 can open the Windows browser through WSL interop. SSH uses the link or code shown in the terminal. **Pair** requests device authentication for Codex or code pairing for Antigravity.
- **Setup** runs in an interactive terminal as the destination user. It looks for the executable on the host PATH and in the user's local bin directories. If missing, Orbit downloads and runs the official installer for [Codex](https://github.com/openai/codex/blob/main/README.md), [Claude Code](https://code.claude.com/docs/en/setup) or [Antigravity](https://antigravity.google/docs/getting-started/?tab=cli). The installer can change the user's shell configuration. Use a regular account. Orbit never requests sudo.
- If needed, complete [Codex device login](https://developers.openai.com/codex/auth/), [Claude authentication](https://code.claude.com/docs/en/cli-reference) or [Antigravity code pairing](https://antigravity.google/docs/cli/reference/) in that terminal. A workspace administrator may disable device login. Setup allows 15 minutes. Closing a terminal can leave installed tools or a partial login on the host.
- **Open** checks sign-in before starting the agent. On Windows it opens a separate console. On Unix it uses the current terminal. A status check establishes only what the CLI reports about sign-in. Confirm the email and workspace in the agent before working. A saved shortcut does not guarantee a current login, a paid plan or a quota reading.
- **Forget** removes the shortcut from this device. Sign out on the host to end a session.

The name `default` uses the provider's usual directories. Named profiles use `~/.local/share/Orbit/profiles/<provider>/profile-<name>` on the destination. Codex uses file-backed credentials in CODEX_HOME. Claude uses CLAUDE_CONFIG_DIR. Antigravity uses a separate home and launches without a shared server. Profiles can still share OS keyrings and filesystem access. Use different OS users for separate trust boundaries.

To monitor quota, choose **Accounts → Add account → Options** or **Manage** on Windows and select the same destination. This requires Python 3, file-backed credentials and a working non-interactive transport. Orbit runs the quota reader on the destination. The Windows app receives the identity, workspace where applicable, plan and usage windows. Unlink the account to stop background checks. Forgetting the shortcut alone leaves a verified quota connection active.

Orbit stores the four shortcut fields in `Orbit/remote-profiles.json` in its local data directory. Hostnames and profile names are visible there. Orbit does not copy remote credential files into the Windows account store. The SSH client handles host keys and authentication. Agent and port forwarding are disabled for these launches.
