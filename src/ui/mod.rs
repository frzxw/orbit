#[cfg(any(windows, test))]
pub(crate) mod automatic;
mod manager;
mod widget;
pub use manager::SIZE;
mod format;
mod logos;
mod notch;
mod style;
use crate::{data, providers};
use chrono::Utc;
use data::Reading;
use egui::*;
use format::*;
pub use notch::OPEN;
#[cfg(windows)]
pub use notch::shoulder;
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
pub use style::install_fonts;
use style::*;
pub struct Island {
    pub managing: bool,
    manager: manager::Manager,
    demo: bool,
    names: [String; 6],
    cache: Option<crate::orca::Cache>,
    plans: [Option<String>; 6],
    passive: bool,
    live: [bool; 6],
    last_probe: Option<Instant>,
    open: bool,
    motion: notch::Motion,
    logos: logos::Logos,
    rows: [Reading; 6],
    rx: Option<mpsc::Receiver<providers::Update>>,
    last: Instant,
    detail: Option<usize>,
}
impl Island {
    pub fn new(ctx: &Context) -> Self {
        let demo = cfg!(not(windows)) || std::env::args().any(|a| a == "--demo");
        let names = providers::names(demo);
        let mut app = Self {
            managing: !std::env::args().any(|a| a == "--widget"),
            manager: manager::Manager::new(demo, &names),
            demo,
            names,
            passive: std::env::args().any(|a| a == "--passive"),
            live: [false; 6],
            last_probe: None,
            plans: std::array::from_fn(|i| {
                demo.then(|| {
                    ["Business", "Business", "Pro", "Pro", "Pro", "Google AI Pro"][i].to_string()
                })
            }),
            cache: if demo {
                None
            } else {
                crate::orca::Cache::load()
            },
            open: true,
            motion: notch::Motion::expanded(),
            logos: logos::Logos::new(ctx),
            rows: [Err("Loading…"); 6],
            rx: None,
            last: Instant::now(),
            detail: None,
        };
        app.refresh();
        app
    }
    fn refresh(&mut self) {
        if self.rx.is_some() || self.manager.connections.busy() {
            return;
        }
        self.last = Instant::now();
        if self.demo {
            self.rows = std::array::from_fn(|i| Ok(data::demo(i)));
            return;
        }
        if !self.names.iter().any(|n| n.contains(' ')) {
            self.rows = [Err("Not linked"); 6];
            return;
        }
        if let Some(cache) = &mut self.cache
            && (self.last_probe.is_none() || self.passive)
        {
            self.rows = cache.read(Utc::now().timestamp());
        }
        if self.passive && self.cache.is_none() {
            self.rows = [Err("No local cache"); 6];
        }
        if !self.passive && self.last_probe.is_none_or(|p| p.elapsed().as_secs() >= 30) {
            self.last_probe = Some(Instant::now());
            self.live = [false; 6];
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            thread::spawn(move || providers::refresh_native(tx));
        }
    }
    pub fn tick(&mut self) -> bool {
        let now = Utc::now().timestamp();
        let mut changed = false;
        if let Some(cache) = self.cache.as_mut()
            && cache.changed()
        {
            let previous = cache.updated;
            let fresh = cache.read(now);
            for i in 0..6 {
                if cache.updated[i] > previous[i] || self.passive {
                    self.rows[i] = fresh[i];
                    self.live[i] = false;
                }
            }
            changed = true;
        }
        for (i, row) in self.rows.iter_mut().enumerate() {
            if let Ok(pair) = row {
                for window in pair.iter_mut() {
                    if window.is_some_and(|q| q.reset.is_some_and(|r| r <= now)) {
                        *window = None;
                        changed = true;
                    }
                }
                if pair.iter().all(Option::is_none) {
                    self.live[i] = false;
                    *row = Err("Awaiting update");
                }
            }
        }
        if !self.passive
            && self
                .last_probe
                .is_some_and(|p| p.elapsed().as_secs() >= if self.open { 90 } else { 300 })
        {
            self.refresh();
            return true;
        }
        changed
    }
    pub fn update(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok((i, result, plan)) => {
                        if plan.is_some() {
                            self.plans[i] = plan;
                        }
                        self.live[i] = result.is_ok();
                        if matches!(
                            result,
                            Err("Unable to refresh" | "Rate limited" | "Network unavailable")
                        ) && self.rows[i].is_ok()
                        {
                            continue;
                        }
                        self.rows[i] = result;
                        if result.is_ok()
                            && let Some(cache) = &mut self.cache
                        {
                            cache.updated[i] = Some(Utc::now().timestamp());
                        }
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
            self.names = providers::names(false);
            self.live[i] = reading.is_ok();
            self.rows[i] = reading;
            self.plans[i] = plan;
            self.cache = crate::orca::Cache::load();
            self.last_probe = Some(Instant::now());
            ctx.request_repaint();
        }
        ctx.request_repaint_after(Duration::from_millis(
            if self.rx.is_some() || links.busy() {
                150
            } else {
                15000
            },
        ));
        if self.managing {
            if self
                .manager
                .show(ui, &self.names, &self.plans, &self.logos, self.demo)
            {
                self.managing = false;
                self.open = true;
                ctx.request_repaint();
            }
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
