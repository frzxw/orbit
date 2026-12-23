use super::*;
use crate::{data::Reading, providers::Update};
use std::sync::mpsc;

#[derive(Clone, Copy)]
enum Action {
    Link,
    Unlink,
    Open,
    Login(bool),
    Inspect,
    #[cfg(windows)]
    Host(&'static str),
}
#[cfg_attr(not(windows), allow(dead_code))]
enum Completed {
    Saved(Update),
    Review(String, Option<String>),
    Opened,
}
type Outcome = Result<Completed, &'static str>;
#[derive(Default)]
pub(crate) struct Connections {
    pub active: bool,
    pub passive: bool,
    pub refreshing: bool,
    pub status: Vec<Option<&'static str>>,
    adding: bool,
    pub add_subscription: bool,
    #[cfg(windows)]
    pub more_tools: bool,
    provider: String,
    accounts_page: usize,
    detected: Vec<&'static str>,
    profiles: bool,
    destination: usize,
    #[cfg(windows)]
    remote: super::remote_profiles::RemoteProfiles,
    kind: usize,
    profile: String,
    available: Vec<String>,
    page: usize,
    selected: Option<usize>,
    folder: String,
    #[cfg(windows)]
    host: String,
    #[cfg(windows)]
    host_id: String,
    #[cfg(windows)]
    saved_host: bool,
    confirm: bool,
    review: Option<(String, Option<String>)>,
    stop: Option<mpsc::Sender<()>>,
    pairing: bool,
    note: Option<(&'static str, bool)>,
    progress: &'static str,
    job: Option<mpsc::Receiver<Outcome>>,
}
impl Connections {
    #[cfg(windows)]
    pub fn editing(&self) -> bool {
        self.busy() || (self.active && self.has_form())
    }
    pub(super) fn has_form(&self) -> bool {
        self.adding || self.selected.is_some() || self.profiles
    }
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn update(&mut self, rows: &[Reading], live: &[bool], refreshing: bool) -> Option<Update> {
        self.refreshing = refreshing;
        self.status.clear();
        self.status.extend((0..rows.len()).map(|i| {
            Some(if live[i] {
                "Connected"
            } else if refreshing {
                "Checking…"
            } else {
                rows[i].err().unwrap_or("Cached")
            })
        }));
        let outcome = match self.job.as_ref()?.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => Err("The operation stopped. Try again."),
        };
        self.job = None;
        self.stop = None;
        match outcome {
            Ok(Completed::Saved(change)) => {
                self.selected = None;
                self.note = Some((
                    if change.1.is_ok() {
                        "Account verified and linked."
                    } else {
                        "Unlinked. Your billing records and CLI session are unchanged."
                    },
                    false,
                ));
                Some(change)
            }
            Ok(Completed::Review(email, id)) => {
                self.review = Some((email, id));
                self.note = None;
                None
            }
            Ok(Completed::Opened) => {
                self.note = Some(("CLI opened in a separate terminal.", false));
                None
            }
            Err(error) => {
                self.note = Some((error, true));
                None
            }
        }
    }
    fn start(&mut self, i: usize, action: Action, name: &str, demo: bool) {
        if self.busy() {
            return;
        }
        if demo || self.passive {
            self.note = Some(("Open Orbit in normal mode to manage connections.", true));
            return;
        }
        if self.refreshing && matches!(action, Action::Link | Action::Unlink) {
            self.note = Some(("Wait for the quota check to finish and try again.", true));
            return;
        }
        self.note = None;
        self.progress = match action {
            Action::Link => "Checking quota and linking the account…",
            Action::Unlink => "Unlinking the account…",
            Action::Open => "Opening CLI…",
            Action::Login(pairing) => {
                self.pairing = pairing;
                "Waiting for sign-in in the provider terminal…"
            }
            #[cfg(windows)]
            Action::Host("login" | "setup" | "pair") => {
                "Finish signing in or close the terminal to cancel."
            }
            #[cfg(windows)]
            Action::Host(_) => "Checking the selected host…",
            Action::Inspect => "Checking the selected Windows session…",
        };
        #[cfg(windows)]
        {
            if matches!(action, Action::Login(_)) {
                let stamp = chrono::Utc::now().timestamp_micros();
                self.folder = if name.starts_with("Codex") {
                    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
                        self.note = Some(("Windows profile unavailable.", true));
                        return;
                    };
                    std::path::PathBuf::from(root)
                        .join("Orbit")
                        .join(format!("codex-{stamp}"))
                        .display()
                        .to_string()
                } else {
                    format!("orbit-{stamp}")
                };
            }
            let folder = self.folder.trim().to_owned();
            let reviewed = self.review.clone();
            let (stop, stopped) = mpsc::channel();
            if matches!(action, Action::Login(_)) {
                self.stop = Some(stop);
            }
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
            let remote =
                if self.destination != 0 && matches!(action, Action::Host(_) | Action::Link) {
                    let target = if self.destination == 1 { "wsl" } else { "ssh" };
                    match crate::host_session::kind(&provider).and_then(|kind| {
                        crate::remote::Profile::new(target, &self.host, kind, &self.host_id)
                    }) {
                        Ok(v) => Some(v),
                        Err(e) => {
                            self.note = Some((e, true));
                            return;
                        }
                    }
                } else {
                    None
                };
            let (tx, rx) = mpsc::channel();
            self.job = Some(rx);
            std::thread::spawn(move || {
                let result = match action {
                    Action::Host(action) => {
                        remote.as_ref().ok_or("Invalid profile").and_then(|host| {
                            if action != "identity" {
                                host.apply(action)?;
                            }
                            let data = crate::host_session::identity(host)?;
                            Ok(Completed::Review(
                                data["email"].as_str().unwrap_or_default().into(),
                                data["account"].as_str().map(str::to_owned),
                            ))
                        })
                    }
                    Action::Open => crate::cli::open(i, false).map(|_| Completed::Opened),
                    Action::Login(pairing) => {
                        crate::sign_in::login(&provider, &folder, pairing, stopped)
                            .map(|(e, id)| Completed::Review(e, id))
                    }
                    Action::Inspect => crate::sign_in::inspect(&provider, &folder)
                        .map(|(e, id)| Completed::Review(e, id)),
                    Action::Link | Action::Unlink => crate::accounts::change(
                        i,
                        &provider,
                        &folder,
                        matches!(action, Action::Unlink),
                        &expected,
                        reviewed,
                        remote.as_ref(),
                    )
                    .map(Completed::Saved),
                };
                let _ = tx.send(result);
            });
        }
        #[cfg(not(windows))]
        let _ = (i, name);
    }
    pub(super) fn begin_link(&mut self, provider: &str, slot: usize) {
        self.active = true;
        self.adding = false;
        self.review = None;
        self.selected = Some(slot);
        self.provider = provider.into();
        self.folder.clear();
        self.confirm = false;
        self.note = None;
        self.destination = 0;
        #[cfg(windows)]
        self.choose_host(provider, None);
    }
    #[cfg(windows)]
    fn choose_host(&mut self, provider: &str, saved: Option<crate::remote::Profile>) {
        self.host.clear();
        self.host_id = "default".into();
        self.destination = 0;
        self.saved_host = saved.is_some();
        if let Some(host) = saved {
            self.destination = if host.target == "wsl" { 1 } else { 2 };
            self.host = host.host;
            self.host_id = host.name;
        } else if let Ok(kind) = crate::host_session::kind(provider)
            && crate::executable::executable(kind).is_none()
            && std::env::var_os("SystemRoot").is_some_and(|r| {
                std::path::PathBuf::from(r)
                    .join("System32/wsl.exe")
                    .exists()
            })
        {
            self.destination = 1;
        }
    }
    pub(super) fn open_profiles(&mut self, kind: usize, destination: usize) {
        self.active = true;
        self.kind = kind;
        self.destination = destination;
        self.profiles = true;
        self.load_destination();
    }
    fn load_destination(&mut self) {
        self.note = None;
        if self.destination == 0 {
            self.load_profiles();
        } else {
            #[cfg(windows)]
            self.remote
                .select(if self.destination == 2 { "ssh" } else { "wsl" });
        }
    }
    fn load_profiles(&mut self) {
        self.page = 0;
        self.profile.clear();
        self.note = None;
        #[cfg(windows)]
        {
            match crate::profiles::list(crate::profiles::TYPES[self.kind]) {
                Ok(items) => {
                    self.profile = items.first().cloned().unwrap_or_default();
                    self.available = items
                }
                Err(e) => {
                    self.note = Some((e, true));
                    self.available.clear();
                }
            }
        }
    }
    fn profile_view(&mut self, ui: &mut Ui, logos: &Logos) {
        let p = ui.painter().clone();
        text(&p, 148., 110., "Open a profile", 27., WHITE);
        #[cfg(windows)]
        if self.destination != 0 && self.remote.busy() {
            self.remote
                .show(ui, logos, if self.destination == 2 { "ssh" } else { "wsl" });
            return;
        }
        if self.selected.is_none()
            && let Some(i) = segments(
                ui,
                area(455., 88., 381., 44.),
                &["Windows", "WSL2", "SSH"],
                self.destination,
            )
            && i != self.destination
        {
            self.destination = i;
            self.load_destination();
        }
        if self.selected.is_some() {
            let provider = crate::catalog::MONITORED[self.kind];
            logos.paint(&p, provider, pos2(167., 174.), 26.);
            text(&p, 193., 174., provider, 18., WHITE);
        }
        if self.destination != 0 {
            #[cfg(windows)]
            if self
                .remote
                .show(ui, logos, if self.destination == 2 { "ssh" } else { "wsl" })
            {
                self.profiles = false;
            }
            return;
        }
        if self.selected.is_none()
            && let Some(i) = segments(
                ui,
                area(148., 154., 688., 44.),
                &["Codex", "Claude", "Antigravity CLI", "Antigravity app"],
                self.kind,
            )
        {
            self.kind = i;
            self.load_profiles();
        }
        text(
            &p,
            148.,
            232.,
            if self.selected.is_some() {
                "Select the profile you want to link."
            } else {
                "Open an existing profile or enter a new name for a separate sign-in."
            },
            14.,
            GRAY,
        );
        for (i, name) in self
            .available
            .iter()
            .skip(self.page * 6)
            .take(6)
            .enumerate()
        {
            let r = area(
                148. + 350. * (i % 2) as f32,
                258. + 54. * (i / 2) as f32,
                338.,
                44.,
            );
            if button(
                ui,
                r,
                "",
                if *name == self.profile {
                    SURFACE
                } else {
                    FIELD
                },
                WHITE,
            ) {
                self.profile.clone_from(name);
            }
            fit(
                &p,
                r.left() + 16.,
                r.center().y,
                306.,
                name,
                14.,
                if *name == self.profile { MINT } else { WHITE },
            );
        }
        if self.page > 0 && button(ui, area(148., 420., 105., 44.), "Previous", FIELD, WHITE) {
            self.page -= 1;
        }
        if (self.page + 1) * 6 < self.available.len()
            && button(ui, area(265., 420., 105., 44.), "Next", FIELD, WHITE)
        {
            self.page += 1;
        }
        let rows = self.available.len().clamp(1, 6).div_ceil(2);
        let field_y = if self.available.len() > 6 {
            488.
        } else {
            298. + 54. * rows as f32
        };
        let buttons_y = field_y + 84.;
        field(
            ui,
            148.,
            field_y,
            688.,
            "Profile name",
            &mut self.profile,
            "Lowercase letters, numbers, underscores or hyphens",
        );
        if button(ui, area(148., buttons_y, 110., 44.), "Back", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            self.profiles = false;
            self.note = None;
            return;
        }
        if self.selected.is_some() {
            if button(
                ui,
                area(664., buttons_y, 172., 44.),
                "Check session",
                MINT,
                BG,
            ) {
                #[cfg(windows)]
                {
                    let id = self.profile.trim();
                    if !self.available.iter().any(|s| s == id) {
                        self.note = Some(("Select a provider profile first.", true));
                        return;
                    }
                    self.folder = if self.kind == 0 {
                        crate::profiles::folder("codex", id)
                            .ok()
                            .flatten()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default()
                    } else {
                        id.into()
                    };
                    self.profiles = false;
                    if let Some(i) = self.selected {
                        let name = self.provider.clone();
                        self.start(i, Action::Inspect, &name, false);
                    }
                }
            }
            return;
        }
        let login = button(
            ui,
            area(510., buttons_y, 147., 44.),
            if self.kind == 3 {
                "New profile"
            } else {
                "Sign in"
            },
            FIELD,
            WHITE,
        );
        if login
            || button(
                ui,
                area(669., buttons_y, 167., 44.),
                "Open profile",
                MINT,
                BG,
            )
        {
            #[cfg(windows)]
            {
                let kind = crate::profiles::TYPES[self.kind];
                let id = self.profile.trim().to_string();
                if !login && !self.available.contains(&id) {
                    self.note = Some(("Select a profile or sign in first.", true));
                    return;
                }
                match crate::profiles::launch(kind, &id, login) {
                    Ok(()) => {
                        self.load_profiles();
                        self.profile = id;
                        self.note = Some((
                            "Profile started. Check the account before sending a prompt.",
                            false,
                        ));
                    }
                    Err(e) => self.note = Some((e, true)),
                }
            }
        }
    }
    pub(super) fn show(&mut self, ui: &mut Ui, names: &[String], logos: &Logos, demo: bool) {
        let p = ui.painter().clone();
        let g = Grid::new(ui.ctx().content_rect().size(), 72.).for_count(names.len(), 72.);
        let bottom = if self.profiles || self.adding || self.selected.is_some() {
            0.
        } else {
            g.bottom
        };
        if self.busy() {
            text(&p, 42., 657. + bottom, self.progress, 14., GRAY);
        } else if let Some((message, error)) = self.note {
            fit(
                &p,
                42.,
                657. + bottom,
                700.,
                message,
                14.,
                if error { RED } else { MINT },
            );
        } else if demo || self.passive {
            text(
                &p,
                42.,
                657. + bottom,
                "Connections are read-only in this mode.",
                14.,
                GRAY,
            );
        }
        if self.profiles {
            self.profile_view(ui, logos);
            return;
        }
        if self.adding {
            text(&p, 148., 113., "Add account", 28., WHITE);
            text(
                &p,
                148.,
                160.,
                "Choose a provider, then select Windows, WSL2 or SSH.",
                14.,
                GRAY,
            );
            for (k, name) in crate::catalog::MONITORED.iter().copied().enumerate() {
                let y = 198. + k as f32 * 66.;
                logos.paint(&p, name, pos2(173., y + 22.), 27.);
                text(&p, 206., y + 22., name, 16., WHITE);
                text(
                    &p,
                    427.,
                    y + 22.,
                    if self.detected.contains(&name) {
                        "Detected"
                    } else {
                        "Choose host"
                    },
                    14.,
                    GRAY,
                );
                if button(ui, area(683., y, 151., 44.), "Link account", FIELD, MINT) {
                    self.begin_link(name, names.len());
                }
            }
            p.hline(148.0..=836., 394., Stroke::new(1.0_f32, LINE));
            text(&p, 148., 438., "Track costs and renewal dates", 18., WHITE);
            text(
                &p,
                148.,
                478.,
                "Add Grok Build and other subscriptions without live quota.",
                14.,
                GRAY,
            );
            if button(
                ui,
                area(641., 416., 195., 44.),
                "Add subscription",
                FIELD,
                MINT,
            ) {
                self.adding = false;
                self.add_subscription = true;
            }
            #[cfg(windows)]
            if !demo
                && !self.passive
                && button(ui, area(148., 592., 182., 44.), "More CLIs", FIELD, WHITE)
            {
                self.adding = false;
                self.more_tools = true;
            }
            #[cfg(windows)]
            if !demo
                && !self.passive
                && button(
                    ui,
                    area(346., 592., 211., 44.),
                    "Remote profile",
                    FIELD,
                    MINT,
                )
            {
                self.adding = false;
                self.open_profiles(0, 2);
                return;
            }
            if button(ui, area(710., 592., 126., 44.), "Cancel", FIELD, WHITE)
                || ui.input(|i| i.key_pressed(Key::Escape))
            {
                self.adding = false;
            }
            return;
        }
        if let Some(i) = self.selected {
            let linked = i < names.len();
            let name = names.get(i).unwrap_or(&self.provider).clone();
            let name = &name;
            let codex = name.split_whitespace().next() == Some("Codex");
            logos.paint(&p, name, pos2(172., 147.), 34.);
            fit(&p, 203., 147., 632., name, 22., WHITE);
            let agy = name.starts_with("Antigravity");
            if self.stop.is_some() {
                text(&p, 148., 219., "Finish signing in", 22., WHITE);
                let steps = if self.pairing {
                    [
                        "Open the link shown in the Antigravity terminal.",
                        "Choose your Google account and approve the request.",
                        "Paste the authorization code in that same terminal and press Enter.",
                    ]
                } else {
                    [
                        "Use the browser opened by the provider or follow the link in its terminal.",
                        "Choose the account you want to link and approve the request.",
                        "Return here to review the signed-in account.",
                    ]
                };
                for (row, line) in steps.iter().enumerate() {
                    let y = 283. + row as f32 * 54.;
                    p.circle_filled(pos2(166., y), 17., FIELD);
                    label(&p, 166., y, Align2::CENTER_CENTER, row + 1, 14., MINT);
                    text(&p, 199., y, line, 15., WHITE);
                }
                text(
                    &p,
                    148.,
                    460.,
                    "Orbit never asks for your code. This step times out after 10 minutes.",
                    14.,
                    GRAY,
                );
                if (button(
                    ui,
                    area(650., 525., 186., 44.),
                    "Cancel sign-in",
                    FIELD,
                    WHITE,
                ) || ui.input(|i| i.key_pressed(Key::Escape)))
                    && let Some(stop) = self.stop.take()
                {
                    let _ = stop.send(());
                }
                return;
            }
            if let Some((email, workspace)) = &self.review {
                text(&p, 148., 215., "Review account", 22., WHITE);
                p.rect_filled(area(148., 254., 688., 122.), 20, SURFACE);
                fit(&p, 171., 294., 641., email, 18., WHITE);
                fit(
                    &p,
                    171.,
                    337.,
                    641.,
                    &self.review_location(workspace.as_deref()),
                    14.,
                    GRAY,
                );
                text(
                    &p,
                    148.,
                    418.,
                    "Orbit will check quota and save this link only if the account still matches.",
                    15.,
                    GRAY,
                );
                if !self.busy() {
                    if button(ui, area(552., 525., 104., 44.), "Back", FIELD, WHITE)
                        || ui.input(|i| i.key_pressed(Key::Escape))
                    {
                        self.review = None;
                        self.note = None;
                    } else if button(ui, area(668., 525., 168., 44.), "Verify and link", MINT, BG) {
                        self.start(i, Action::Link, name, demo);
                    }
                }
                return;
            }
            #[cfg(windows)]
            if !demo && !self.passive {
                if self.busy() {
                    text(&p, 148., 235., "Checking account", 17., WHITE);
                    if self.destination != 0 {
                        fit(
                            &p,
                            148.,
                            283.,
                            688.,
                            if self.destination == 1 {
                                "Use your Windows browser. If it stays closed, open the link in the terminal."
                            } else {
                                "Open the link in the terminal and follow the provider’s instructions."
                            },
                            14.,
                            GRAY,
                        );
                    }
                    return;
                }
                if let Some(dest) = segments(
                    ui,
                    area(148., 183., 688., 44.),
                    &["Windows", "WSL2", "SSH"],
                    self.destination,
                ) && dest != self.destination
                {
                    self.destination = dest;
                    self.host.clear();
                    self.host_id = "default".into();
                    self.note = None;
                    self.confirm = false;
                }
            }
            if self.destination == 0 {
                field(
                    ui,
                    148.,
                    252.,
                    520.,
                    if codex {
                        "Codex profile folder"
                    } else {
                        "Orbit CLI profile"
                    },
                    &mut self.folder,
                    if codex {
                        "Default Windows profile (.codex)"
                    } else {
                        "default"
                    },
                );
                if button(ui, area(680., 267., 156., 44.), "Use profile", FIELD, MINT)
                    && !self.busy()
                {
                    self.provider = name
                        .split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .to_owned();
                    self.kind = if codex {
                        0
                    } else if agy {
                        2
                    } else {
                        1
                    };
                    self.destination = 0;
                    self.profiles = true;
                    self.load_profiles();
                    self.note = None;
                    return;
                }
                text(
                    &p,
                    148.,
                    338.,
                    "Leave blank to check your default Windows session.",
                    14.,
                    GRAY,
                );
                p.hline(148.0..=836., 366., Stroke::new(1.0_f32, LINE));
                text(&p, 148., 396., "Sign in to a separate profile", 18., WHITE);
                text(
                    &p,
                    148.,
                    428.,
                    if agy {
                        "Pair with an authorization code in the agy terminal or sign in through your browser."
                    } else if codex {
                        "Sign in with ChatGPT in the browser. Your current Codex login stays active."
                    } else {
                        "Sign in with Claude Code in the browser. Your current login stays active."
                    },
                    14.,
                    GRAY,
                );
                if !self.busy() {
                    let pair = agy
                        && button(
                            ui,
                            area(148., 455., 159., 44.),
                            "Pair with code",
                            FIELD,
                            MINT,
                        );
                    if pair
                        || button(
                            ui,
                            area(if agy { 319. } else { 148. }, 455., 178., 44.),
                            if linked {
                                "Sign in again"
                            } else {
                                "Browser sign-in"
                            },
                            FIELD,
                            WHITE,
                        )
                    {
                        self.confirm = false;
                        self.start(i, Action::Login(pair), name, demo);
                        return;
                    }
                } else {
                    return;
                }
            } else {
                #[cfg(windows)]
                {
                    let ssh = self.destination == 2;
                    field(
                        ui,
                        148.,
                        252.,
                        392.,
                        if ssh { "SSH host" } else { "WSL distribution" },
                        &mut self.host,
                        if ssh { "user@server" } else { "default" },
                    );
                    field(
                        ui,
                        556.,
                        252.,
                        280.,
                        "Profile name",
                        &mut self.host_id,
                        "default",
                    );
                    fit(
                        &p,
                        148.,
                        339.,
                        688.,
                        "Use default for an existing login or name a separate profile.",
                        14.,
                        GRAY,
                    );
                    p.hline(148.0..=836., 366., Stroke::new(1.0_f32, LINE));
                    text(&p, 148., 396., "Sign in on this host", 18., WHITE);
                    fit(
                        &p,
                        148.,
                        428.,
                        688.,
                        if ssh {
                            "Open the link in the terminal and follow the provider’s instructions."
                        } else {
                            "Use your Windows browser. If it stays closed, open the link in the terminal."
                        },
                        14.,
                        GRAY,
                    );
                    if button(
                        ui,
                        area(148., 455., 187., 44.),
                        if linked {
                            "Sign in again"
                        } else {
                            "Browser sign-in"
                        },
                        FIELD,
                        MINT,
                    ) {
                        self.start(i, Action::Host("login"), name, demo);
                        return;
                    }
                    if !ssh
                        && (codex || agy)
                        && button(
                            ui,
                            area(347., 455., 157., 44.),
                            "Pair with code",
                            FIELD,
                            WHITE,
                        )
                    {
                        self.start(i, Action::Host("pair"), name, demo);
                        return;
                    }
                    if button(ui, area(686., 455., 150., 44.), "Set up", FIELD, WHITE) {
                        self.start(i, Action::Host("setup"), name, demo);
                        return;
                    }
                    fit(
                        &p,
                        148.,
                        607.,
                        688.,
                        "Set up installs the missing CLI and checks sign-in on this host.",
                        13.,
                        GRAY,
                    );
                }
            }
            if linked
                && !demo
                && !self.passive
                && button(
                    ui,
                    area(148., 525., 153., 44.),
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
                    self.start(i, Action::Unlink, name, demo);
                } else {
                    self.confirm = true;
                }
            }
            if (button(ui, area(552., 525., 104., 44.), "Cancel", FIELD, WHITE)
                || ui.input(|i| i.key_pressed(Key::Escape)))
                && !self.busy()
            {
                self.selected = None;
                self.note = None;
            }
            if button(ui, area(668., 525., 168., 44.), "Check session", MINT, BG) {
                #[cfg(windows)]
                if self.destination != 0 {
                    self.start(i, Action::Host("identity"), name, demo);
                    return;
                }
                self.start(i, Action::Inspect, name, demo);
            }
            return;
        }
        if !demo
            && !self.passive
            && !self.busy()
            && button(
                ui,
                area(555. + g.x, 101. + g.top, 184., 44.),
                "Add account",
                MINT,
                BG,
            )
        {
            self.adding = true;
            self.detected = crate::providers::detect();
            self.note = None;
            return;
        }
        if !demo
            && !self.passive
            && !self.busy()
            && button(
                ui,
                area(755. + g.x, 101. + g.top, 184., 44.),
                "Open a profile",
                FIELD,
                MINT,
            )
        {
            self.open_profiles(self.kind, 0);
            return;
        }
        text(&p, 40. - g.x, 114. + g.top, "Accounts", 27., WHITE);
        text(
            &p,
            40. - g.x,
            151. + g.top,
            "Link accounts to check quota. Open a profile to switch sessions.",
            15.,
            GRAY,
        );
        p.rect_filled(
            area(24. - g.x, 187. + g.top, 936. + 2. * g.x, 432. + g.height()),
            22,
            SURFACE,
        );
        if names.is_empty() {
            let cy = 403. + (g.top + g.bottom) * 0.5;
            for (i, name) in crate::catalog::MONITORED.iter().enumerate() {
                let center = pos2(438. + 54. * i as f32, cy - 38.);
                p.circle_filled(center, 23., FIELD);
                logos.paint(&p, name, center, 24.);
            }
            label(
                &p,
                492.,
                cy + 12.,
                Align2::CENTER_CENTER,
                "No linked accounts",
                20.,
                WHITE,
            );
            label(
                &p,
                492.,
                cy + 44.,
                Align2::CENTER_CENTER,
                if demo || self.passive {
                    "Connections are read-only in this mode."
                } else {
                    "Choose Add account to connect a CLI profile."
                },
                14.,
                GRAY,
            );
        }
        pager(ui, &mut self.accounts_page, names.len(), g);
        for (pos, (i, name)) in names
            .iter()
            .enumerate()
            .skip(self.accounts_page * g.rows)
            .take(g.rows)
            .enumerate()
        {
            let y = 223. + g.top + 72. * pos as f32;
            let linked = name.contains(' ');
            if pos > 0 {
                p.hline(
                    (94. - g.x)..=(939. + g.x),
                    y - 36.,
                    Stroke::new(1.0_f32, LINE),
                );
            }
            logos.paint(&p, name, pos2(61. - g.x, y), 27.);
            fit(&p, 93. - g.x, y, 337. + g.x, name, 15., WHITE);
            let status = if demo {
                "Demo"
            } else if linked {
                self.status.get(i).copied().flatten().unwrap_or("Checking…")
            } else {
                "Not linked"
            };
            fit(
                &p,
                440.,
                y,
                210. + g.x,
                status,
                14.,
                if status == "Connected" { MINT } else { GRAY },
            );
            let needs_login = matches!(
                status,
                "Sign in required" | "Sign in to agy" | "Check agy login" | "Check CLI login"
            );
            if linked
                && !demo
                && !self.passive
                && !self.busy()
                && button(
                    ui,
                    area(658. + g.x, y - 22., 128., 44.),
                    if needs_login {
                        "Sign in again"
                    } else {
                        "Open CLI"
                    },
                    FIELD,
                    MINT,
                )
            {
                if !needs_login {
                    self.start(i, Action::Open, name, demo);
                    return;
                }
                self.manage(i, name, demo);
                #[cfg(windows)]
                if self.destination != 0 {
                    if self.saved_host {
                        self.start(i, Action::Host("login"), name, demo);
                    }
                } else if crate::host_session::kind(
                    name.split_whitespace().next().unwrap_or_default(),
                )
                .is_ok_and(|kind| crate::executable::executable(kind).is_some())
                {
                    self.start(i, Action::Login(false), name, demo);
                }
                return;
            }
            if button(
                ui,
                area(800. + g.x, y - 22., 134., 44.),
                if linked { "Manage" } else { "Link account" },
                FIELD,
                WHITE,
            ) && !self.busy()
            {
                self.manage(i, name, demo);
            }
        }
    }

    fn review_location(&self, workspace: Option<&str>) -> String {
        #[cfg(windows)]
        if self.destination != 0 {
            let target = if self.destination == 1 { "WSL2" } else { "SSH" };
            let host = if self.host.is_empty() {
                "default"
            } else {
                &self.host
            };
            return format!(
                "{target}   {host}   {}   {}",
                self.host_id,
                workspace.unwrap_or_default()
            );
        }
        match workspace {
            Some(w) => format!("Workspace  {w}"),
            None => format!(
                "Profile  {}",
                if self.folder.trim().is_empty() {
                    "default"
                } else {
                    self.folder.trim()
                }
            ),
        }
    }

    fn manage(&mut self, i: usize, _name: &str, _demo: bool) {
        self.review = None;
        self.selected = Some(i);
        self.folder.clear();
        self.destination = 0;
        #[cfg(windows)]
        if !_demo
            && !self.passive
            && let Some(profiles) = crate::native::profiles()
            && let Some(p) = profiles.get(i)
        {
            self.folder = p["home"].as_str().unwrap_or_default().into();
            self.choose_host(
                _name.split_whitespace().next().unwrap_or_default(),
                crate::host_session::linked(p).ok().flatten(),
            );
        }
        self.note = None;
        self.confirm = false;
    }
}
