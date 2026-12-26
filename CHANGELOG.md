# Changelog

## [1.1.1](https://github.com/frzxw/orbit/releases/tag/v1.1.1)

- A 5-hour session that has reset and is not in use yet shows its full 5 hours instead of "—". Claude reports no reset time until the first use.
- The widget no longer replaces "Resets in" with an estimate such as "~26m left".

## [1.1.0](https://github.com/frzxw/orbit/releases/tag/v1.1.0)

- **Install and sign in** appears when a CLI is missing while you link an account. Orbit runs the provider's official installer, then continues to sign-in. It covers Codex, Claude, Antigravity, Grok, Cursor and Amp on every system, and GitHub CLI on Windows through winget. CLI profiles has the same **Install** button.
- A CLI in the installer's usual folder is found right away, so Orbit needs no restart after an installation.

## [1.0.1](https://github.com/frzxw/orbit/releases/tag/v1.0.1)

- Linking, unlinking or changing accounts in another window no longer shows "Accounts changed. Restart Orbit." on every row. The rows follow the new list by themselves.
- An account linked through a CLI's usual login is followed to another login on this device when that CLI switches accounts. **Separate sign-in** is now the suggested choice, because it keeps tracking either way.
- Separate Codex and Claude logins stay signed in: Orbit asks the provider's own CLI to renew them before or when their token runs out. Claude still ends a login after about a month.
- Live Codex session readings are only used for the account the CLI is signed in to.
- **Link order** in the widget now also lists accounts with quota left first, then exhausted ones by soonest reset.

## [1.0.0](https://github.com/frzxw/orbit/releases/tag/v1.0.0)

**Before you update.** Sign-in now belongs to each provider's own CLI. Orbit no longer runs its own Claude browser sign-in and no longer refreshes or rewrites anyone's tokens. Accounts linked through that flow need one re-link.

**Unofficial quota sources.** Several readings use endpoints that providers do not document for third parties, and Anthropic's terms restrict third-party use of Claude.ai sessions. A provider may change them without notice or restrict an account. Link only accounts you accept that risk for.

### One linking flow for 17 providers
- Add account now goes choose provider, choose method, sign in, review identity and quota, then save. Nothing is stored before the review.
- Live quota for Codex, Claude, Antigravity, Grok Build (Cursor or xAI account), GitHub Copilot, OpenCode Go, OpenRouter, Z.ai, Kimi Code, ElevenLabs, Mistral Vibe, Factory, ClinePass, Kilo Pass, Ollama Cloud, Amp and Muse Code. API keys are stored with Windows DPAPI, or in a `0600` file on Linux and macOS.
- Codex, Claude, Antigravity and xAI accounts can each hold several logins in separate homes.
- Re-linking with a different identity asks whether to replace the account or add it. The same email in another workspace can be linked separately.
- An account file that cannot be read is never overwritten, and each save keeps a `.bak` copy.
- Missing or unlimited quota shows as "No quota reported", never as 0%.
- **Accounts** is now a table like Plans, with where each account signs in, both quota windows and their resets. An account's page shows its quota, its details and every action.
- Linking takes three steps, and the second asks where the login lives: this device, WSL or SSH. A failed or cancelled attempt returns to the step it started from.
- The provider filter is now a pop-up menu that lists every choice, instead of a button that cycled through them.
- Verified against real accounts on Linux: Claude, Antigravity, Cursor, xAI CLI and GitHub Copilot. API-key providers and the Windows-only paths are tested against response fixtures.

### Accounts where they live
- Accounts signed in on WSL or an SSH host are back, now for Codex, Claude, Antigravity and both kinds of Grok Build account. Quota is read on that machine and its credentials never leave it. Links saved by 0.5.1 work again without re-linking.
- **Open CLI** starts a linked account's own CLI in a new window after checking who is signed in, on Windows, WSL or SSH.
- **Profiles** lists every supported CLI, not only four. It shows the account behind Codex, Claude, Antigravity and xAI logins, and keeps separate named logins for 11 more CLIs that document their own home directory. The remaining CLIs keep one login per user, and Orbit says so.
- Kimi quota also reads the response format of the current Kimi Code CLI.
- Augment sign-in uses `auggie auth login`, the command of Auggie 1.x.
- **Models** in a subscription records the models of that plan and suggests them from the linked account's CLI.
- WSL and SSH accounts are checked at most every five minutes, plus once after a known reset, and a stopped WSL distribution is never started for a background check.
- Linux and macOS now show the **Accounts** tab. Linking was built for them but hidden.

### Realtime Quota
- Added native local telemetry for accounts on this device: Claude Code `statusLine` push hook (`orbit-cli hook claude`), Codex session JSONL byte-offset tailing, and generic live quota reporting (`orbit-cli report PROVIDER USED_PCT [RESET_EPOCH]`) for any AI CLI.
- Added boundary-aware reconciliation: zero HTTP polling while local telemetry is active, with a single targeted refresh 15 seconds after a known reset boundary so idle users still receive immediate replenishment updates and notifications.

### Token-Maximizer Pacing & Natural Sorting
- Fixed quota sorting and availability rules so an exhausted weekly limit (`0%`) always marks an account blocked even when the 5-hour window shows `100%`, excludes it from best-headroom recommendations and waste alerts, and orders exhausted accounts by soonest unblocking time.
- Added live burn-rate ETA, best-headroom highlighting, and unused-quota-before-reset alerts.

### Fluid Left/Right Edge Widget, Trials & Notifications
- Enabled full 2D drag-and-grab across the screen to dock the widget on either the left or right rail, with mirrored concave shoulders, fluid grab lift, and ease-out snap persistence.
- Docking is now liquid on both edges: a neck stretches between the screen edge and the widget as it approaches or leaves, and the widget settles with a short splash. The left dock mirrors the right one, with meters and the collapse arrow facing the edge. Reduced motion turns the splash off.
- Added manual trial end dates (`End date (trial)`) in the subscription editor with calendar picker, `Trial` / `Ends …` / `Ended` row indicators, reminders for free trials, and one-click provider & trial filters plus notes/currency search.
- Windows notifications now display the matching subscription/provider logo for each alert.
- Updated the Codex icon to use the ChatGPT logo and compacted all 64 provider PNG icons to 64×64 (64% smaller icon payload).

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
