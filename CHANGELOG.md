# Changelog

## 0.5.1

Choose **Connect** to sign in through the browser. Orbit displays provider-specific pairing instructions and a fallback link. Use **Options** to choose Windows, WSL2 or SSH when linking Codex, Claude Code or Antigravity. The linked host handles quota checks, model discovery and CLI launches. Remote quota checks require Python 3 on the destination. Existing links stay unchanged until you verify a new destination.

Use **Sign in again** to start a new browser session when the CLI still reports an expired login as active. Codex and Antigravity also support code pairing in WSL2.

## [0.5.0](https://github.com/frzxw/orbit/releases/tag/v0.5.0)

Choose **Settings → Notifications** on Windows to test desktop delivery. Orbit uses its app icon, groups simultaneous events and keeps email addresses out of banners. Choose sound or silent delivery, quota events, low quota warnings, renewal reminders and sign-in notices.

Track models per subscription in **Plans → Models**. Select currencies directly from a searchable grid. Claude checks now run at most every five minutes, and Orbit remembers provider retry times across restarts.

Run Codex, Claude Code or Antigravity on a Linux VM, VPS or WSL2 distribution without installing the provider CLI on Windows.

Open **Accounts → Add account → Remote profile**. Check an existing session, or choose **Set up** to install a missing CLI and complete provider sign-in on the destination. After a successful status check, Orbit remembers the host, provider and profile name. Use **Open profile** to return to it.

Remote profiles are separate from billing and Windows quota connections. Orbit does not import remote tokens. Setup runs the provider's official installer on the selected machine when needed. Only use trusted hosts.

The Windows installer and ZIP are unsigned. Verify the checksum before installing. Existing subscriptions and Windows links use their original files.

## [0.4.2](https://github.com/frzxw/orbit/releases/tag/v0.4.2)

Windows Settings now groups preferences under General, Widget, Usage and alerts, and CLI profiles. Open a setup guide, link an account or choose a profile from the CLI section. The desktop and CLI share Microsoft Store Codex discovery. Run `orbit-cli connections` to check local installations.

Search 65 providers or browse 48 suggestions. The new CLI directory lists 23 commands for 22 additional providers, including Auggie, LM Studio, DeepSeek Harness and the legacy Cursor command for Grok Build. Check the command before signing in. These tools manage their own accounts. Live quota remains available for Codex, Claude and Antigravity.

Selecting a detected provider opens a local identity review. Confirm before linking. The new 30-second refresh option is the default unless five-minute polling is saved. Temporary failures slow checks for that account. Additional monthly and annual estimates fill in when you select a plan. Review estimates against your invoice.

Search results have a clear button. Account and profile screens explain the next action. Linux and macOS previews show billing preferences without Windows connection controls.

The Windows installer and ZIP are unsigned. Verify the SHA-256 checksum and save open forms before updating. Existing subscriptions and preferences use the same files.

## [0.4.1](https://github.com/frzxw/orbit/releases/tag/v0.4.1)

Orbit now offers 36 subscription providers across three searchable pages. The first two pages keep their existing order. New choices include JetBrains AI, Devin, Bolt, Factory, Augment Code, Ollama, Hugging Face, Kimi, MiniMax, Z.ai, Poe and OpenRouter.

Monthly estimates include starting prices for Bolt and Lovable. Review the invoice for usage charges, additional seats or discounts. These billing records do not create live quota connections.

Windows x64 packages are unsigned. Verify the SHA-256 checksum before installing. Save open forms and close Orbit CLI before updating. Linux and macOS dashboards are available as experimental source builds.

## [0.4.0](https://github.com/frzxw/orbit/releases/tag/v0.4.0)

Orbit now separates live quota connections from billing presets. Choose from 24 providers across two pages or enter your own.

- Check Codex, Claude and Antigravity limits in the widget. Get Windows alerts for observed quota changes and upcoming renewals.
- Track Grok Build, GitHub Copilot, Gemini, ChatGPT, Kiro, OpenCode, Perplexity, Mistral Vibe and v0 costs and renewals. Search the second page for creative and workspace subscriptions such as Higgsfield, InstaBox, Figma and Notion. These and other billing presets stay out of live quota views.
- Review suggested prices, convert amounts using ECB reference rates and match receipts from an optional local payment feed. Orbit cannot verify bank transactions.
- Switch between English and Indonesian, adjust zoom and drag the collapsed sidebar. The widget stays off the taskbar.
- Open a local profile or start a WSL or SSH terminal. Remote terminals use their own sign-in.
- Try the experimental Linux and macOS billing dashboard from source. Native macOS validation is pending.

### Updating Windows x64

Save any open forms, close Orbit CLI and choose **Quit Orbit** in the tray for versions through 0.3.0. Run **Orbit-Setup-x64.exe**. Setup keeps the installation location, shortcut preference and local records. Back up local data before downgrading. The installer and portable ZIP are unsigned. Verify the SHA-256 file for your download. Review the [terms](https://github.com/frzxw/orbit/blob/v0.4.0/TERMS.md) and [payment feed instructions](https://github.com/frzxw/orbit/blob/v0.4.0/docs/payments.md).

## [0.3.0](https://github.com/frzxw/orbit/releases/tag/v0.3.0)

- Setup adds Orbit to Start and offers a desktop shortcut. Updates remember the choice. Uninstall from Windows Settings to remove the app and its shortcuts while keeping records and profiles.
- Expanded the terms and privacy notice with account access, billing, data removal and support guidance.
- Fixed diagonal resizing at all four rounded window corners.
- Moved widget visibility into Settings and added motion, tray, privacy, paging and refresh preferences.
- Made maximized tables fit more rows. Expanded widgets now fit the current page.
- Added account review and Antigravity code pairing through the provider terminal.
- Added a coding shortlist and searchable catalog with logos and guided sign-in for 19 additional CLIs.

## [0.2.2](https://github.com/frzxw/orbit/releases/tag/v0.2.2)

- Replaced fixed account slots with paginated lists and local provider suggestions. Existing links keep their cache mappings.
- Smoothed widget transitions and animated account reordering.
- Added sidebar ordering, account visibility, quota reserves and a local agent cost estimator.
- Added close-to-tray behavior and a draggable sidebar that adjusts to nearby panels.
- Added named profile launchers, a JSON CLI, model discovery and a read-only session planner.
- Expanded subscription suggestions and added optional list prices by tier and billing cycle.
- Fixed the Orbit logo reopening onboarding after setup.
- Added a per-user Windows installer, upgrade support and an uninstaller that preserves user data.
- Added a first-run guide, a resizable manager and controls for maximizing and restoring the window.
- Added editable selectors and billing suggestions based on saved plans.
- Updated the window controls and clarified account and billing actions.
- Added a saved choice between remaining and used quota in the widget and pill.
- Limited Orca readings to passive mode to keep older samples separate from live provider data.
- Added a monochrome Orbit mark, Windows icons, executable metadata and a shared interface palette.
- Reduced the focus delay to 180 ms and hover delay to 110 ms. The animation timer targets 60–144 Hz based on the primary display.

## 0.2.1

- Added automatic docking on focus loss, idle collapse and hover expansion.
- Protected editing and account setup from automatic navigation and added a manual mode with `--no-auto`.
- Added deterministic timer tests and Windows navigation checks.

## 0.2.0

- Renamed Quota Island to Orbit and preserved Windows profile compatibility.
- Added local subscriptions, recurring dates, currency summaries and a renewal calendar.
- Added account verification, unlinking, Codex terminal selection and a transition between the manager and widget.

## 0.1.0

- Introduced the six-account Windows quota widget.
