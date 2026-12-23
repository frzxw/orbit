<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/orbit-light-lockup.svg">
    <img src="assets/brand/orbit-lockup.svg" alt="Orbit" width="240">
  </picture>
</h1>

<p align="center">Track AI subscriptions, expenses and renewals on your desktop.</p>
<p align="center">
  <a href="https://github.com/frzxw/orbit/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/frzxw/orbit/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-77e2c7"></a>
  <a href="https://github.com/frzxw/orbit/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/frzxw/orbit"></a>
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-a5bfff">
  <img alt="Linux and macOS preview" src="https://img.shields.io/badge/Linux_and_macOS-preview-77e2c7">
</p>

[Choose a platform](#start-here) · [Track expenses](#subscriptions-and-renewals) · [Connect accounts](#connect-accounts) · [Widget](#widget) · [Privacy](#privacy-and-recovery) · [Build](#build-from-source) · [Contribute](CONTRIBUTING.md)

Orbit keeps a local record of what you pay for AI services and when each plan renews. Track a single invoice or organize several accounts across providers. On Windows, a dockable widget also shows remaining limits for supported accounts.

![Orbit dashboard on Windows with fictional billing records](docs/orbit.png)

## Start here

| Platform | Get Orbit | Features |
| --- | --- | --- |
| Windows x64 | [Installer](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Setup-x64.exe) or [portable ZIP](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Windows-x64.zip) | Billing dashboard, live quota, profiles, widget, tray and notifications |
| Linux | [Build the preview](#linux-and-macos) | Billing dashboard and CLI. Desktop tested on X11. |
| macOS | [Build the preview](#linux-and-macos) | Billing dashboard and CLI. Interactive desktop validation pending. |

See [all releases and checksums](https://github.com/frzxw/orbit/releases). The Windows ZIP runs without installation. Linux and macOS use the Rust feature named `portable-ui` and require a source build.

### Windows

1. Download the installer and its [SHA-256 checksum](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Setup-x64.exe.sha256). Releases are unsigned. Compare the checksum with `Get-FileHash .\Orbit-Setup-x64.exe -Algorithm SHA256` in PowerShell before running it.
2. Save open forms and close Orbit CLI. For Orbit 0.3.0 or earlier, choose **Quit Orbit** in the tray first. Setup asks newer versions to exit and reuses the registered folder. Setup installs for your Windows account in %LOCALAPPDATA%\Programs\Orbit and adds **Orbit** to Start. Clear **Desktop shortcut** to skip the desktop icon. Updates remember this choice.
3. For portable use, [verify the ZIP](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Windows-x64.zip.sha256), extract it and open `orbit.exe`. Both editions share the same local data. See the [terms and privacy notice](TERMS.md).

To remove the installed edition, quit Orbit and open **Windows Settings → Apps → Installed apps → Orbit → Uninstall**. The uninstaller removes the program and its shortcuts. [Local records and login profiles](#privacy-and-recovery) stay on the device. To revoke access or stop billing, use the provider’s account settings.

On first launch, choose **Link an account** or **Add a subscription**. The [welcome screen](docs/welcome.png) appears once on a new profile. Drag an edge or any of the four corners to resize the manager. The opposite edge or corner stays in place. The middle window control switches between the available desktop area and the previous size. The [maximized view](docs/wide.png) widens columns and fits more rows while limiting text enlargement.

### Linux and macOS

Install stable Rust with Cargo and a native linker. On macOS, install the Xcode Command Line Tools. On Linux, use a graphical session with OpenGL and the X11 or Wayland client libraries.

```sh
git clone https://github.com/frzxw/orbit.git
cd orbit
cargo build --release --locked --features portable-ui --bins
./target/release/orbit
```

Choose **Add a subscription** on first launch. The operating system manages the window. Close the app before moving your local records. To update a clean checkout, run `git pull --ff-only` and repeat the build command. To remove the build, delete the compiled executables. The [data directory](#privacy-and-recovery) stays in place.

For JSON output, run `./target/release/orbit-cli catalog` for plan suggestions or `./target/release/orbit-cli subscriptions` for saved billing records.

## Subscriptions and renewals

Open **Plans → Add subscription**. Search the provider picker or type a custom name into the form. The first page keeps 12 familiar coding and chat tools in place. Browse 48 suggestions across four pages or search all 65 providers. Orbit remembers custom entries.

| Use | Providers |
| --- | --- |
| Live quota on Windows and billing on all platforms | Codex, Claude, Antigravity |
| Chat and coding expenses | Grok Build, GitHub Copilot, Gemini, ChatGPT, Kiro, OpenCode, Perplexity, Mistral Vibe, v0 |
| Design and productivity | Figma, Notion, Canva |
| Image, video, voice and music | Higgsfield, Runway, Adobe Firefly, Midjourney, ElevenLabs, Suno |
| Development and hosting | InstaBox, Lovable, Replit |
| Coding and automation | JetBrains AI, Devin, Bolt, Factory, Augment Code, Amp, Kilo Code, Qwen Code, Manus |
| Models, chat and inference | Ollama, Hugging Face, Kimi, MiniMax, Z.ai, Poe, OpenRouter, DeepSeek, LM Studio |
| API expenses | OpenAI API, Anthropic API, Google AI Studio, xAI API, Groq, Replicate |

The [selection criteria](docs/plans.md#provider-selection) reflect developer adoption and consumer use. Type another name to track a different subscription. Existing records keep their original prices and renewal dates.

**Billing** tracks expenses and renewal dates. **Live quota** indicates a supported Windows integration. Adding a subscription never creates a live connection. Manual entries stay out of the widget and capacity ranking. If one invoice covers several tools, record it once.

Use the arrows to select an account email, [plan](docs/plans.png), price or [currency](docs/currencies.png). You can also type a custom value. Orbit fills in the [US list price](docs/plans.md) for recognized plans, including detected plans on linked accounts. Switch between **Monthly** and **Yearly** to see the amount for the whole cycle. Enter a discount or select **Use list price** to restore the standard rate. An existing discount stays with its account. If the provider reports only Business, choose a seat type first. Check your invoice before saving.

Select a row to edit it. Use **Choose** or enter a date as `YYYY-MM-DD`. Without a first renewal, Orbit calculates it from the start date and cycle. A saved plan overrides the provider label. Clear the field to return to automatic detection.

Orbit shows monthly averages and annual estimates for active, priced subscriptions. Select the currency to convert the dashboard total without changing saved invoices. Search by currency code or select from the grid. Orbit flags missing conversions.

In the editor, changing currency converts the original price, including any discount. Check the estimate against your statement before saving. Orbit includes an offline snapshot of exchange rates. Prices use up to two decimal places. The calendar includes today and the next six days across all currencies. Choose **Renewals** for the chronological list. Pausing, cancelling and deleting only change local records. Manage payments directly with the provider.

Open **Plans**, choose a subscription and select **[Models](docs/models.png)**. Review models from a matching local or remote profile, or enter the model IDs available to that account. Save the subscription to keep your list. Trial access can differ from the regular plan. A cached or configured model does not guarantee access.

![Subscription form](docs/editor.png)

Orbit calculates renewal dates automatically. It can also read an optional local [payment feed](docs/payments.md). A plan label or available quota alone cannot prove that an invoice was paid.

### Language and zoom

Orbit uses the Windows display language or the locale environment on Linux and macOS. Indonesian and English are available. Switch immediately in **Settings → General → Language** or **Pengaturan → Umum → Bahasa**. Choose **Auto**, **85%**, **100%**, **115%** or **130%** under Zoom. Orbit limits the scale when a form would extend beyond the work area. The compact widget keeps its original proportions.

## Connect accounts

The following connection, profile and widget instructions apply to Windows.

Choose **Accounts → Add account → Connect** beside the provider. Approve access in your browser, review the account in Orbit, then choose **Verify and link**. Orbit starts a separate profile using the Windows CLI when available, otherwise it tries the default WSL distribution. It runs the provider helper in the background. Use **Open browser** to retry or **Copy link** to use another browser. Keep the link private.

For a specific host or an existing profile, choose **Options** before signing in. To reconnect an account, choose **Sign in again** or open **Manage** to change the host. For example, choose **WSL2**, enter `Ubuntu` and use `default` to access an existing Claude Code login. **Check session** reads the identity without starting a new login. **Set up** can install a missing CLI on the selected Linux host.

| Provider | If the browser cannot return to Orbit |
| --- | --- |
| [Codex](https://developers.openai.com/codex/auth/) | In WSL2 choose **Pair with code**. Enter the device code shown in Orbit on the OpenAI sign-in page. SSH uses this method by default. |
| [Claude](https://code.claude.com/docs/en/authentication) | If Claude shows a code, choose **I have a code** and paste it into Orbit. |
| [Antigravity](https://antigravity.google/docs/cli/reference/) | Choose **Pair with code** or use SSH. Paste the authorization code or full callback URL into Orbit. If Google asks you to compare numbers, approve only matching numbers. |

WSL2 and SSH quota links need Python 3 and file-backed credentials on the host. Orbit runs usage checks there and receives account details and filtered results. Remote access tokens stay on the host. Signing in again can change the active account in the selected profile. SSH needs non-interactive authentication and a trusted host key. **Open CLI** and model discovery use the linked host.

### Local Windows profiles

- **Codex** accepts a Windows profile folder containing `auth.json`. Leave it blank for `%USERPROFILE%\.codex`. **Connect** starts Codex login in a separate folder for that account. Complete browser login, then verify. Orbit matches email and workspace ID and allows one Codex link per email. A Team workspace appears as Business. The seat tier may differ.
- **Claude** uses the signed-in Windows Claude Code account with file-backed OAuth credentials. Plan detection uses local metadata for the matching email.
- **Antigravity** requires the Windows `agy` CLI at `%LOCALAPPDATA%\agy\bin\agy.exe`. Orbit reads the Gemini pool from `agy usage --json`. Enter the plan manually when the CLI omits it. Cancel a pending sign-in or start again after the ten-minute timeout.

Choose **Open CLI** beside a linked account to start a new Windows terminal. For Codex, Orbit checks the identity and login status in the linked folder, the sign-in folder, the default Codex folder or the local Orca runtime home. It sets `CODEX_HOME` only for the new process. Existing terminals keep their accounts. Install the Windows Codex app or put the official executable in `%USERPROFILE%\.local\bin` or `%LOCALAPPDATA%\Programs\Codex`.

A quota connection alone cannot sign you into Codex. Each account needs a matching CLI session. If it expires, sign in again with that CLI. Orbit never rotates refresh tokens. Unlink removes Orbit's live connection and leaves the provider session and billing history intact.

![Windows account linking options](docs/accounts.png)

### Run agents on a VM or VPS

Open **Accounts → Add account → Remote profile**. Choose SSH or WSL2, enter the Linux host or distribution and select Codex, Claude or Antigravity. Use `default` for an existing login or choose a profile name for a separate session.

**Check session** tests sign-in without installing anything. **Set up** installs a missing provider CLI on the destination, starts sign-in if needed and saves a shortcut when the CLI reports success. **Open profile** starts the agent there. Windows needs only OpenSSH or WSL. Saving a shortcut alone leaves quota tracking off. Use **Options → Check session** to link an existing profile. [Remote commands and requirements](docs/cli.md#remote-profiles)

![Orbit remote profile setup](docs/remote.png)

### Profiles and CLI

Choose **Accounts → Open a profile** to launch Codex, Claude Code, Antigravity CLI or the Antigravity app. Sign in to each named profile once and verify the identity in the provider window. The desktop profile option is experimental. These launches leave existing quota links unchanged.

On Windows, open **Settings → CLI profiles → More CLIs** to search by name or command. Check the command before opening the terminal. Signing in can change the active account in that tool. Choose **Track billing** to record a subscription even if the CLI is missing.

![CLI directory on Windows](docs/directory.png)

The included [Orbit CLI](https://github.com/frzxw/orbit/blob/main/docs/cli.md) provides JSON for local tools. Use `orbit-cli.exe models agy default` to list models or `orbit-cli.exe plan gemini-4-hydrogen-high 20` to check availability across distinct profiles. Planning sends no prompts.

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

![Orbit preferences](docs/settings.png)

### Desktop notifications

On Windows, open **Settings → Notifications** and choose **Send test**. Orbit reports whether Windows accepted the request and updates the status if Windows confirms display. Use **Windows settings** to check system permissions and Do not disturb. A manual test works even when automatic notifications are off.

![Windows notification settings and Orbit banner preview](docs/notifications.png)

- Choose sound, silent delivery or off. Click a banner to reopen Orbit.
- Follow quota resets, exhausted limits or both. Set an optional warning when remaining quota falls to 10%, 20% or 30%. Only fresh provider readings trigger quota changes. Banners show the provider, local account number and usage window. Email addresses stay private.
- Get one daily summary of active, priced renewals due today or within one, three or seven days. Orbit remembers delivery across restarts.
- Enable sign-in notices to learn when a linked session needs attention. Repeated failures stay quiet until the session recovers.

Keep Orbit running in the tray to receive notifications. Windows controls the banner layout, sound and visibility.

## Widget

Use [**Settings → Widget → Visibility and order**](https://github.com/frzxw/orbit/blob/main/docs/sidebar.png) to choose which linked accounts appear. The panel shrinks to the number of visible rows on the current page. Select the page control to see the next group. Manual subscriptions remain in **Plans**. **Plan first** puts ready accounts above exhausted or unverified ones, then sorts by a tier heuristic and the lower of the two remaining percentages. **Most quota** prioritizes that percentage. **Link order** keeps positions fixed. The ranking always uses remaining capacity, even in Used mode.

Choose a 0%, 10%, 20% or 30% reserve. **Ready only** requires both windows to have current readings above the reserve. Cached and partial readings stay out of this view. The reserve does not limit provider usage. See [multi-agent workflows](https://github.com/frzxw/orbit/blob/main/docs/workflows.md) for model planning and a local cost estimate.


Only the dashboard appears on the taskbar. The widget and compact pill stay in the notification area. By default, closing the dashboard docks it to the sidebar. Open forms stay in the tray. Launching Orbit again restores the existing window. Click its icon to restore the dashboard. Right-click for **Show widget** or **Quit Orbit**. Drag the compact strip, widget logo or footer up or down. Orbit remembers the position and looks for visible panels at the right edge of the primary work area. It moves inward when there is no vertical gap. As it leaves the edge, the black panel gradually rounds its right corners. When running a demo alongside Orbit, the demo moves aside first. Choose **Settings → General → Motion → Reduced** to skip the slide. Some transparent overlays and full-screen surfaces cannot be identified reliably.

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
- `%LOCALAPPDATA%\QuotaIsland\profiles.dpapi` imports older installations automatically. Orbit drops empty placeholders and stores the provider with each link on the next edit. Back up the file before editing if you plan to downgrade. Windows user protection covers email, workspace ID, profile path and usage access tokens. The optional `orca.json` maps legacy cache slots.
- Codex owns the sessions in `%LOCALAPPDATA%\Orbit\codex-N` created by **Browser sign-in**. Treat CLI files and backups as secrets. See [security guidance](SECURITY.md).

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
