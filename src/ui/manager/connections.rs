//! Streamlined local account linking and telemetry hook setup.
use super::*;
use crate::{data::Reading, providers};
use std::sync::mpsc;

#[derive(Clone, Copy)]
enum Action {
    Inspect,
    Link,
    Unlink,
}
#[cfg_attr(not(windows), allow(dead_code))]
enum Completed {
    Review(String, Option<String>),
    Saved(providers::Update),
}

#[derive(Default)]
pub struct Connections {
    pub active: bool,
    pub passive: bool,
    pub more_tools: bool,
    pub add_subscription: bool,
    selected: Option<usize>,
    adding: bool,
    provider: String,
    folder: String,
    review: Option<(String, Option<String>)>,
    confirm: bool,
    note: Option<(&'static str, bool)>,
    job: Option<mpsc::Receiver<Result<Completed, &'static str>>>,
    results: Vec<Reading>,
    live: Vec<bool>,
    refreshing: bool,
    scroll: usize,
}

impl Connections {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn has_form(&self) -> bool {
        self.selected.is_some() || self.adding
    }
    #[cfg(windows)]
    pub fn editing(&self) -> bool {
        self.active && (self.has_form() || self.busy())
    }
    pub fn update(
        &mut self,
        rows: &[Reading],
        live: &[bool],
        refreshing: bool,
    ) -> Option<providers::Update> {
        self.results.clear();
        self.results.extend_from_slice(rows);
        self.live.clear();
        self.live.extend_from_slice(live);
        self.refreshing = refreshing;
        let rx = self.job.as_ref()?;
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => {
                self.job = None;
                return None;
            }
        };
        self.job = None;
        match result {
            Ok(Completed::Review(email, workspace)) => {
                self.review = Some((email, workspace));
                self.note = None;
                None
            }
            Ok(Completed::Saved(update)) => {
                self.selected = None;
                self.adding = false;
                self.review = None;
                self.confirm = false;
                self.note = Some(("Account updated.", false));
                Some(update)
            }
            Err(err) => {
                self.note = Some((err, true));
                None
            }
        }
    }
    pub(super) fn connect(&mut self, provider: &str, slot: usize, demo: bool) {
        self.active = true;
        self.adding = false;
        self.selected = Some(slot);
        self.provider = provider.into();
        self.folder.clear();
        self.review = None;
        self.confirm = false;
        self.note = None;
        self.start(slot, Action::Inspect, provider, demo);
    }
    pub(super) fn install_claude_hook(&mut self) {
        #[cfg(windows)]
        {
            let home = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from);
            let cli = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("orbit-cli.exe")))
                .filter(|p| p.is_file())
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "orbit-cli".into());
            self.note = Some(match home {
                Some(dir) => match crate::telemetry::install_claude_hook(
                    &dir.join(".claude/settings.json"),
                    &cli,
                ) {
                    Ok(()) => ("Claude live hook installed.", false),
                    Err(e) => (e, true),
                },
                None => ("Windows profile unavailable.", true),
            });
        }
        #[cfg(not(windows))]
        {
            self.note = Some(("Open Orbit on Windows to install the local hook.", true));
        }
    }
    fn start(&mut self, slot: usize, action: Action, name: &str, demo: bool) {
        if demo || self.passive {
            self.note = Some(("Open Orbit in normal mode to manage connections.", true));
            return;
        }
        if self.refreshing || self.busy() {
            self.note = Some(("Wait for the quota check to finish and try again.", true));
            return;
        }
        #[cfg(windows)]
        {
            let folder = self.folder.trim().to_owned();
            let reviewed = self.review.clone();
            let provider = name
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string();
            let expected = name
                .split_once(' ')
                .map(|v| v.1)
                .unwrap_or_default()
                .to_owned();
            let (tx, rx) = mpsc::channel();
            self.job = Some(rx);
            std::thread::spawn(move || {
                let res = match action {
                    Action::Inspect => crate::accounts::session(&provider, &folder).and_then(|p| {
                        let email = p["email"]
                            .as_str()
                            .filter(|v| v.contains('@') && !v.contains(char::is_whitespace))
                            .ok_or("No email found. Sign in to the local CLI first.")?;
                        Ok(Completed::Review(
                            email.into(),
                            p["account"].as_str().map(str::to_owned),
                        ))
                    }),
                    Action::Link | Action::Unlink => crate::accounts::change(
                        slot,
                        &provider,
                        &folder,
                        matches!(action, Action::Unlink),
                        &expected,
                        reviewed,
                    )
                    .map(Completed::Saved),
                };
                let _ = tx.send(res);
            });
        }
        #[cfg(not(windows))]
        let _ = (slot, action, name);
    }

    pub(super) fn show(&mut self, ui: &mut Ui, names: &[String], logos: &Logos, demo: bool) {
        let p = ui.painter().clone();
        if self.adding {
            self.show_add(ui, names.len(), logos, demo);
            return;
        }
        if let Some(slot) = self.selected {
            self.show_detail(ui, slot, names.get(slot).map(String::as_str), logos, demo);
            return;
        }
        text(&p, 48., 118., "Accounts", 28., WHITE);
        text(
            &p,
            48.,
            152.,
            "Local Windows sessions and realtime CLI hooks (zero WSL overhead).",
            14.,
            GRAY,
        );
        if button(ui, area(574., 98., 162., 44.), "Install hook", FIELD, MINT) {
            self.install_claude_hook();
        }
        if button(ui, area(750., 98., 186., 44.), "Add account", MINT, BG) {
            self.adding = true;
            self.note = None;
        }
        let g = Grid::new(ui.ctx().content_rect().size(), 56.);
        let rows = g.rows.max(1);
        let max_scroll = names.len().saturating_sub(rows);
        self.scroll = self.scroll.min(max_scroll);
        if names.is_empty() {
            text(
                &p,
                48.,
                240.,
                "No accounts linked yet. Choose Add account to connect a local session.",
                15.,
                GRAY,
            );
        }
        for (idx, name) in names.iter().enumerate().skip(self.scroll).take(rows) {
            let y = 216. + (idx - self.scroll) as f32 * 56.;
            let r = area(48., y - 24., 888., 48.);
            let resp = ui
                .interact(r, Id::new(("acct-row", idx)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if resp.hovered() {
                p.rect_filled(r, 14, Color32::from_rgb(36, 40, 46));
            }
            if resp.clicked() {
                let provider = name.split_whitespace().next().unwrap_or("Claude");
                self.selected = Some(idx);
                self.provider = provider.into();
                self.folder.clear();
                self.review = None;
                self.confirm = false;
                self.note = None;
            }
            logos.paint(&p, name, pos2(72., y), 24.);
            fit(&p, 98., y, 420., name, 14., WHITE);
            let status = match self.results.get(idx) {
                Some(Ok(_)) if self.live.get(idx).copied().unwrap_or(false) => ("Live", MINT),
                Some(Ok(_)) => ("Cached", PERIWINKLE),
                Some(Err(e)) => (*e, GOLD),
                None => ("Pending", GRAY),
            };
            text(&p, 560., y, status.0, 13., status.1);
            text(&p, 912., y, "›", 18., GRAY);
        }
        if button(ui, area(48., 620., 180., 42.), "More tools", FIELD, WHITE) {
            self.more_tools = true;
        }
        if button(
            ui,
            area(242., 620., 196., 42.),
            "Add subscription",
            FIELD,
            MINT,
        ) {
            self.add_subscription = true;
        }
        if let Some((msg, err)) = self.note {
            fit(&p, 456., 641., 480., msg, 13., if err { RED } else { MINT });
        }
    }

    fn show_add(&mut self, ui: &mut Ui, next_slot: usize, logos: &Logos, demo: bool) {
        let p = ui.painter().clone();
        text(&p, 148., 118., "Link local account", 28., WHITE);
        text(
            &p,
            148.,
            154.,
            "Choose a provider already signed in on Windows.",
            14.,
            GRAY,
        );
        for (i, provider) in crate::catalog::MONITORED.iter().enumerate() {
            let y = 216. + i as f32 * 72.;
            let r = area(148., y - 26., 688., 56.);
            let resp = ui
                .interact(r, Id::new(("add-provider", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            p.rect_filled(
                r,
                16,
                if resp.hovered() {
                    Color32::from_rgb(36, 40, 46)
                } else {
                    SURFACE
                },
            );
            logos.paint(&p, provider, pos2(180., y), 26.);
            text(&p, 214., y, *provider, 16., WHITE);
            text(&p, 796., y, "Link ›", 14., MINT);
            if resp.clicked() {
                self.connect(provider, next_slot, demo);
            }
        }
        if button(ui, area(148., 599., 120., 42.), "Back", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            self.adding = false;
            self.note = None;
        }
    }

    fn show_detail(
        &mut self,
        ui: &mut Ui,
        slot: usize,
        existing: Option<&str>,
        logos: &Logos,
        demo: bool,
    ) {
        let p = ui.painter().clone();
        let provider = self.provider.clone();
        let name = existing.unwrap_or(&provider);
        logos.paint(&p, &provider, pos2(166., 118.), 30.);
        text(
            &p,
            196.,
            118.,
            if existing.is_some() {
                "Manage account"
            } else {
                "Verify local session"
            },
            26.,
            WHITE,
        );
        fit(&p, 148., 162., 688., name, 15., GRAY);
        field(
            ui,
            148.,
            210.,
            688.,
            "Profile folder (optional)",
            &mut self.folder,
            "Leave blank for default session",
        );
        if button(
            ui,
            area(148., 296., 190., 44.),
            "Check local session",
            FIELD,
            MINT,
        ) {
            self.start(slot, Action::Inspect, name, demo);
        }
        if let Some((email, ws)) = &self.review {
            text(&p, 148., 376., "Detected account", 13., GRAY);
            let label = match ws {
                Some(w) => format!("{email} ({w})"),
                None => email.clone(),
            };
            fit(&p, 148., 404., 688., &label, 16., MINT);
            if button(ui, area(148., 438., 190., 44.), "Verify and link", MINT, BG) {
                self.start(slot, Action::Link, name, demo);
            }
        }
        if existing.is_some()
            && button(
                ui,
                area(148., 520., 160., 42.),
                if self.confirm {
                    "Confirm unlink"
                } else {
                    "Unlink account"
                },
                FIELD,
                RED,
            )
        {
            if self.confirm {
                self.start(slot, Action::Unlink, name, demo);
            } else {
                self.confirm = true;
            }
        }
        if let Some((msg, err)) = self.note {
            fit(&p, 148., 576., 688., msg, 13., if err { RED } else { MINT });
        }
        if button(ui, area(716., 599., 120., 42.), "Back", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            self.selected = None;
            self.review = None;
            self.confirm = false;
            self.note = None;
        }
    }
}
