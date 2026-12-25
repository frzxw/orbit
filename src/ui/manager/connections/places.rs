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
const PER_PAGE: usize = 6;

#[derive(Default)]
pub(super) struct HostForm {
    ssh: bool,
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

    pub(super) fn show_host(&mut self, ui: &mut Ui, provider: &'static str, logos: &Logos) {
        self.heading(
            ui,
            logos,
            provider,
            "Login on another machine",
            "Orbit reads quota there. Credentials stay on that machine.",
        );
        let form = &mut self.host;
        if cfg!(windows)
            && let Some(i) = segments(
                ui,
                area(148., 186., 330., 44.),
                &["WSL", "SSH"],
                usize::from(form.ssh),
            )
        {
            form.ssh = i == 1;
            form.host.clear();
        }
        let methods = host_methods(provider);
        if methods.len() > 1 {
            let labels: Vec<_> = methods.iter().map(|m| m.label).collect();
            if let Some(i) = segments(ui, area(498., 186., 338., 44.), &labels, form.method) {
                form.method = i;
            }
        }
        let method = methods[form.method.min(methods.len() - 1)];
        field(
            ui,
            148.,
            256.,
            if method.isolated { 392. } else { 688. },
            if form.ssh {
                "SSH host"
            } else {
                "WSL distribution"
            },
            &mut form.host,
            if form.ssh { "user@server" } else { "default" },
        );
        if method.isolated {
            field(
                ui,
                556.,
                256.,
                280.,
                "Profile name",
                &mut form.name,
                "default",
            );
        } else {
            form.name.clear();
        }
        if !form.ssh {
            for (i, name) in form.distros.iter().take(4).enumerate() {
                if button(
                    ui,
                    area(148. + i as f32 * 174., 336., 166., 40.),
                    name,
                    FIELD,
                    if form.host == *name { MINT } else { WHITE },
                ) {
                    form.host.clone_from(name);
                }
            }
        }
        for (i, line) in [
            if method.isolated {
                "Use default for the usual login there, or name a separate profile."
            } else {
                "This CLI keeps one login per user."
            },
            if form.renew {
                "Sign in replaces the login saved in this profile."
            } else {
                "Sign in keeps an existing login."
            },
            if matches!(method.id, "codex" | "claude" | "agy") {
                "If the CLI is missing there, Sign in runs the provider's official installer."
            } else {
                "The CLI must already be installed there."
            },
        ]
        .iter()
        .enumerate()
        {
            fit(
                ui.painter(),
                148.,
                402. + i as f32 * 24.,
                688.,
                line,
                14.,
                GRAY,
            );
        }
        let renew = form.renew;
        let ink = |primary| if primary { (MINT, BG) } else { (FIELD, WHITE) };
        let (fill, color) = ink(!renew);
        let existing = button(
            ui,
            area(148., 486., 190., 44.),
            "Use existing login",
            fill,
            color,
        );
        let (fill, color) = ink(renew);
        let login = button(ui, area(350., 486., 190., 44.), "Sign in", fill, color);
        if existing || login {
            let target = if self.host.ssh { "ssh" } else { "wsl" };
            match Host::new(target, &self.host.host, method.id, &self.host.name) {
                Err(e) => self.note = Some((e, true)),
                Ok(host) => {
                    self.note = None;
                    self.step = Step::Waiting(provider);
                    self.resume = Some(Step::Host(provider));
                    if existing {
                        self.spawn(move || review_host(method, &host));
                    } else {
                        let (flow, worker) = oauth::channel();
                        self.flow = Some(flow);
                        let action = if renew { "browser" } else { "provision" };
                        self.spawn(move || {
                            worker.run_cli(host.command(action)?, provider)?;
                            review_host(method, &host)
                        });
                    }
                }
            }
        }
        if self.footer(ui, "Back") && matches!(self.step, Step::Host(_)) {
            self.choose_method(provider);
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
        self.heading(
            ui,
            logos,
            "",
            "Profiles",
            "Separate logins on this device. Opening one never changes your usual login.",
        );
        if let Some(i) = segments(
            ui,
            area(148., 180., 688., 44.),
            &PROFILES.map(|p| p.1),
            index,
        ) && i != index
        {
            self.note = None;
            self.choose_profiles(i);
            return;
        }
        let form = &mut self.profiles;
        let pages = form.items.len().div_ceil(PER_PAGE).max(1);
        if pages > 1 {
            if button(ui, area(740., 96., 44., 44.), "‹", FIELD, WHITE) {
                form.page = form.page.saturating_sub(1);
            }
            if button(ui, area(792., 96., 44., 44.), "›", FIELD, WHITE) {
                form.page = (form.page + 1).min(pages - 1);
            }
        }
        for (i, (name, email)) in form
            .items
            .iter()
            .skip(form.page * PER_PAGE)
            .take(PER_PAGE)
            .enumerate()
        {
            let r = area(
                148. + 350. * (i % 2) as f32,
                240. + 54. * (i / 2) as f32,
                338.,
                48.,
            );
            let chosen = *name == form.name;
            if button(ui, r, "", if chosen { SURFACE } else { FIELD }, WHITE) {
                form.name.clone_from(name);
            }
            let (x, y) = (r.left() + 16., r.center().y);
            let color = if chosen { MINT } else { WHITE };
            fit(ui.painter(), x, y - 9., 306., name, 14., color);
            let detail = email.as_deref().unwrap_or(if kind == "desktop" {
                "Account shown in the app"
            } else {
                "Not signed in"
            });
            fit(ui.painter(), x, y + 10., 306., detail, 12., GRAY);
        }
        field(
            ui,
            148.,
            412.,
            688.,
            "Profile name",
            &mut form.name,
            "Lowercase letters, numbers, underscores or hyphens",
        );
        let id = form.name.trim().to_string();
        let exists = form.items.iter().any(|p| p.0 == id);
        let open = button(ui, area(148., 498., 190., 44.), "Open", MINT, BG);
        let method = link::method(kind);
        let mut sign = false;
        let mut track = false;
        if method.is_some() {
            sign = button(ui, area(350., 498., 190., 44.), "Sign in", FIELD, WHITE);
            track = button(ui, area(552., 498., 190., 44.), "Track quota", FIELD, WHITE);
        }
        if open || sign || track {
            self.note = if !crate::profiles::valid(&id) {
                Some((
                    "Use lowercase letters, digits, underscores or hyphens for the profile name.",
                    true,
                ))
            } else if !exists && !sign && kind != "desktop" {
                Some(("Select a profile or sign in first.", true))
            } else if sign && id == "default" {
                Some(("Enter a new name to keep your usual login.", true))
            } else {
                None
            };
            if self.note.is_none() {
                if open {
                    self.note = Some(match crate::profiles::launch(kind, &id) {
                        Ok(()) => ("Profile started. Check the account there.", false),
                        Err(e) => (e, true),
                    });
                    if !exists {
                        self.choose_profiles(index);
                    }
                } else if let Some(m) = method {
                    self.step = Step::Waiting(provider);
                    self.resume = Some(Step::Profiles(index));
                    if track {
                        self.spawn(move || review(m, &id, Staged(None)));
                    } else {
                        let (flow, worker) = oauth::channel();
                        self.flow = Some(flow);
                        self.spawn(move || sign_in(m, Some(id), worker));
                    }
                }
            }
        }
        if self.footer(ui, "Back") && matches!(self.step, Step::Profiles(_)) {
            self.leave();
        }
    }
}
