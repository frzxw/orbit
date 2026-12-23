# Orbit interface map

Follow the numbered paths to review a build. Screenshots show an isolated Windows user directory. The detected tools in the images belong to that directory.

| Step | Screen | Action and expected result | Edge case |
| --- | --- | --- | --- |
| 1 | [Welcome](welcome.png) | Choose an account, subscription or skip. Orbit remembers the choice. | On Linux and macOS, start with billing. |
| 2 | [Plans](orbit.png) | Review active costs, change display currency, search and filter. | Clear search using the cross. A display currency change preserves invoice amounts. |
| 3 | Renewals | Check upcoming dates and open a row. | Empty results explain the search or missing date. The table keeps its height. |
| 4 | [Editor](editor.png) | Enter a provider, email, cycle, price and dates. Save or cancel. | A custom price can differ from the list price. Review estimated conversions. |
| 5 | [Selectors](plans.png) | Search across provider pages and select a plan or type a custom value. | Price suggestions depend on the cycle and currency. |
| 6 | Calendar | Set the start date and renewal anchor. | Check short months and leap years. Clear removes the override. |
| 7 | [Accounts](accounts.png) | Choose Add account, then a provider. | A detected file may belong to an expired session. |
| 8 | [Link account](link.png) | Choose Connect to open the browser. Options lets you pick a local, WSL2 or SSH profile. Review the account and verify quota. | An expired or mismatched identity needs review. Cancel before saving if the identity is wrong. |
| 9 | [Antigravity pairing](pair.png) | Follow the terminal prompt and enter the authorization code in the same terminal. | Cancel or retry after timeout. Keep codes out of screenshots. |
| 10 | [Profiles](profile.png) | Open an existing profile or enter a new name and sign in. | The default profile uses the provider's usual account. Named profiles separate sessions. |
| 11 | [WSL2 and SSH](remote.png) | Choose a host, provider and profile. Check the session or choose Set up. Reopen a saved profile. | Forget profile removes the local shortcut. Login and quota are separate checks. |
| 12 | [General](settings.png) | Set language, zoom, motion, docking and close behavior. | Linux and macOS expose language and zoom. Reduced motion follows platform support. |
| 13 | [Widget](widgetsettings.png) | Choose how to open the pill, which percentage to display, email privacy and page size. | Private masks addresses in the widget only. |
| 14 | [Visibility and order](sidebar.png) | Adjust sorting, reserve, ready filter and account visibility. | A filter can hide all accounts. Return to Widget to change it. |
| 15 | [Usage](usage.png) | Choose a refresh interval. | Claude checks run at most every five minutes. |
| 16 | [CLI profiles](clisettings.png) | Rescan for installed tools. Choose Setup guide, Connect or Open a profile. | Installed describes an executable. Session verification is separate. Demo and passive modes restrict actions. |
| 17 | [Widget](open.png) and [pill](compact.png) | Expand, inspect a quota window, page, collapse and drag. | The last page fits its rows. Nearby panels can move the widget inward. |
| 18 | Window and tray | Resize from corners, maximize, restore, close, reopen and quit. | A form can stay in the tray. A second launch restores the first instance. |
| 19 | [Command line](cli.md) | Run connections, list profiles and inspect available models. | Readiness depends on the local session and matching workspace. |
| 20 | [Installation and recovery](releases.md) | Update from the registered location and check shortcuts and uninstallation. | Save open forms first. Keep a backup of local records. |
| 21 | [More CLIs](directory.png) | Search by name or executable, inspect the command and open the installed CLI. | Track billing preselects the provider even if the tool is missing. Back preserves the search. |
| 22 | [Notifications](notifications.png) | Choose Windows delivery, event types, thresholds and reminders. Test delivery. | Windows can silence notifications. Only confirmed readings trigger resets. |
| 23 | [Models](models.png) | Review discovered models or add a model ID. | Save the subscription to keep edits. Availability can change. |
| 24 | [Currency](currencies.png) | Search by code and select a currency directly. | Changing the dashboard leaves saved invoices intact. |

## Design decisions

The old preferences screen placed the notification selector over the quota refresh row and separated the pill control from the widget options. Five sections now keep related choices together. One row owns one control. The account picker shows the provider while choosing a saved profile. The profile form follows the visible rows.

## Accessibility review

Check the keyboard focus outline, text clipping in both languages, zoom limits and readability with reduced motion. Check that status text conveys availability without color. Screenshots cannot establish screen reader support, keyboard traversal order, authentication success or notification delivery.
