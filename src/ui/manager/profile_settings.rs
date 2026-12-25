use super::*;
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
    pub(super) fn profile_settings(&mut self, ui: &mut Ui, logos: &Logos, demo: bool, card: Rect) {
        let p = ui.painter().clone();
        let start = card.left();
        let end = card.right();
        let top = card.top() + 40.;
        for (i, name) in crate::catalog::MONITORED.iter().enumerate() {
            let at = pos2(
                start + 36. + (i % 9) as f32 * ((card.width() - 72.) / 8.),
                top + (i / 9) as f32 * 48.,
            );
            logos.paint(&p, name, at, 28.);
        }
        text(
            &p,
            start + 24.,
            top + 100.,
            "Sign-in stays with each provider's own CLI.",
            14.,
            GRAY,
        );
        if button(
            ui,
            area(start + 24., top + 134., 180., 44.),
            "Add account",
            MINT,
            BG,
        ) {
            self.settings_open = false;
            self.connections.add(demo);
        }
        #[cfg(windows)]
        if button(
            ui,
            area(start + 216., top + 134., 166., 44.),
            "More CLIs",
            FIELD,
            WHITE,
        ) {
            self.directory = Some(super::tool_directory::Directory::scan(ui.ctx()));
        }
        if cfg!(windows)
            && button(
                ui,
                area(start + 394., top + 134., 140., 44.),
                "Profiles",
                FIELD,
                WHITE,
            )
        {
            self.settings_open = false;
            self.connections.open_profiles(demo);
        }
        let y = card.bottom() + 93.;
        text(&p, start + 6., y, "Claude live telemetry", 17., WHITE);
        if button(
            ui,
            area(end - 180., y - 22., 180., 44.),
            "Install hook",
            FIELD,
            MINT,
        ) {
            self.connections.install_claude_hook(demo);
        }
        text(
            &p,
            start + 6.,
            y + 44.,
            "Reads Claude Code statusLine updates locally, without polling.",
            14.,
            GRAY,
        );
    }
}
