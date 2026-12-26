<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/orbit-light-lockup.svg">
    <img src="assets/brand/orbit-lockup.svg" alt="Orbit" width="240">
  </picture>
</h1>

<p align="center">Real-time AI quota monitor, burn-rate pacer and subscription tracker for Windows, macOS and Linux.</p>

<p align="center">
  <a href="https://github.com/frzxw/orbit/releases/latest/download/Orbit-Setup-x64.exe"><img src="assets/brand/download-windows.svg" alt="Download for Windows" height="44"></a>
  &nbsp;
  <a href="https://github.com/frzxw/orbit/releases/latest/download/Orbit-macOS-arm64.tar.gz"><img src="assets/brand/download-macos.svg" alt="Download for macOS" height="44"></a>
  &nbsp;
  <a href="https://github.com/frzxw/orbit/releases/latest/download/Orbit-Linux-x64.tar.gz"><img src="assets/brand/download-linux.svg" alt="Download for Linux" height="44"></a>
</p>
<p align="center">
  <sub><a href="https://github.com/frzxw/orbit/releases/latest/download/Orbit-Windows-x64.zip">Windows Portable ZIP</a> · <a href="https://github.com/frzxw/orbit/releases/latest/download/SHA256SUMS.txt">SHA-256 Checksums</a> · <a href="https://github.com/frzxw/orbit/releases/latest">Release Notes</a></sub>
</p>

<p align="center">
  <a href="https://github.com/frzxw/orbit/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/frzxw/orbit/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-77e2c7"></a>
  <a href="https://github.com/frzxw/orbit/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/frzxw/orbit"></a>
  <img alt="Windows macOS Linux" src="https://img.shields.io/badge/Windows_%7C_macOS_%7C_Linux-x64_%2F_arm64-a5bfff">
</p>

[Choose a platform](#start-here) · [Track expenses](#subscriptions-and-renewals) · [Connect accounts](#connect-accounts) · [Widget](#widget) · [Privacy](#privacy-and-recovery) · [Build](#build-from-source) · [Contribute](CONTRIBUTING.md)

Orbit keeps a local record of what you pay for AI services and when each plan renews. Track a single invoice or organize several accounts across providers. On Windows, a dockable widget also shows remaining limits for supported accounts.

![Orbit dashboard on Windows with fictional billing records](docs/orbit.png)

## Start here

| Platform | Get Orbit | Features |
| --- | --- | --- |
| Windows x64 | [Installer](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Setup-x64.exe) or [Portable ZIP](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Windows-x64.zip) | Full dashboard, multi-account browser sign-in, live quota, left/right edge widget, tray and logo notifications |
| macOS (Apple Silicon) | [Orbit-macOS-arm64.tar.gz](https://github.com/frzxw/orbit/releases/latest/download/Orbit-macOS-arm64.tar.gz) | Full dashboard, multi-account browser sign-in, live quota, local telemetry and CLI |
| Linux x64 | [Orbit-Linux-x64.tar.gz](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Linux-x64.tar.gz) | Full dashboard, multi-account browser sign-in, live quota, local telemetry and CLI |

See [all releases and checksums](https://github.com/frzxw/orbit/releases). The Windows ZIP and the Linux and macOS archives run without installation.

### Windows

1. Download the installer and its [SHA-256 checksum](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Setup-x64.exe.sha256). Releases are unsigned. Compare the checksum with `Get-FileHash .\Orbit-Setup-x64.exe -Algorithm SHA256` in PowerShell before running it.
2. Save open forms and close Orbit CLI. For Orbit 0.3.0 or earlier, choose **Quit Orbit** in the tray first. Setup asks newer versions to exit and reuses the registered folder. Setup installs for your Windows account in %LOCALAPPDATA%\Programs\Orbit and adds **Orbit** to Start. Clear **Desktop shortcut** to skip the desktop icon. Updates remember this choice.
3. For portable use, [verify the ZIP](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Windows-x64.zip.sha256), extract it and open `orbit.exe`. Both editions share the same local data. See the [terms and privacy notice](TERMS.md).

To remove the installed edition, quit Orbit and open **Windows Settings → Apps → Installed apps → Orbit → Uninstall**. The uninstaller removes the program and its shortcuts. [Local records and login profiles](#privacy-and-recovery) stay on the device. To revoke access or stop billing, use the provider’s account settings.

On first launch, choose **Link an account** or **Add a subscription**. The [welcome screen](docs/welcome.png) appears once on a new profile. Drag an edge or any of the four corners to resize the manager. The opposite edge or corner stays in place. The middle window control switches between the available desktop area and the previous size. The [maximized view](docs/wide.png) widens columns and fits more rows while limiting text enlargement.

### Linux and macOS

Download the archive and its checksum from the [latest release](https://github.com/frzxw/orbit/releases/latest), then verify, extract and start it. On macOS, use `Orbit-macOS-arm64.tar.gz` and `shasum -a 256 -c`.

```sh
sha256sum -c Orbit-Linux-x64.tar.gz.sha256
tar -xzf Orbit-Linux-x64.tar.gz
./Orbit/orbit
```

The builds are unsigned. If macOS blocks a verified download, run `xattr -dr com.apple.quarantine Orbit`. Linux needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12) and a graphical session with OpenGL. To update, close Orbit and replace the extracted folder.

To build from source instead, install stable Rust with Cargo and a native linker. On macOS, install the Xcode Command Line Tools. On Linux, use a graphical session with OpenGL and the X11 or Wayland client libraries.

```sh
git clone https://github.com/frzxw/orbit.git
cd orbit
cargo build --release --locked --features portable-ui --bins
./target/release/orbit
```

On first launch, choose **Link an account** or **Add a subscription**. The operating system manages the window. Close the app before moving your local records. To update a clean checkout, run `git pull --ff-only` and repeat the build command. To remove the build, delete the compiled executables. The [data directory](#privacy-and-recovery) stays in place.

For JSON output, run `./target/release/orbit-cli catalog` for plan suggestions or `./target/release/orbit-cli subscriptions` for saved billing records.

## Subscriptions and renewals

Open **Plans → Add subscription**. Search the provider picker or type a custom name into the form. The first page keeps 12 familiar coding and chat tools in place. Browse 48 suggestions across four pages or search all 65 providers. Orbit remembers custom entries.

| Use | Providers |
| --- | --- |
| Live quota | Codex, Claude, Antigravity, Grok Build, GitHub Copilot, OpenCode, OpenRouter, Z.ai, Kimi, ElevenLabs, Mistral Vibe, Factory, Cline, Kilo Code, Ollama, Amp, Muse Code |
| Chat and coding expenses | Gemini, ChatGPT, Kiro, Perplexity, Mistral Vibe, v0 |
| Design and productivity | Figma, Notion, Canva |
| Image, video, voice and music | Higgsfield, Runway, Adobe Firefly, Midjourney, Suno |
| Development and hosting | InstaBox, Lovable, Replit |
| Coding and automation | JetBrains AI, Devin, Bolt, Factory, Augment Code, Amp, Kilo Code, Qwen Code, Manus |
| Models, chat and inference | Ollama, Hugging Face, MiniMax, Poe, DeepSeek, LM Studio |
| API expenses | OpenAI API, Anthropic API, Google AI Studio, xAI API, Groq, Replicate |

The [selection criteria](docs/plans.md#provider-selection) reflect developer adoption and consumer use. Type another name to track a different subscription. Existing records keep their original prices and renewal dates.

**Billing** tracks expenses and renewal dates. **Live quota** indicates a supported integration. Adding a subscription never creates a live connection. Manual entries stay out of the widget and capacity ranking. If one invoice covers several tools, record it once.

Use the arrows to select an account email, [plan](docs/plans.png), price or [currency](docs/currencies.png). You can also type a custom value. Orbit fills in the [US list price](docs/plans.md) for recognized plans, including detected plans on linked accounts. Switch between **Monthly** and **Yearly** to see the amount for the whole cycle. Enter a discount or select **Use list price** to restore the standard rate. An existing discount stays with its account. If the provider reports only Business, choose a seat type first. Check your invoice before saving.

Select a row to edit it. Use **Choose** or enter a date as `YYYY-MM-DD`. Without a first renewal, Orbit calculates it from the start date and cycle. Set **End date (trial)** to track free or paid trials with countdown badges (`Trial`, `Ends …`, `Ended`) and expiry reminders. Filter subscriptions in one click by **provider** from the menu, status (`All`, `Active`, `Trial`, `Paused`, `Cancelled`), or full-text search across provider, email, plan, notes and currency. A saved plan overrides the provider label. Clear the field to return to automatic detection.

Orbit shows monthly averages and annual estimates for active, priced subscriptions. Select the currency to convert the dashboard total without changing saved invoices. Search by currency code or select from the grid. Orbit flags missing conversions.

In the editor, changing currency converts the original price, including any discount. Check the estimate against your statement before saving. Orbit includes an offline snapshot of exchange rates. Prices use up to two decimal places. The calendar includes today and the next six days across all currencies. Choose **Renewals** for the chronological list. Pausing, cancelling and deleting only change local records. Manage payments directly with the provider.

![Subscription form](docs/editor.png)

Orbit calculates renewal dates automatically. It can also read an optional local [payment feed](docs/payments.md). A plan label or available quota alone cannot prove that an invoice was paid.

### Language and zoom

Orbit uses the Windows display language or the locale environment on Linux and macOS. Indonesian and English are available. Switch immediately in **Settings → General → Language** or **Pengaturan → Umum → Bahasa**. Choose **Auto**, **85%**, **100%**, **115%** or **130%** under Zoom. Orbit limits the scale when a form would extend beyond the work area. The compact widget keeps its original proportions.

## Connect accounts

Choose **Accounts → Add account**, pick a provider, then a method. Orbit uses a session you are already signed in to, or starts the provider CLI's own sign-in and shows its link or one-time code. You review the identity and first quota reading before anything is saved.

| Provider | How it connects | Separate logins |
| --- | --- | --- |
| Codex | [Codex CLI](https://developers.openai.com/codex/cli) | Several |
| Claude | [Claude Code](https://code.claude.com/docs/en/setup) | Several |
| Antigravity | [Antigravity CLI](https://antigravity.google/docs/cli/install) | Several |
| Grok Build | [Cursor CLI](https://cursor.com/docs/cli/installation) or [Grok CLI](https://x.ai/cli) | Several with Grok CLI |
| GitHub Copilot | [GitHub CLI](https://cli.github.com) | One |
| OpenCode Go, OpenRouter, Z.ai, Kimi Code, ElevenLabs, Mistral Vibe, Factory, ClinePass, Kilo Pass, Ollama Cloud | API key | Several |
| Amp, Muse Code | Provider CLI | One per user |

Orbit does not copy or refresh CLI tokens itself. It reads them when it checks quota and sends each one only to its own provider. For the separate Codex and Claude logins it created, it starts the provider's CLI in the background to renew a token that is running out, without sending a prompt. A separate sign-in keeps its quota visible when you switch accounts in the CLI. API keys are stored with Windows DPAPI, or in a `0600` file on Linux and macOS. Unlinking leaves the CLI signed in. When a session expires, open the account and choose **Sign in again**.

Some quota endpoints are not documented for third parties, and Anthropic's terms restrict third-party use of Claude.ai sessions. They can change without notice, and a provider may restrict an account. Link only accounts you accept that risk for.

### Accounts on WSL, SSH and named profiles

Codex, Claude, Antigravity and Grok Build accounts can also live in a WSL distribution or on an SSH host. After picking the provider, switch **This device** to **WSL** or **SSH**. Quota is read on that machine, and its credentials stay there. On Windows, **Profiles** opens any of the 26 supported CLIs and keeps several named logins for those that document a separate home, and **Open CLI** starts the CLI of a linked Codex, Claude, Antigravity or Grok Build account. See the [guide](docs/cli.md#wsl-and-ssh-accounts).

### Local telemetry

- **Claude:** choose **Install hook** on the page of a linked Claude account (or run `orbit-cli install-hook`) to receive Claude Code `statusLine` updates without polling.
- **Codex:** Orbit tails local session files for 5-hour and weekly updates.
- **Any other AI CLI** can push readings with `orbit-cli report <provider> <used_percent> [reset_epoch]`.

Claude, Antigravity, Grok Build, GitHub Copilot, Amp and Muse Code are checked at most every five minutes, because Claude rate-limits and the CLIs are heavy to start. The same limit applies to every WSL and SSH account. A known reset is the one exception:

When a `resets_at` boundary passes (+15s buffer), Orbit performs a single targeted refresh so idle users still receive immediate **Quota replenished** updates and notifications.

![Windows account linking options](docs/accounts.png)

### CLI directory & Orbit CLI

On Windows, open **Settings → CLI profiles → More CLIs** to browse 23+ popular AI coding CLIs, view setup guides or start sign-in.

The included `orbit-cli.exe` provides fast JSON commands for scripts and hooks:
- `orbit-cli.exe install-hook` — safely configure Claude Code `statusLine` (wrapping any existing statusLine command with `--wrap-b64`).
- `orbit-cli.exe hook claude` — receive Claude Code `statusLine` JSON on stdin and write live snapshots atomically.
- `orbit-cli.exe report <provider> <used_pct> [reset_epoch]` — push live quota for any AI CLI.
- `orbit-cli.exe live` / `connections` / `tools` / `catalog` / `subscriptions` / `estimate`.

### Windows preferences

Open **Settings** in the last tab. See the [interface map](docs/interface.md) for individual screens.

| Section | Controls |
| --- | --- |
| General | Language, zoom, motion, docking and close behavior |
| Widget | Click or hover, remaining or used quota, email privacy, page size, visibility and order |
| Usage | Refresh interval for linked accounts |
| Notifications | Windows delivery, sound, quota thresholds, renewals and sign-in issues |
| CLI profiles | Detect Codex, Claude and Antigravity, open setup guides, link accounts, select profiles and launch WSL2 or SSH |

The CLI scan recognizes Codex installed through the Microsoft Store. Choose **Link account** to review a session and verify quota. Choose **Open a profile** to use a CLI. After installation, select **Rescan**. Restart Orbit if Windows changed PATH.

If a CLI is missing, choose **Install and sign in** while linking an account. Orbit downloads the provider's own installer over HTTPS from the address shown beside the button, runs it as your user and continues to sign-in. Installers can change your PATH. GitHub CLI comes from winget on Windows, which can ask for administrator approval. Nothing is installed until you choose it. **Install guide** opens the provider's instructions instead.

![Orbit preferences](docs/settings.png)

### Desktop notifications

On Windows, open **Settings → Notifications** and choose **Send test**. Orbit reports whether Windows accepted the request and updates the status if Windows confirms display. Use **Windows settings** to check system permissions and Do not disturb. A manual test works even when automatic notifications are off.

![Windows notification settings and Orbit banner preview](docs/notifications.png)

- Choose sound, silent delivery or off. Click a banner to reopen Orbit. Each notification displays the matching subscription or provider logo.
- Follow quota resets, exhausted limits, unused-quota-before-reset alerts or low-quota thresholds (10%, 20% or 30%). Email addresses stay private.
- Get daily reminders for active renewals and manual trial end dates due today or within one, three or seven days. Orbit remembers delivery across restarts.
- Enable sign-in notices to learn when a linked session needs attention. Repeated failures stay quiet until the session recovers.

Keep Orbit running in the tray to receive notifications. Windows controls the banner layout, sound and visibility.

## Widget

Use [**Settings → Widget → Visibility and order**](https://github.com/frzxw/orbit/blob/main/docs/sidebar.png) to choose which linked accounts appear. The panel shrinks to the number of visible rows on the current page. Effective usable quota is bounded by the tightest active window: if a weekly limit is `0%`, the account is treated as blocked even when the 5-hour window shows `100%`. Every sort order lists usable accounts first and exhausted ones by soonest unblocking time. The widget highlights the account with the best usable headroom and estimates burn-rate ETA while active.

Only the dashboard appears on the taskbar. The widget and compact pill stay in the notification area. By default, closing the dashboard docks it to the sidebar. Drag the compact pill, widget logo or footer freely across the screen to dock on either the **left or right rail** with fluid grab lift and ease-out snap. Orbit remembers your chosen side and vertical position in `Orbit/rail.txt` and avoids visible panels along that edge. Choose **Settings → General → Motion → Reduced** to skip animations.

With Auto dock enabled, Orbit docks as a widget after 180 ms in the background. If Orbit starts in the background or stays active with the pointer outside, docking takes 30 seconds of inactivity. An open editor, calendar, account setup or connection operation keeps the manager in place. The minus button docks the dashboard and minimizes an open editor to the taskbar. Windows taskbar minimize and restore remain available.

After two seconds with the pointer outside, the widget contracts into a pill. Drag anywhere on the pill to reposition it without expanding. Click to open. To expand after 400 ms instead, choose **Settings → Widget → Hover to open**. After a drag or manual collapse, move the pointer out and back in to expand by hovering. Windows animation preferences apply at launch.

Select **Open widget** from the manager. Click a row to reveal its plan and quota windows. Select **Remaining** or **Used** at the top of the widget. Each time window has its own denominator. If a provider reports 12% used for five hours and 60% used for the week, Orbit shows 88% and 40% remaining. The pill follows the selected view for the most constrained window. Amber warns when less than 20% remains in either view. Changing the view makes no network requests.

Escape collapses the widget. Click the strip to expand it. Choose **Manage** to return to the app.

<p align="center">
  <img src="docs/open.png" width="49%" alt="Expanded widget at the right edge of a Windows desktop">
  <img src="docs/compact.png" width="49%" alt="Compact pill anchored to the screen edge">
</p>

The Windows screenshots use fictional accounts. The widget runs in passive mode with example cached readings.

Orbit runs HTTPS requests and CLI usage commands on the linked host. It sends no model prompts. Orbit checks Claude at most once every five minutes and other providers every 30 seconds by default, with up to three requests at a time. This is polling. Providers can delay updates. Rate limits pause checks for the affected account. Orbit respects the provider’s retry time across restarts. When a mapped local usage file is available, Orbit checks it for changes once a second. Newer Claude readings can update the five-hour and weekly windows independently during a cooldown. The retry time refers to the next network check. Open the account in the widget to see when the data was updated. Choose **Settings → Usage** for a five-minute interval or adaptive mode. Adaptive updates run every 90 seconds when open and every five minutes when compact. Manual refresh has a 30-second cooldown. Providers may throttle requests or change their interfaces. Passive mode reads optional local usage files. Cached data can be stale. If a live refresh fails temporarily, the widget labels retained readings **Last known**. A dash means no reading is available.

### Windows launch options

| Option | Behavior |
| --- | --- |
| `--no-tray` | Exit when the window closes |
| `--no-auto` | Disable automatic docking, collapse and hover expansion. The minus button minimizes to the taskbar |
| `--widget` | Open the quota panel |
| `--demo` | Use sample data without provider calls |
| `--passive` | Read local quota cache only, disable linking and CLI launch |
| `--check` | Query linked accounts and print status and available plans |
| `--check-cli` | Check linked sessions and CLI availability without launching interactive terminals |

Run diagnostics separately. They take precedence over UI options.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Linux or macOS produces an image and exits | Rebuild with `--features portable-ui` and run the resulting executable without `--preview`. |
| A billing entry has no quota | Only a verified account connection supplies quota. Check **Accounts**. |
| A quota value differs from the provider | Check the selected view and the time window. Compare the provider and account email, then refresh. |
| Sign in required | Select **Sign in again**. Confirm the host, finish browser sign-in and select **Verify and link**. |
| A CLI account cannot open | Confirm the email and workspace match the file-backed Codex profile. |
| Windows shows an older icon | Exit the earlier build. Reopen the new executable and repin it if Explorer still shows the old icon. |

## Privacy and recovery

| Platform | Local data directory |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Orbit` |
| Linux | `$XDG_DATA_HOME/Orbit` or `~/.local/share/Orbit` |
| macOS | `~/Library/Application Support/Orbit` |

`subscriptions.json` contains emails, notes and billing records in plain text. Keep secrets out of notes. Close Orbit and back up the folder before restoring `subscriptions.json.bak`. Keep any local payment feed private.

### Windows profiles

- `%LOCALAPPDATA%\Orbit\profiles` can contain provider credentials. Uninstalling preserves these directories, the rail position and the welcome preference.
- `%LOCALAPPDATA%\Orbit\quota-view.json` stores the last display choice. Demo mode leaves it unchanged.
- `%LOCALAPPDATA%\QuotaIsland\profiles.dpapi` (Linux and macOS: `Orbit/profiles.json`) holds linked accounts: email, provider, login folder, workspace ID and, for API-key providers, the key. It keeps no CLI tokens. Older files are read as they are and tokens stored by earlier versions are dropped on the next change. A `.bak` copy of the previous file sits next to it.
- `%LOCALAPPDATA%\Orbit\profiles` contains the separate logins made by **Sign in**. Treat them as secrets. See [security guidance](SECURITY.md).

## Build from source

Use stable Rust 1.95 or newer. For the [Linux and macOS dashboard](#linux-and-macos), enable `portable-ui`. Without this feature the non-Windows executable renders a development preview. Run `cargo test --locked --features portable-ui` for the dashboard tests.

For Windows x64, install Visual Studio C++ Build Tools and run these commands in PowerShell.

```powershell
cargo run --locked
cargo test --locked
.\scripts\package.ps1
```

To build the installer, install NSIS 3 and run `.\scripts\installer.ps1` after packaging. Read the [release guide](https://github.com/frzxw/orbit/blob/main/docs/releases.md) for versioning and checks.

The package script writes the ZIP and SHA-256 checksum under `dist`. See the [architecture](docs/architecture.md), [contribution guide](CONTRIBUTING.md) and [license notices](THIRD_PARTY_NOTICES.md).

## Project

See the [changelog](CHANGELOG.md), [code of conduct](CODE_OF_CONDUCT.md), [security policy](SECURITY.md) and [visual identity](https://github.com/frzxw/orbit/tree/main/docs/brand). Use fictional accounts in bug reports and screenshots.

Orbit is independent of the providers it displays. Source code is available under the [MIT license](LICENSE).
