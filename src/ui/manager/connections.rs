//! One linking flow for every provider: choose provider, choose method, sign in,
//! review the identity, then save. Nothing is stored before the review.
mod places;
use super::*;
use crate::{data::Reading, link, oauth, providers};
use link::{Kind, METHODS, Method};
use serde_json::{Value, json};
use std::sync::mpsc;

/// What this device offers for one method.
struct Offer {
    method: &'static Method,
    installed: bool,
    signed_in: Option<String>,
}

/// A login directory made by this attempt. Dropping it removes it, wherever the review ends up.
struct Staged(Option<std::path::PathBuf>);

impl Drop for Staged {
    fn drop(&mut self) {
        if let Some(dir) = self.0.take() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

struct Review {
    record: Value,
    reading: Reading,
    plan: Option<String>,
    staged: Staged,
}

enum Done {
    Offers(Vec<Offer>),
    Reviewed(Box<Review>),
    Distros(Vec<String>),
    Profiles(Vec<(String, Option<String>)>),
    Opened,
}

#[derive(Default)]
enum Step {
    #[default]
    List,
    Provider,
    Method(&'static str),
    Key(&'static Method),
    Host(&'static str),
    Profiles(usize),
    Waiting(&'static str),
    Review(Box<Review>),
    Detail(usize),
}

#[derive(Default)]
pub struct Connections {
    pub active: bool,
    pub passive: bool,
    pub more_tools: bool,
    pub add_subscription: bool,
    step: Step,
    /// Where a failed attempt returns to, instead of the provider list.
    resume: Option<Step>,
    host: places::HostForm,
    profiles: places::ProfileForm,
    /// Slot being re-linked, `None` when adding.
    relink: Option<usize>,
    offers: Vec<Offer>,
    email: String,
    key: String,
    confirm: bool,
    note: Option<(&'static str, bool)>,
    flow: Option<oauth::Flow>,
    code: String,
    job: Option<mpsc::Receiver<Result<Done, &'static str>>>,
    saved: Option<providers::Update>,
    results: Vec<Reading>,
    live: Vec<bool>,
    refreshing: bool,
    scroll: usize,
}

fn open_link(url: &str) -> bool {
    #[cfg(windows)]
    {
        super::profile_settings::setup_guide(url)
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        std::process::Command::new(opener).arg(url).spawn().is_ok()
    }
}

/// Look for installed CLIs and existing sessions. `network` also asks GitHub.
fn offers(provider: Option<&str>) -> Vec<Offer> {
    METHODS
        .iter()
        .filter(|m| provider.is_none_or(|p| m.provider == p))
        .map(|method| {
            let installed =
                method.kind == Kind::Key || crate::executable::executable(method.bin).is_some();
            let ask = method.id != "copilot" || (installed && provider.is_some());
            let signed_in = (method.kind == Kind::Cli && ask)
                .then(|| link::identity(method, "default").ok().map(|i| i.email))
                .flatten();
            Offer {
                method,
                installed,
                signed_in,
            }
        })
        .collect()
}

/// Build the record for a verified identity and take a first reading.
fn review(method: &'static Method, home: &str, staged: Staged) -> Result<Done, &'static str> {
    let identity = link::identity(method, home)?;
    let mut record = json!({
        "provider": method.provider,
        "via": method.id,
        "email": identity.email,
        "home": home,
    });
    if let Some(account) = identity.account {
        record["account"] = json!(account);
    }
    Ok(reviewed(record, identity.plan, staged))
}

fn reviewed(record: Value, plan: Option<String>, staged: Staged) -> Done {
    let (_, reading, reported) = providers::probe(0, &record);
    Done::Reviewed(Box::new(Review {
        record,
        reading,
        plan: reported.or(plan),
        staged,
    }))
}

/// `named` signs in to a profile the user keeps even without linking it.
fn sign_in(
    method: &'static Method,
    named: Option<String>,
    worker: oauth::Worker,
) -> Result<Done, &'static str> {
    let keep = named.is_some();
    let id = named.unwrap_or_else(|| {
        if method.isolated {
            format!("acct-{}", chrono::Utc::now().timestamp_micros())
        } else {
            "default".into()
        }
    });
    // Only a directory this attempt creates may be removed again.
    let mut staged = Staged(crate::profiles::folder(method.id, &id)?.filter(|d| !d.exists()));
    let result = crate::profiles::command(method.id, &id, true).and_then(|mut cmd| {
        cmd.args(method.login);
        worker.run_cli(cmd, method.provider)
    });
    result?;
    if keep {
        staged.0 = None;
    }
    review(method, &id, staged)
}

/// Where the login behind this record lives.
fn location(record: &Value) -> String {
    match crate::remote::linked(record) {
        Ok(Some(host)) => host.label(),
        Err(e) => e.into(),
        Ok(None) => match record["home"].as_str().unwrap_or_default() {
            "" | "default" => "This device".into(),
            home => format!("This device · {home}"),
        },
    }
}

fn quota_text(reading: &Reading) -> String {
    match reading {
        Ok(limits) => limits
            .iter()
            .flatten()
            .map(|l| match l.minutes {
                Some(m) if m < 1_440 => format!("{}h {}% left", m / 60, l.left),
                Some(m) if m < 43_200 => format!("Week {}% left", l.left),
                _ => format!("Month {}% left", l.left),
            })
            .collect::<Vec<_>>()
            .join(" · "),
        Err(e) => (*e).into(),
    }
}

impl Connections {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    #[cfg(windows)]
    pub fn has_form(&self) -> bool {
        !matches!(self.step, Step::List)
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
        if let Some(result) = self.job.as_ref().map(mpsc::Receiver::try_recv) {
            match result {
                Ok(done) => {
                    self.job = None;
                    self.flow = None;
                    match done {
                        Ok(Done::Offers(offers)) => self.offers = offers,
                        Ok(Done::Reviewed(review)) => self.step = Step::Review(review),
                        Ok(Done::Distros(names)) => self.host.distros = names,
                        Ok(Done::Profiles(items)) => self.profiles.items = items,
                        Ok(Done::Opened) => {
                            self.note = Some(("CLI started in a new window.", false));
                        }
                        Err(e) => {
                            self.note = Some((e, true));
                            if matches!(self.step, Step::Waiting(_)) {
                                match self.resume.take() {
                                    // Lists a profile directory this attempt may have made.
                                    Some(Step::Profiles(i)) => self.choose_profiles(i),
                                    Some(step) => self.step = step,
                                    None => {
                                        self.step = Step::Provider;
                                        self.load(None);
                                    }
                                }
                            }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(_) => {
                    self.job = None;
                    self.flow = None;
                }
            }
        }
        self.saved.take()
    }

    fn spawn(&mut self, work: impl FnOnce() -> Result<Done, &'static str> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
    }

    fn load(&mut self, provider: Option<&'static str>) {
        self.offers.clear();
        self.spawn(move || Ok(Done::Offers(offers(provider))));
    }

    fn choose_provider(&mut self, demo: bool) {
        if demo || self.passive {
            self.note = Some(("Open Orbit in normal mode to manage connections.", true));
            return;
        }
        if let Err(e) = crate::accounts::load() {
            self.note = Some((e, true));
            return;
        }
        self.note = None;
        self.step = Step::Provider;
        self.load(None);
    }

    /// Re-link starts where the account's login lives.
    fn reconnect(&mut self, method: &'static Method, record: &Value) {
        match crate::remote::linked(record) {
            Ok(Some(host)) => self.choose_host(method.provider, Some(host), true),
            _ => self.choose_method(method.provider),
        }
    }

    fn choose_method(&mut self, provider: &'static str) {
        self.note = None;
        self.step = Step::Method(provider);
        self.load(Some(provider));
    }

    fn leave(&mut self) {
        if let Some(flow) = self.flow.take() {
            let _ = flow.requests.send(oauth::Request::Cancel);
        }
        self.job = None;
        self.resume = None;
        self.step = Step::List;
        self.relink = None;
        self.confirm = false;
        self.email.clear();
        self.key.clear();
        self.code.clear();
    }

    pub(super) fn install_claude_hook(&mut self, demo: bool) {
        if demo || self.passive {
            self.note = Some(("Open Orbit in normal mode to manage connections.", true));
            return;
        }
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

    /// Entry point used by Settings and the welcome screen.
    pub(super) fn add(&mut self, demo: bool) {
        self.active = true;
        self.leave();
        self.choose_provider(demo);
    }

    pub(super) fn show(&mut self, ui: &mut Ui, names: &[String], logos: &Logos, demo: bool) {
        match self.step {
            Step::List => self.show_list(ui, names, logos, demo),
            Step::Provider => self.show_providers(ui, logos),
            Step::Method(provider) => self.show_methods(ui, provider, names.len(), logos),
            Step::Key(method) => self.show_key(ui, method, logos),
            Step::Host(provider) => self.show_host(ui, provider, logos),
            Step::Profiles(index) => self.show_profiles(ui, index, logos),
            Step::Waiting(provider) => self.show_waiting(ui, provider, logos),
            Step::Review(_) => self.show_review(ui, names, logos),
            Step::Detail(slot) => self.show_detail(ui, slot, names, logos, demo),
        }
    }

    fn heading(&self, ui: &Ui, logos: &Logos, mark: &str, title: &str, subtitle: &str) {
        let p = ui.painter();
        let x = if mark.is_empty() {
            148.
        } else {
            logos.paint(p, mark, pos2(166., 118.), 30.);
            196.
        };
        text(p, x, 118., title, 26., WHITE);
        fit(p, 148., 158., 688., subtitle, 14., GRAY);
    }

    fn footer(&mut self, ui: &mut Ui, title: &str) -> bool {
        if let Some((msg, err)) = self.note {
            fit(
                ui.painter(),
                148.,
                568.,
                688.,
                msg,
                13.,
                if err { RED } else { MINT },
            );
        }
        button(ui, area(148., 599., 140., 44.), title, FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
    }

    fn show_list(&mut self, ui: &mut Ui, names: &[String], logos: &Logos, demo: bool) {
        let p = ui.painter().clone();
        text(&p, 48., 118., "Accounts", 28., WHITE);
        let (line, color) = match self.note {
            Some((msg, err)) => (msg, if err { RED } else { MINT }),
            None => (
                "Sign-in stays with each provider's own CLI. Orbit reads quota only.",
                GRAY,
            ),
        };
        fit(&p, 48., 152., 510., line, 14., color);
        if button(ui, area(574., 98., 162., 44.), "Install hook", FIELD, MINT) {
            self.install_claude_hook(demo);
        }
        if button(ui, area(750., 98., 186., 44.), "Add account", MINT, BG) {
            self.add(demo);
        }
        let g = Grid::new(ui.ctx().content_rect().size(), 56.);
        let first = pager(ui, &mut self.scroll, names.len(), g);
        if names.is_empty() {
            text(
                &p,
                48.,
                240.,
                "No accounts linked yet. Choose Add account to start.",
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
            if resp.hovered() || resp.has_focus() {
                p.rect_filled(r, 14, Color32::from_rgb(36, 40, 46));
            }
            if resp.clicked() {
                self.note = None;
                self.confirm = false;
                self.step = Step::Detail(idx);
            }
            logos.paint(&p, name, pos2(72., y), 24.);
            fit(&p, 98., y, 440., name, 14., WHITE);
            let status = match self.results.get(idx) {
                Some(Ok(_)) if self.live.get(idx).copied().unwrap_or(false) => ("Live", MINT),
                Some(Ok(_)) => ("Cached", PERIWINKLE),
                Some(Err(e)) => (*e, GOLD),
                None => ("Pending", GRAY),
            };
            fit(&p, 560., y, 320., status.0, 13., status.1);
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
        if cfg!(windows) && button(ui, area(452., 620., 140., 42.), "Profiles", FIELD, WHITE) {
            self.open_profiles(demo);
        }
    }

    fn show_providers(&mut self, ui: &mut Ui, logos: &Logos) {
        self.heading(
            ui,
            logos,
            "",
            "Choose a provider",
            "Providers with live quota. Use Add subscription to track any other bill.",
        );
        if self.offers.is_empty() {
            text(ui.painter(), 148., 220., "Checking this device…", 15., MINT);
        }
        let mut providers: Vec<(&'static str, u8)> = Vec::new();
        for offer in &self.offers {
            let rank = if offer.signed_in.is_some() {
                0
            } else if offer.method.kind == Kind::Cli && offer.installed {
                1
            } else if offer.method.kind == Kind::Key {
                2
            } else {
                3
            };
            match providers.iter_mut().find(|p| p.0 == offer.method.provider) {
                Some(found) => found.1 = found.1.min(rank),
                None => providers.push((offer.method.provider, rank)),
            }
        }
        providers.sort_by_key(|p| p.1);
        let mut picked = None;
        for (i, (provider, rank)) in providers.iter().enumerate() {
            let r = area(
                148. + (i % 2) as f32 * 350.,
                188. + (i / 2) as f32 * 72.,
                338.,
                60.,
            );
            let resp = ui
                .interact(r, Id::new(("provider", *provider)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let p = ui.painter();
            p.rect_filled(
                r,
                16,
                if resp.hovered() || resp.has_focus() {
                    FIELD
                } else {
                    SURFACE
                },
            );
            logos.paint(p, provider, pos2(r.left() + 30., r.center().y), 26.);
            text(p, r.left() + 56., r.center().y - 10., *provider, 15., WHITE);
            let (status, color) = [
                ("Signed in on this device", MINT),
                ("CLI found", PERIWINKLE),
                ("API key", GRAY),
                ("CLI not installed", GOLD),
            ][usize::from(*rank)];
            text(p, r.left() + 56., r.center().y + 11., status, 12., color);
            if resp.clicked() {
                picked = Some(*provider);
            }
        }
        if let Some(provider) = picked {
            self.choose_method(provider);
        }
        if self.footer(ui, "Cancel") {
            self.leave();
        }
    }

    fn show_methods(&mut self, ui: &mut Ui, provider: &'static str, next: usize, logos: &Logos) {
        self.heading(
            ui,
            logos,
            provider,
            provider,
            "Choose how to connect this account.",
        );
        if self.offers.is_empty() {
            text(ui.painter(), 148., 220., "Checking this device…", 15., MINT);
        }
        enum Pick {
            Use(&'static Method),
            Login(&'static Method),
            Key(&'static Method),
            Guide(&'static str),
            Rescan,
            Host,
        }
        let mut pick = None;
        let mut y = 204.;
        for offer in &self.offers {
            let m = offer.method;
            let p = ui.painter();
            p.rect_filled(area(148., y - 14., 688., 108.), 16, SURFACE);
            text(p, 170., y + 8., m.label, 16., WHITE);
            let state = match (&offer.signed_in, offer.installed, m.kind) {
                (Some(email), ..) => format!("Signed in as {email}"),
                (None, _, Kind::Key) => "The key is stored encrypted on this device.".into(),
                (None, true, _) => "CLI installed, not signed in here.".into(),
                (None, false, _) => format!("Install {} first.", m.bin),
            };
            fit(p, 170., y + 32., 640., &state, 13., GRAY);
            let by = y + 46.;
            if m.kind == Kind::Key {
                if button(ui, area(170., by, 190., 44.), "Enter API key", MINT, BG) {
                    pick = Some(Pick::Key(m));
                }
            } else if !offer.installed {
                if button(ui, area(170., by, 190., 44.), "Install guide", MINT, BG) {
                    pick = Some(Pick::Guide(m.guide));
                }
                if button(ui, area(372., by, 140., 44.), "Check again", FIELD, WHITE) {
                    pick = Some(Pick::Rescan);
                }
            } else {
                let mut x = 170.;
                if offer.signed_in.is_some() {
                    if button(ui, area(x, by, 190., 44.), "Use this session", MINT, BG) {
                        pick = Some(Pick::Use(m));
                    }
                    x += 202.;
                }
                {
                    // Without isolation this replaces the CLI's only session, so it says so.
                    let title = match (&offer.signed_in, m.isolated) {
                        (Some(_), true) => "Sign in another",
                        (Some(_), false) => "Replace CLI sign-in",
                        (None, _) => "Sign in",
                    };
                    let primary = offer.signed_in.is_none();
                    if button(
                        ui,
                        area(x, by, 190., 44.),
                        title,
                        if primary { MINT } else { FIELD },
                        if primary { BG } else { WHITE },
                    ) {
                        pick = Some(Pick::Login(m));
                    }
                }
            }
            y += 122.;
        }
        if Self::offers_hosts(provider) {
            let title = if cfg!(windows) {
                "On WSL or SSH"
            } else {
                "On an SSH host"
            };
            if button(ui, area(300., 599., 190., 44.), title, FIELD, MINT) {
                pick = Some(Pick::Host);
            }
        }
        let slot = self.relink.unwrap_or(next);
        debug_assert!(slot <= next);
        match pick {
            Some(Pick::Use(m)) => {
                self.note = None;
                self.step = Step::Waiting(provider);
                self.spawn(move || review(m, "default", Staged(None)));
            }
            Some(Pick::Login(m)) => {
                self.note = None;
                self.step = Step::Waiting(provider);
                let (flow, worker) = oauth::channel();
                self.flow = Some(flow);
                self.spawn(move || sign_in(m, None, worker));
            }
            Some(Pick::Key(m)) => {
                self.note = None;
                self.step = Step::Key(m);
            }
            Some(Pick::Guide(url)) if !open_link(url) => {
                self.note = Some(("Could not open the setup guide.", true));
            }
            Some(Pick::Guide(_)) => {}
            Some(Pick::Rescan) => self.load(Some(provider)),
            Some(Pick::Host) => self.choose_host(provider, None, false),
            None => {}
        }
        if self.footer(ui, "Back") && matches!(self.step, Step::Method(_)) {
            self.step = Step::Provider;
            self.load(None);
        }
    }

    fn show_key(&mut self, ui: &mut Ui, m: &'static Method, logos: &Logos) {
        self.heading(ui, logos, m.provider, m.provider, m.label);
        field(
            ui,
            148.,
            210.,
            688.,
            "Account email",
            &mut self.email,
            "Used to tell accounts apart",
        );
        field(
            ui,
            148.,
            296.,
            688.,
            "API key",
            &mut self.key,
            "Paste the key",
        );
        if button(ui, area(148., 390., 190., 44.), "Check key", MINT, BG) {
            let email = self.email.trim().to_owned();
            let key = self.key.trim().to_owned();
            if !email.contains('@') || email.contains(char::is_whitespace) || key.is_empty() {
                self.note = Some(("Enter an account email and a key.", true));
            } else {
                self.note = None;
                self.step = Step::Waiting(m.provider);
                self.spawn(move || {
                    let record =
                        json!({"provider": m.provider, "via": m.id, "email": email, "key": key});
                    Ok(reviewed(record, None, Staged(None)))
                });
            }
        }
        if button(ui, area(350., 390., 190., 44.), "Get a key", FIELD, WHITE) && !open_link(m.guide)
        {
            self.note = Some(("Could not open the setup guide.", true));
        }
        if self.footer(ui, "Back") && matches!(self.step, Step::Key(_)) {
            self.key.clear();
            self.choose_method(m.provider);
        }
    }

    fn show_waiting(&mut self, ui: &mut Ui, provider: &'static str, logos: &Logos) {
        let subtitle = if self.flow.is_some() {
            "Approve the request in your browser."
        } else {
            "Checking the account…"
        };
        self.heading(ui, logos, provider, provider, subtitle);
        if let Some(flow) = &mut self.flow {
            if let Some(link) = flow.link.clone() {
                let p = ui.painter();
                p.rect_filled(area(148., 196., 688., 46.), 12, SURFACE);
                fit(p, 164., 219., 656., &link, 12., PERIWINKLE);
                if button(ui, area(148., 256., 170., 44.), "Open browser", MINT, BG) {
                    let _ = oauth::open_browser(provider, &link);
                }
                if button(ui, area(332., 256., 156., 44.), "Copy link", FIELD, WHITE) {
                    ui.ctx().copy_text(link);
                    self.note = Some(("Sign-in link copied to clipboard.", false));
                }
            }
            if let Some(device) = &flow.device {
                let p = ui.painter();
                text(p, 148., 330., "One-time code", 13., GRAY);
                text(p, 148., 356., device, 22., MINT);
            }
            field(
                ui,
                148.,
                398.,
                512.,
                "Code from the browser, if asked",
                &mut self.code,
                "Paste code",
            );
            if button(ui, area(674., 413., 162., 44.), "Submit code", FIELD, MINT)
                && !self.code.trim().is_empty()
            {
                let _ = flow
                    .requests
                    .send(oauth::Request::Code(self.code.trim().to_string()));
                self.code.clear();
            }
        }
        if self.footer(ui, "Cancel") {
            self.leave();
        }
    }

    fn show_review(&mut self, ui: &mut Ui, names: &[String], logos: &Logos) {
        let Step::Review(review) = &self.step else {
            return;
        };
        let record = review.record.clone();
        let provider = record["provider"].as_str().unwrap_or_default().to_string();
        let email = record["email"].as_str().unwrap_or_default().to_string();
        let account = record["account"].as_str().map(str::to_owned);
        let plan = review.plan.clone();
        let quota = quota_text(&review.reading);
        let rejected = matches!(review.reading, Err("Sign in required" | "Account changed"));
        self.heading(ui, logos, &provider, "Check the account", &provider);
        let p = ui.painter();
        p.rect_filled(area(148., 184., 688., 208.), 16, SURFACE);
        for (i, (label, value)) in [
            ("Account", Some(email.clone())),
            ("Location", Some(location(&record))),
            ("Workspace", account),
            ("Plan", plan),
            ("Quota", Some(quota)),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 210. + i as f32 * 39.;
            text(p, 172., y, label, 13., GRAY);
            fit(
                p,
                300.,
                y,
                512.,
                value.as_deref().unwrap_or("Not reported"),
                15.,
                WHITE,
            );
        }
        let profiles = crate::accounts::load().unwrap_or_default();
        let duplicate = profiles.iter().enumerate().position(|(i, p)| {
            Some(i) != self.relink
                && p["provider"] == record["provider"]
                && p["account"] == record["account"]
                && p["email"]
                    .as_str()
                    .is_some_and(|e| e.eq_ignore_ascii_case(&email))
        });
        // Re-linking with a different identity must be an explicit choice.
        let other = self.relink.and_then(|slot| {
            let old = profiles.get(slot)?;
            let same = old["provider"] == record["provider"]
                && old["account"] == record["account"]
                && old["email"]
                    .as_str()
                    .is_some_and(|e| e.eq_ignore_ascii_case(&email));
            let label = names.get(slot).cloned().unwrap_or_default();
            (!same).then(|| match old["account"].as_str() {
                Some(workspace) => format!("{label} (workspace {workspace})"),
                None => label,
            })
        });
        let mut save_at = None;
        if let Some(slot) = duplicate {
            text(p, 148., 414., "This account is already linked.", 14., GOLD);
            if button(ui, area(148., 440., 190., 44.), "Open it", MINT, BG) {
                self.leave();
                self.step = Step::Detail(slot);
                return;
            }
        } else if rejected {
            text(
                p,
                148.,
                414.,
                "The provider rejected this session. Sign in again.",
                14.,
                GOLD,
            );
            if button(ui, area(148., 440., 190., 44.), "Sign-in options", MINT, BG)
                && let Some(method) = link::method_of(&record)
            {
                let relink = self.relink;
                self.leave();
                self.relink = relink;
                self.reconnect(method, &record);
                return;
            }
        } else if let (Some(old), Some(slot)) = (other, self.relink) {
            fit(p, 148., 414., 688., &format!("Replaces {old}"), 14., GOLD);
            if button(ui, area(148., 440., 190., 44.), "Replace", MINT, BG) {
                save_at = Some(slot);
            }
            if button(ui, area(350., 440., 190., 44.), "Add as new", FIELD, WHITE) {
                save_at = Some(names.len());
            }
        } else if button(ui, area(148., 440., 190., 44.), "Save", MINT, BG) {
            save_at = Some(self.relink.unwrap_or(names.len()));
        }
        if let Some(slot) = save_at {
            let Step::Review(mut review) = std::mem::take(&mut self.step) else {
                return;
            };
            match crate::accounts::save(slot, review.record.clone()) {
                Ok(()) => {
                    // The saved account now owns the login directory.
                    review.staged.0 = None;
                    self.saved = Some((slot, review.reading, review.plan));
                    self.leave();
                    self.note = Some(("Account linked.", false));
                }
                Err(e) => {
                    self.note = Some((e, true));
                    self.step = Step::Review(review);
                }
            }
            ui.ctx().request_repaint();
            return;
        }
        if self.footer(ui, "Cancel") {
            self.leave();
        }
    }

    fn show_detail(
        &mut self,
        ui: &mut Ui,
        slot: usize,
        names: &[String],
        logos: &Logos,
        demo: bool,
    ) {
        let Some(name) = names.get(slot) else {
            self.step = Step::List;
            return;
        };
        let provider = name.rsplit_once(' ').map_or(name.as_str(), |p| p.0);
        self.heading(ui, logos, provider, provider, name);
        let record = crate::accounts::load()
            .ok()
            .and_then(|all| all.into_iter().nth(slot))
            .unwrap_or_default();
        let method = link::method_of(&record);
        let reading = self.results.get(slot).copied();
        let p = ui.painter();
        p.rect_filled(area(148., 190., 688., 196.), 16, SURFACE);
        let place = location(&record);
        let status = reading
            .as_ref()
            .map_or_else(|| "Pending".into(), quota_text);
        for (i, (label, value)) in [
            (
                "Connected through",
                method.map_or("Unsupported provider", |m| m.label),
            ),
            ("Location", place.as_str()),
            (
                "Workspace",
                record["account"].as_str().unwrap_or("Not reported"),
            ),
            ("Status", status.as_str()),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 222. + i as f32 * 44.;
            text(p, 172., y, label, 13., GRAY);
            fit(p, 320., y, 492., value, 15., WHITE);
        }
        let broken = matches!(reading, Some(Err("Sign in required" | "Account changed")));
        if let Some(m) = method {
            let title = if broken { "Sign in again" } else { "Re-link" };
            if button(
                ui,
                area(148., 410., 190., 44.),
                title,
                if broken { MINT } else { FIELD },
                if broken { BG } else { WHITE },
            ) {
                if demo || self.passive {
                    self.note = Some(("Open Orbit in normal mode to manage connections.", true));
                } else if !self.refreshing {
                    self.relink = Some(slot);
                    self.reconnect(m, &record);
                    return;
                } else {
                    self.note = Some(("Wait for the quota check to finish and try again.", true));
                }
            }
        }
        if cfg!(windows)
            && method.is_some_and(|m| m.kind == Kind::Cli && m.id != "copilot")
            && button(ui, area(552., 410., 190., 44.), "Open CLI", FIELD, MINT)
        {
            if demo || self.passive {
                self.note = Some(("Open Orbit in normal mode to manage connections.", true));
            } else if !self.busy() {
                self.note = Some(("Checking the account…", false));
                let record = record.clone();
                self.spawn(move || link::open(&record).map(|()| Done::Opened));
            }
        }
        let title = if self.confirm {
            "Confirm unlink"
        } else {
            "Unlink account"
        };
        if button(ui, area(350., 410., 190., 44.), title, FIELD, RED) {
            if demo || self.passive || self.refreshing {
                self.note = Some(("Wait for the quota check to finish and try again.", true));
            } else if self.confirm {
                match crate::accounts::unlink(slot) {
                    Ok(()) => {
                        self.saved = Some((slot, Err("Not linked"), None));
                        self.leave();
                        self.note = Some(("Account unlinked. The CLI stays signed in.", false));
                        ui.ctx().request_repaint();
                        return;
                    }
                    Err(e) => self.note = Some((e, true)),
                }
            } else {
                self.confirm = true;
            }
        }
        if self.footer(ui, "Back") {
            self.leave();
        }
    }
}
