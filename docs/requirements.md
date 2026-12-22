# Multi-account workflows

## Discovery

The personas below are working hypotheses from public issue reports and this product's workflows. They have not been validated in interviews. [Codex users](https://github.com/openai/codex/issues/67274) describe using different accounts for work and personal chat. [Claude Code users](https://github.com/anthropics/claude-code/issues/89785) describe separate organizations, costs and sign-ins. These reports establish examples of friction, not how common each problem is.

Orbit uses [Windows settings guidance](https://learn.microsoft.com/en-us/windows/apps/design/app-settings/guidelines-for-app-settings) to group persistent preferences in one place. The account list is for connections. Plans and Renewals cover money. Settings controls behavior and widget visibility. The primary display order is Plans, Renewals, Accounts, Settings.

## Stories and acceptance criteria

| Priority | Persona and problem | User story | Acceptance check |
| --- | --- | --- | --- |
| P0 | Developer using a VM or VPS | I want my agent to run on the machine that has the workspace and login. | A remote profile works without a Windows provider CLI. Check never installs software. Setup reuses existing sign-in and saves a shortcut only after a successful provider status check. |
| P0 | Contractor with work and personal profiles | I need to know which account will be saved before Orbit reads quota. | Show the session email and available workspace ID. Reject duplicate identities, account changes and failed quota checks. The Windows smoke test changes the email during review. |
| P0 | Google user signing in on another device | I need to know where to paste a code and how to cancel. | Pair with code starts a separate agy profile. The terminal receives the code. Cancel or timeout leaves no new link. Verify browser consent manually with an authorized test account. |
| P0 | Developer evaluating a new CLI | I need to tell a detected tool from a verified connection. | Search by tool or service. A launcher returns started and verified separately. A billing record never creates a live quota row. |
| P0 | Presenter sharing a screen | I need to show availability without revealing email addresses. | Private replaces email with a local number in both widget views. The manager still shows full identities. Verify with two accounts of the same provider. |
| P1 | Agent operator managing many profiles | I need the most useful accounts first and a short list on the desktop. | Sort by plan and available capacity, apply a reserve, hide a row and switch pages. Three rows require 374 logical pixels. A partial last page shrinks. Unknown readings never pass Ready only. |
| P1 | User on a large display | I need additional room for rows without oversized controls. | At 1920 × 1032 and 100% DPI the Plans table fits ten rows. Restore and edit a subscription. Test the grid at 100–200% DPI and with a portrait work area. |
| P1 | Laptop user with limited resources | I want predictable updates and control over background behavior. | Select five-minute refresh, reduced motion, stay open and quit on close. Restart and confirm the choices persist. Launch flags and Windows motion policy take precedence. |
| P1 | Team lead reconciling invoices | I need reliable recurring charges even when a provider shares no usage data. | Enter the invoice price, currency and renewal. Keep unpriced plans out of totals. Never infer that a trial permits a specific model. |

## Connection states

1. Detect local files and executable names on request. No login starts during discovery.
2. For quota providers, inspect a saved session or launch a separate sign-in. Keep codes in the provider terminal. The user reviews the account before the quota request.
3. Compare identity and workspace again and verify a usable reading. Store the protected link only on success. Retry from the session screen if the account changes.
4. For other tools, show the command and explain the account scope. Let the user verify the identity in the provider CLI. Billing stays optional and independent.
5. Unlinking retains the CLI login and billing details. Signing out or cancelling a subscription requires the provider.

## Delivery and validation

Each new live adapter needs fixtures for success, missing credentials, changed identity, expired sessions, incomplete readings and rate limits. Add a catalog entry and an icon test independently of live access. Keep terminal arguments fixed. Never infer plan or model availability from the presence of an executable.

Run the [contributor checks](../CONTRIBUTING.md) and the [release checklist](releases.md) before publishing. Use isolated Windows profiles for the install, upgrade, UI and CLI tests. Restore a known working version if a connection regression appears. Back up local data before downgrading.

Next, observe consenting users completing the stories with fictional profiles. Record completion time, wrong-account selections and recovery from an expired code. Do not record email addresses, authorization URLs or terminal contents. Review failure patterns before expanding automation. See [agent workflows](workflows.md) for budget and concurrency questions.

## Provider selection

A long subscription list slows the first account decision. The Coding view gives the provider picker one page of twelve choices. Three of them have dedicated quota flows. Browse providers shows the other nine, plus detected tools that have sign-in support. Search and All providers keep existing billing records and specialized services reachable. A local installation takes priority over alphabetical order.

The following public projects informed this selection. A product listing shows compatibility, not active users or market share.

| Reference | Evidence used |
| --- | --- |
| [T3 Code](https://github.com/pingdotgg/t3code/blob/6bee9cfa022327c41ac9422ca7cc2ec9e433c6b9/README.md) | Lists Codex, Claude Code, OpenCode, Grok Build, Antigravity, Kiro, Pi and Muse Code among its drivers. |
| [Orca](https://github.com/stablyai/orca/blob/39d051c669bffde122024be568e8ac525f1f1589/README.md) | Includes those agents and also lists Cursor, GitHub Copilot, Hermes Agent, Kimi, Devin and Kilo Code. |
| [OpenBot](https://github.com/openbot-hub/openbot/blob/30577f1c825e76b6fcccc33ad69b6fc231d81f8b/docs/architecture/providers.md) | Describes native sessions and ACP, including OpenCode, Google runtimes, Pi and Muse. The [README](https://github.com/openbot-hub/openbot/blob/30577f1c825e76b6fcccc33ad69b6fc231d81f8b/README.md) highlights Codex, Claude Code, Gemini and Grok. |

The default set favors cross-project coverage, existing quota links and distinct sign-in paths. Gemini CLI and Antigravity have separate authentication paths. Pi and Hermes can use another provider's subscription. Avoid recording that invoice twice. Validate the shortlist in user sessions by measuring how often users have to search or switch to All providers.

[Cursor and Grok Build now share a product name](https://forum.cursor.com/t/cursor-is-now-grok-build/179623). Orbit uses the Cursor mark, offers one Grok Build choice and recognizes both previous names. Kimi occupies the remaining position in the twelve-item picker. Saved invoice identifiers and amounts stay intact. Two old records with the same email may still represent separate invoices. Review them before cancelling either record.
