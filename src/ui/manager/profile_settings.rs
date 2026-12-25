use super::*;
#[derive(Default)]
pub(super) struct CliStatus {
    guide_failed: bool,
    found: Option<[bool; 3]>,
    pub(super) pending: Option<std::sync::mpsc::Receiver<[bool; 3]>>,
}
impl CliStatus {
    pub(super) fn scan(&mut self, ctx: &Context) {
        self.guide_failed = false;
        #[cfg(windows)]
        {
            let ctx = ctx.clone();
            let (send, recv) = std::sync::mpsc::channel();
            self.pending = Some(recv);
            std::thread::spawn(move || {
                let found = ["codex", "claude", "agy"]
                    .map(|bin| crate::executable::executable(bin).is_some());
                let _ = send.send(found);
                ctx.request_repaint();
            });
        }
        #[cfg(not(windows))]
        let _ = ctx;
    }
}

#[cfg(windows)]
pub(super) fn setup_guide(url: &str) -> bool {
    use windows_sys::{Win32::UI::Shell::ShellExecuteW, core::w};
    let url: Vec<u16> = url.encode_utf16().chain([0]).collect();
    // SAFETY: the fixed settings URI or HTTPS URL and verb are null-terminated and live through the call.
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            w!("open"),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        ) as isize
            > 32
    }
}

impl Manager {
    pub(super) fn profile_settings(
        &mut self,
        ui: &mut Ui,
        logos: &Logos,
        demo: bool,
        account_count: usize,
        card: Rect,
    ) {
        let p = ui.painter().clone();
        let start = card.left();
        let end = card.right();
        let pitch = card.height() / 3.;
        let first = card.top() + pitch / 2.;
        let top = first - 98.;

        let blocked = demo
            || self.connections.passive
            || self.connections.busy()
            || self.connections.has_form();
        if self.cli_status.pending.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(rx) = &self.cli_status.pending
            && let Ok(found) = rx.try_recv()
        {
            self.cli_status.found = Some(found);
            self.cli_status.pending = None;
        }
        #[cfg(windows)]
        if !blocked
            && button(
                ui,
                area(end - 316., top - 22., 166., 44.),
                "More CLIs",
                FIELD,
                WHITE,
            )
        {
            self.directory = Some(super::tool_directory::Directory::scan(ui.ctx()));
        }
        if !demo
            && self.cli_status.pending.is_none()
            && button(
                ui,
                area(end - 138., top - 22., 138., 44.),
                "Rescan",
                FIELD,
                MINT,
            )
        {
            self.cli_status.scan(ui.ctx());
        }
        for (i, name) in crate::catalog::MONITORED.iter().enumerate() {
            let cy = first + i as f32 * pitch;
            logos.paint(&p, name, pos2(start + 36., cy), 26.);
            text(&p, start + 64., cy, *name, 16., WHITE);
            let installed = self.cli_status.found.is_some_and(|found| found[i]);
            let state = if demo {
                "Demo"
            } else if self.cli_status.pending.is_some() {
                "Checking…"
            } else if installed {
                "Installed"
            } else {
                "Not on Windows"
            };
            text(
                &p,
                start + 206.,
                cy,
                state,
                14.,
                if installed { MINT } else { GRAY },
            );
            if !blocked
                && button(
                    ui,
                    area(end - 332., cy - 22., 148., 44.),
                    "Connect",
                    FIELD,
                    WHITE,
                )
            {
                self.settings_open = false;
                self.connections.connect(name, account_count, demo);
            }
            #[cfg(windows)]
            if !installed
                && !blocked
                && self.cli_status.pending.is_none()
                && button(
                    ui,
                    area(end - 174., cy - 22., 156., 44.),
                    "Setup guide",
                    FIELD,
                    PERIWINKLE,
                )
            {
                self.cli_status.guide_failed = !setup_guide(
                    [
                        "https://developers.openai.com/codex/cli/",
                        "https://code.claude.com/docs/en/setup",
                        "https://antigravity.google/docs/cli/installation",
                    ][i],
                );
            }
        }
        let y = card.bottom() + 25.;
        text(
            &p,
            start + 6.,
            y,
            if self.cli_status.guide_failed {
                "Could not open the setup guide."
            } else if demo || self.connections.passive {
                "Connections are read-only in this mode."
            } else if blocked {
                "Finish the open account action in Accounts first."
            } else {
                "Link local Windows CLI sessions for realtime quota without WSL overhead."
            },
            14.,
            GRAY,
        );
        if !blocked {
            text(&p, start + 6., y + 68., "Claude live telemetry", 17., WHITE);
            if button(
                ui,
                area(end - 180., y + 46., 180., 44.),
                "Install hook",
                FIELD,
                MINT,
            ) {
                self.connections.install_claude_hook();
            }
            text(
                &p,
                start + 6.,
                y + 112.,
                "Reads Claude Code statusLine updates locally with zero HTTP 429.",
                14.,
                GRAY,
            );
        }
    }
}
