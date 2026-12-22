use super::*;
use crate::data::Reading;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Default, Serialize, Deserialize, PartialEq, Clone)]
#[serde(default)]
pub(crate) struct Settings {
    pub(super) preferences: preferences::Preferences,
    hidden: Vec<bool>,
    sort: usize,
    reserve: usize,
    ready_only: bool,
}
#[derive(Clone, Copy, Default)]
pub(crate) struct State {
    left: Option<u8>,
    reset: Option<i64>,
    tier: u8,
    live: bool,
    complete: bool,
}
fn tier(plan: &str) -> u8 {
    match plan.to_ascii_lowercase().as_str() {
        "enterprise" | "pro 500" | "google ai ultra 20x" | "max 20x" => 6,
        "pro 200" | "business premium" | "google ai ultra 5x" | "max 5x" => 5,
        "pro 100" | "business" | "business standard" | "team premium" => 4,
        "plus" | "pro" | "team" | "google ai pro" => 3,
        "go" | "google ai plus" => 2,
        "free" => 1,
        _ => 0,
    }
}
impl State {
    fn from(row: Reading, live: bool, plan: &str) -> Self {
        let limits = row.unwrap_or_default();
        let left = limits.iter().flatten().map(|q| q.left).min();
        let reset = limits
            .iter()
            .flatten()
            .filter(|q| Some(q.left) == left)
            .filter_map(|q| q.reset)
            .max();
        Self {
            left,
            reset,
            tier: tier(plan),
            live,
            complete: limits.iter().all(Option::is_some),
        }
    }
    fn ready(self, floor: u8) -> bool {
        self.live && self.complete && self.left.is_some_and(|v| v > floor)
    }
}
const RESERVES: [u8; 4] = [0, 10, 20, 30];
fn path() -> Option<PathBuf> {
    Some(crate::local::data()?.join("Orbit/sidebar.json"))
}
impl Settings {
    pub(super) fn load(demo: bool) -> Self {
        if demo {
            return Self::default();
        }
        let mut s: Self = path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        s.sort = s.sort.min(2);
        s.reserve = s.reserve.min(3);
        s
    }
    pub(super) fn save(&self) -> std::io::Result<()> {
        let file = path().ok_or(std::io::ErrorKind::NotFound)?;
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let temp = file.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, serde_json::to_vec(self)?)?;
        fs::rename(temp, file)
    }
    fn order(&self, states: &[State]) -> Vec<usize> {
        let mut order: Vec<_> = (0..states.len()).collect();
        if self.sort != 2 {
            order.sort_unstable_by_key(|&i| {
                let s = states[i];
                let left = s.left.unwrap_or_default();
                let class = if s.ready(RESERVES[self.reserve]) {
                    4
                } else if left == 0 {
                    0
                } else if !s.live {
                    1
                } else if !s.complete {
                    2
                } else {
                    3
                };
                let (a, b) = if self.sort == 1 {
                    (left, s.tier)
                } else {
                    (s.tier, left)
                };
                (std::cmp::Reverse((class, a, b)), i)
            });
        }
        order
    }
    fn visible(&self, i: usize, s: State) -> bool {
        !self.hidden.get(i).copied().unwrap_or(false)
            && (!self.ready_only || s.ready(RESERVES[self.reserve]))
    }
}
impl Manager {
    pub(crate) fn readings(
        &mut self,
        names: &[String],
        plans: &[Option<String>],
        rows: &[Reading],
        live: &[bool],
    ) {
        self.states.clear();
        self.states.reserve(names.len());
        let overrides: std::collections::HashMap<_, _> = self
            .store
            .items
            .iter()
            .filter(|s| !s.plan.is_empty())
            .map(|s| (s.name().to_ascii_lowercase(), s.plan.as_str()))
            .collect();
        for i in 0..names.len() {
            self.states.push(State::from(
                rows[i],
                live[i],
                overrides
                    .get(&names[i].to_ascii_lowercase())
                    .copied()
                    .or(plans[i].as_deref())
                    .unwrap_or_default(),
            ));
        }
    }
    pub(crate) fn removed(&mut self, index: usize, demo: bool) {
        if index < self.settings.hidden.len() {
            self.settings.hidden.remove(index);
            self.settings_failed = !demo && self.settings.save().is_err();
        }
    }
    pub(crate) fn visible_count(&self) -> usize {
        self.states
            .iter()
            .enumerate()
            .filter(|(i, s)| self.settings.visible(*i, **s))
            .count()
    }
    pub(crate) fn sidebar(&self) -> impl Iterator<Item = usize> + '_ {
        self.settings
            .order(&self.states)
            .into_iter()
            .filter(|&i| self.settings.visible(i, self.states[i]))
    }
    pub(super) fn capacity_view(
        &mut self,
        ui: &mut Ui,
        names: &[String],
        plans: &[Option<String>],
        demo: bool,
        logos: &Logos,
    ) {
        let p = ui.painter().clone();
        let g = Grid::new(ui.ctx().content_rect().size(), 56.).for_count(names.len(), 56.);
        self.settings.hidden.resize(names.len(), false);
        let old = self.settings.clone();
        let ready = self
            .states
            .iter()
            .filter(|s| s.ready(RESERVES[self.settings.reserve]))
            .count();
        if button(
            ui,
            area(36. - g.x, 88. + g.top, 114., 44.),
            "‹ Settings",
            FIELD,
            WHITE,
        ) || ui.input(|i| i.key_pressed(Key::Escape))
        {
            self.widget_settings = false;
        }
        text(&p, 169. - g.x, 110. + g.top, "Widget accounts", 23., WHITE);
        text(
            &p,
            36. - g.x,
            151. + g.top,
            format!("{ready} ready across all accounts. Both windows must exceed your reserve."),
            14.,
            GRAY,
        );
        if let Some(i) = segments(
            ui,
            area(551. + g.x, 100. + g.top, 398., 44.),
            &["Plan first", "Most quota", "Link order"],
            self.settings.sort,
        ) {
            self.settings.sort = i;
        }
        text(&p, 36. - g.x, 205. + g.top, "Reserve", 14., GRAY);
        if let Some(i) = segments(
            ui,
            area(110. - g.x, 183. + g.top, 330., 44.),
            &["0%", "10%", "20%", "30%"],
            self.settings.reserve,
        ) {
            self.settings.reserve = i;
        }
        if let Some(i) = segments(
            ui,
            area(551. + g.x, 183. + g.top, 398., 44.),
            &["All selected", "Ready only"],
            usize::from(self.settings.ready_only),
        ) {
            self.settings.ready_only = i == 1;
        }
        for (x, title) in [
            (42. - g.x, "Account"),
            (372. - g.x * 0.15, "Plan"),
            (558. + g.x * 0.4, "Lowest left"),
            (684. + g.x * 0.7, "Window reset"),
            (844. + g.x, "Widget"),
        ] {
            text(&p, x, 263. + g.top, title, 13., GRAY);
        }
        p.rect_filled(
            area(25. - g.x, 282. + g.top, 934. + 2. * g.x, 342. + g.height()),
            22,
            SURFACE,
        );
        if names.is_empty() {
            label(
                &p,
                492.,
                453. + (g.top + g.bottom) * 0.5,
                Align2::CENTER_CENTER,
                "Link an account in Accounts to see its quota here.",
                16.,
                GRAY,
            );
        }
        pager(ui, &mut self.capacity_page, names.len(), g);
        for (pos, i) in self
            .settings
            .order(&self.states)
            .into_iter()
            .skip(self.capacity_page * g.rows)
            .take(g.rows)
            .enumerate()
        {
            let y = 311. + g.top + pos as f32 * 56.;
            let state = self.states[i];
            let color = if state.ready(RESERVES[self.settings.reserve]) {
                MINT
            } else {
                GRAY
            };
            if pos > 0 {
                p.hline(
                    (45. - g.x)..=(939. + g.x),
                    y - 28.,
                    Stroke::new(1.0_f32, LINE),
                );
            }
            logos.paint(&p, &names[i], pos2(53. - g.x, y), 22.);
            fit(&p, 77. - g.x, y, 282. + g.x * 0.85, &names[i], 14., WHITE);
            fit(
                &p,
                372. - g.x * 0.15,
                y,
                169. + g.x * 0.55,
                self.override_plan(&names[i])
                    .or(plans[i].as_deref())
                    .unwrap_or("Unknown"),
                14.,
                GRAY,
            );
            let left = match state.left {
                None => "Unknown".into(),
                Some(v) if !state.live => format!("{v}% cached"),
                Some(v) if !state.complete => format!("{v}% partial"),
                Some(v) => format!("{v}%"),
            };
            text(&p, 558. + g.x * 0.4, y, left, 14., color);
            text(
                &p,
                684. + g.x * 0.7,
                y,
                state
                    .reset
                    .map(|r| super::super::format::countdown(r - chrono::Utc::now().timestamp()))
                    .unwrap_or_else(|| "—".into()),
                14.,
                GRAY,
            );
            if button(
                ui,
                area(819. + g.x, y - 22., 120., 44.),
                if self.settings.hidden[i] {
                    "Hidden"
                } else {
                    "Visible"
                },
                FIELD,
                if self.settings.hidden[i] { GRAY } else { MINT },
            ) {
                self.settings.hidden[i] ^= true;
            }
        }
        if old != self.settings {
            self.settings_failed = !demo && self.settings.save().is_err();
            ui.ctx().request_repaint();
        }
        text(
            &p,
            36. - g.x,
            660. + g.bottom,
            if self.settings_failed {
                "Could not save settings. Check your Windows profile permissions."
            } else {
                "Reserve filters the widget only. It does not block requests or change provider limits."
            },
            13.,
            if self.settings_failed { RED } else { GRAY },
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn available_before_exhausted_and_unknown() {
        let mut s = [State::default(); 6];
        for (i, tier, left, live) in [
            (0, 6, 0, true),
            (1, 3, 90, true),
            (2, 5, 45, true),
            (3, 6, 100, false),
            (4, 5, 65, true),
            (5, 5, 65, true),
        ] {
            s[i] = State {
                left: Some(left),
                tier,
                live,
                complete: true,
                reset: None,
            };
        }
        let mut cfg = Settings::default();
        assert_eq!(cfg.order(&s), [4, 5, 2, 1, 3, 0]);
        cfg.sort = 1;
        assert_eq!(cfg.order(&s)[0], 1);
        cfg.ready_only = true;
        cfg.reserve = 2;
        s[2].complete = false;
        assert!(!cfg.visible(2, s[2]));
        assert!(!cfg.visible(0, s[0]));
        assert!(!cfg.visible(3, s[3]));
        cfg.hidden = vec![false, true];
        assert!(!cfg.visible(1, s[1]));
    }
}
