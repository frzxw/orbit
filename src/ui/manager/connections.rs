use super::*;
use crate::{data::Reading, providers::Update};
use std::sync::mpsc;

#[derive(Clone, Copy)]
enum Action {
    Link,
    Unlink,
    Open,
    Login,
}
type Outcome = Result<Option<Update>, &'static str>;
#[derive(Default)]
pub(crate) struct Connections {
    pub active: bool,
    pub passive: bool,
    pub refreshing: bool,
    pub status: [Option<&'static str>; 6],
    profiles: bool,
    kind: usize,
    profile: String,
    available: Vec<String>,
    page: usize,
    selected: Option<usize>,
    folder: String,
    confirm: bool,
    note: Option<(&'static str, bool)>,
    progress: &'static str,
    job: Option<mpsc::Receiver<Outcome>>,
}
impl Connections {
    #[cfg(windows)]
    pub fn editing(&self) -> bool {
        self.busy() || (self.active && (self.selected.is_some() || self.profiles))
    }
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn update(
        &mut self,
        rows: &[Reading; 6],
        live: &[bool; 6],
        refreshing: bool,
    ) -> Option<Update> {
        self.refreshing = refreshing;
        self.status = std::array::from_fn(|i| {
            Some(if live[i] {
                "Connected"
            } else if refreshing {
                "Checking…"
            } else {
                rows[i].err().unwrap_or("Cached")
            })
        });
        let outcome = match self.job.as_ref()?.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => Err("The operation stopped. Try again."),
        };
        self.job = None;
        match outcome {
            Ok(Some(change)) => {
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
            Ok(None) => {
                self.note = Some(("Codex opened in a separate terminal.", false));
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
            Action::Open => "Opening Codex…",
            Action::Login => "Starting Codex sign-in…",
        };
        #[cfg(windows)]
        {
            let folder = self.folder.clone();
            let expected = name
                .split_once(' ')
                .map(|v| v.1)
                .unwrap_or_default()
                .to_owned();
            let (tx, rx) = mpsc::channel();
            self.job = Some(rx);
            std::thread::spawn(move || {
                let result = match action {
                    Action::Open | Action::Login => {
                        crate::cli::open(i, matches!(action, Action::Login), false).map(|_| None)
                    }
                    Action::Link | Action::Unlink => crate::accounts::change(
                        i,
                        &folder,
                        matches!(action, Action::Unlink),
                        &expected,
                    )
                    .map(Some),
                };
                let _ = tx.send(result);
            });
        }
        #[cfg(not(windows))]
        let _ = (i, name);
    }
    fn load_profiles(&mut self) {
        self.page = 0;
        self.profile.clear();
        self.note = None;
        #[cfg(windows)]
        {
            match crate::profiles::list(crate::profiles::TYPES[self.kind]) {
                Ok(items) => self.available = items,
                Err(e) => {
                    self.note = Some((e, true));
                    self.available.clear();
                }
            }
        }
    }
    fn profile_view(&mut self, ui: &mut Ui) {
        let p = ui.painter().clone();
        text(&p, 148., 110., "Open a profile", 27., WHITE);
        if let Some(i) = segments(
            ui,
            area(148., 154., 688., 44.),
            &["Codex", "Claude", "Antigravity CLI", "Antigravity app"],
            self.kind,
        ) {
            self.kind = i;
            self.load_profiles();
        }
        text(
            &p,
            148.,
            232.,
            "Choose a profile or create one. Check the signed-in account in the app.",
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
        field(
            ui,
            148.,
            488.,
            688.,
            "Profile name",
            &mut self.profile,
            "Lowercase letters, numbers, underscores or hyphens",
        );
        if button(ui, area(148., 572., 110., 44.), "Back", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            self.profiles = false;
            self.note = None;
            return;
        }
        let login = button(
            ui,
            area(510., 572., 147., 44.),
            if self.kind == 3 {
                "New profile"
            } else {
                "Sign in"
            },
            FIELD,
            WHITE,
        );
        if login || button(ui, area(669., 572., 167., 44.), "Open profile", MINT, BG) {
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
    pub fn show(&mut self, ui: &mut Ui, names: &[String; 6], logos: &Logos, demo: bool) {
        let p = ui.painter().clone();
        if self.busy() {
            text(&p, 42., 657., self.progress, 14., GRAY);
        } else if let Some((message, error)) = self.note {
            fit(
                &p,
                42.,
                657.,
                900.,
                message,
                14.,
                if error { RED } else { MINT },
            );
        } else if demo || self.passive {
            text(
                &p,
                42.,
                657.,
                "Connections are read-only in this mode.",
                14.,
                GRAY,
            );
        }
        if self.profiles {
            self.profile_view(ui);
            return;
        }
        if let Some(i) = self.selected {
            let linked = names[i].contains(' ');
            let name = &names[i];
            logos.paint(&p, i, pos2(172., 147.), 34.);
            fit(&p, 203., 147., 632., name, 22., WHITE);
            text(&p, 148., 205., "Link a Windows session", 18., WHITE);
            if i < 4 {
                field(
                    ui,
                    148.,
                    256.,
                    688.,
                    "Codex profile folder",
                    &mut self.folder,
                    "Default Windows profile (.codex)",
                );
                if button(
                    ui,
                    area(148., 334., 136., 44.),
                    "Sign in to Codex",
                    FIELD,
                    MINT,
                ) && !self.busy()
                {
                    #[cfg(windows)]
                    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
                        self.folder = std::path::PathBuf::from(base)
                            .join("Orbit")
                            .join(format!("codex-{}", i + 1))
                            .display()
                            .to_string();
                    }
                    self.start(i, Action::Login, name, demo);
                }
                text(
                    &p,
                    302.,
                    356.,
                    "Finish login in the browser, then choose Verify and link.",
                    14.,
                    GRAY,
                );
            } else {
                text(
                    &p,
                    148.,
                    267.,
                    if i == 4 {
                        "Sign in to Claude Code on Windows, then verify the current user."
                    } else {
                        "Sign in to the Antigravity CLI on Windows, then verify the current user."
                    },
                    15.,
                    GRAY,
                );
            }
            text(
                &p,
                148.,
                424.,
                "Orbit checks quota before saving the connection under your Windows account.",
                14.,
                GRAY,
            );
            text(
                &p,
                148.,
                451.,
                if linked {
                    "Unlinking keeps your CLI signed in and preserves your billing history."
                } else {
                    ""
                },
                14.,
                GRAY,
            );
            if linked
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
            if button(ui, area(668., 525., 168., 44.), "Verify and link", MINT, BG) {
                self.start(i, Action::Link, name, demo);
            }
            return;
        }
        if !demo
            && !self.passive
            && !self.busy()
            && button(
                ui,
                area(755., 101., 184., 44.),
                "Open a profile",
                FIELD,
                MINT,
            )
        {
            self.profiles = true;
            self.load_profiles();
            return;
        }
        text(&p, 40., 114., "Accounts", 27., WHITE);
        text(
            &p,
            40.,
            151.,
            "Link accounts to check quota. Open a profile to switch sessions.",
            15.,
            GRAY,
        );
        p.rect_filled(area(24., 187., 936., 432.), 22, SURFACE);
        for (i, name) in names.iter().enumerate() {
            let y = 223. + 72. * i as f32;
            let linked = name.contains(' ');
            if i > 0 {
                p.hline(94.0..=939., y - 36., Stroke::new(1.0_f32, LINE));
            }
            logos.paint(&p, i, pos2(61., y), 27.);
            fit(&p, 93., y, 337., name, 15., WHITE);
            let status = if demo {
                "Demo"
            } else if linked {
                self.status[i].unwrap_or("Checking…")
            } else {
                "Not linked"
            };
            fit(
                &p,
                440.,
                y,
                210.,
                status,
                14.,
                if status == "Connected" { MINT } else { GRAY },
            );
            if i < 4
                && linked
                && button(ui, area(658., y - 22., 128., 44.), "Open CLI", FIELD, MINT)
            {
                self.start(i, Action::Open, name, demo);
            }
            if button(
                ui,
                area(800., y - 22., 134., 44.),
                if linked { "Manage" } else { "Link account" },
                FIELD,
                WHITE,
            ) && !self.busy()
            {
                self.selected = Some(i);
                self.folder.clear();
                #[cfg(windows)]
                if i < 4
                    && !demo
                    && let Some(p) = crate::native::profiles()
                    && let Some(path) = p[i]["home"].as_str()
                {
                    self.folder = path.into();
                }
                self.note = None;
                self.confirm = false;
            }
        }
    }
}
