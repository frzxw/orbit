<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/orbit-light-lockup.svg">
    <img src="assets/brand/orbit-lockup.svg" alt="Orbit" width="240">
  </picture>
</h1>

<p align="center">Track AI subscriptions and see how much quota you have left, right on your Windows desktop.</p>
<p align="center">
  <a href="https://github.com/frzxw/orbit/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/frzxw/orbit/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-77e2c7"></a>
  <a href="https://github.com/frzxw/orbit/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/frzxw/orbit"></a>
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-a5bfff">
</p>

[Getting started](#start-here) · [Link accounts](#connect-accounts) · [Quota views](#widget) · [Privacy](#privacy-and-recovery) · [Build](#build-from-source) · [Contribute](CONTRIBUTING.md)

Orbit brings recurring AI costs, renewal dates and account limits into one Windows app. Track subscriptions manually or link supported command-line tools to check usage. Keep the dashboard open, dock the widget at the screen edge or collapse it to a narrow strip.

**[Install for Windows x64](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Setup-x64.exe)** · [Portable ZIP](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Windows-x64.zip) · [All versions and checksums](https://github.com/frzxw/orbit/releases)

![Subscription dashboard with example billing records](docs/orbit.png)

## Start here

1. Download the installer and its [SHA-256 checksum](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Setup-x64.exe.sha256). Releases are unsigned. Compare the checksum with `Get-FileHash .\Orbit-Setup-x64.exe -Algorithm SHA256` in PowerShell before running it.
2. Choose **Quit Orbit** in the tray and close Orbit CLI before installing or updating. Setup installs for your Windows account in %LOCALAPPDATA%\Programs\Orbit and adds **Orbit** to Start. Clear **Desktop shortcut** to skip the desktop icon. Updates remember this choice.
3. For portable use, [verify the ZIP](https://github.com/frzxw/orbit/releases/latest/download/Orbit-Windows-x64.zip.sha256), extract it and open `orbit.exe`. Both editions share the same local data. See the [terms and privacy notice](TERMS.md).

To remove the installed edition, quit Orbit and open **Windows Settings → Apps → Installed apps → Orbit → Uninstall**. The uninstaller removes the program and its shortcuts. [Local records and login profiles](#privacy-and-recovery) stay on the device. To revoke access or stop billing, use the provider’s account settings.

On first launch, choose **Link an account** or **Add a subscription**. The [welcome screen](docs/welcome.png) appears once on a new profile. Drag an edge or any of the four corners to resize the manager. The opposite edge or corner stays in place. The middle window control switches between the available desktop area and the previous size. The [maximized view](docs/wide.png) widens columns and fits more rows while limiting text enlargement.

Choose **Add subscription** and use the arrows to select a provider, account email, [plan](docs/plans.png), price or currency. You can also type a custom value. Orbit fills in the [US list price](docs/plans.md) for recognized plans, including detected plans on linked accounts. Switch between **Monthly** and **Yearly** to see the amount for the whole cycle. Enter a discount or select **Use list price** to restore the standard rate. An existing discount stays with its account. If the provider reports only Business, choose a seat type first. Check your invoice before saving.

Select a row to edit it. Use **Choose** or enter a date as `YYYY-MM-DD`. Without a first renewal, Orbit calculates it from the start date and cycle. A saved plan overrides the provider label. Clear the field to return to automatic detection.

Orbit shows monthly averages and annual estimates for active, priced subscriptions. Select the currency to convert the dashboard total without changing saved invoices. Orbit shows the date of the European Central Bank (ECB) rates and flags any missing conversions.

In the editor, changing currency converts the original price, including any discount. Check the estimate against your statement before saving. Orbit uses [ECB reference rates](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html), with a bundled snapshot for offline use. Prices use up to two decimal places. The calendar includes today and the next six days across all currencies. Choose **Renewals** for the chronological list. Pausing, cancelling and deleting only change local records. Manage payments directly with the provider.

![Subscription form](docs/editor.png)

## Connect accounts

A new profile starts empty. Open **Accounts → Add account** to check common Windows locations for Codex, Claude, Antigravity, Grok Build (formerly Cursor), Windsurf, GitHub Copilot, Gemini and Perplexity. **Detected** means a local app or profile was found. You decide what to link.

Codex, Claude and Antigravity support live quota checks across multiple profiles. The **Coding** picker starts with 12 tools. **Browse providers** shows the other nine and prioritizes detected CLIs. Search by name or choose **All providers** for the full billing catalog. **Other provider** accepts a custom name. CLI launchers can change the provider’s active account. Verify it in the provider terminal.

![Add account on Windows](docs/discovery.png)

Use **Link account** for a new connection or **Manage** for an existing one. Select **Check session** to review an existing identity or **Browser sign-in** to start a separate profile. Review the email and workspace before choosing **Verify and link**. Orbit checks quota before saving. Use only your own trusted local CLI profiles.

- **Codex** accepts a Windows profile folder containing `auth.json`. Leave it blank for `%USERPROFILE%\.codex`. **Browser sign-in** starts Codex login in a separate folder for that account. Complete browser login, then verify. Orbit matches email and workspace ID and allows one Codex link per email. A Team workspace appears as Business. The seat tier may differ.
- **Claude** uses the signed-in Windows Claude Code account with file-backed OAuth credentials. Plan detection uses local metadata for the matching email.
- **Antigravity** requires the Windows `agy` CLI at `%LOCALAPPDATA%\agy\bin\agy.exe`. Orbit reads the Gemini pool from `agy usage --json`. Enter the plan manually when the CLI omits it. For [code pairing](docs/pair.png), select **Pair with code**, open the URL printed by the [official CLI](https://antigravity.google/docs/cli/reference/), approve Google access and paste the code into the same terminal. Return to Orbit to confirm the email. Cancelling stops the pending sign-in. A timeout after ten minutes requires a fresh attempt.

![Search providers and CLIs](docs/directory.png)

Choose **Open CLI** beside the desired Codex account to start a new Windows terminal. Orbit checks the identity and login status in the linked folder, the sign-in folder, the default Codex folder or the local Orca runtime home. It sets `CODEX_HOME` only for the new process. Existing terminals keep their accounts. Install the Windows Codex app or put the official executable in `%USERPROFILE%\.local\bin` or `%LOCALAPPDATA%\Programs\Codex`.

A quota connection alone cannot sign you into Codex. Each account needs a matching CLI session. If it expires, sign in again with that CLI. Orbit never rotates refresh tokens. Unlink removes Orbit's live connection and leaves the provider session and billing history intact.

![Windows account linking options](docs/accounts.png)

## Profiles and CLI

Choose **Accounts → Open a profile** to launch Codex, Claude Code, Antigravity CLI or the Antigravity app. Sign in to each named profile once and verify the identity in the provider window. The desktop profile option is experimental. These launches leave existing quota links unchanged.

The included [Orbit CLI](https://github.com/frzxw/orbit/blob/main/docs/cli.md) provides JSON for local tools. Use `orbit-cli.exe models agy default` to list models or `orbit-cli.exe plan gemini-4-hydrogen-high 20` to check availability across distinct profiles. Planning sends no prompts.

## Settings

Settings is the last tab. Choose how Orbit behaves on focus loss and close, reduce motion, switch between remaining and used quota, change the refresh interval and show one to six accounts per widget page. **Private** hides emails in the widget. The manager still displays full account names.

![Orbit preferences](docs/settings.png)

## Widget

Use [**Settings → Widget accounts**](https://github.com/frzxw/orbit/blob/main/docs/sidebar.png) to choose which linked accounts appear. The panel shrinks to the number of visible rows on the current page. Select the page control to see the next group. Manual subscriptions remain in **Plans**. **Plan first** puts ready accounts above exhausted or unverified ones, then sorts by a tier heuristic and the lower of the two remaining percentages. **Most quota** prioritizes that percentage. **Link order** keeps positions fixed. The ranking always uses remaining capacity, even in Used mode.

Choose a 0%, 10%, 20% or 30% reserve. **Ready only** requires both windows to have current readings above the reserve. Cached and partial readings stay out of this view. The reserve does not limit provider usage. See [multi-agent workflows](https://github.com/frzxw/orbit/blob/main/docs/workflows.md) for model planning and a local cost estimate.


Only the dashboard appears on the taskbar. The widget and compact pill stay in the notification area. By default, closing the dashboard docks it to the sidebar. Open forms stay in the tray. Launching Orbit again restores the existing window. Click its icon to restore the dashboard. Right-click for **Show widget** or **Quit Orbit**. Drag the compact strip, widget logo or footer up or down. Orbit remembers the position and looks for visible panels at the right edge of the primary work area. It moves inward when there is no vertical gap. As it leaves the edge, the black panel gradually rounds its right corners. When running a demo alongside Orbit, the demo moves aside first. Choose **Settings → Motion → Reduced** to skip the slide. Some transparent overlays and full-screen surfaces cannot be identified reliably.

With Auto dock enabled, Orbit docks as a widget after 180 ms in the background. If Orbit starts in the background or stays active with the pointer outside, docking takes 30 seconds of inactivity. An open editor, calendar, account setup or connection operation keeps the manager in place. The minus button docks the dashboard and minimizes an open editor to the taskbar. Windows taskbar minimize and restore remain available.

After two seconds with the pointer outside, the widget contracts into a pill. Drag anywhere on the pill to reposition it without expanding. Click to open. To expand after 400 ms instead, choose **Settings → Hover to open**. After a drag or manual collapse, move the pointer out and back in to expand by hovering. Windows animation preferences apply at launch.

Select **Open widget** from the manager. Click a row to reveal its plan and quota windows. Select **Remaining** or **Used** at the top of the widget. Each time window has its own denominator. If a provider reports 12% used for five hours and 60% used for the week, Orbit shows 88% and 40% remaining. The pill follows the selected view for the most constrained window. Amber warns when less than 20% remains in either view. Changing the view makes no network requests.

Escape collapses the widget. Click the strip to expand it. Choose **Manage** to return to the app.

<p align="center">
  <img src="docs/open.png" width="49%" alt="Expanded widget at the right edge of a Windows desktop">
  <img src="docs/compact.png" width="49%" alt="Compact pill anchored to the screen edge">
</p>

The Windows screenshots use fictional accounts. The widget runs in passive mode with example cached readings.

Orbit uses Windows HTTPS requests and local CLI usage commands. It sends no model prompts. Adaptive updates run every 90 seconds when open and every five minutes when compact. Manual refresh has a 30-second cooldown. Providers may throttle requests or change their interfaces. Passive mode reads optional local usage files. Cached data can be stale. If a live refresh fails temporarily, the widget labels retained readings **Last known**. A dash means no reading is available.

| Option | Behavior |
| --- | --- |
| `--no-tray` | Exit when the window closes |
| `--no-auto` | Disable automatic docking, collapse and hover expansion. The minus button minimizes to the taskbar |
| `--widget` | Open the quota panel |
| `--demo` | Use sample data without provider calls |
| `--passive` | Read local quota cache only, disable linking and CLI launch |
| `--check` | Query linked accounts and print status and available plans |
| `--check-cli` | Check matching Codex CLI logins without starting interactive terminals |

Run diagnostics separately. They take precedence over UI options.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| A quota value differs from the provider | Check the selected view and the time window. Compare the provider and account email, then refresh. |
| Sign in required | Open the matching Windows CLI session and use **Manage** → **Verify and link**. |
| A CLI account cannot open | Confirm the email and workspace match the file-backed Codex profile. |
| Windows shows an older icon | Exit the earlier build. Reopen the new executable and repin it if Explorer still shows the old icon. |

## Privacy and recovery

- `%LOCALAPPDATA%\Orbit\profiles` can contain provider credentials. Uninstalling preserves these directories, the rail position and the welcome preference.
- `%LOCALAPPDATA%\Orbit\quota-view.json` stores the last display choice. Demo mode leaves it unchanged.

- `%LOCALAPPDATA%\Orbit\subscriptions.json` holds manual records, emails and notes in plain text. Keep secrets out of notes. To recover, close Orbit and restore `subscriptions.json.bak` after preserving a copy of the current file.
- `%LOCALAPPDATA%\QuotaIsland\profiles.dpapi` imports older installations automatically. Orbit drops empty placeholders and stores the provider with each link on the next edit. Back up the file before editing if you plan to downgrade. Windows user protection covers email, workspace ID, profile path and usage access tokens. The optional `orca.json` maps legacy cache slots.
- Codex owns the sessions in `%LOCALAPPDATA%\Orbit\codex-N` created by **Browser sign-in**. Treat CLI files and backups as secrets. See [security guidance](SECURITY.md).

## Build from source

Install stable Rust 1.95 or newer and Visual Studio C++ Build Tools on Windows x64.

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

### Language and zoom

Orbit follows the Windows display language, using Indonesian for Bahasa Indonesia and English otherwise. Switch immediately in **Settings → Language** or **Pengaturan → Bahasa**. Choose **Auto**, **85%**, **100%**, **115%** or **130%** under Zoom. Orbit limits the scale when a form would extend beyond the work area. The compact widget keeps its original proportions.

## Experimental Linux and macOS dashboard

Run `cargo run --locked --features portable-ui --bin orbit` to manage local subscriptions, prices, settings and renewals. This optional desktop uses the OS window manager. The Windows installer, live links, account switching, tray notifications and edge widget require Windows. The Linux dashboard has been launched on X11. The macOS target still needs native validation.

Data lives under `$XDG_DATA_HOME/Orbit` (normally `~/.local/share/Orbit`) or `~/Library/Application Support/Orbit` on macOS. The development preview still runs with `--preview`.

## Notifications and receipts

On Windows, **Settings → Notifications** selects all alerts, quota only or off. Orbit compares fresh readings with the last confirmed readings and can notify you when a limit is exhausted or replenished. Expired timers alone never trigger a reset alert. Quota alerts identify the provider and local account number. A daily reminder summarizes priced renewals due today or tomorrow. Restarting Orbit resets the reminder history. Windows can suppress alerts.

Orbit calculates renewal dates automatically. It can also read an optional local [payment feed](docs/payments.md). A plan label or available quota alone cannot prove that an invoice was paid.
