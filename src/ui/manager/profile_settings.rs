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
pub(super) fn setup_guide(url: &'static str) -> bool {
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
                "Not found"
            };
            text(
                &p,
                start + 206.,
                cy,
                state,
                14.,
                if installed { MINT } else { GRAY },
            );
            if installed
                && !blocked
                && button(
                    ui,
                    area(end - 332., cy - 22., 148., 44.),
                    "Link account",
                    FIELD,
                    WHITE,
                )
            {
                self.settings_open = false;
                self.connections.begin_link(name, account_count);
            }
            #[cfg(windows)]
            if !installed
                && !blocked
                && self.cli_status.pending.is_none()
                && button(
                    ui,
                    area(end - 200., cy - 22., 180., 44.),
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
            if installed
                && !blocked
                && button(
                    ui,
                    area(end - 174., cy - 22., 156., 44.),
                    "Open a profile",
                    FIELD,
                    MINT,
                )
            {
                self.settings_open = false;
                self.connections.open_profiles(i, 0);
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
                if self.cli_status.found == Some([true; 3]) {
                    "Link an account for quota or open a profile to use its CLI."
                } else {
                    "Install missing CLIs on Windows, then rescan."
                }
            },
            14.,
            GRAY,
        );
        if !blocked {
            text(&p, start + 6., y + 68., "Remote profiles", 17., WHITE);
            for (i, name) in ["WSL2", "SSH"].iter().enumerate() {
                if button(
                    ui,
                    area(end - 260. + i as f32 * 136., y + 46., 124., 44.),
                    name,
                    FIELD,
                    WHITE,
                ) {
                    self.settings_open = false;
                    self.connections.open_profiles(0, i + 1);
                }
            }
            text(
                &p,
                start + 6.,
                y + 112.,
                "Set up a provider on a Linux VM, VPS or WSL distribution.",
                14.,
                GRAY,
            );
        }
    }
}
