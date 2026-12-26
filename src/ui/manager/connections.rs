//! One linking flow for every provider: choose provider, choose method, sign in,
//! review the identity, then save. Nothing is stored before the review.
mod overview;
mod places;
use super::*;
use crate::{data::Reading, install, link, oauth, providers};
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
    /// Profiles found and whether their CLI is installed.
    Profiles(Vec<(String, Option<String>)>, bool),
    Opened,
    Installed,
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
    /// Account names and where each one signs in.
    places: Option<(Vec<String>, Vec<String>)>,
    /// A menu was open when the frame started, so Escape belongs to it.
    menu: bool,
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
            // These answer through their CLI, which is too slow for the provider list.
            let slow = matches!(method.id, "copilot" | "amp" | "muse");
            let ask = !slow || (installed && provider.is_some());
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
    use crate::ui::locale::tr;
    match reading {
        Ok(limits) => limits
            .iter()
            .flatten()
            .enumerate()
            .map(|(i, l)| {
                let left = format!("{}% left", l.left);
                format!("{} {}", tr(&overview::window_name(l, i)), tr(&left))
            })
            .collect::<Vec<_>>()
            .join(" · "),
        Err(e) => (*e).into(),
    }
}

const KEY_NOTE: &str = if cfg!(windows) {
    "The key is stored encrypted on this device."
} else {
    "The key is stored in a file only your user can read."
};
const CAN_INSTALL: &str = "Orbit can install it from ";
const WHERE: &str = "Choose where this login lives, then how to connect it.";

/// Title and state on the left, actions on the right. `y` is the middle of a 76 px card row.
fn option_row(
    ui: &mut Ui,
    y: f32,
    title: &str,
    state: &str,
    items: &[(&str, Color32, Color32)],
) -> Option<usize> {
    let (clicked, left) = actions(ui, 816., y - 22., items);
    let p = ui.painter();
    fit(p, 170., y - 11., left - 178., title, 15., WHITE);
    fit(p, 170., y + 12., left - 178., state, 13., GRAY);
    clicked
}

fn waiting(ui: &Ui, y: f32, line: &str) {
    let mut x = 170.;
    if ui.style().animation_time > 0. {
        egui::Spinner::new()
            .color(MINT)
            .paint_at(ui, area(x, y - 8., 16., 16.));
        x += 28.;
    }
    text(ui.painter(), x, y, line, 15., WHITE);
}

impl Connections {
    pub fn busy(&self) -> bool {
        // A saved change counts until the rows follow it.
        self.job.is_some() || self.saved.is_some()
    }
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
                    oauth::Prompt::Installed => flow.installing = None,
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
                        Ok(Done::Profiles(items, installed)) => {
                            self.profiles.items = items;
                            self.profiles.missing = !installed;
                        }
                        Ok(Done::Opened) => {
                            self.note = Some(("CLI started in a new window.", false));
                        }
                        Ok(Done::Installed) => {
                            self.resume();
                            self.note = Some(("CLI installed.", false));
                        }
                        Err(e) => {
                            self.note = Some((e, true));
                            if matches!(self.step, Step::Waiting(_)) {
                                self.resume();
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

    /// Return to the page that started the attempt, with its entries intact.
    fn resume(&mut self) {
        match self.resume.take() {
            // Lists a profile directory this attempt may have made.
            Some(Step::Profiles(i)) => self.choose_profiles(i),
            // The attempt may have installed the CLI before it stopped.
            Some(Step::Method(provider)) if self.offers.iter().any(|o| !o.installed) => {
                self.step = Step::Method(provider);
                self.load(Some(provider));
            }
            Some(step) => self.step = step,
            None => {
                self.step = Step::Provider;
                self.load(None);
            }
        }
    }

    /// Show the waiting page while `work` runs.
    fn attempt(
        &mut self,
        provider: &'static str,
        work: impl FnOnce() -> Result<Done, &'static str> + Send + 'static,
    ) {
        self.note = None;
        self.resume = Some(std::mem::replace(&mut self.step, Step::Waiting(provider)));
        self.spawn(work);
    }

    /// Install a missing CLI, then go on with `next`.
    fn install(
        &mut self,
        bin: &'static str,
        provider: &'static str,
        next: impl FnOnce(oauth::Worker) -> Result<Done, &'static str> + Send + 'static,
    ) {
        let (mut flow, worker) = oauth::channel();
        flow.installing = install::source(bin);
        self.attempt(provider, move || {
            install::run(bin, &worker)?;
            next(worker)
        });
        self.flow = Some(flow);
    }

    /// One step back: to the account being re-linked, or to the provider list.
    fn back(&mut self) {
        self.note = None;
        if let Some(slot) = self.relink {
            self.leave();
            self.step = Step::Detail(slot);
        } else {
            self.key.clear();
            self.step = Step::Provider;
            self.load(None);
        }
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
        // Nothing to choose when an API key is the only way in.
        let mut methods = METHODS.iter().filter(|m| m.provider == provider);
        if let (Some(m), None) = (methods.next(), methods.next())
            && m.kind == Kind::Key
        {
            self.step = Step::Key(m);
            return;
        }
        self.step = Step::Method(provider);
        self.load(Some(provider));
    }

    fn leave(&mut self) {
        if let Some(flow) = self.flow.take() {
            let _ = flow.requests.send(oauth::Request::Cancel);
        }
        self.job = None;
        self.resume = None;
        self.places = None;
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

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        names: &[String],
        logos: &Logos,
        demo: bool,
        mode: crate::ui::quota::Mode,
    ) {
        self.menu = egui::Popup::is_any_open(ui.ctx());
        if self.relink.is_none() {
            let step = match self.step {
                Step::Provider => Some("Step 1 of 3"),
                Step::Method(_) | Step::Key(_) | Step::Host(_) => Some("Step 2 of 3"),
                Step::Review(_) => Some("Step 3 of 3"),
                _ => None,
            };
            if let Some(step) = step {
                let p = ui.painter();
                label(p, 836., 110., Align2::RIGHT_CENTER, step, 13., GRAY);
            }
        }
        match self.step {
            Step::List => self.show_list(ui, names, logos, demo, mode),
            Step::Provider => self.show_providers(ui, logos),
            Step::Method(provider) => self.show_methods(ui, provider, logos),
            Step::Key(method) => self.show_key(ui, method, logos),
            Step::Host(provider) => self.show_host(ui, provider, logos),
            Step::Profiles(index) => self.show_profiles(ui, index, logos),
            Step::Waiting(provider) => self.show_waiting(ui, provider, logos),
            Step::Review(_) => self.show_review(ui, names, logos),
            Step::Detail(slot) => self.show_detail(ui, slot, names, logos, demo, mode),
        }
    }

    /// Message line and right-aligned actions. The first action also answers Escape.
    fn footer(&self, ui: &mut Ui, items: &[(&str, Color32, Color32)]) -> Option<usize> {
        if let Some((msg, err)) = self.note {
            let color = if err { RED } else { MINT };
            fit(ui.painter(), 148., 580., 688., msg, 13., color);
        }
        let escape = !self.menu && ui.input(|i| i.key_pressed(Key::Escape));
        actions(ui, 836., 599., items).0.or(escape.then_some(0))
    }

    /// Where the login lives: this device, WSL or SSH.
    fn show_place(&mut self, ui: &mut Ui, provider: &'static str) {
        let titles: &[&str] = if cfg!(windows) {
            &["This device", "WSL", "SSH"]
        } else {
            &["This device", "SSH"]
        };
        let last = titles.len() - 1;
        let selected = match self.step {
            Step::Host(_) if self.host.ssh => last,
            Step::Host(_) => 1,
            _ => 0,
        };
        match segments(ui, area(148., 186., 688., 44.), titles, selected) {
            Some(i) if i == selected => {}
            Some(0) => self.choose_method(provider),
            Some(i) if matches!(self.step, Step::Host(_)) => self.move_host(i == last),
            Some(i) => {
                self.choose_host(provider, None, false);
                self.move_host(i == last);
            }
            None => {}
        }
    }

    fn show_providers(&mut self, ui: &mut Ui, logos: &Logos) {
        heading(
            ui,
            logos,
            "",
            "Choose a provider",
            "Orbit reads live quota for these. Track any other bill from Plans.",
        );
        if self.offers.is_empty() {
            waiting(ui, 224., "Checking this device…");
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
                148. + (i % 3) as f32 * 232.,
                186. + (i / 3) as f32 * 64.,
                224.,
                56.,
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
        if self.footer(ui, &[("Cancel", FIELD, WHITE)]).is_some() {
            self.leave();
        }
    }

    fn show_methods(&mut self, ui: &mut Ui, provider: &'static str, logos: &Logos) {
        let hosts = Self::offers_hosts(provider);
        heading(
            ui,
            logos,
            provider,
            provider,
            if hosts {
                WHERE
            } else {
                "Choose how to connect this account."
            },
        );
        let mut top = 186.;
        if hosts {
            self.show_place(ui, provider);
            if !matches!(self.step, Step::Method(_)) {
                return;
            }
            top = 246.;
        }
        if self.offers.is_empty() {
            waiting(ui, top + 38., "Checking this device…");
        } else {
            card(ui.painter(), top, 76., self.offers.len());
        }
        if self
            .offers
            .iter()
            .any(|o| o.method.isolated && o.signed_in.is_some())
        {
            fit(
                ui.painter(),
                170.,
                top + 76. * self.offers.len() as f32 + 24.,
                644.,
                "A separate sign-in keeps tracking when you switch accounts in the CLI.",
                13.,
                GRAY,
            );
        }
        let mut pick = None;
        for (i, offer) in self.offers.iter().enumerate() {
            let m = offer.method;
            let y = top + 38. + 76. * i as f32;
            let state = match (&offer.signed_in, offer.installed, m.kind) {
                (Some(email), ..) => format!("Signed in as {email}"),
                (None, _, Kind::Key) => KEY_NOTE.into(),
                (None, true, _) => "CLI installed, not signed in here.".into(),
                (None, false, _) => match install::source(m.bin) {
                    Some(from) => format!("{CAN_INSTALL}{from}"),
                    None => format!("Install {} first.", m.bin),
                },
            };
            let items: &[_] = match (&offer.signed_in, offer.installed, m.kind) {
                (_, _, Kind::Key) => &[("Enter API key", MINT, BG)],
                (_, false, _) if install::source(m.bin).is_some() => &[
                    ("Install guide", FIELD, WHITE),
                    ("Install and sign in", MINT, BG),
                ],
                (_, false, _) => &[("Check again", FIELD, WHITE), ("Install guide", MINT, BG)],
                (None, ..) => &[("Sign in", MINT, BG)],
                (Some(_), ..) if m.isolated => &[
                    ("Use this session", FIELD, WHITE),
                    ("Separate sign-in", MINT, BG),
                ],
                // Without isolation this replaces the CLI's only session, so it says so.
                (Some(_), ..) => &[
                    ("Replace CLI sign-in", FIELD, WHITE),
                    ("Use this session", MINT, BG),
                ],
            };
            if let Some(i) = option_row(ui, y, m.label, &state, items) {
                pick = Some((m, items[i].0));
            }
        }
        match pick {
            Some((m, "Use this session")) => {
                self.attempt(provider, move || review(m, "default", Staged(None)));
            }
            Some((m, "Enter API key")) => {
                self.note = None;
                self.step = Step::Key(m);
            }
            Some((m, "Install guide")) if open_link(m.guide) => {}
            Some((_, "Install guide")) => {
                self.note = Some(("Could not open the setup guide.", true));
            }
            Some((_, "Check again")) => self.load(Some(provider)),
            Some((m, "Install and sign in")) => {
                self.install(m.bin, provider, move |worker| sign_in(m, None, worker))
            }
            Some((m, _)) => {
                let (flow, worker) = oauth::channel();
                self.attempt(provider, move || sign_in(m, None, worker));
                self.flow = Some(flow);
            }
            None => {}
        }
        if self.footer(ui, &[("Back", FIELD, WHITE)]).is_some()
            && matches!(self.step, Step::Method(_))
        {
            self.back();
        }
    }

    fn show_key(&mut self, ui: &mut Ui, m: &'static Method, logos: &Logos) {
        heading(ui, logos, m.provider, m.provider, KEY_NOTE);
        field(
            ui,
            148.,
            200.,
            688.,
            "Account email",
            &mut self.email,
            "Used to tell accounts apart",
        );
        field(
            ui,
            148.,
            280.,
            688.,
            "API key",
            &mut self.key,
            "Paste the key",
        );
        let w = title_width(ui, "Get a key");
        if button(ui, area(148., 599., w, 44.), "Get a key", FIELD, MINT) && !open_link(m.guide) {
            self.note = Some(("Could not open the setup guide.", true));
        }
        match self.footer(ui, &[("Back", FIELD, WHITE), ("Check key", MINT, BG)]) {
            Some(0) => {
                self.key.clear();
                let only = METHODS.iter().filter(|x| x.provider == m.provider).count() == 1;
                if only {
                    self.back();
                } else {
                    self.choose_method(m.provider);
                }
            }
            Some(_) => {
                let email = self.email.trim().to_owned();
                let key = self.key.trim().to_owned();
                if !email.contains('@') || email.contains(char::is_whitespace) || key.is_empty() {
                    self.note = Some(("Enter an account email and a key.", true));
                } else {
                    self.attempt(m.provider, move || {
                        let record = json!({"provider": m.provider, "via": m.id, "email": email, "key": key});
                        Ok(reviewed(record, None, Staged(None)))
                    });
                }
            }
            None => {}
        }
    }

    fn show_waiting(&mut self, ui: &mut Ui, provider: &'static str, logos: &Logos) {
        let installing = self.flow.as_ref().and_then(|f| f.installing);
        let subtitle = if installing.is_some() {
            "Orbit runs the official installer. This can take a few minutes."
        } else if self.flow.is_some() {
            "Approve the request in your browser."
        } else {
            "Orbit reads the account and its quota before saving anything."
        };
        heading(ui, logos, provider, provider, subtitle);
        card(ui.painter(), 186., 76., 1);
        let link = self.flow.as_ref().and_then(|f| f.link.clone());
        if let Some(link) = link {
            let items = [("Copy link", FIELD, WHITE), ("Open browser", MINT, BG)];
            match option_row(ui, 224., "Sign-in page", &link, &items) {
                Some(0) => {
                    ui.ctx().copy_text(link);
                    self.note = Some(("Sign-in link copied to clipboard.", false));
                }
                Some(_) => {
                    let _ = oauth::open_browser(provider, &link);
                }
                None => {}
            }
        } else if let Some(from) = installing {
            waiting(ui, 224., &format!("Installing from {from}"));
        } else if self.flow.is_some() {
            waiting(ui, 224., "Starting sign-in…");
        } else {
            waiting(ui, 224., "Checking the account…");
        }
        if let Some(flow) = &mut self.flow
            && installing.is_none()
        {
            let mut y = 292.;
            if let Some(device) = flow.device.clone() {
                let p = ui.painter();
                card(p, 278., 76., 1);
                text(p, 170., 304., "One-time code", 13., GRAY);
                text(p, 170., 330., &device, 20., MINT);
                let copy = [("Copy code", FIELD, WHITE)];
                if actions(ui, 816., 294., &copy).0.is_some() {
                    ui.ctx().copy_text(device);
                    self.note = Some(("Code copied to clipboard.", false));
                }
                y = 384.;
            }
            let submit = [("Submit code", FIELD, MINT)];
            let (clicked, left) = actions(ui, 836., y + 15., &submit);
            field(
                ui,
                148.,
                y,
                left - 148.,
                "Code from the browser, if asked",
                &mut self.code,
                "Paste code",
            );
            if clicked.is_some() && !self.code.trim().is_empty() {
                let _ = flow
                    .requests
                    .send(oauth::Request::Code(self.code.trim().to_string()));
                self.code.clear();
            }
        }
        if self.footer(ui, &[("Cancel", FIELD, WHITE)]).is_some() {
            if let Some(flow) = self.flow.take() {
                let _ = flow.requests.send(oauth::Request::Cancel);
            }
            self.job = None;
            self.code.clear();
            self.note = None;
            self.resume();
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
        heading(
            ui,
            logos,
            &provider,
            "Check the account",
            "Nothing is saved until you confirm.",
        );
        let p = ui.painter().clone();
        let place = location(&record);
        facts(
            &p,
            186.,
            &[
                ("Account", &email),
                ("Location", &place),
                ("Workspace", account.as_deref().unwrap_or("Not reported")),
                ("Plan", plan.as_deref().unwrap_or("Not reported")),
                ("Quota", &quota),
            ],
        );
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
        let cancel = ("Cancel", FIELD, WHITE);
        let (line, items) = if duplicate.is_some() {
            (
                Some("This account is already linked.".into()),
                vec![cancel, ("Open it", MINT, BG)],
            )
        } else if rejected {
            (
                Some("The provider rejected this session. Sign in again.".into()),
                vec![cancel, ("Sign-in options", MINT, BG)],
            )
        } else if let Some(old) = other {
            (
                Some(format!("Replaces {old}")),
                vec![cancel, ("Add as new", FIELD, WHITE), ("Replace", MINT, BG)],
            )
        } else {
            (None, vec![cancel, ("Save", MINT, BG)])
        };
        if let Some(line) = line {
            fit(&p, 170., 430., 644., &line, 14., GOLD);
        }
        let save_at = match self.footer(ui, &items).map(|i| items[i].0) {
            Some("Cancel") => {
                self.leave();
                return;
            }
            Some("Open it") => {
                self.leave();
                self.step = duplicate.map_or(Step::List, Step::Detail);
                return;
            }
            Some("Sign-in options") => {
                if let Some(method) = link::method_of(&record) {
                    let relink = self.relink;
                    self.leave();
                    self.relink = relink;
                    self.reconnect(method, &record);
                }
                return;
            }
            Some("Add as new") => Some(names.len()),
            Some(_) => Some(self.relink.unwrap_or(names.len())),
            None => None,
        };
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
        }
    }
}
