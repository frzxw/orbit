//! Logins outside the default one: WSL and SSH hosts, and named profiles on this device.
use super::*;
use crate::remote::{self, Host};

/// Profile kinds and labels. The desktop app has no quota method, so it can only be opened.
const PROFILES: [(&str, &str); 5] = [
    ("codex", "Codex"),
    ("claude", "Claude"),
    ("agy", "Antigravity"),
    ("grok", "Grok Build"),
    ("desktop", "Antigravity app"),
];
const PER_PAGE: usize = 4;

#[derive(Default)]
pub(super) struct HostForm {
    pub ssh: bool,
    host: String,
    name: String,
    method: usize,
    /// Replace the login on that machine instead of keeping one that exists.
    renew: bool,
    pub distros: Vec<String>,
}

#[derive(Default)]
pub(super) struct ProfileForm {
    /// Profile name and the account signed in there.
    pub items: Vec<(String, Option<String>)>,
    name: String,
    page: usize,
}

fn host_methods(provider: &str) -> Vec<&'static Method> {
    METHODS
        .iter()
        .filter(|m| m.provider == provider && remote::supports(m.id))
        .collect()
}

/// Read the session on its machine, then take a first reading for the review.
fn review_host(method: &'static Method, host: &Host) -> Result<Done, &'static str> {
    let identity = host.identity()?;
    let mut record = remote::record(method.provider, host, &identity.email);
    if let Some(account) = identity.account {
        record["account"] = json!(account);
    }
    Ok(reviewed(record, identity.plan, Staged(None)))
}

fn list_profiles(kind: &str) -> Result<Done, &'static str> {
    let method = link::method(kind);
    let items = crate::profiles::list(kind)?
        .into_iter()
        .map(|id| {
            let email = method.and_then(|m| link::identity(m, &id).ok().map(|i| i.email));
            (id, email)
        })
        .collect();
    Ok(Done::Profiles(items))
}

impl Connections {
    pub(super) fn offers_hosts(provider: &str) -> bool {
        !host_methods(provider).is_empty()
    }

    pub(super) fn choose_host(&mut self, provider: &'static str, saved: Option<Host>, renew: bool) {
        self.note = None;
        self.host = HostForm {
            ssh: !cfg!(windows),
            renew,
            ..Default::default()
        };
        if let Some(host) = saved {
            self.host.method = host_methods(provider)
                .iter()
                .position(|m| m.id == host.provider)
                .unwrap_or_default();
            self.host.ssh = host.target == "ssh";
            self.host.host = host.host;
            self.host.name = host.name;
        }
        self.step = Step::Host(provider);
        if cfg!(windows) {
            self.spawn(|| Ok(Done::Distros(remote::distros(false))));
        }
    }

    /// Switch between WSL and SSH. A host name from one never fits the other.
    pub(super) fn move_host(&mut self, ssh: bool) {
        if self.host.ssh != ssh {
            self.host.ssh = ssh;
            self.host.host.clear();
        }
    }

    pub(super) fn show_host(&mut self, ui: &mut Ui, provider: &'static str, logos: &Logos) {
        heading(ui, logos, provider, provider, WHERE);
        self.show_place(ui, provider);
        if !matches!(self.step, Step::Host(_)) {
            return;
        }
        let form = &mut self.host;
        let methods = host_methods(provider);
        let method = methods[form.method.min(methods.len() - 1)];
        let columns = 1 + usize::from(methods.len() > 1) + usize::from(method.isolated);
        let w = (688. - 12. * (columns - 1) as f32) / columns as f32;
        let mut x = 148.;
        if form.ssh {
            let hint = "user@server";
            field(ui, x, 256., w, "SSH host", &mut form.host, hint);
        } else {
            text(ui.painter(), x, 256., "WSL distribution", 13., GRAY);
            let mut names = vec!["Default distribution"];
            names.extend(form.distros.iter().map(String::as_str));
            let saved = form.host.as_str();
            if !matches!(saved, "" | "default") && !names.contains(&saved) {
                names.push(saved);
            }
            let selected = names.iter().position(|n| *n == saved).unwrap_or(0);
            let r = area(x, 271., w, 44.);
            if let Some(i) = select(ui, r, 13, "distro", &names, selected) {
                form.host = if i == 0 {
                    String::new()
                } else {
                    names[i].to_owned()
                };
            }
        }
        x += w + 12.;
        if methods.len() > 1 {
            text(ui.painter(), x, 256., "Account type", 13., GRAY);
            let labels: Vec<_> = methods.iter().map(|m| m.label).collect();
            let r = area(x, 271., w, 44.);
            if let Some(i) = select(ui, r, 13, "host-method", &labels, form.method) {
                form.method = i;
            }
            x += w + 12.;
        }
        if method.isolated {
            field(ui, x, 256., w, "Profile name", &mut form.name, "default");
        } else {
            form.name.clear();
        }
        let renew = form.renew;
        let end = card(ui.painter(), 335., 76., 2);
        let ink = |primary| if primary { (MINT, BG) } else { (FIELD, WHITE) };
        let (fill, color) = ink(!renew);
        let existing = option_row(
            ui,
            373.,
            "Use existing login",
            "Orbit reads quota there. Credentials stay on that machine.",
            &[("Connect", fill, color)],
        )
        .is_some();
        let (fill, color) = ink(renew);
        let login = option_row(
            ui,
            449.,
            "New sign-in",
            if renew {
                "Sign in replaces the login saved in this profile."
            } else if matches!(method.id, "codex" | "claude" | "agy") {
                "Installs the official CLI there if it is missing."
            } else {
                "The CLI must already be installed there."
            },
            &[("Sign in", fill, color)],
        )
        .is_some();
        fit(
            ui.painter(),
            170.,
            end + 24.,
            644.,
            if method.isolated {
                "Use default for the usual login there, or name a separate profile."
            } else {
                "This CLI keeps one login per user."
            },
            13.,
            GRAY,
        );
        if existing || login {
            let target = if self.host.ssh { "ssh" } else { "wsl" };
            match Host::new(target, &self.host.host, method.id, &self.host.name) {
                Err(e) => self.note = Some((e, true)),
                Ok(host) if existing => self.attempt(provider, move || review_host(method, &host)),
                Ok(host) => {
                    let (flow, worker) = oauth::channel();
                    let action = if renew { "browser" } else { "provision" };
                    self.attempt(provider, move || {
                        worker.run_cli(host.command(action)?, provider)?;
                        review_host(method, &host)
                    });
                    self.flow = Some(flow);
                }
            }
        }
        if self.footer(ui, &[("Back", FIELD, WHITE)]).is_some()
            && matches!(self.step, Step::Host(_))
        {
            self.back();
        }
    }

    /// Entry point used by Accounts and Settings.
    pub(in crate::ui::manager) fn open_profiles(&mut self, demo: bool) {
        self.active = true;
        self.leave();
        if demo || self.passive {
            self.note = Some(("Open Orbit in normal mode to manage connections.", true));
            return;
        }
        self.note = None;
        self.choose_profiles(0);
    }

    pub(super) fn choose_profiles(&mut self, index: usize) {
        self.step = Step::Profiles(index);
        self.profiles = ProfileForm::default();
        self.spawn(move || list_profiles(PROFILES[index].0));
    }

    pub(super) fn show_profiles(&mut self, ui: &mut Ui, index: usize, logos: &Logos) {
        let (kind, provider) = PROFILES[index];
        heading(
            ui,
            logos,
            "",
            "Profiles",
            "Separate logins on this device. Opening one never changes your usual login.",
        );
        if let Some(i) = segments(
            ui,
            area(148., 186., 688., 44.),
            &PROFILES.map(|p| p.1),
            index,
        ) && i != index
        {
            self.note = None;
            self.choose_profiles(i);
            return;
        }
        let method = link::method(kind);
        let mut pick = None;
        let form = &mut self.profiles;
        let total = form.items.len();
        pages(ui, &mut form.page, total.div_ceil(PER_PAGE));
        let shown = form.items.iter().skip(form.page * PER_PAGE).take(PER_PAGE);
        if total > 0 {
            card(ui.painter(), 246., 60., shown.len());
        } else if self.job.is_some() {
            waiting(ui, 276., "Checking this device…");
        } else {
            let line = "No profiles yet. Create one below.";
            text(ui.painter(), 170., 276., line, 14., GRAY);
        }
        for (i, (name, email)) in shown.enumerate() {
            let y = 276. + 60. * i as f32;
            let mut items = vec![("Open", FIELD, WHITE)];
            if method.is_some() && email.is_some() {
                items.push(("Track quota", FIELD, MINT));
            } else if method.is_some() && name != "default" {
                items.push(("Sign in", FIELD, MINT));
            }
            let (clicked, left) = actions(ui, 816., y - 22., &items);
            let detail = email.as_deref().unwrap_or(if kind == "desktop" {
                "Account shown in the app"
            } else {
                "Not signed in"
            });
            let p = ui.painter();
            fit(p, 170., y - 10., left - 178., name, 14., WHITE);
            fit(p, 170., y + 11., left - 178., detail, 12., GRAY);
            if let Some(i) = clicked {
                pick = Some((name.clone(), items[i].0));
            }
        }
        // The desktop app signs in by itself, so a new profile only has to be opened.
        let create = if method.is_some() { "Sign in" } else { "Open" };
        let (clicked, left) = actions(ui, 836., 523., &[(create, MINT, BG)]);
        field(
            ui,
            148.,
            508.,
            left - 148.,
            "New profile",
            &mut form.name,
            "Lowercase letters, numbers, underscores or hyphens",
        );
        if clicked.is_some() {
            pick = Some((form.name.trim().to_string(), create));
        }
        if let Some((id, action)) = pick {
            let exists = form.items.iter().any(|p| p.0 == id);
            self.note = if !crate::profiles::valid(&id) {
                Some((
                    "Use lowercase letters, digits, underscores or hyphens for the profile name.",
                    true,
                ))
            } else if action == "Sign in" && id == "default" {
                Some(("Enter a new name to keep your usual login.", true))
            } else {
                None
            };
            match (self.note, action, method) {
                (Some(_), ..) => {}
                (None, "Open", _) => {
                    self.note = Some(match crate::profiles::launch(kind, &id) {
                        Ok(()) => ("Profile started. Check the account there.", false),
                        Err(e) => (e, true),
                    });
                    if !exists {
                        self.choose_profiles(index);
                    }
                }
                (None, "Track quota", Some(m)) => {
                    self.attempt(provider, move || review(m, &id, Staged(None)));
                }
                (None, _, Some(m)) => {
                    let (flow, worker) = oauth::channel();
                    self.attempt(provider, move || sign_in(m, Some(id), worker));
                    self.flow = Some(flow);
                }
                (None, _, None) => {}
            }
        }
        if self.footer(ui, &[("Back", FIELD, WHITE)]).is_some()
            && matches!(self.step, Step::Profiles(_))
        {
            self.leave();
            self.note = None;
        }
    }
}
