//! The Accounts table and the page of one linked account.
use super::*;
use crate::{
    data::Limit,
    ui::{
        format::{countdown, period},
        quota::Mode,
    },
};

pub(super) fn window_name(limit: &Limit, index: usize) -> String {
    match limit.minutes {
        Some(300) => "5 hours".into(),
        minutes => period(minutes, index),
    }
}

fn resets(limit: &Limit) -> Option<String> {
    let left = limit.reset? - chrono::Utc::now().timestamp();
    Some(countdown(left))
}

fn meter_color(limit: &Limit) -> Color32 {
    if limit.left < 20 { GOLD } else { MINT }
}

impl Connections {
    /// Where each account signs in. Read once per change, because the store is encrypted.
    fn places(&mut self, names: &[String], demo: bool) -> &[String] {
        if self.places.as_ref().is_none_or(|(of, _)| of != names) {
            let records = if demo {
                Vec::new()
            } else {
                crate::accounts::load().unwrap_or_default()
            };
            let places = (0..names.len())
                .map(|i| {
                    records
                        .get(i)
                        .map_or_else(|| "This device".into(), location)
                })
                .collect();
            self.places = Some((names.to_vec(), places));
        }
        self.places.as_ref().map_or(&[], |(_, places)| places)
    }

    fn state(&self, slot: usize) -> (&'static str, Color32) {
        match self.results.get(slot) {
            Some(Ok(_)) if self.live.get(slot).copied().unwrap_or(false) => ("Live", MINT),
            Some(Ok(_)) => ("Cached", PERIWINKLE),
            Some(Err("Loading…")) | None => ("Pending", GRAY),
            Some(Err(_)) => ("Attention", GOLD),
        }
    }

    pub(super) fn show_list(
        &mut self,
        ui: &mut Ui,
        names: &[String],
        logos: &Logos,
        demo: bool,
        mode: Mode,
    ) {
        let p = ui.painter().clone();
        let mut g = Grid::subscriptions(ui.ctx().content_rect().size());
        g.rows += 2;
        text(&p, 38. - g.x, 110. + g.top, "Accounts", 28., WHITE);
        let mut items = vec![("Add account", MINT, BG)];
        if cfg!(windows) {
            items.insert(0, ("Profiles", FIELD, WHITE));
        }
        let (clicked, left) = actions(ui, 958. + g.x, 88. + g.top, &items);
        let (line, color) = match self.note {
            Some((msg, err)) => (msg, if err { RED } else { MINT }),
            None => (
                "Sign-in stays with each provider's own CLI. Orbit reads quota only.",
                GRAY,
            ),
        };
        fit(
            &p,
            38. - g.x,
            150. + g.top,
            left.max(560.) - 38. + g.x,
            line,
            14.,
            color,
        );
        match clicked.map(|i| items[i].0) {
            Some("Profiles") => return self.open_profiles(demo),
            Some(_) => return self.add(demo),
            None => {}
        }
        let used = mode == Mode::Used;
        for (x, title) in [
            (38. - g.x, "Account"),
            (g.plan(), "Location"),
            (g.price(), if used { "Quota used" } else { "Quota left" }),
            (g.status(), "Status"),
        ] {
            text(&p, x, 191. + g.top, title, 13., GRAY);
        }
        p.rect_filled(
            area(24. - g.x, 210. + g.top, 936. + 2. * g.x, 432. + g.height()),
            22,
            SURFACE,
        );
        if names.is_empty() {
            label(
                &p,
                492.,
                426.,
                Align2::CENTER_CENTER,
                "No accounts linked yet. Choose Add account to start.",
                15.,
                GRAY,
            );
        }
        let first = g.page(&mut self.scroll, names.len()) * g.rows;
        let places = self.places(names, demo).to_vec();
        for (pos, (slot, name)) in names
            .iter()
            .enumerate()
            .skip(first)
            .take(g.rows)
            .enumerate()
        {
            let y = 238. + g.top + pos as f32 * 52.;
            if table_row(ui, Id::new(("acct-row", slot)), y, g, pos > 0) {
                self.note = None;
                self.confirm = false;
                self.step = Step::Detail(slot);
            }
            logos.paint(&p, name, pos2(53. - g.x, y), 24.);
            fit(&p, 77. - g.x, y, 296. + 0.8 * g.x, name, 14., WHITE);
            fit(&p, g.plan(), y, 129. + 0.45 * g.x, &places[slot], 13., GRAY);
            match self.results.get(slot) {
                Some(Ok(limits)) => {
                    // A single window always starts in the first column.
                    for ((i, limit), x) in limits
                        .iter()
                        .enumerate()
                        .filter_map(|(i, l)| Some((i, l.as_ref()?)))
                        .zip([g.price(), g.renewal()])
                    {
                        let v = mode.percent(limit.left);
                        text(&p, x, y - 8., format!("{v}%"), 14., WHITE);
                        meter(&p, area(x + 46., y - 10., 78., 4.), v, meter_color(limit));
                        let name = crate::ui::locale::tr(&window_name(limit, i)).into_owned();
                        let line = match resets(limit) {
                            Some(left) => format!("{name} · {left}"),
                            None => name,
                        };
                        fit(&p, x, y + 11., 136., &line, 12., GRAY);
                    }
                }
                Some(Err("Loading…")) | None => text(&p, g.price(), y, "—", 14., GRAY),
                Some(Err(e)) => fit(&p, g.price(), y, 288. + g.x * 0.7, e, 13., GOLD),
            }
            let (state, color) = self.state(slot);
            fit(&p, g.status(), y, 92., state, 13., color);
        }
        table_footer(
            ui,
            &mut self.scroll,
            names.len(),
            g,
            format!(
                "{} account{}",
                names.len(),
                if names.len() == 1 { "" } else { "s" }
            ),
            "Select a row to manage an account",
        );
    }

    fn show_quota(&self, p: &Painter, slot: usize, mode: Mode) {
        card(p, 186., 104., 1);
        let limits = match self.results.get(slot) {
            Some(Ok(limits)) => limits,
            other => {
                let (line, color) = match other {
                    Some(Err(e)) if *e != "Loading…" => (*e, GOLD),
                    _ => ("Pending", GRAY),
                };
                fit(p, 170., 238., 644., line, 15., color);
                return;
            }
        };
        let count = limits.iter().flatten().count().max(1) as f32;
        let w = (644. - 32. * (count - 1.)) / count;
        for (pos, (i, limit)) in limits
            .iter()
            .enumerate()
            .filter_map(|(i, l)| Some((i, l.as_ref()?)))
            .enumerate()
        {
            let x = 170. + pos as f32 * (w + 32.);
            let v = mode.percent(limit.left);
            text(p, x, 209., window_name(limit, i), 13., GRAY);
            let word = if mode == Mode::Used { "used" } else { "left" };
            text(p, x, 235., format!("{v}% {word}"), 20., WHITE);
            if let Some(left) = resets(limit) {
                let line = format!("{} {left}", crate::ui::locale::tr("Resets in"));
                label(p, x + w, 236., Align2::RIGHT_CENTER, line, 13., GRAY);
            }
            meter(p, area(x, 260., w, 6.), v, meter_color(limit));
        }
    }

    pub(super) fn show_detail(
        &mut self,
        ui: &mut Ui,
        slot: usize,
        names: &[String],
        logos: &Logos,
        demo: bool,
        mode: Mode,
    ) {
        let Some(name) = names.get(slot) else {
            self.step = Step::List;
            return;
        };
        let (provider, email) = name.rsplit_once(' ').unwrap_or((name, ""));
        heading(ui, logos, provider, provider, email);
        let record = crate::accounts::load()
            .ok()
            .and_then(|all| all.into_iter().nth(slot))
            .unwrap_or_default();
        let method = link::method_of(&record);
        let p = ui.painter().clone();
        self.show_quota(&p, slot, mode);
        let place = location(&record);
        let end = facts(
            &p,
            306.,
            &[
                ("Status", self.state(slot).0),
                (
                    "Connected through",
                    method.map_or("Unsupported provider", |m| m.label),
                ),
                ("Location", &place),
                (
                    "Workspace",
                    record["account"].as_str().unwrap_or("Not reported"),
                ),
            ],
        );
        if method.is_some_and(|m| m.id == "claude") && record["remote"].is_null() {
            card(&p, end + 16., 60., 1);
            let y = end + 46.;
            text(&p, 170., y - 10., "Live updates", 14., WHITE);
            let hint = "Reads Claude Code statusLine updates locally, without polling.";
            fit(&p, 170., y + 11., 470., hint, 12., GRAY);
            let hook = [("Install hook", FIELD, MINT)];
            if actions(ui, 816., y - 22., &hook).0.is_some() {
                self.install_claude_hook(demo);
            }
        }
        let blocked = demo || self.passive;
        const NORMAL: &str = "Open Orbit in normal mode to manage connections.";
        const WAIT: &str = "Wait for the quota check to finish and try again.";
        let title = if self.confirm {
            "Confirm unlink"
        } else {
            "Unlink account"
        };
        let w = title_width(ui, title);
        if button(ui, area(148., 599., w, 44.), title, FIELD, RED) {
            if blocked {
                self.note = Some((NORMAL, true));
            } else if self.refreshing {
                self.note = Some((WAIT, true));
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
                self.note = Some(("Stop tracking this account? The CLI stays signed in.", true));
            }
        }
        let broken = matches!(
            self.results.get(slot),
            Some(Err("Sign in required" | "Account changed"))
        );
        let mut items = vec![("Back", FIELD, WHITE)];
        if method.is_some() {
            items.push(if broken {
                ("Sign in again", MINT, BG)
            } else {
                ("Re-link", FIELD, WHITE)
            });
        }
        if cfg!(windows) && method.is_some_and(|m| m.kind == Kind::Cli && m.id != "copilot") {
            items.push(("Open CLI", FIELD, MINT));
        }
        match self.footer(ui, &items).map(|i| items[i].0) {
            None => {}
            Some("Back") => {
                self.leave();
                self.note = None;
            }
            Some(_) if blocked => self.note = Some((NORMAL, true)),
            Some("Open CLI") if self.busy() => {}
            Some("Open CLI") => {
                self.note = Some(("Checking the account…", false));
                self.spawn(move || link::open(&record).map(|()| Done::Opened));
            }
            Some(_) if self.refreshing => self.note = Some((WAIT, true)),
            Some(_) => {
                if let Some(m) = method {
                    self.relink = Some(slot);
                    self.reconnect(m, &record);
                }
            }
        }
    }
}
