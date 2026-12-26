//! Logins outside the default one: WSL and SSH hosts, and named profiles on this device.
use super::*;
use crate::remote::{self, Host};
use crate::tools::{Home, TOOLS, Tool};

/// Profiles Orbit can verify, then every other CLI, which it can only open.
/// The desktop app has no quota method either.
const VERIFIED: [(&str, &str); 5] = [
    ("codex", "Codex"),
    ("claude", "Claude"),
    ("agy", "Antigravity"),
    ("grok", "Grok Build"),
    ("desktop", "Antigravity app"),
];

/// One entry of the CLI menu.
#[derive(Clone, Copy)]
struct Kind {
    id: &'static str,
    label: &'static str,
    provider: &'static str,
    guide: &'static str,
    /// `None` when Orbit reads the session itself.
    tool: Option<&'static Tool>,
}

fn kinds() -> Vec<Kind> {
    let mut all: Vec<Kind> = VERIFIED
        .iter()
        .map(|&(id, label)| Kind {
            id,
            label,
            provider: label.trim_end_matches(" app"),
            guide: link::method(id).map_or("https://antigravity.google/download", |m| m.guide),
            tool: None,
        })
        .collect();
    let mut rest: Vec<Kind> = TOOLS
        .iter()
        .filter(|t| t.bin != "grok")
        .map(|t| Kind {
            id: t.bin,
            label: if t.bin == "cursor-agent" {
                "Grok Build (Cursor account)"
            } else {
                t.name
            },
            provider: t.name,
            guide: t.guide,
            tool: Some(t),
        })
        .collect();
    rest.sort_by_key(|k| k.label);
    all.append(&mut rest);
    all
}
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
    pub missing: bool,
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

fn list_profiles(kind: Kind) -> Result<Done, &'static str> {
    let method = link::method(kind.id).filter(|_| kind.tool.is_none());
    let installed = if kind.id == "desktop" {
        crate::profiles::command(kind.id, "default", false).is_ok()
    } else {
        crate::executable::executable(kind.id).is_some()
    };
    let items = crate::profiles::list(kind.id)?
        .into_iter()
        .map(|id| {
            let email = method.and_then(|m| link::identity(m, &id).ok().map(|i| i.email));
            (id, email)
        })
        .collect();
    Ok(Done::Profiles(items, installed))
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
        self.spawn(move || list_profiles(kinds()[index]));
    }

    pub(super) fn show_profiles(&mut self, ui: &mut Ui, index: usize, logos: &Logos) {
        let all = kinds();
        let kind = all[index];
        let method = link::method(kind.id).filter(|_| kind.tool.is_none());
        heading(
            ui,
            logos,
            kind.provider,
            "Profiles",
            if kind.tool.is_some_and(|t| t.home == Home::Shared) {
                "This CLI keeps one login per user."
            } else {
                "Separate logins on this device. Opening one never changes your usual login."
            },
        );
        let labels: Vec<_> = all.iter().map(|k| k.label).collect();
        if let Some(i) = select(ui, area(148., 186., 688., 44.), 13, "cli", &labels, index) {
            self.note = None;
            self.choose_profiles(i);
            return;
        }
        if self.profiles.items.is_empty() {
            if self.job.is_some() {
                waiting(ui, 276., "Checking this device…");
            }
        } else if self.profiles.missing {
            card(ui.painter(), 246., 76., 1);
            let source = install::source(kind.id);
            let (items, line) = match source {
                Some(from) => (
                    [("Install guide", FIELD, WHITE), ("Install", MINT, BG)],
                    format!("{CAN_INSTALL}{from}"),
                ),
                None => (
                    [("Check again", FIELD, WHITE), ("Install guide", MINT, BG)],
                    "Install it, then check again.".into(),
                ),
            };
            let title = "Not installed on this device";
            match option_row(ui, 284., title, &line, &items).map(|i| items[i].0) {
                Some("Check again") => self.choose_profiles(index),
                Some("Install") => self.install(kind.id, kind.provider, |_| Ok(Done::Installed)),
                Some(_) if !open_link(kind.guide) => {
                    self.note = Some(("Could not open the setup guide.", true));
                }
                _ => {}
            }
        } else {
            self.profile_rows(ui, index, kind, method);
        }
        if self.footer(ui, &[("Back", FIELD, WHITE)]).is_some()
            && matches!(self.step, Step::Profiles(_))
        {
            self.leave();
            self.note = None;
        }
    }

    fn profile_rows(
        &mut self,
        ui: &mut Ui,
        index: usize,
        kind: Kind,
        method: Option<&'static Method>,
    ) {
        let mut pick = None;
        let form = &mut self.profiles;
        let total = form.items.len();
        pages(ui, &mut form.page, total.div_ceil(PER_PAGE));
        let shown = form.items.iter().skip(form.page * PER_PAGE).take(PER_PAGE);
        card(ui.painter(), 246., 60., shown.len());
        for (i, (name, email)) in shown.enumerate() {
            let y = 276. + 60. * i as f32;
            let mut items = Vec::new();
            if kind.tool.is_none_or(Tool::interactive) {
                items.push(("Open", FIELD, WHITE));
            }
            if method.is_some() && email.is_some() {
                items.push(("Track quota", FIELD, MINT));
            } else if (method.is_some() && name != "default")
                || kind.tool.is_some_and(|t| !t.args.is_empty())
            {
                items.push(("Sign in", FIELD, MINT));
            }
            let (clicked, left) = actions(ui, 816., y - 22., &items);
            let detail = email.as_deref().unwrap_or(match kind.tool {
                Some(_) => "Account shown in the CLI",
                None if kind.id == "desktop" => "Account shown in the app",
                None => "Not signed in",
            });
            let p = ui.painter();
            fit(p, 170., y - 10., left - 178., name, 14., WHITE);
            fit(p, 170., y + 11., left - 178., detail, 12., GRAY);
            if let Some(i) = clicked {
                pick = Some((name.clone(), items[i].0));
            }
        }
        if kind.tool.is_none_or(|t| t.home != Home::Shared) {
            // Without a sign-in command the app or CLI asks by itself once it is open.
            let sign_in = method.is_some() || kind.tool.is_some_and(|t| !t.args.is_empty());
            let create = if sign_in { "Sign in" } else { "Open" };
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
        }
        let Some((id, action)) = pick else {
            return;
        };
        let exists = form.items.iter().any(|p| p.0 == id);
        self.note = if !crate::profiles::valid(&id) {
            Some((
                "Use lowercase letters, digits, underscores or hyphens for the profile name.",
                true,
            ))
        } else if method.is_some() && action == "Sign in" && id == "default" {
            Some(("Enter a new name to keep your usual login.", true))
        } else {
            None
        };
        if self.note.is_some() {
            return;
        }
        match (action, method) {
            ("Track quota", Some(m)) => {
                self.attempt(kind.provider, move || review(m, &id, Staged(None)));
            }
            ("Sign in", Some(m)) => {
                let (flow, worker) = oauth::channel();
                self.attempt(kind.provider, move || sign_in(m, Some(id), worker));
                self.flow = Some(flow);
            }
            _ => {
                let started = match kind.tool {
                    Some(tool) => tool.open(&id, action == "Sign in"),
                    None => crate::profiles::launch(kind.id, &id),
                };
                if !exists {
                    self.choose_profiles(index);
                }
                self.note = Some(match started {
                    Ok(()) => ("Profile started. Check the account there.", false),
                    Err(e) => (e, true),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cli_is_listed_once_and_keeps_its_own_login() {
        let all = kinds();
        // `grok` is verified; the desktop app and three more CLIs are not in the directory.
        assert_eq!(all.len(), TOOLS.len() + 4);
        for tool in TOOLS {
            assert_eq!(all.iter().filter(|k| k.id == tool.bin).count(), 1);
        }
        let mut labels: Vec<_> = all.iter().map(|k| k.label).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), all.len());
    }
}
