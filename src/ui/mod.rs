pub(crate) mod alerts;
#[cfg(any(windows, test))]
pub(crate) mod automatic;
pub(crate) mod locale;
mod manager;
mod poll;
mod quota;
#[cfg(any(windows, test))]
pub(crate) mod rail;
mod widget;
pub use manager::SIZE;
#[cfg(any(windows, feature = "portable-ui"))]
pub use manager::grid::zoom;
mod format;
mod logos;
pub(crate) mod marks;
mod notch;
mod style;
use crate::{data, providers};
use chrono::Utc;
use data::Reading;
use egui::*;
use format::*;
#[cfg(not(windows))]
pub use notch::OPEN;
#[cfg(windows)]
pub use notch::{detachment, shoulder};
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
pub use style::install_fonts;
use style::*;
pub struct Island {
    pub managing: bool,
    pub(crate) manager: manager::Manager,
    quota: quota::Preference,
    pub(crate) alerts: alerts::Alerts,
    demo: bool,
    names: Vec<String>,
    /// Accounts read through WSL or SSH. Local telemetry never describes them.
    hosted: Vec<bool>,
    cache: Option<crate::usage_cache::Cache>,
    fallback: Option<crate::usage_cache::Cache>,
    plans: Vec<Option<String>>,
    passive: bool,
    live: Vec<bool>,
    polls: Vec<poll::Poll>,
    open: bool,
    motion: notch::Motion,
    pub(crate) rail_position: Vec2,
    pub(crate) rail_left: bool,
    pub(crate) rail_grab: bool,
    /// The pill floats near the edge; the window must stay against the edge to draw the link.
    pub(crate) rail_bridged: bool,
    logos: logos::Logos,
    telemetry: crate::telemetry::Telemetry,
    rows: Vec<Reading>,
    rx: Option<mpsc::Receiver<providers::Update>>,
    last: Instant,
    detail: Option<usize>,
    widget_page: usize,
    widget_count: usize,
}
impl Island {
    pub fn new(ctx: &Context) -> Self {
        let demo = cfg!(not(any(windows, feature = "portable-ui")))
            || std::env::args().any(|a| a == "--preview")
            || std::env::args().any(|a| a == "--demo");
        let (names, hosted) = if demo {
            let names = providers::names(true);
            let hosted = vec![false; names.len()];
            (names, hosted)
        } else {
            providers::linked()
        };
        let n = names.len();
        let passive = std::env::args().any(|a| a == "--passive");
        let mut app = Self {
            hosted,
            alerts: alerts::Alerts::new(!demo && !passive),
            managing: !std::env::args().any(|a| a == "--widget"),
            quota: quota::Preference::load(demo),
            manager: manager::Manager::new(demo, &names),
            demo,
            names,
            passive,
            live: vec![demo; n],
            polls: vec![poll::Poll::default(); n],
            plans: (0..n)
                .map(|i| {
                    demo.then(|| {
                        ["Business", "Business", "Pro", "Pro", "Pro", "Google AI Pro"][i]
                            .to_string()
                    })
                })
                .collect(),
            fallback: if demo || passive {
                None
            } else {
                crate::usage_cache::Cache::load()
            },
            cache: if demo || !passive {
                None
            } else {
                crate::usage_cache::Cache::load()
            },
            open: true,
            motion: notch::Motion::expanded(),
            rail_position: Vec2::ZERO,
            rail_left: false,
            rail_grab: false,
            rail_bridged: false,
            logos: logos::Logos::new(ctx),
            telemetry: crate::telemetry::Telemetry::default(),
            rows: vec![Err("Loading…"); n],
            rx: None,
            last: Instant::now(),
            detail: None,
            widget_page: 0,
            widget_count: n,
        };
        app.refresh();
        app
    }
    fn refresh(&mut self) {
        if self.rx.is_some() || self.manager.connections.busy() {
            return;
        }

        if self.demo {
            self.rows = (0..self.names.len()).map(|i| Ok(data::demo(i))).collect();
            return;
        }
        if !self.names.iter().any(|n| n.contains(' ')) {
            self.rows.clear();
            return;
        }
        if let Some(cache) = &mut self.cache {
            self.rows = cache.read(Utc::now().timestamp());
            self.rows.resize(self.names.len(), Err("No local cache"));
        }
        if self.passive && self.cache.is_none() {
            self.rows.fill(Err("No local cache"));
        }
        if !self.passive {
            self.probe_due(30);
        }
    }
    fn probe_due(&mut self, interval: u64) -> bool {
        if self.rx.is_some() || self.manager.connections.busy() {
            return false;
        }
        let now = Instant::now();
        let epoch_now = Utc::now().timestamp();
        let due_for = |((p, name), hosted): ((&poll::Poll, &String), &bool)| {
            p.due(now, epoch_now, interval, *hosted || poll::slow(name))
        };
        let slots = self.polls.iter().zip(&self.names).zip(&self.hosted);
        if !slots.clone().any(due_for) {
            return false;
        }
        let due = slots.map(due_for).collect();

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let names = self.names.clone();
        thread::spawn(move || providers::refresh_native(tx, Some(names), Some(due)));
        true
    }
    pub fn tick(&mut self) -> bool {
        locale::apply(self.manager.preferences().language);
        let now = Utc::now().timestamp();
        let mut changed = false;
        if !self.demo {
            let today = chrono::Local::now().date_naive();
            if let Some(due) = self.manager.payment_status(today) {
                changed = true;
                if !self.passive && self.manager.preferences().alerts == 0 {
                    self.alerts.reminders(today, &due);
                }
            }
            // Event-driven local telemetry updates before falling back to HTTP.
            let instant_now = Instant::now();
            let mut snapshots = self.telemetry.poll_live(now);
            if let Some(codex) = self.telemetry.poll_codex(now) {
                snapshots.push(codex);
            }
            for snap in snapshots {
                let Some(incoming) = snap.reading else {
                    continue;
                };
                let prefix = format!("{} ", snap.provider);
                let matching: Vec<usize> = self
                    .names
                    .iter()
                    .enumerate()
                    .filter(|(i, name)| {
                        if self.hosted[*i] {
                            false
                        } else if let Some(email) = snap.email.as_deref() {
                            name.eq_ignore_ascii_case(&format!("{} {email}", snap.provider))
                        } else {
                            name.starts_with(&prefix)
                        }
                    })
                    .map(|(i, _)| i)
                    .collect();
                // Without an explicit email in the snapshot, only update when unambiguous.
                if snap.email.is_none() && matching.len() != 1 {
                    continue;
                }
                for i in matching {
                    // Reject cached telemetry that is not newer than the accepted reading.
                    if snap.updated_at <= self.polls[i].samples[0] {
                        continue;
                    }
                    // Preserve any active window omitted by a partial telemetry report.
                    let mut merged = self.rows[i].unwrap_or_default();
                    for k in 0..2 {
                        if incoming[k].is_some() {
                            merged[k] = incoming[k];
                        }
                    }
                    if self.rows[i] != Ok(merged) {
                        self.rows[i] = Ok(merged);
                        self.live[i] = true;
                        self.polls[i].live_at = Some(instant_now);
                        self.polls[i].samples[0] = snap.updated_at;
                        self.polls[i].track_reset(merged);
                        self.telemetry.record(i, now, merged);
                        if !self.passive && self.manager.preferences().alerts < 2 {
                            let prefs = self.manager.preferences();
                            self.alerts.observe(
                                &self.names[i],
                                i,
                                merged,
                                now,
                                prefs.quota_events,
                                prefs.low_percent(),
                            );
                        }
                        changed = true;
                    }
                }
            }
            if !self.passive && self.manager.preferences().alerts < 2 {
                for (i, row) in self.rows.iter().enumerate() {
                    if let Ok(pair) = *row
                        && let Some((left, mins)) = crate::telemetry::waste_risk(pair, now)
                        && let Some(reset_at) = pair[0].and_then(|l| l.reset)
                    {
                        self.alerts.waste(&self.names[i], i, left, mins, reset_at);
                    }
                }
            }
            changed |= self.alerts.has_pending();
        }
        if let Some(cache) = self.cache.as_mut()
            && cache.changed()
        {
            self.rows = cache.read(now);
            self.rows.resize(self.names.len(), Err("No local cache"));
            changed = true;
        }
        if let Some(cache) = self.fallback.as_mut()
            && cache.changed()
        {
            for (i, sample) in cache
                .read(now)
                .into_iter()
                .take(self.rows.len())
                .enumerate()
            {
                let poll = &mut self.polls[i];
                // Never mask a sign-in failure or treat an external sample as a live probe.
                if (poll.retry_in().is_some()
                    || (self.names[i].starts_with("Claude ") && self.rows[i].is_ok()))
                    && crate::usage_cache::merge(
                        &mut self.rows[i],
                        &mut poll.samples,
                        sample,
                        cache.updated[i],
                        now,
                    )
                {
                    self.live[i] = false;
                    changed = true;
                }
            }
        }
        for (i, row) in self.rows.iter_mut().enumerate() {
            if let Ok(pair) = row {
                for window in pair.iter_mut() {
                    if window.is_some_and(|q| q.reset.is_some_and(|r| r <= now)) {
                        *window = None;
                        self.polls[i].expired = true;
                        changed = true;
                    }
                }
                if pair.iter().all(Option::is_none) {
                    self.live[i] = false;
                    *row = Err("Awaiting update");
                }
            }
        }
        if !self.passive && !self.demo {
            let prefs = self.manager.preferences();
            let interval = if prefs.slow_refresh {
                300
            } else if prefs.adaptive_refresh {
                if self.open || self.managing { 90 } else { 300 }
            } else {
                30
            };
            changed |= self.probe_due(interval);
        }
        changed
    }
    pub fn update(&mut self, ui: &mut Ui) {
        locale::apply(self.manager.preferences().language);
        let ctx = ui.ctx().clone();
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok((i, result, plan)) => {
                        if i >= self.names.len() {
                            continue;
                        }
                        self.last = Instant::now();
                        self.polls[i].finish(self.last, result.as_ref().err().copied());
                        #[cfg(windows)]
                        if matches!(result, Err("Rate limited")) {
                            self.polls[i]
                                .respect_server(crate::cooldown::remaining(&self.names[i]));
                            // Force a snapshot on the first 429 even when the file is unchanged.
                            if self.fallback.is_none() {
                                self.fallback = crate::usage_cache::Cache::load();
                            }
                            if let Some(cache) = &mut self.fallback {
                                cache.invalidate();
                            }
                        }
                        if plan.is_some() {
                            self.plans[i] = plan;
                        }
                        let prefs = self.manager.preferences();
                        if !self.demo && !self.passive {
                            self.alerts.connection(
                                &self.names[i],
                                i,
                                result.as_ref().err().copied(),
                                prefs.alerts < 2 && prefs.connection_notifications,
                            );
                        }
                        if let Ok(pair) = result {
                            self.polls[i].track_reset(pair);
                            self.telemetry.record(i, Utc::now().timestamp(), pair);
                        }
                        if let Ok(pair) = result
                            && !self.demo
                            && !self.passive
                        {
                            self.alerts.observe(
                                &self.names[i],
                                i,
                                pair,
                                Utc::now().timestamp(),
                                if prefs.alerts >= 2 {
                                    3
                                } else {
                                    prefs.quota_events
                                },
                                if prefs.alerts >= 2 {
                                    0
                                } else {
                                    prefs.low_percent()
                                },
                            );
                        }
                        self.live[i] = result.is_ok();
                        if matches!(
                            result,
                            Err("Unable to refresh"
                                | "Rate limited"
                                | "Network unavailable"
                                | "Connection timed out."
                                | crate::remote::STOPPED)
                        ) && self.rows[i].is_ok()
                        {
                            continue;
                        }
                        self.rows[i] = result;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        self.rx = None;
                        break;
                    }
                }
            }
        }
        let links = &mut self.manager.connections;
        links.passive = self.passive;
        if let Some((i, reading, plan)) = links.update(&self.rows, &self.live, self.rx.is_some()) {
            self.fallback = crate::usage_cache::Cache::load();
            let (names, hosted) = providers::linked();
            let previous = std::mem::replace(&mut self.names, names);
            self.hosted = hosted;
            self.detail = None;
            self.widget_page = 0;
            let removed = self.names.len() < previous.len() && i < previous.len();
            if removed {
                self.manager.removed(i, self.demo);
                self.live.remove(i);
                self.polls.remove(i);
                let _ = self.rows.remove(i);
                self.plans.remove(i);
            }
            let n = self.names.len();
            self.live.resize(n, false);
            self.polls.resize(n, Default::default());
            self.rows.resize(n, Err("Loading…"));
            self.plans.resize(n, None);
            if !removed && i < n {
                self.last = Instant::now();
                self.polls[i] = Default::default();
                self.polls[i].finish(self.last, None);
                self.live[i] = reading.is_ok();
                self.rows[i] = reading;
                self.plans[i] = plan;
            }

            ctx.request_repaint();
        }
        ctx.request_repaint_after(Duration::from_millis(
            if self.rx.is_some() || self.manager.connections.busy() {
                150
            } else {
                15000
            },
        ));
        self.manager
            .readings(&self.names, &self.plans, &self.rows, &self.live);
        if self.managing {
            if self.manager.show(
                ui,
                &self.names,
                &self.plans,
                &self.logos,
                self.demo,
                &mut self.quota,
            ) {
                self.managing = false;
                self.open = true;
                ctx.request_repaint();
            }
            let page = self.manager.preferences().page_size();
            let total = self.manager.visible_count();
            self.widget_page = self.widget_page.min(total.saturating_sub(1) / page);
            self.widget_count = (total - self.widget_page * page).min(page);
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.open = false
        }
        if ctx.memory(|m| m.focused().is_none()) && ctx.input(|i| i.key_pressed(Key::Space)) {
            self.open = !self.open
        }

        let t = self.motion.update(&ctx, self.open);
        self.view(ui, t);
    }
}

#[cfg(windows)]
impl Island {
    pub fn widget_size(&self, compact: bool) -> Vec2 {
        notch::size(self.widget_count, compact)
    }
    pub fn auto_view(&self, focused: bool) -> automatic::View {
        if self.managing {
            automatic::View::Manager { focused }
        } else if self.open {
            automatic::View::Widget
        } else {
            automatic::View::Pill
        }
    }
    pub fn editing(&self) -> bool {
        self.managing && self.manager.editing()
    }
    pub fn navigate(&mut self, action: automatic::Action) {
        self.managing = false;
        self.open = action != automatic::Action::Collapse;
        if !self.open {
            self.detail = None;
        }
    }
}
