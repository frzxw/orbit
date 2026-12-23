//! User choices are separate from process flags and OS accessibility policy.
use super::*;
use crate::ui::quota::{Mode, Preference};
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct Preferences {
    scale: u8,
    pub alerts: u8,
    pub silent: bool,
    pub quota_events: u8,
    pub low: u8,
    pub renewal_notice: u8,
    pub connection_notifications: bool,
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
    pub fn renewal_days(self) -> i64 {
        match self.renewal_notice {
            1 => 0,
            2 => 3,
            3 => 7,
            _ => 1,
        }
    }
    pub fn low_percent(self) -> u8 {
        [0, 10, 20, 30][self.low.min(3) as usize]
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
    Notifications,
    Profiles,
}
impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Widget => "Widget",
            Self::Usage => "Usage",
            Self::Notifications => "Notifications",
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
        Section::Notifications => {
            p.add(Shape::line(
                vec![
                    c + vec2(-9., 5.),
                    c + vec2(-7., 1.),
                    c + vec2(-6., -5.),
                    c + vec2(-4., -8.),
                    c + vec2(0., -9.),
                    c + vec2(4., -8.),
                    c + vec2(6., -5.),
                    c + vec2(7., 1.),
                    c + vec2(9., 5.),
                    c + vec2(-9., 5.),
                ],
                stroke,
            ));
            line(vec2(-2., 9.), vec2(2., 9.));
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
        let pitch = if self.section == Notifications {
            72.
        } else {
            84.
        } + dy * 0.22;
        let first = top + 98.;
        if desktop {
            text(&p, left + 8., top, "Settings", 27., WHITE);
            for (i, section) in [General, Widget, Usage, Notifications, Profiles]
                .into_iter()
                .enumerate()
            {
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
            Usage => 2,
            Notifications => 5,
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
                let cy = first + pitch;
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
                fit(
                    &p,
                    start + 7.,
                    card.bottom() + 28.,
                    end - start - 14.,
                    "Claude uses newer local readings during provider cooldowns.",
                    14.,
                    GRAY,
                );
            }
            Notifications => {
                if let Some(i) = choice(
                    0,
                    "Desktop",
                    &["Sound", "Silent", "Off"],
                    if prefs.alerts >= 2 {
                        2
                    } else {
                        prefs.silent.into()
                    },
                ) {
                    if prefs.alerts == 1 {
                        prefs.renewal_notice = 4;
                    }
                    if i == 2 {
                        prefs.alerts = 2;
                    } else {
                        prefs.alerts = if prefs.renewal_notice == 4 { 1 } else { 0 };
                        prefs.silent = i == 1;
                    }
                }
                if let Some(i) = choice(
                    1,
                    "Quota events",
                    &["Both", "Reset", "Empty", "Off"],
                    prefs.quota_events.min(3) as usize,
                ) {
                    prefs.quota_events = i as u8;
                }
                if let Some(i) = choice(
                    2,
                    "Low quota",
                    &["Off", "10%", "20%", "30%"],
                    prefs.low.min(3) as usize,
                ) {
                    prefs.low = i as u8;
                }
                if let Some(i) = choice(
                    3,
                    "Renewals",
                    &["Today", "1d", "3d", "7d", "Off"],
                    if prefs.alerts == 1 {
                        4
                    } else {
                        [1, 0, 2, 3, 4][prefs.renewal_notice.min(4) as usize]
                    },
                ) {
                    prefs.renewal_notice = [1, 0, 2, 3, 4][i];
                    if prefs.alerts < 2 {
                        prefs.alerts = u8::from(i == 4);
                    }
                }
                if let Some(i) = choice(
                    4,
                    "Sign-in issues",
                    &["Off", "On"],
                    prefs.connection_notifications.into(),
                ) {
                    prefs.connection_notifications = i == 1;
                }
                #[cfg(windows)]
                {
                    if button(
                        ui,
                        area(end - 180., top - 22., 180., 44.),
                        "Send test",
                        FIELD,
                        MINT,
                    ) {
                        self.request_test = true;
                        self.delivery = None;
                    }
                    if button(
                        ui,
                        area(end - 370., top - 22., 178., 44.),
                        "Windows settings",
                        FIELD,
                        WHITE,
                    ) {
                        super::profile_settings::setup_guide("ms-settings:notifications");
                    }
                    let sample = crate::ui::alerts::Notification::test();
                    let y = card.bottom() + 54.;
                    p.rect_filled(area(start, y - 39., end - start, 78.), 20, SURFACE);
                    logos.orbit(&p, pos2(start + 38., y), 34.);
                    text(
                        &p,
                        start + 76.,
                        y - 12.,
                        format!("Orbit  ·  {}", crate::ui::locale::tr(sample.title)),
                        16.,
                        WHITE,
                    );
                    fit(
                        &p,
                        start + 76.,
                        y + 12.,
                        end - start - 100.,
                        &sample.body,
                        14.,
                        GRAY,
                    );
                    let status = self.delivery.unwrap_or(if prefs.alerts >= 2 {
                        "Notifications are off. You can still send a test."
                    } else {
                        "Windows may silence notifications during Do not disturb."
                    });
                    fit(
                        &p,
                        start + 6.,
                        y + 63.,
                        end - start - 10.,
                        status,
                        14.,
                        match self.delivery {
                            Some("Windows displayed the test notification.") => MINT,
                            Some("Delivery failed. Check the Orbit tray icon and try again.") => {
                                RED
                            }
                            _ => GRAY,
                        },
                    );
                }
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
