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
    pub adaptive_refresh: bool,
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
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    #[default]
    General,
    Widget,
    Usage,
    Profiles,
}
impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Widget => "Widget",
            Self::Usage => "Usage and alerts",
            Self::Profiles => "CLI profiles",
        }
    }
}

fn section_icon(p: &Painter, c: Pos2, section: Section, color: Color32) {
    let stroke = Stroke::new(1.65_f32, color);
    let line = |a, b| p.line_segment([c + a, c + b], stroke);
    match section {
        Section::General => {
            for (y, x) in [(-5., -3.), (5., 3.)] {
                line(vec2(-9., y), vec2(x - 3., y));
                line(vec2(x + 3., y), vec2(9., y));
                p.circle_stroke(c + vec2(x, y), 2.8, stroke);
            }
        }
        Section::Widget => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(20., 16.)),
                4,
                stroke,
                StrokeKind::Inside,
            );
            line(vec2(3., -7.), vec2(3., 7.));
        }
        Section::Usage => {
            for (x, y) in [(-7., 1.), (0., -7.), (7., -3.)] {
                line(vec2(x, 7.), vec2(x, y));
            }
        }
        Section::Profiles => {
            line(vec2(-8., -6.), vec2(-2., 0.));
            line(vec2(-2., 0.), vec2(-8., 6.));
            line(vec2(1., 6.), vec2(9., 6.));
        }
    }
}

impl Manager {
    pub fn preferences(&self) -> Preferences {
        self.settings.preferences
    }
    pub(super) fn preferences_view(
        &mut self,
        ui: &mut Ui,
        quota: &mut Preference,
        demo: bool,
        logos: &Logos,
        account_count: usize,
    ) {
        use crate::ui::locale::Language;
        use Section::*;
        let p = ui.painter().clone();
        let desktop = cfg!(windows) || demo;
        let extra = (ui.ctx().content_rect().size() - SIZE).max(Vec2::ZERO);
        let dx = (extra.x * 0.5).min(110.);
        let dy = (extra.y * 0.5).min(72.);
        let left = 30. - dx;
        let right = 954. + dx;
        let top = 112. - dy;
        let start = if desktop { 280. - dx } else { left + 88. };
        let end = if desktop { right } else { right - 88. };
        let pitch = 84. + dy * 0.22;
        let first = top + 98.;
        if desktop {
            text(&p, left + 8., top, "Settings", 27., WHITE);
            for (i, section) in [General, Widget, Usage, Profiles].into_iter().enumerate() {
                let r = area(left, top + 49. + i as f32 * 56., 224., 48.);
                let selected = self.section == section;
                let b = ui
                    .interact(r, Id::new(("settings section", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if selected || b.hovered() {
                    p.rect_filled(
                        r,
                        14,
                        if selected {
                            Color32::from_rgb(20, 44, 40)
                        } else {
                            SURFACE
                        },
                    );
                }
                if b.has_focus() {
                    p.rect_stroke(r, 14, Stroke::new(1.0_f32, MINT), StrokeKind::Inside);
                }
                let ink = if selected {
                    MINT
                } else if b.hovered() {
                    WHITE
                } else {
                    GRAY
                };
                section_icon(&p, r.left_center() + vec2(26., 0.), section, ink);
                text(&p, r.left() + 49., r.center().y, section.title(), 15., ink);
                if b.clicked() {
                    self.section = section;
                    ui.ctx().request_repaint();
                    if section == Profiles && !demo && self.cli_status.pending.is_none() {
                        self.cli_status.scan(ui.ctx());
                    }
                }
            }
        }
        text(
            &p,
            start + 6.,
            top,
            if desktop {
                self.section.title()
            } else {
                "Settings"
            },
            25.,
            WHITE,
        );
        let old = self.preferences();
        let prefs = &mut self.settings.preferences;
        let count = match self.section {
            General if !desktop => 2,
            General | Widget => 5,
            Usage => 3,
            Profiles => 3,
        };
        let card = area(start, first - pitch / 2., end - start, pitch * count as f32);
        p.rect_filled(card, 22, SURFACE);
        for i in 1..count {
            p.hline(
                start + 22. ..=end - 22.,
                card.top() + pitch * i as f32,
                Stroke::new(1.0_f32, LINE),
            );
        }
        let mut choice = |i: usize, title: &str, values: &[&str], selected: usize| {
            let cy = first + pitch * i as f32;
            text(&p, start + 22., cy, title, 15., WHITE);
            let w = if values.len() == 2 { 300. } else { 390. };
            ui.push_id((self.section.title(), i), |ui| {
                segments(ui, area(end - 20. - w, cy - 22., w, 44.), values, selected)
            })
            .inner
        };
        match self.section {
            General => {
                if let Some(i) = choice(
                    0,
                    "Language",
                    &["System", "English", "Indonesian"],
                    prefs.language as usize,
                ) {
                    prefs.language = [Language::System, Language::English, Language::Indonesian][i];
                    crate::ui::locale::apply(prefs.language);
                }
                if let Some(i) = choice(
                    1,
                    "Zoom",
                    &["Auto", "85%", "100%", "115%", "130%"],
                    prefs.scale.min(4) as usize,
                ) {
                    prefs.scale = i as u8;
                }
                if desktop {
                    if let Some(i) = choice(
                        2,
                        "Motion",
                        &["System", "Reduced"],
                        prefs.reduce_motion.into(),
                    ) {
                        prefs.reduce_motion = i == 1;
                    }
                    if let Some(i) = choice(
                        3,
                        "When focus changes",
                        &["Auto dock", "Stay open"],
                        prefs.manual_dock.into(),
                    ) {
                        prefs.manual_dock = i == 1;
                    }
                    if let Some(i) = choice(
                        4,
                        "When closing Orbit",
                        &["Keep running", "Quit"],
                        prefs.quit_on_close.into(),
                    ) {
                        prefs.quit_on_close = i == 1;
                    }
                    text(
                        &p,
                        start + 7.,
                        card.bottom() + 28.,
                        if prefs.quit_on_close {
                            "Closing Orbit stops background updates."
                        } else if prefs.manual_dock {
                            "Close Orbit to keep it running in the tray."
                        } else {
                            "Closing docks Orbit. Open forms stay in the tray."
                        },
                        14.,
                        GRAY,
                    );
                }
            }
            Widget => {
                if let Some(i) = choice(
                    0,
                    "Open widget",
                    &["Click pill", "Hover to open"],
                    prefs.hover_expand.into(),
                ) {
                    prefs.hover_expand = i == 1;
                }
                if let Some(i) = choice(
                    1,
                    "Quota display",
                    &["Remaining", "Used"],
                    usize::from(quota.mode == Mode::Used),
                ) {
                    quota.select(if i == 1 { Mode::Used } else { Mode::Remaining });
                }
                if let Some(i) = choice(
                    2,
                    "Widget identity",
                    &["Email", "Private"],
                    prefs.private_widget.into(),
                ) {
                    prefs.private_widget = i == 1;
                }
                if let Some(i) = choice(
                    3,
                    "Accounts per page",
                    &["1", "2", "3", "4", "5", "6"],
                    prefs.page_size() - 1,
                ) {
                    prefs.rows = i + 1;
                }
                let cy = first + 4. * pitch;
                text(&p, start + 22., cy, "Widget accounts", 15., WHITE);
                if button(
                    ui,
                    area(end - 202., cy - 22., 182., 44.),
                    "Visibility and order",
                    FIELD,
                    MINT,
                ) {
                    self.widget_settings = true;
                }
                text(
                    &p,
                    start + 7.,
                    card.bottom() + 28.,
                    "Private hides account emails in the widget.",
                    14.,
                    GRAY,
                );
            }
            Usage => {
                if let Some(i) = choice(
                    0,
                    "Quota refresh",
                    &["30 seconds", "Adaptive", "5 minutes"],
                    if prefs.slow_refresh {
                        2
                    } else {
                        prefs.adaptive_refresh.into()
                    },
                ) {
                    prefs.slow_refresh = i == 2;
                    prefs.adaptive_refresh = i == 1;
                }
                if let Some(i) = choice(
                    1,
                    "Notifications",
                    &["All alerts", "Quota", "Off"],
                    prefs.alerts.min(2) as usize,
                ) {
                    prefs.alerts = i as u8;
                }
                let cy = first + 2. * pitch;
                text(
                    &p,
                    start + 22.,
                    cy - 12.,
                    if prefs.slow_refresh {
                        "5 minutes"
                    } else if prefs.adaptive_refresh {
                        "Adaptive"
                    } else {
                        "30 seconds"
                    },
                    15.,
                    MINT,
                );
                text(
                    &p,
                    start + 22.,
                    cy + 13.,
                    if prefs.slow_refresh {
                        "Check every five minutes in both views."
                    } else if prefs.adaptive_refresh {
                        "90 seconds when open, 5 minutes when compact. Claude uses 5 minutes."
                    } else {
                        "Claude checks run at most every 5 minutes. Other providers use 30 seconds."
                    },
                    14.,
                    GRAY,
                );
                text(
                    &p,
                    start + 7.,
                    card.bottom() + 28.,
                    match prefs.alerts {
                        1 => "Get alerts when quota runs out or returns.",
                        2 => "Desktop notifications are off.",
                        _ => "Get quota alerts and reminders for renewals due today or tomorrow.",
                    },
                    14.,
                    GRAY,
                );
            }
            Profiles => {
                self.profile_settings(ui, logos, demo, account_count, card);
            }
        }
        if old != self.preferences() {
            self.settings_failed = !demo && self.settings.save().is_err();
            ui.ctx().request_repaint();
        }
        if self.settings_failed || quota.failed {
            text(
                &p,
                start + 6.,
                666. + dy,
                "Could not save settings. Check Windows file permissions.",
                14.,
                RED,
            );
        } else if demo {
            text(
                &p,
                start + 6.,
                666. + dy,
                "Demo preferences last until you close Orbit.",
                13.,
                GRAY,
            );
        }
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
