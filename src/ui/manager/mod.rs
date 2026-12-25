mod calendar;
mod capacity;
mod connections;
mod controls;
mod editor;
pub(crate) mod grid;
mod picker;
use grid::Grid;
mod preferences;
mod profile_settings;
mod rows;
mod summary;
#[cfg(windows)]
mod tool_directory;
mod welcome;
use super::{logos::Logos, style::*};
use crate::billing::{self, Cycle, Status, Store, Subscription};
use chrono::{Local, NaiveDate};
pub(super) use controls::segments;
use controls::*;
use editor::Editor;
use egui::*;

pub const SIZE: Vec2 = vec2(984., 704.);
const BG: Color32 = Color32::BLACK;
const PAGE: usize = 6;

fn price_text(cents: u64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

#[derive(Clone)]
struct Entry {
    record: Subscription,
    slot: Option<usize>,
    index: Option<usize>,
    detected: Option<String>,
}
impl Entry {
    fn plan(&self) -> &str {
        if self.record.plan.trim().is_empty() {
            self.detected.as_deref().unwrap_or("Set plan")
        } else {
            &self.record.plan
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum SubFilter {
    #[default]
    All,
    Active,
    Trial,
    Paused,
    Cancelled,
}
#[derive(Default)]
pub struct Manager {
    pub connections: connections::Connections,
    #[cfg(windows)]
    directory: Option<tool_directory::Directory>,
    #[cfg(windows)]
    pub(crate) request_test: bool,
    #[cfg(windows)]
    pub(crate) delivery: Option<&'static str>,
    settings_open: bool,
    section: preferences::Section,
    widget_settings: bool,
    settings: capacity::Settings,
    states: Vec<capacity::State>,
    capacity_anchor: usize,
    settings_failed: bool,
    welcome: bool,
    store: Store,
    receipts: billing::receipts::Receipts,
    editor: Option<Editor>,
    search: String,
    anchor: usize,
    renewals: bool,
    filter: SubFilter,
    provider_filter: Option<String>,
    currency: String,
    currency_picker: Option<picker::Picker>,
}
impl Manager {
    #[cfg(windows)]
    pub fn editing(&self) -> bool {
        self.currency_picker.is_some()
            || self.settings_open
            || self.welcome
            || self.editor.is_some()
            || self.connections.editing()
    }
    pub fn new(demo: bool, names: &[String]) -> Self {
        let mut store = Store::open(demo);
        if demo {
            let today = Local::now().date_naive();
            for (i, name) in names.iter().enumerate() {
                let Some((provider, email)) = name.rsplit_once(' ') else {
                    continue;
                };
                store.items.push(Subscription {
                    provider: provider.into(),
                    email: email.into(),
                    anchor: today.checked_add_days(chrono::Days::new([2, 6, 12, 16, 20, 26][i])),
                    cents: Some([2500, 2500, 20000, 20000, 2000, 1999][i]),
                    ..Default::default()
                });
            }
        }
        Self {
            settings: capacity::Settings::load(demo),
            welcome: Self::first_launch(demo, &store, names),
            store,
            ..Default::default()
        }
    }
    pub(super) fn payment_status(
        &mut self,
        today: NaiveDate,
    ) -> Option<Vec<super::alerts::Reminder>> {
        if !self.receipts.refresh() {
            return None;
        }
        let days = self.preferences().renewal_days();
        let mut due = Vec::new();
        for s in &mut self.store.items {
            s.paid_until = None;
            s.paid_until = self.receipts.paid_until(s, today);
            if s.status == Status::Active
                && (s.ends.is_some() || s.cents.is_some_and(|c| c > 0))
                && let Some(date) = s.renewal(today)
            {
                let days_left = (date - today).num_days();
                if (0..=days).contains(&days_left) {
                    due.push(super::alerts::Reminder {
                        provider: s.provider.clone(),
                        days_left,
                        trial: s.ends.is_some(),
                    });
                }
            }
        }
        Some(due)
    }
    pub fn override_plan(&self, name: &str) -> Option<&str> {
        self.store
            .items
            .iter()
            .find(|s| s.matches(name) && !s.plan.is_empty())
            .map(|s| s.plan.as_str())
    }
    fn entries(&self, names: &[String], plans: &[Option<String>]) -> Vec<Entry> {
        let mut entries = Vec::with_capacity(names.len() + self.store.items.len());
        let by_name: std::collections::HashMap<_, _> = self
            .store
            .items
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name().to_ascii_lowercase(), i))
            .collect();
        let mut linked = vec![false; self.store.items.len()];
        for (slot, name) in names.iter().enumerate() {
            let Some((provider, email)) = name.rsplit_once(' ') else {
                continue;
            };
            let saved = by_name.get(&name.to_ascii_lowercase()).copied();
            if let Some(i) = saved {
                linked[i] = true;
            }
            let record = saved
                .map(|i| self.store.items[i].clone())
                .unwrap_or_else(|| Subscription {
                    provider: provider.into(),
                    email: email.into(),
                    ..Default::default()
                });
            entries.push(Entry {
                record,
                slot: Some(slot),
                index: saved,
                detected: plans[slot].clone(),
            });
        }

        for (i, s) in self.store.items.iter().enumerate() {
            if !linked[i] {
                entries.push(Entry {
                    record: s.clone(),
                    index: Some(i),
                    slot: None,
                    detected: None,
                })
            }
        }
        entries
    }

    fn new_subscription(&mut self) {
        self.new_for_provider("");
    }
    fn new_for_provider(&mut self, provider: &str) {
        self.editor = Some(Editor::new(Entry {
            record: Subscription {
                provider: provider.into(),
                started: Some(Local::now().date_naive()),
                ..Default::default()
            },
            slot: None,
            index: None,
            detected: None,
        }));
    }
    /// Returns true when the choice changed.
    fn provider_menu(&mut self, ui: &mut Ui, r: Rect, providers: &[String]) -> bool {
        let response = ui
            .interact(r, Id::new("provider-filter"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter();
        p.rect_filled(r, 22, FIELD);
        if response.has_focus() {
            p.rect_stroke(r, 22, Stroke::new(1.0_f32, MINT), StrokeKind::Inside);
        }
        let ink = if self.provider_filter.is_some() {
            MINT
        } else {
            WHITE
        };
        fit(
            p,
            r.left() + 14.,
            r.center().y,
            r.width() - 40.,
            self.provider_filter.as_deref().unwrap_or("All providers"),
            14.,
            ink,
        );
        let c = pos2(r.right() - 18., r.center().y);
        let stroke = Stroke::new(1.5_f32, GRAY);
        p.line_segment([c + vec2(-4., -2.), c + vec2(0., 2.)], stroke);
        p.line_segment([c + vec2(0., 2.), c + vec2(4., -2.)], stroke);
        let before = self.provider_filter.clone();
        egui::Popup::menu(&response).show(|ui| {
            ui.set_min_width(200.);
            egui::ScrollArea::vertical()
                .max_height(320.)
                .show(ui, |ui| {
                    let options = std::iter::once(None).chain(providers.iter().map(Some));
                    for option in options {
                        let title = option.map_or_else(
                            || crate::ui::locale::tr("All providers").into_owned(),
                            String::clone,
                        );
                        let selected = self.provider_filter.as_ref() == option;
                        let mark = if selected { "✔ " } else { "    " };
                        if ui.button(format!("{mark}{title}")).clicked() {
                            self.provider_filter = option.cloned();
                        }
                    }
                });
        });
        before != self.provider_filter
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        names: &[String],
        plans: &[Option<String>],
        logos: &Logos,
        demo: bool,
        quota: &mut super::quota::Preference,
    ) -> bool {
        let p = ui.painter().clone();
        let rect = if cfg!(all(not(windows), feature = "portable-ui")) {
            ui.max_rect()
        } else {
            ui.ctx().content_rect()
        };
        let maximized = ui.input(|i| i.viewport().maximized.unwrap_or_default());
        // Win32 layered windows pass clicks through zero-alpha pixels.
        // Only the four rounded corners need a nearly transparent hit surface.
        if !maximized {
            for center in [
                rect.left_top(),
                rect.right_top(),
                rect.left_bottom(),
                rect.right_bottom(),
            ] {
                p.rect_filled(
                    Rect::from_center_size(center, Vec2::splat(60.)).intersect(rect),
                    0,
                    Color32::from_black_alpha(1),
                );
            }
        }
        p.rect_filled(rect, if maximized { 0 } else { 30 }, BG);
        let x = rect.left();
        let y = rect.top();
        brand(&p, logos, x, y);
        let right = rect.right();
        for (i, title) in [
            "Minimize",
            if maximized { "Restore" } else { "Maximize" },
            self.preferences().close_title(),
        ]
        .iter()
        .enumerate()
        {
            let r = area(right - 164. + 48. * i as f32, y + 17., 44., 44.);
            let c = r.center();
            let response = ui
                .interact(r, Id::new(("window", i)), Sense::click())
                .on_hover_text(crate::ui::locale::tr(title).into_owned());
            let active = response.hovered() || response.has_focus();
            p.circle_filled(
                c,
                19.,
                if active {
                    if i == 2 { RED } else { Color32::from_gray(60) }
                } else {
                    FIELD
                },
            );
            let stroke = Stroke::new(1.5_f32, WHITE);
            match i {
                0 => {
                    p.line_segment([c - vec2(6., 0.), c + vec2(6., 0.)], stroke);
                }
                1 => {
                    let d = if maximized {
                        vec2(1.5, -1.5)
                    } else {
                        Vec2::ZERO
                    };
                    let r = Rect::from_center_size(c + d, Vec2::splat(12.));
                    p.rect_stroke(r, 2, stroke, StrokeKind::Middle);
                    if maximized {
                        p.rect(r.translate(-2. * d), 2, FIELD, stroke, StrokeKind::Middle);
                    }
                }
                _ => {
                    for dy in [-5., 5.] {
                        let d = vec2(5., dy);
                        p.line_segment([c - d, c + d], stroke);
                    }
                }
            }
            if response.clicked() {
                ui.ctx().send_viewport_cmd(match i {
                    0 => ViewportCommand::Minimized(true),
                    1 => ViewportCommand::Maximized(!maximized),
                    _ => ViewportCommand::Close,
                });
            }
        }
        if self.welcome {
            self.welcome(ui, logos, demo);
            return false;
        }
        if demo {
            text(&p, x + 139., y + 39., "Demo", 12., GOLD);
        }
        if let Some(picker) = &mut self.currency_picker {
            if let Some(choice) = picker.show(ui, logos) {
                if let Some(code) = choice {
                    self.currency = code;
                }
                self.currency_picker = None;
                ui.ctx().request_repaint();
            }
            return false;
        }
        if let Some(editor) = &mut self.editor {
            if editor.show(
                ui,
                &mut self.store,
                names,
                logos,
                !demo && !self.connections.passive,
            ) {
                self.editor = None;
            }
            return false;
        }
        let compact_nav = !cfg!(windows) && !demo;
        if let Some(index) = segments(
            ui,
            area(213. + (-rect.left()).clamp(0., 56.), y + 17., 446., 44.),
            if compact_nav {
                &["Plans", "Renewals", "Settings"]
            } else {
                &["Plans", "Renewals", "Accounts", "Settings"]
            },
            if self.connections.active {
                2
            } else if self.settings_open {
                if compact_nav { 2 } else { 3 }
            } else {
                usize::from(self.renewals)
            },
        ) {
            self.connections.active = !compact_nav && index == 2;
            self.settings_open = index == if compact_nav { 2 } else { 3 };
            self.widget_settings = false;
            #[cfg(windows)]
            {
                self.directory = None;
            }
            self.renewals = index == 1;
            self.filter = SubFilter::All;
            self.provider_filter = None;
            self.anchor = 0;
        }
        if (cfg!(windows) || demo)
            && button(
                ui,
                area(right - 306., y + 17., 132., 44.),
                "Open widget",
                FIELD,
                WHITE,
            )
        {
            return true;
        }
        if self.settings_open {
            #[cfg(windows)]
            if let Some(dir) = &mut self.directory {
                match dir.show(ui, logos, demo || self.connections.passive) {
                    tool_directory::Action::Stay => {}
                    tool_directory::Action::Back => self.directory = None,
                    tool_directory::Action::Track(name) => {
                        self.directory = None;
                        self.settings_open = false;
                        self.renewals = false;
                        self.new_for_provider(name);
                    }
                }
                return false;
            }
            if self.widget_settings {
                self.capacity_view(ui, names, plans, demo, logos);
            } else {
                self.preferences_view(ui, quota, demo, logos);
            }
            return false;
        }
        if self.connections.active {
            self.connections.show(ui, names, logos, demo);
            #[cfg(windows)]
            if std::mem::take(&mut self.connections.more_tools) {
                self.connections.active = false;
                self.settings_open = true;
                self.section = preferences::Section::Profiles;
                self.directory = Some(tool_directory::Directory::scan(ui.ctx()));
            }
            if std::mem::take(&mut self.connections.add_subscription) {
                self.connections.active = false;
                self.new_subscription();
            }
            return false;
        }
        let g = Grid::subscriptions(ui.ctx().content_rect().size());
        let today = Local::now().date_naive();
        let mut entries = self.entries(names, plans);
        self.summary(ui, &entries, today, !demo && !self.connections.passive);
        let p = ui.painter().clone();
        if let Some(error) = &self.store.error {
            fit(
                &p,
                34. - g.x,
                221. + g.top,
                900. + 2. * g.x,
                error,
                13.,
                RED,
            );
        }
        let mut providers: Vec<String> = entries
            .iter()
            .map(|e| crate::catalog::canonical(&e.record.provider).to_string())
            .collect();
        providers.sort_unstable();
        providers.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        if self
            .provider_filter
            .as_ref()
            .is_some_and(|p| !providers.iter().any(|x| x.eq_ignore_ascii_case(p)))
        {
            self.provider_filter = None;
        }
        if input(
            ui,
            area(26. - g.x, 237. + g.top, 184. + g.x * 0.5, 44.),
            "Search",
            &mut self.search,
            "Provider, email, plan…",
        ) {
            self.anchor = 0;
        }
        if self.provider_menu(
            ui,
            area(218. - g.x * 0.5, 237. + g.top, 134. + g.x * 0.5, 44.),
            &providers,
        ) {
            self.anchor = 0;
        }
        if !self.renewals {
            let filters = [
                SubFilter::All,
                SubFilter::Active,
                SubFilter::Trial,
                SubFilter::Paused,
                SubFilter::Cancelled,
            ];
            let picked = filters.iter().position(|v| *v == self.filter).unwrap_or(0);
            if let Some(i) = segments(
                ui,
                area(360., 237. + g.top, 390. + g.x, 44.),
                &["All", "Active", "Trial", "Paused", "Cancelled"],
                picked,
            ) {
                self.filter = filters[i];
                self.anchor = 0;
            }
        } else {
            text(
                &p,
                379.,
                262. + g.top,
                "Upcoming charges by date",
                14.,
                GRAY,
            );
        }
        if button(
            ui,
            area(765. + g.x, 237. + g.top, 193., 44.),
            "Add subscription",
            MINT,
            BG,
        ) {
            self.new_subscription();
        }
        let query = self.search.trim().to_lowercase();
        entries.retain(|e| {
            let status_ok = match self.filter {
                SubFilter::All => true,
                SubFilter::Active => e.record.status == Status::Active,
                SubFilter::Trial => e.record.ends.is_some(),
                SubFilter::Paused => e.record.status == Status::Paused,
                SubFilter::Cancelled => e.record.status == Status::Cancelled,
            };
            let provider_ok = self.provider_filter.as_deref().is_none_or(|p| {
                crate::catalog::canonical(&e.record.provider).eq_ignore_ascii_case(p)
            });
            let query_ok = query.is_empty()
                || format!(
                    "{} {} {} {} {}",
                    e.record.name(),
                    e.plan(),
                    e.record.notes,
                    e.record.currency,
                    if e.record.ends.is_some() { "trial" } else { "" }
                )
                .to_lowercase()
                .contains(&query);
            status_ok && provider_ok && query_ok
        });
        if self.renewals {
            entries.retain(|e| e.record.renewal(today).is_some());
            entries.sort_by_key(|e| e.record.renewal(today));
        }
        for (x, s) in [
            (38. - g.x, "Account"),
            (g.plan(), "Plan"),
            (g.price(), "Price"),
            (g.renewal(), "Next renewal"),
            (g.status(), "Status"),
        ] {
            text(&p, x, 309. + g.top, s, 13., GRAY);
        }
        let pages = entries.len().div_ceil(g.rows).max(1);
        let page = g.page(&mut self.anchor, entries.len());
        p.rect_filled(
            area(24. - g.x, 328. + g.top, 936. + 2. * g.x, 314. + g.height()),
            22,
            SURFACE,
        );
        if entries.is_empty() {
            label(
                &p,
                492.,
                485. + (g.top + g.bottom) * 0.5,
                Align2::CENTER_CENTER,
                if !query.is_empty() {
                    "No results. Clear the search or try another name."
                } else if self.store.items.is_empty()
                    && !names.iter().any(|name| name.contains(' '))
                {
                    if cfg!(windows) && !self.connections.passive {
                        "Add a subscription or link an account to get started."
                    } else {
                        "Add a subscription to track expenses and renewals."
                    }
                } else if self.renewals {
                    "No upcoming renewals. Add a billing date to an active subscription."
                } else {
                    "No matching subscriptions. Clear the search or choose All."
                },
                15.,
                GRAY,
            );
        }
        self.draw_rows(ui, &entries, logos, today, g, page * g.rows);

        text(
            &p,
            36. - g.x,
            671. + g.bottom,
            format!(
                "{} subscription{}",
                entries.len(),
                if entries.len() == 1 { "" } else { "s" }
            ),
            13.,
            GRAY,
        );
        if pages > 1 {
            if button(
                ui,
                area(759. + g.x, 649. + g.bottom, 44., 44.),
                "‹",
                FIELD,
                WHITE,
            ) {
                self.anchor = page.saturating_sub(1) * g.rows;
            }
            label(
                &p,
                855.5 + g.x,
                671. + g.bottom,
                Align2::CENTER_CENTER,
                format!("{} / {}", page + 1, pages),
                13.,
                WHITE,
            );
            if button(
                ui,
                area(908. + g.x, 649. + g.bottom, 44., 44.),
                "›",
                FIELD,
                WHITE,
            ) {
                self.anchor = (page + 1).min(pages - 1) * g.rows;
            }
        } else if !entries.is_empty() {
            label(
                &p,
                SIZE.x - (36. - g.x),
                671. + g.bottom,
                Align2::RIGHT_CENTER,
                "Select a row to edit details",
                13.,
                GRAY,
            );
        }
        false
    }
}
