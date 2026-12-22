use super::*;
use std::{fs, path::PathBuf};

fn marker() -> Option<PathBuf> {
    Some(crate::local::data()?.join("Orbit/welcome-seen"))
}
impl Manager {
    pub(super) fn first_launch(demo: bool, store: &Store, names: &[String]) -> bool {
        !demo
            && store.error.is_none()
            && store.items.is_empty()
            && !names.iter().any(|n| n.contains(' '))
            && marker().is_some_and(|p| !p.exists())
    }
    pub(super) fn welcome(&mut self, ui: &mut Ui, logos: &Logos, demo: bool) {
        let p = ui.painter().clone();
        logos.orbit(&p, pos2(492., 169.), 80.);
        let center =
            |y, title, size, color| label(&p, 492., y, Align2::CENTER_CENTER, title, size, color);
        center(255., "Welcome to Orbit", 36., WHITE);
        center(
            307.,
            "See your AI usage and upcoming renewals in one place.",
            17.,
            GRAY,
        );
        center(
            336.,
            if cfg!(windows) {
                "Start with a signed-in Windows CLI or track a subscription manually."
            } else {
                "Track billing"
            },
            15.,
            GRAY,
        );
        let link =
            cfg!(windows) && button(ui, area(334., 389., 316., 48.), "Link an account", MINT, BG);
        let add = button(
            ui,
            area(334., 450., 316., 48.),
            "Add a subscription",
            FIELD,
            WHITE,
        );
        if link
            || add
            || button(ui, area(412., 514., 160., 44.), "Skip for now", BG, GRAY)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            self.welcome = false;
            self.connections.active = link;
            self.renewals = false;
            if add {
                self.new_subscription()
            }
            if !demo
                && let Some(path) = marker()
                && let Some(dir) = path.parent()
                && fs::create_dir_all(dir).is_ok()
            {
                let _ = fs::write(path, []);
            }
            ui.ctx().request_repaint();
        }
        center(
            632.,
            "Billing details stay on this PC. Usage checks send no prompts.",
            13.,
            GRAY,
        );
    }
}
