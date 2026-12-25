//! Multi-account browser OAuth sign-in (auto-redirect + copy link + manual code),
//! local session import, invalid-account relinking, and Claude live hook setup.
use super::*;
use crate::{data::Reading, oauth, providers};
use std::sync::mpsc;

#[derive(Clone, Copy)]
enum Action {
    BrowserLogin,
    Inspect,
    Link,
    Unlink,
}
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
    flow: Option<oauth::Flow>,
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
        self.selected.is_some() || self.adding || self.flow.is_some()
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
        if let Some(flow) = &mut self.flow {
            while let Ok(prompt) = flow.prompts.try_recv() {
                match prompt {
                    oauth::Prompt::Link(url) => flow.link = Some(url),
                    oauth::Prompt::Device(code) => flow.device = Some(code),
                }
            }
        }
        let rx = self.job.as_ref()?;
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => {
                self.job = None;
                self.flow = None;
                return None;
            }
        };
        self.job = None;
        self.flow = None;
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
                self.note = Some(("Account linked.", false));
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
        self.start(slot, Action::BrowserLogin, provider, demo);
    }
    pub(super) fn install_claude_hook(&mut self) {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(std::path::PathBuf::from);
        let cli_name = if cfg!(windows) {
            "orbit-cli.exe"
        } else {
            "orbit-cli"
        };
        let cli = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(cli_name)))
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
            None => ("Home directory unavailable.", true),
        });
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
        self.note = None;
        let folder = self.folder.trim().to_owned();
        let reviewed = self.review.clone();
        let provider = name
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_string();
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);

        if matches!(action, Action::BrowserLogin) {
            let (flow, worker) = oauth::channel();
            self.flow = Some(flow);
            std::thread::spawn(move || {
                let res = browser_login(slot, &provider, worker).map(Completed::Saved);
                let _ = tx.send(res);
            });
            return;
        }

        std::thread::spawn(move || {
            let res = match action {
                Action::Inspect => crate::accounts::session(&provider, &folder).and_then(|p| {
                    let email = p["email"]
                        .as_str()
                        .filter(|v| v.contains('@') && !v.contains(char::is_whitespace))
                        .ok_or("No email found. Sign in first.")?;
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
                    reviewed,
                )
                .map(Completed::Saved),
                Action::BrowserLogin => unreachable!(),
            };
            let _ = tx.send(res);
        });
    }

    pub(super) fn show(&mut self, ui: &mut Ui, names: &[String], logos: &Logos, demo: bool) {
        let p = ui.painter().clone();
        if self.flow.is_some() {
            self.show_browser_flow(ui, logos);
            return;
        }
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
            "Multi-account browser sign-in, local sessions, and realtime CLI hooks.",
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
        let first = pager(ui, &mut self.scroll, names.len(), g);
        if names.is_empty() {
            text(
                &p,
                48.,
                240.,
                "No accounts linked yet. Choose Add account to sign in or import a session.",
                15.,
                GRAY,
            );
        }
        for (pos, (idx, name)) in names
            .iter()
            .enumerate()
            .skip(first)
            .take(g.rows)
            .enumerate()
        {
            let y = 216. + pos as f32 * 56.;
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
        if cfg!(windows) && button(ui, area(48., 620., 180., 42.), "More tools", FIELD, WHITE) {
            self.more_tools = true;
        }
        if button(
            ui,
            area(if cfg!(windows) { 242. } else { 48. }, 620., 196., 42.),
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

    fn show_browser_flow(&mut self, ui: &mut Ui, logos: &Logos) {
        let p = ui.painter().clone();
        let provider = self.provider.clone();
        logos.paint(&p, &provider, pos2(166., 118.), 30.);
        text(&p, 196., 118., format!("Sign in to {provider}"), 26., WHITE);
        text(
            &p,
            148.,
            162.,
            "Approve in your browser for automatic redirect, or copy the link / paste the code below.",
            14.,
            GRAY,
        );
        let mut cancel = false;
        if let Some(flow) = &mut self.flow {
            if let Some(link) = flow.link.clone() {
                p.rect_filled(area(148., 206., 688., 46.), 12, SURFACE);
                fit(&p, 164., 229., 656., &link, 12., PERIWINKLE);
                if button(ui, area(148., 268., 170., 44.), "Open browser", MINT, BG) {
                    let _ = oauth::open_browser(&provider, &link);
                }
                if button(ui, area(332., 268., 156., 44.), "Copy link", FIELD, WHITE) {
                    ui.ctx().copy_text(link);
                    self.note = Some(("Sign-in link copied to clipboard.", false));
                }
            } else {
                text(&p, 148., 224., "Preparing browser sign-in link…", 15., MINT);
            }
            if let Some(device) = &flow.device {
                text(&p, 148., 334., "One-time device code", 13., GRAY);
                text(&p, 148., 360., device, 22., MINT);
            }
            field(
                ui,
                148.,
                398.,
                512.,
                "Authorization code or callback URL (if redirect did not return)",
                &mut flow.code,
                "Paste code or http://localhost:... callback",
            );
            if button(ui, area(674., 413., 162., 44.), "Submit code", FIELD, MINT)
                && !flow.code.trim().is_empty()
            {
                let _ = flow
                    .requests
                    .send(oauth::Request::Code(flow.code.trim().to_string()));
                flow.code.clear();
            }
            if button(
                ui,
                area(148., 599., 160., 42.),
                "Cancel sign-in",
                FIELD,
                RED,
            ) || ui.input(|i| i.key_pressed(Key::Escape))
            {
                let _ = flow.requests.send(oauth::Request::Cancel);
                cancel = true;
            }
        }
        if cancel {
            self.flow = None;
            self.job = None;
            self.note = Some(("Sign-in cancelled.", true));
        }
        if let Some((msg, err)) = self.note {
            fit(&p, 148., 554., 688., msg, 13., if err { RED } else { MINT });
        }
    }

    fn show_add(&mut self, ui: &mut Ui, next_slot: usize, logos: &Logos, demo: bool) {
        let p = ui.painter().clone();
        text(&p, 148., 118., "Add account", 28., WHITE);
        text(
            &p,
            148.,
            154.,
            "Sign in via browser for multi-account support, or import an existing local session.",
            14.,
            GRAY,
        );
        for (i, provider) in crate::catalog::MONITORED.iter().enumerate() {
            let y = 224. + i as f32 * 84.;
            let r = area(148., y - 30., 688., 64.);
            p.rect_filled(r, 16, SURFACE);
            logos.paint(&p, provider, pos2(180., y + 2.), 26.);
            text(&p, 214., y + 2., *provider, 16., WHITE);
            if button(
                ui,
                area(480., y - 20., 168., 44.),
                "Browser sign-in",
                MINT,
                BG,
            ) {
                self.connect(provider, next_slot, demo);
            }
            if button(
                ui,
                area(660., y - 20., 160., 44.),
                "Local session",
                FIELD,
                WHITE,
            ) {
                self.adding = false;
                self.selected = Some(next_slot);
                self.provider = (*provider).into();
                self.folder.clear();
                self.review = None;
                self.confirm = false;
                self.start(next_slot, Action::Inspect, provider, demo);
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
                "Manage or re-link account"
            } else {
                "Verify local session"
            },
            26.,
            WHITE,
        );
        fit(&p, 148., 162., 688., name, 15., GRAY);
        if button(
            ui,
            area(148., 202., 224., 44.),
            if existing.is_some() {
                "Browser sign-in (re-link)"
            } else {
                "Browser sign-in"
            },
            MINT,
            BG,
        ) {
            self.start(slot, Action::BrowserLogin, name, demo);
        }
        field(
            ui,
            148.,
            268.,
            688.,
            "Local profile folder (optional)",
            &mut self.folder,
            "Leave blank for default session",
        );
        if button(
            ui,
            area(148., 352., 190., 44.),
            "Check local session",
            FIELD,
            MINT,
        ) {
            self.start(slot, Action::Inspect, name, demo);
        }
        if let Some((email, ws)) = &self.review {
            text(&p, 148., 424., "Detected account", 13., GRAY);
            let label = match ws {
                Some(w) => format!("{email} ({w})"),
                None => email.clone(),
            };
            fit(&p, 148., 452., 688., &label, 16., MINT);
            if button(ui, area(148., 484., 190., 44.), "Verify and link", MINT, BG) {
                self.start(slot, Action::Link, name, demo);
            }
        }
        if existing.is_some()
            && button(
                ui,
                area(148., 542., 160., 42.),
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
            fit(&p, 148., 596., 540., msg, 13., if err { RED } else { MINT });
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

fn browser_login(
    slot: usize,
    provider: &str,
    worker: oauth::Worker,
) -> Result<providers::Update, &'static str> {
    if provider == "Claude" {
        let record = worker.claude_pkce()?;
        return crate::accounts::save_direct(slot, record);
    }
    let kind = match provider {
        "Codex" => "codex",
        "Antigravity" => "agy",
        _ => return Err("Unsupported provider."),
    };
    let id = format!("acct-{}", chrono::Utc::now().timestamp_micros());
    let mut cmd = crate::profiles::command(kind, &id, true)?;
    cmd.arg("login");
    worker.run_cli(cmd, provider)?;
    let mut candidate = crate::accounts::session(provider, &id)?;
    candidate["provider"] = serde_json::json!(provider);
    if provider != "Codex" {
        candidate["home"] = serde_json::json!(id);
    }
    crate::accounts::save_direct(slot, candidate)
}
