# Provider account linking: redesign

Date: 2026-12-25. Status: awaiting approval. Base: `main` at `62fd085`.

## Intent

Linking an account is wrong in logic and flow, and only Codex, Claude and Antigravity can be linked. Rebuild linking on the patterns used by t3code, CodexBar, Orca and OpenBot, and improve on them. Cursor and Grok appear as one provider, **Grok Build**. Orbit is open source: the design serves any user on Windows, macOS and Linux, and takes the lightest implementation that works.

## Goals

- One linking flow for every provider: provider, method, identity check, confirm, save.
- More providers, added by writing a descriptor and a usage parser.
- Readings as close to realtime as each source allows, at the lowest memory cost.
- The same behaviour on Windows, macOS and Linux.
- No existing account is ever lost or silently replaced.

## Non-goals

- Importing browser cookies.
- Orbit running its own OAuth flow for any provider.
- Switching the active account of a CLI.
- WSL or SSH bridging. WSL users can run the Linux build or push readings with `orbit-cli report`.

## Lightness budget

- No new runtime dependency. No SQLite reader, PTY, browser engine or plugin system.
- No daemon or resident child process. A CLI runs only for sign-in or a due refresh, then exits.
- A provider is one static descriptor plus one parser function.
- A provider whose quota needs more than one HTTPS GET, one short CLI command or one local file waits.

## What we take from each reference, and what we do better

| Source | Taken | Improved |
| --- | --- | --- |
| Orca | The provider CLI owns login and token refresh. Orbit only reads. | Orbit never writes a CLI credential file (today `update_claude_tokens` does). |
| t3code | One isolated home directory per account. | The home is created in staging and removed if sign-in fails or is cancelled. |
| OpenBot | Each provider declares its sign-in kind: CLI browser, device code, pasted code, API key, terminal. | The UI renders from that declaration, with no per-provider screens. |
| CodexBar | Ordered usage sources per provider, last good reading kept, source shown. | Each reading shows its source, and unofficial sources are labelled. |

## Rules

1. **Credentials.** Orbit stores `{id, provider, method, home, identity, workspace}`. It stores no OAuth token. API keys are the one secret it stores, with DPAPI on Windows and a 0600 file elsewhere.
2. **Platform.** A method appears only if its CLI or credential store works on the running OS. Missing CLI shows the install link.
3. **Identity.** An account is unique by `provider + identity + workspace`. Without a verified identity the user names the account. No placeholder email.
4. **Re-link.** If the new session has a different identity, show both and ask: replace, add as new, or cancel.
5. **Storage safety.** A store that exists but cannot be read blocks all writes and says why. Records with an unknown provider or field are preserved. Writes are atomic and keep one `.bak`.
6. **Unofficial sources are allowed.** Orbit may read the token a provider CLI stored and call that provider's usage endpoint, sending it only to that provider's host. It never writes or refreshes the token. These sources are labelled, and the link screen says once that a provider may restrict the account or change the endpoint.
7. **Install on request.** If a CLI is missing, Orbit shows the vendor's install command and runs it on this device only after the user confirms.

## Sources and timing

Each provider uses the first source that works, in this order:

1. **Passive** (hook or file watch): updates within about a second, no process, no network.
2. **One HTTPS GET** with a stored token or API key: no process.
3. **Short CLI command:** only when 1 and 2 are unavailable, one at a time, then exit.

GET timing: every 30 seconds for visible accounts, every 5 minutes for hidden ones. A 429 or failure backs off to 60 minutes and follows `Retry-After`. Claude is polled at most every 5 minutes. A passive reading suppresses polling while fresh. Nothing stays resident.

When a token has expired, Orbit keeps the last reading, marks its age and offers **Refresh with CLI**, which lets the CLI renew its own login.

Peak memory measured once on Linux (WSL2): `codex app-server` rate-limit read 110 MB, `agy --version` 207 MB, `grok usage --json` 263 MB. This is why CLI commands come last.

## Providers

| Provider | Sign-in | Realtime (passive) | Otherwise |
| --- | --- | --- | --- |
| Codex | `codex login` | session JSONL tail (in the app today) | GET with CLI token (unofficial) |
| Claude | `claude auth login` | `statusLine` hook | GET with CLI token (unofficial) |
| Antigravity | `agy login` | `statusLine` callback | `agy usage --json` |
| Grok Build (Cursor) | `cursor-agent login` | none | GET with CLI token (unofficial) |
| Grok Build (xAI) | `grok login` | none | GET with CLI token (unofficial), else `grok usage --json` |
| OpenCode Go | API key | none | documented GET |
| OpenRouter, DeepSeek | API key | none | documented GET |
| Kimi, Z.ai, Moonshot, ElevenLabs | API key | none | GET, docs not yet checked |
| Copilot | GitHub device sign-in done by the CLI | none | internal GET (unofficial) |

Phase 1: every row above. Phase 2: Gemini, Kiro, Amp, MiniMax, Muse, Augment, CodeRabbit. Every other catalog entry stays billing-only and says so.

Grok Build is one catalog entry and one logo. Each linked account shows whether it is a Cursor or an xAI account, because quota differs. Saved subscriptions named Cursor or Grok keep their data.

## Screens

Today one screen mixes sign-in, local-session import, re-link and unlink, the add screen lists three fixed providers, and Connect in Settings starts a browser sign-in at once. Replace these with one flow. Every entry point (Accounts, Settings, welcome) opens step 1.

```
1 Choose provider        2 Choose method          3 Sign in            4 Review and save
[search..........]       Codex                    Waiting for Codex    sam@example.org
Codex      Signed in     (o) Use this session     Code: ABCD-1234      Workspace: Acme
Grok Build CLI found     ( ) Sign in with another [Open] [Copy]        Plan: Plus
Claude     Not installed ( ) API key              [Cancel]             5h 62% left
OpenRouter API key                                                     [Save] [Back]
```

- Step 1 lists providers with live quota, ready ones first. Billing-only tools are reached through **Add subscription**.
- Step 2 shows only methods that work for this provider and OS. It is skipped when there is one.
- Step 3 renders from the sign-in kind: browser, device code, pasted code, terminal, API key or install.
- Nothing is saved before step 4. Cancel or Back leaves no account and no profile directory.

Account detail shows identity, source, age of the reading and one primary action chosen by state:

| Case | What the user sees | Primary action |
| --- | --- | --- |
| No accounts | one explanation | Add account |
| CLI not installed | vendor command | Install, after confirmation |
| Signed in already | the detected identity | Use this session |
| Second account of a provider | isolated sign-in; if the provider cannot isolate logins, say so | Sign in with another |
| Same email, other workspace | both listed, workspace shown | none |
| Account already linked | the existing row | Open it |
| Sign-in cancelled, timed out or failed | the CLI's reason | Try again |
| Token expired | last reading and its age | Refresh with CLI |
| Session now belongs to someone else | old and new identity | Replace, Add as new, Cancel |
| Rate limited | retry time | none |
| Offline or endpoint changed | last reading, marked stale | Retry |
| No quota window in the response | "No quota reported", never 0% | none |
| Account store unreadable | reason and file path; adding is disabled | Open folder |

Unlink asks once and states that the CLI stays signed in. Private mode hides identities on every step.

## Removed

- The Claude browser PKCE sign-in and Orbit's own token refresh and write-back. Login and refresh belong to the CLI, which needs less code and no token storage.
- Existing records that hold OAuth tokens are converted to "Sign in again"; their tokens are deleted after a backup.

Anthropic does not allow third-party apps to use subscription tokens: <https://code.claude.com/docs/en/legal-and-compliance>. The Claude GET source does so anyway, by the maintainer's decision, and the release notes say it.

## Approaches

| Approach | Trade-off | Verdict |
| --- | --- | --- |
| Official sources only | Safest. No Cursor or Copilot quota; idle accounts need a CLI run. | Rejected by the maintainer. |
| CLI for every reading | Simple, but 100 to 260 MB per check. | Rejected: too heavy. |
| **Passive first, then direct GET, CLI last** | Lightest and freshest. Unofficial endpoints can break or restrict accounts. | **Chosen.** |

## Acceptance

- One UI test per case in the Screens table, driven by a fake adapter.
- Fixtures per adapter: success, no credentials, changed identity, expired session, partial reading, rate limit.
- Regression tests: unreadable store is not overwritten; same email with two workspaces links twice; re-link to another identity asks first; unknown provider record survives a save.
- Unit and fixture tests run in CI on Windows, Linux and macOS.
- A contributor test note per provider: the three manual steps to link, refresh and unlink.
- A provider and OS pair not tested against a real account is labelled so in the release notes.

## To verify before coding

- Fields of the `agy` `statusLine` callback, and whether it carries quota and account identity.
- Where `cursor-agent` and Copilot CLI keep tokens on each OS.
- Whether `agy`, `grok` and `cursor-agent` keep separate logins per home directory.

## Release

The `v1.0.0` tag is locked at `51ea3f4` by a repository rule. Ship this as `v1.0.1`, or lift the rule once to move the tag. Decided at release time.

## Changes made while building
- Filter: the cycling provider button is a HIG pop-up menu with a checkmark on the current choice. The status filter stays a segmented control.
- Store records are `{provider, via, email, home, account, key}`. `key` exists only for API-key methods.
- Antigravity renamed its token file to `antigravity-oauth-token-unified`; both names are read.
- A Grok login issued by Cursor has no email. It is taken from Cursor's `cli-config.json` when the user ids match, and quota comes from `grok usage --json`.
- Claude, Antigravity, Grok Build and Copilot are polled no more than every five minutes. No hidden/visible interval split and no escalating backoff: the existing cooldown covers 429.
- DeepSeek stays billing-only: it reports a balance, not a quota window.
