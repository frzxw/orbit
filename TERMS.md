# Orbit terms of use and privacy notice

Version 0.4.0 | Effective 22 December 2026

Orbit helps you track AI subscriptions and check supported accounts on Windows. You can use manual records without linking an account. Closing the window can leave checks running in the tray. Choose Quit Orbit to stop the desktop app. Removing Orbit leaves your records and sessions on the device. Manage payments and revoke access directly with each provider.

## 1. Scope and license

This notice covers the experimental desktop for Linux and macOS and the Orbit project’s Windows installer, portable package, desktop app, widget and command-line tool (CLI). The project is maintained by open source contributors. Other distributors, modified builds, employers and service providers may handle data differently.

The MIT license in LICENSE governs your rights to use, copy, modify, publish, distribute, sublicense and sell copies of Orbit. Include its copyright and permission notices in copies or substantial portions. This notice explains the software's operation and risks. It adds no license restrictions or payment obligation. If the wording conflicts with the MIT license, the license controls for Orbit code.

Dependencies, fonts and icons retain their own licenses. Review THIRD_PARTY_NOTICES.md and the bundled license files before redistribution. Provider names and logos identify services. Their owners retain their rights. Orbit is independent. Listing a provider implies no partnership, endorsement or permission to use its trademarks in your branding.

## 2. Account authority and provider rules

Use accounts, devices, profiles and workspaces you have permission to access. Check each provider's age, consent, regional and organizational requirements. Obtain any required guardian or administrator permission. If you manage a team, confirm who may see billing details, link sessions and run tools under each identity. Follow applicable privacy, retention and workplace rules before recording another person's data.

Provider terms govern access to their services. Respect seat assignments, rate limits, trial restrictions and automation policies. Avoid using multiple profiles to bypass restrictions, share credentials or gain unauthorized access. Linking a profile, buying a plan or seeing a model in a list does not guarantee availability, eligibility or capacity.

## 3. Sign-in, account switching and agents

Orbit can open the provider’s authorization link in your browser and forward a code or callback URL you enter to the selected provider process. Orbit does not save these values to your account records. Copy link places the temporary link on your system clipboard, where clipboard history or synchronization may retain it. Keep these links private.

Review the provider domain, requested access, account email and workspace before approving sign-in. Use a trusted installation of the provider's CLI. Enter pairing codes only in the intended provider flow. Never post codes, passwords, session files or keys in notes or support requests. Reject unexpected approvals.

A launcher can open a separate profile or change the provider's current login. Existing terminals and background agents can retain an earlier identity. Desktop profile isolation for Antigravity is experimental. Check the active identity inside the destination tool before sending work. On shared devices, separate Windows user accounts help keep sessions apart.

Quota checks request account information. They do not submit a generation prompt. Providers control request limits and metering. Commands and agents you launch can send prompts, code, files and other information to external services, change files, consume credits and incur charges. Review permissions and spending limits before enabling unattended or parallel work. Quitting Orbit may leave separately launched processes running.

## 4. Billing and estimates

The project charges no subscription fee for this release. Orbit does not process payments, act as a reseller, issue refunds or administer provider contracts. Adding, editing, pausing, cancelling or deleting a record affects the local tracker only. Contact the seller or billing platform for actual renewals, cancellation, taxes, refunds and disputes. Keep confirmation of any cancellation.

Plan names, prices, dates, usage, reset times, model lists and cost projections can be missing, stale or incorrect. A suggestion may reflect a previous record, another workspace or a public list price. Discounts, taxes, time zones, seat counts and trial terms can change what you owe. Converted totals use dated reference rates. Your bank or provider may apply different rates and fees. Check for amounts excluded due to missing rates. Verify deadlines, balances and invoices with the provider. Keep independent reminders for important renewals.

## 5. What stays on the device

Orbit has no central Orbit account database. The installed and portable editions share local Windows data. The following locations use the current user's Local AppData folder.

- %LOCALAPPDATA%\Orbit\subscriptions.json contains manual records such as emails, prices, dates and notes. Its .bak copy may contain earlier values. Both can be read as plain text.
- %LOCALAPPDATA%\Orbit\remote-profiles.json may remain from version 0.5. It lists saved destinations and profile names. Current versions do not read it, and you can delete it.
- %LOCALAPPDATA%\Orbit also holds preferences such as widget placement, visibility and quota display. Local caches and CLI output can reveal account status and usage.
- %LOCALAPPDATA%\QuotaIsland\profiles.dpapi stores linked account information such as email, workspace identifiers, profile paths and usage tokens under Windows user protection. Orbit can read existing links from earlier versions.
- %LOCALAPPDATA%\Orbit\profiles and codex-N folders can hold provider-managed sessions. Other CLI and cache files may live outside Orbit's folders.

Windows user protection does not prevent every application running under the same user from accessing connections. Protect your device, backups and terminal history. Keep payment card numbers and secrets out of records. Widget privacy hides emails on the widget only. Review the dashboard, notifications, screenshots and command output before sharing your screen or logs.

## 6. Network activity and other recipients

Local discovery checks for installed tools and profiles. When you sign in, check a session or refresh a linked account, Orbit or the provider tool can send authentication material, account or workspace identifiers and network details such as your IP address to the provider. Responses can include identity, plan, usage and reset information. Automatic refresh can continue in the tray. To read available cached usage without live checks, launch orbit.exe --passive. This mode disables linking and CLI launch in that instance.

Linking a WSL or SSH account authorizes periodic quota checks on that machine while Orbit is running. Orbit launches a script there to read the selected session and contact the provider. The host returns identity, plan and usage details to Orbit. Orbit stores the account and destination in the Windows account store. Credentials used by the script stay on the host. Signing in again can change the active session on that host. To stop remote quota checks, unlink the account in Accounts.

When you choose Install or Install and sign in, Orbit downloads and runs the provider's installer on this device under your account, or asks winget to install GitHub CLI. The provider's own terms apply to that software. An installer can change your PATH and shell settings. Orbit does not review or verify the contents of an installer. Remove the tool with the provider's instructions.

When you select Sign in for an SSH or WSL account, Orbit runs commands on that host under your account. If the Codex, Claude or Antigravity CLI is missing, Orbit downloads and runs the provider’s installer there. The installer can modify shell settings. The provider may store credentials on that host. Use only machines you trust and are authorized to manage. Unlinking removes the account from this device only. Sign out and uninstall the tool on the host separately if needed.

When you use a currency control, Orbit can request the public daily exchange rate file from the European Central Bank. This HTTPS request exposes ordinary network information such as your IP address. It sends no account details, currency choices or invoice amounts. Rates are stored in memory for the session. Demo and passive modes use the bundled rates without contacting the bank.

Orbit does not upload your subscription list to a project server. Providers, browsers, CLI tools, device administrators and backup or sync services may process information independently, including outside your country. Review their terms for retention, transfers, safeguards and available controls. GitHub handles downloads, issues and security reports under its own policies. A public issue can be indexed, copied and retained by others.

## 7. Installation, removal and retention

Setup registers Orbit for the current Windows user in Installed apps, adds a Start Menu entry and offers a desktop shortcut. It remembers the shortcut choice for updates. Your desktop may sync across devices. Extracting the portable ZIP skips installer registration.

Local data can remain until you remove it. Take these steps according to what you want to remove.

1. Unlink an account in Orbit to remove its saved connection. Delete unwanted billing records separately. Prior values may remain in backups.
2. Sign out of the relevant CLI and revoke sessions or tokens with the provider. Review other devices and running agents. Unlinking alone does not revoke access.
3. Quit Orbit from the tray and close Orbit CLI. Remove Orbit from Windows Settings under Apps, Installed apps. For a portable copy, remove the extracted program folder.
4. To erase remaining local records, review the locations in section 5, including backups, profile folders and shared caches. Remove only files you own and no longer need. Check synced copies, the Recycle Bin and backup retention separately. Deleting a shared profile may sign you out of another tool.

The uninstaller preserves user data for reinstallation. It cannot erase provider records or cancel subscriptions. Ordinary file deletion does not guarantee secure erasure. Follow device disposal and organizational retention policies.

## 8. Privacy requests and security incidents

You can inspect and correct local records on your device. Contributors cannot remotely retrieve or erase those files. Depending on applicable law, you may have rights to access, correct, delete, restrict, object to or obtain a copy of personal data, withdraw consent where relevant or complain to a competent authority. Direct requests about hosted data to the provider, organization or platform handling it. For project contributions, use GitHub's privacy controls or contact the maintainers as described below. Avoid publishing identifying details.

If a session may be exposed, stop affected agents, revoke the session with the provider, rotate affected keys and notify the appropriate administrator promptly. Use the private security channel below for suspected Orbit vulnerabilities.

## 9. Updates, availability and support

Download releases from https://github.com/frzxw/orbit/releases and compare the published SHA-256 checksum. This release is unsigned. A matching checksum alone cannot authenticate the publisher. Back up sensitive files securely before updating. Older versions may lose preferences or fail to read newer formats. Third-party interfaces, pricing and access may change or disappear. The project offers no guaranteed support response, maintenance period, uptime or continued integration.

## 10. Warranties, liability and legal rights

The MIT license supplies the software as is. Its warranty disclaimer and limitation of liability apply to the extent permitted by applicable law. The project gives no additional warranty of accuracy, uninterrupted access, security, compatibility or fitness for a particular purpose. Foreseeable risks include missed renewals, charges, account restrictions, data loss, disclosure and interrupted work. Review the full license in LICENSE.

Nothing here excludes liability or limits rights or remedies that cannot lawfully be excluded or limited. Mandatory consumer protections, privacy rights and any nonwaivable liability for misconduct remain in force. This notice imposes no arbitration requirement, exclusive forum, waiver of collective remedies or choice of governing law. If a provision is unenforceable, the remainder continues to the extent allowed by law.

## 11. Changes and contact

Review the notice included with your version. Future revisions will carry a new effective date and appear in the repository. They do not withdraw rights previously granted under the MIT license.

General questions and corrections (public)
https://github.com/frzxw/orbit/issues

Security reports (private)
https://github.com/frzxw/orbit/security/advisories/new

Include the affected version and steps using fictional data. Omit credentials, personal records, payment details and raw provider responses.

## 12. Optional features in this release

The local payment feed can include account emails, payment dates, plan names and amounts. Orbit trusts the supplied file and cannot establish issuer authenticity. Keep it private, correct refunds at the source and remove payments.json separately when deleting local records. On Linux and macOS, review the data locations in the README. The experimental desktop uses the bundled exchange rates.

Windows notifications may be visible to anyone who can see the screen, including on a lock screen. They can identify a provider, account number or upcoming renewal count. You can turn them off in Settings. Delivery depends on Windows and can be delayed or suppressed.

Opening a WSL or SSH terminal starts the Windows system tool. Verify the destination and host identity before signing in. Your SSH configuration, server operator, shell startup files and provider CLI determine what runs and what data the destination receives or logs. Orbit does not transfer provider sessions to that host.
