//! User choices are separate from process flags and OS accessibility policy.
use super::*;
use crate::ui::quota::{Mode, Preference};
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct Preferences {
    scale: u8,
    pub alerts: u8,
    pub language: crate::ui::locale::Language,
    pub manual_dock: bool,
    pub hover_expand: bool,
    pub quit_on_close: bool,
    pub reduce_motion: bool,
    pub private_widget: bool,
    pub slow_refresh: bool,
    rows: usize,
}
impl Preferences {
    #[cfg(any(windows, feature = "portable-ui"))]
    pub fn scale(self) -> f32 {
        match self.scale {
            1 => 0.85,
            2 => 1.,
            3 => 1.15,
            4 => 1.3,
            _ => 0.,
        }
    }
    pub fn page_size(self) -> usize {
        match self.rows {
            1..=6 => self.rows,
            _ => 6,
        }
    }
    pub fn close_title(self) -> &'static str {
        if self.quit_on_close {
            "Quit Orbit"
        } else if !self.manual_dock {
            "Dock to sidebar"
        } else {
            "Close to tray"
        }
    }
}
impl Manager {
    pub fn preferences(&self) -> Preferences {
        self.settings.preferences
    }
    pub(super) fn preferences_view(&mut self, ui: &mut Ui, quota: &mut Preference, demo: bool) {
        let p = ui.painter().clone();
        let g = Grid::new(ui.ctx().content_rect().size(), 64.);
        let x = g.x.min(72.);
        let y = g.top.max(-60.);
        let old = self.preferences();
        let prefs = &mut self.settings.preferences;
        text(&p, 42. - x, 112. + y, "Settings", 28., WHITE);
        if button(
            ui,
            area(715. + x, 91. + y, 226., 44.),
            "Widget accounts  ›",
            FIELD,
            MINT,
        ) {
            self.widget_settings = true;
        }
        if let Some(i) = segments(
            ui,
            area(404. + x, 91. + y, 298., 44.),
            &["Click pill", "Hover to open"],
            prefs.hover_expand.into(),
        ) {
            prefs.hover_expand = i == 1;
        }
        let rows: [(&str, &str, &[&str], usize); 7] = [
            (
                "When focus changes",
                "Dock the manager when you switch apps.",
                &["Auto dock", "Stay open"],
                prefs.manual_dock.into(),
            ),
            (
                "When closing Orbit",
                "Auto dock keeps the sidebar visible. Open forms stay in the tray.",
                &["Keep running", "Quit"],
                prefs.quit_on_close.into(),
            ),
            (
                "Motion",
                "Follow Windows animation settings or reduce motion.",
                &["System", "Reduced"],
                prefs.reduce_motion.into(),
            ),
            (
                "Quota display",
                "Choose what the widget percentages mean.",
                &["Remaining", "Used"],
                usize::from(quota.mode == Mode::Used),
            ),
            (
                "Widget identity",
                "Replace email addresses with local account numbers.",
                &["Email", "Private"],
                prefs.private_widget.into(),
            ),
            (
                "Accounts per page",
                "The widget shrinks to fit the visible accounts.",
                &["1", "2", "3", "4", "5", "6"],
                prefs.page_size() - 1,
            ),
            (
                "Quota refresh",
                "Use 90 seconds when open and 5 minutes when compact.",
                &["Adaptive", "5 minutes"],
                prefs.slow_refresh.into(),
            ),
        ];
        for (i, (title, hint, choices, selected)) in rows.into_iter().enumerate() {
            let cy = 178. + y + i as f32 * 54.;
            if i == 0 || i == 3 {
                p.rect_filled(
                    area(
                        26. - x,
                        cy - 26.,
                        932. + 2. * x,
                        if i == 0 { 156. } else { 214. },
                    ),
                    22,
                    SURFACE,
                );
            } else {
                p.hline((46. - x)..=(938. + x), cy - 27., Stroke::new(1.0_f32, LINE));
            }
            text(&p, 48. - x, cy - 11., title, 15., WHITE);
            text(&p, 48. - x, cy + 12., hint, 13., GRAY);
            if let Some(value) =
                segments(ui, area(605. + x, cy - 22., 330., 44.), choices, selected)
            {
                let on = value == 1;
                match i {
                    0 => prefs.manual_dock = on,
                    1 => prefs.quit_on_close = on,
                    2 => prefs.reduce_motion = on,
                    3 => quota.select(if on { Mode::Used } else { Mode::Remaining }),
                    4 => prefs.private_widget = on,
                    5 => prefs.rows = value + 1,
                    6 => prefs.slow_refresh = on,
                    _ => unreachable!(),
                }
            }
        }
        if cfg!(windows) {
            text(&p, 48. - x, 540. + y, "Notifications", 15., WHITE);
            if let Some(i) = segments(
                ui,
                area(454. + x, 518. + y, 480., 44.),
                &["All alerts", "Quota", "Off"],
                usize::from(prefs.alerts.min(2)),
            ) {
                prefs.alerts = i as u8;
            }
        }
        text(&p, 48. - x, 592. + y, "Zoom", 15., WHITE);
        if let Some(i) = segments(
            ui,
            area(454. + x, 570. + y, 480., 44.),
            &["Auto", "85%", "100%", "115%", "130%"],
            usize::from(prefs.scale.min(4)),
        ) {
            prefs.scale = i as u8;
        }
        use crate::ui::locale::Language;
        text(&p, 48. - x, 644. + y, "Language", 15., WHITE);
        if let Some(i) = segments(
            ui,
            area(454. + x, 622. + y, 480., 44.),
            &["System", "English", "Bahasa Indonesia"],
            prefs.language as usize,
        ) {
            prefs.language = [Language::System, Language::English, Language::Indonesian][i];
            crate::ui::locale::apply(prefs.language);
        }
        if old != self.preferences() {
            self.settings_failed = !demo && self.settings.save().is_err();
            ui.ctx().request_repaint();
        }
        let failed = self.settings_failed || quota.failed;
        text(
            &p,
            42. - x,
            683. + y,
            if failed {
                "Could not save settings. Check Windows file permissions."
            } else if demo {
                "Demo preferences last until you close Orbit."
            } else {
                "Changes are saved on this device. Startup options can override these settings."
            },
            13.,
            if failed { RED } else { GRAY },
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_and_unknown_page_size() {
        let s: capacity::Settings =
            serde_json::from_str(r#"{"hidden":[true],"sort":1,"ready_only":true}"#).unwrap();
        assert_eq!(s.preferences.page_size(), 6);
        assert!(!s.preferences.quit_on_close);
        let p: Preferences = serde_json::from_str(r#"{"rows":999}"#).unwrap();
        assert_eq!(p.page_size(), 6);
    }
}
