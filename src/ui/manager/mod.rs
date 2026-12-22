mod calendar;
mod connections;
mod controls;
mod editor;
mod picker;
mod rows;
mod summary;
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
#[derive(Clone)]
struct Entry {
    record: Subscription,
    slot: Option<usize>,
    index: Option<usize>,
    detected: Option<String>,
}
impl Entry {
    fn plan(&self) -> &str {
        if self.record.plan.is_empty() {
            self.detected.as_deref().unwrap_or("Set plan")
        } else {
            &self.record.plan
        }
    }
}
#[derive(Default)]
pub struct Manager {
    pub connections: connections::Connections,
    store: Store,
    editor: Option<Editor>,
    search: String,
    page: usize,
    renewals: bool,
    filter: Option<Status>,
    currency: String,
}
impl Manager {
    #[cfg(windows)]
    pub fn editing(&self) -> bool {
        self.editor.is_some() || self.connections.editing()
    }
    pub fn new(demo: bool, names: &[String; 6]) -> Self {
        let mut store = Store::open(demo);
        if demo {
            let today = Local::now().date_naive();
            for (i, name) in names.iter().enumerate() {
                let Some((provider, email)) = name.split_once(' ') else {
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
            store,
            ..Default::default()
        }
    }
    pub fn override_plan(&self, name: &str) -> Option<&str> {
        self.store
            .items
            .iter()
            .find(|s| s.matches(name) && !s.plan.is_empty())
            .map(|s| s.plan.as_str())
    }
    fn entries(&self, names: &[String; 6], plans: &[Option<String>; 6]) -> Vec<Entry> {
        let mut entries = Vec::new();
        for (slot, name) in names.iter().enumerate() {
            let Some((provider, email)) = name.split_once(' ') else {
                continue;
            };
            let saved = self.store.items.iter().position(|s| s.matches(name));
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
        let linked = entries.len();
        for (i, s) in self.store.items.iter().enumerate() {
            if !entries[..linked].iter().any(|e| e.index == Some(i)) {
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

    pub fn show(
        &mut self,
        ui: &mut Ui,
        names: &[String; 6],
        plans: &[Option<String>; 6],
        logos: &Logos,
        demo: bool,
    ) -> bool {
        let p = ui.painter().clone();
        p.rect_filled(area(0., 0., SIZE.x, SIZE.y), 30, BG);
        brand(&p, logos);

        if demo {
            text(&p, 139., 39., "Demo", 12., GOLD);
        }
        if let Some(editor) = &mut self.editor {
            if editor.show(ui, &mut self.store, names) {
                self.editor = None;
            }
            return false;
        }
        if let Some(index) = segments(
            ui,
            area(226., 17., 446., 44.),
            &["Subscriptions", "Renewals", "Accounts"],
            if self.connections.active {
                2
            } else {
                usize::from(self.renewals)
            },
        ) {
            self.connections.active = index == 2;
            self.renewals = index == 1;
            self.filter = None;
            self.page = 0;
        }
        if button(ui, area(710., 17., 136., 44.), "Quota widget", FIELD, WHITE) {
            return true;
        }
        if button(ui, area(858., 17., 44., 44.), "−", FIELD, WHITE) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if button(ui, area(908., 17., 44., 44.), "×", FIELD, WHITE) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        if self.connections.active {
            self.connections.show(ui, names, logos, demo);
            return false;
        }
        let today = Local::now().date_naive();
        let mut entries = self.entries(names, plans);
        self.summary(ui, &entries, today);
        let p = ui.painter().clone();
        if let Some(error) = &self.store.error {
            fit(&p, 34., 221., 900., error, 13., RED);
        }
        if input(
            ui,
            area(26., 237., 319., 44.),
            "Search",
            &mut self.search,
            "Search provider, email or plan",
        ) {
            self.page = 0;
        }
        if !self.renewals {
            let statuses = [
                None,
                Some(Status::Active),
                Some(Status::Paused),
                Some(Status::Cancelled),
            ];
            let picked = statuses.iter().position(|v| *v == self.filter).unwrap_or(0);
            if let Some(i) = segments(
                ui,
                area(360., 237., 390., 44.),
                &["All", "Active", "Paused", "Cancelled"],
                picked,
            ) {
                self.filter = statuses[i];
                self.page = 0;
            }
        } else {
            text(&p, 379., 262., "Upcoming charges by date", 14., GRAY);
        }
        if button(
            ui,
            area(765., 237., 193., 44.),
            "+  Add subscription",
            MINT,
            BG,
        ) {
            self.editor = Some(Editor::new(Entry {
                record: Subscription {
                    started: Some(today),
                    ..Default::default()
                },
                slot: None,
                index: None,
                detected: None,
            }));
        }
        let query = self.search.trim().to_lowercase();
        entries.retain(|e| {
            self.filter.is_none_or(|s| e.record.status == s)
                && (query.is_empty()
                    || format!("{} {}", e.record.name(), e.plan())
                        .to_lowercase()
                        .contains(&query))
        });
        if self.renewals {
            entries.retain(|e| e.record.renewal(today).is_some());
            entries.sort_by_key(|e| e.record.renewal(today));
        }
        for (x, s) in [
            (38., "Account"),
            (388., "Plan"),
            (535., "Price"),
            (682., "Next renewal"),
            (835., "Status"),
        ] {
            text(&p, x, 309., s, 13., GRAY);
        }
        let pages = entries.len().div_ceil(PAGE).max(1);
        self.page = self.page.min(pages - 1);
        if entries.is_empty() {
            label(
                &p,
                492.,
                470.,
                Align2::CENTER_CENTER,
                if self.renewals {
                    "No upcoming renewals. Add a billing date to an active subscription."
                } else {
                    "No subscriptions found."
                },
                15.,
                GRAY,
            );
        }
        if !entries.is_empty() {
            p.rect_filled(area(24., 328., 936., 314.), 22, SURFACE);
        }
        self.draw_rows(ui, &entries, logos, today);

        text(
            &p,
            36.,
            671.,
            format!(
                "{} subscription{}",
                entries.len(),
                if entries.len() == 1 { "" } else { "s" }
            ),
            13.,
            GRAY,
        );
        if pages > 1 {
            if button(ui, area(759., 649., 44., 44.), "‹", FIELD, WHITE) {
                self.page = self.page.saturating_sub(1);
            }
            text(
                &p,
                817.,
                671.,
                format!("{} / {}", self.page + 1, pages),
                13.,
                WHITE,
            );
            if button(ui, area(908., 649., 44., 44.), "›", FIELD, WHITE) {
                self.page = (self.page + 1).min(pages - 1);
            }
        } else {
            text(&p, 745., 671., "Select a row to edit details", 13., GRAY);
        }
        false
    }
}
