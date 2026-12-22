# Architecture

Orbit uses one Win32 layered window, egui and a software renderer. The event loop waits for input or a frame deadline. It reads the primary display rate at startup and on display changes, targets 60–144 Hz, and uses a high-resolution waitable timer for short deadlines when available. A short transition keeps the outgoing shapes while the incoming layout appears. Position, width, height and the two right corners change together. The larger surface is released after docking.

The shell notification icon keeps the process available when the main window is hidden. The rail sorts visible edge intervals and selects the nearest space that fits in O(n log n) time. An optional slot mapping in `%LOCALAPPDATA%\Orbit\cache-slots.json` selects `usage-readings.json` in the same folder. Legacy cache files are a fallback only in passive mode.

## Boundaries

- `desktop` owns Windows messages, clipboard, scale, presentation and the transition. `ui` owns screen state and rendering. Both screens share type, icons, color and interaction styles.
- `billing` owns validation, recurring dates, integer amounts and versioned JSON. The store locks the write, compares the version it read, saves the previous bytes and replaces the file. Invalid input blocks edits.
- `accounts` reads the selected CLI session and checks identity before a quota probe. A failed probe leaves the saved profile unchanged. Each linked account stores its provider. Legacy records keep their original cache index during migration. New links skip the legacy cache.
- `native` handles Windows DPAPI and fixed-host WinHTTP. `providers` maps usage responses to two optional windows. `usage_cache` is a read-only cache adapter used only in passive mode. Workers send readings or short errors to the main loop.
- `cli` opens a separate console with a per-process Codex profile. It never rewrites the global CLI login. The Codex CLI manages its own credentials.

## Interface guidelines

The design adapts Apple's [buttons](https://developer.apple.com/design/human-interface-guidelines/buttons), [segmented controls](https://developer.apple.com/design/human-interface-guidelines/segmented-controls), [motion](https://developer.apple.com/design/human-interface-guidelines/motion) and [accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility) guidance to Windows. Controls target 44 logical pixels. Labels accompany status colors. The app reads Windows animation preferences at startup. Tab moves focus and Escape dismisses the calendar or editor.

The window scales to the primary display. Large-text reflow, Windows UI Automation and screen-reader compatibility remain open work. Test changes at multiple DPI settings and with animations disabled.

## Settings and connections

See [user stories and acceptance checks](requirements.md). The manager stores preferences alongside widget visibility in `Orbit/sidebar.json`. Older files receive default behavior. The widget and Settings share `Orbit/quota-view.json`. Windows accessibility settings and process flags override application preferences. Private widget mode affects displayed identity only.

The layout uses a shared DPI transform for input and paint. Tables gain rows with available height. The widget, rail and transition share the visible row count. Provider PNGs are embedded and decoded on demand.

The sign-in worker waits for the provider process and returns the email and optional workspace for review. External CLI launchers in `tools` have fixed arguments and no quota adapter. Opening a terminal can change that provider’s active session.
