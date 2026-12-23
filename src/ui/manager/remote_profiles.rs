use super::*;
use crate::remote::{self, Profile};
use std::sync::mpsc::{self, Receiver};

type Outcome = Result<&'static str, &'static str>;

#[derive(Default)]
pub(super) struct RemoteProfiles {
    profiles: Vec<Profile>,
    slot: usize,
    kind: usize,
    host: String,
    name: String,
    pending: Option<Receiver<Outcome>>,
    flow: Option<crate::browser::Flow>,
    status: Option<Outcome>,
}

impl RemoteProfiles {
    pub fn select(&mut self, target: &str) {
        self.status = None;
        self.slot = 0;
        self.profiles = match remote::saved() {
            Ok(items) => items.into_iter().filter(|p| p.target == target).collect(),
            Err(e) => {
                self.status = Some(Err(e));
                vec![]
            }
        };
        self.load();
    }
    fn load(&mut self) {
        if let Some(p) = self.profiles.get(self.slot) {
            self.host.clone_from(&p.host);
            self.name.clone_from(&p.name);
            self.kind = crate::profiles::TYPES
                .iter()
                .position(|s| *s == p.provider)
                .unwrap_or_default();
        } else {
            self.host.clear();
            self.name = "default".into();
            self.kind = 0;
        }
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn start(&mut self, profile: Profile, action: &'static str, ctx: &Context) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.status = None;
        let ctx = ctx.clone();
        let provider = crate::catalog::MONITORED[self.kind];
        let (flow, worker) = crate::browser::channel(profile.target == "ssh");
        let login = matches!(action, "login" | "setup");
        if login {
            self.flow = Some(flow);
        }
        std::thread::spawn(move || {
            let result = if login {
                crate::sign_in::host_login(&profile, action, provider, worker).map(|_| action)
            } else {
                profile.apply(action).map(|()| action)
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    pub fn show(&mut self, ui: &mut Ui, logos: &Logos, target: &str) -> bool {
        let p = ui.painter().clone();
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    if let Some(flow) = &mut self.flow {
                        let provider = crate::catalog::MONITORED[self.kind];
                        logos.paint(&p, provider, pos2(167., 174.), 26.);
                        text(&p, 193., 174., provider, 18., WHITE);
                        super::browser_login::show(ui, flow, provider, false);
                    } else {
                        text(&p, 148., 250., "Waiting for the host", 22., WHITE);
                    }
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(250));
                    return false;
                }
                result => {
                    let status = result.unwrap_or(Err("The operation stopped. Try again."));
                    self.pending = None;
                    self.flow = None;
                    if matches!(status, Ok("setup" | "login" | "forget")) {
                        self.select(target);
                    }
                    self.status = Some(status.map(|action| match action {
                        "setup" | "login" => "Signed in. Profile saved on this device.",
                        "forget" => "Removed from Orbit. The session stays on the host.",
                        _ => "The provider reports a signed-in session.",
                    }));
                }
            }
        }
        let ssh = target == "ssh";
        let previous = self.kind;
        if !self.profiles.is_empty() {
            let total = self.profiles.len();
            text(&p, 148., 181., "Saved profiles", 15., GRAY);
            let caption = self
                .profiles
                .get(self.slot)
                .map(|v| {
                    format!(
                        "{} / {}    {}    {}    {}",
                        self.slot + 1,
                        total,
                        v.host,
                        v.provider,
                        v.name
                    )
                })
                .unwrap_or_default();
            fit(&p, 285., 181., 320., &caption, 14., WHITE);
            let prev = button(ui, area(606., 159., 44., 44.), "‹", FIELD, WHITE);
            let next = button(ui, area(658., 159., 44., 44.), "›", FIELD, WHITE);
            if prev || next || button(ui, area(710., 159., 126., 44.), "New", FIELD, MINT) {
                self.slot = if prev {
                    (self.slot + total - 1) % total
                } else if next {
                    (self.slot + 1) % total
                } else {
                    total
                };
                self.load();
                self.status = None;
            }
        } else {
            text(&p, 148., 181., "Connect to a Linux host", 18., WHITE);
        }
        let host_changed = field(
            ui,
            148.,
            235.,
            392.,
            if ssh { "SSH host" } else { "WSL distribution" },
            &mut self.host,
            if ssh { "user@server" } else { "default" },
        );
        let name_changed = field(
            ui,
            556.,
            235.,
            280.,
            "Profile name",
            &mut self.name,
            "default",
        );
        if let Some(i) = segments(
            ui,
            area(148., 320., 688., 46.),
            crate::catalog::MONITORED,
            self.kind,
        ) {
            self.kind = i;
        }
        if previous != self.kind || host_changed || name_changed {
            self.status = None;
        }
        p.rect_filled(area(148., 390., 688., 106.), 18, SURFACE);
        logos.paint(
            &p,
            crate::catalog::MONITORED[self.kind],
            pos2(184., 443.),
            30.,
        );
        fit(
            &p,
            216.,
            422.,
            606.,
            "Set up installs the missing CLI and checks sign-in on this host.",
            15.,
            WHITE,
        );
        fit(
            &p,
            216.,
            462.,
            606.,
            "Use default for an existing login or name a separate profile.",
            14.,
            GRAY,
        );
        let profile = Profile::new(
            target,
            &self.host,
            crate::profiles::TYPES[self.kind],
            &self.name,
        );
        if button(
            ui,
            area(148., 516., 180., 44.),
            "Open terminal",
            FIELD,
            WHITE,
        ) {
            self.status =
                Some(crate::terminal::launch(target, &self.host).map(|_| "Terminal started."));
        }
        if button(
            ui,
            area(340., 516., 185., 44.),
            "Sign in again",
            FIELD,
            MINT,
        ) {
            match profile {
                Ok(item) => self.start(item, "login", ui.ctx()),
                Err(e) => self.status = Some(Err(e)),
            }
            return false;
        }
        if let Ok(ref item) = profile
            && self.profiles.contains(item)
            && button(
                ui,
                area(652., 516., 184., 44.),
                "Forget profile",
                FIELD,
                WHITE,
            )
        {
            self.start(item.clone(), "forget", ui.ctx());
        }
        if button(ui, area(148., 582., 104., 44.), "Back", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            return true;
        }
        for (x, w, title, action) in [
            (314., 166., "Check session", "check"),
            (492., 166., "Open profile", "open"),
            (670., 166., "Set up", "setup"),
        ] {
            let primary = action == "setup";
            if button(
                ui,
                area(x, 582., w, 44.),
                title,
                if primary { MINT } else { FIELD },
                if primary { BG } else { WHITE },
            ) {
                match profile {
                    Ok(item) if action == "open" => {
                        self.status = Some(
                            item.open_terminal()
                                .map(|()| "Terminal started. Confirm the account in the CLI."),
                        )
                    }
                    Ok(item) => self.start(item, action, ui.ctx()),
                    Err(e) => self.status = Some(Err(e)),
                }
                break;
            }
        }
        if let Some(status) = self.status {
            let (msg, color) = match status {
                Ok(m) => (m, MINT),
                Err(e) => (e, RED),
            };
            fit(&p, 148., 658., 688., msg, 14., color);
        }
        false
    }
}
