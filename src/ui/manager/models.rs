//! The account owner's saved choices are separate from provider suggestions.
use super::*;
use std::sync::mpsc;
type ResultList = Result<Vec<String>, &'static str>;
#[derive(Default)]
pub(super) struct Models {
    query: String,
    anchor: usize,
    picking: bool,
    found: Vec<String>,
    source: String,
    error: Option<&'static str>,
    pending: Option<mpsc::Receiver<ResultList>>,
    #[cfg(windows)]
    hosts: Vec<crate::remote::Profile>,
}

impl Models {
    pub fn new(_entry: &Entry, _online: bool, _ctx: &Context) -> Self {
        #[cfg(windows)]
        if _online {
            let provider = &_entry.record.provider;
            let mut view = Self::default();
            if let Some(i) = crate::catalog::MONITORED
                .iter()
                .position(|v| provider.eq_ignore_ascii_case(v))
            {
                view.hosts = crate::remote::saved()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|p| p.provider == crate::profiles::TYPES[i])
                    .collect();
            }
            if let Some(slot) = _entry.slot {
                let name = _entry.record.name();
                view.fetch(_ctx, "Linked profile".into(), move || {
                    crate::cli::linked_models(slot, &name)
                });
            }
            return view;
        }
        Self::default()
    }
    #[cfg(windows)]
    fn fetch(
        &mut self,
        ctx: &Context,
        source: String,
        read: impl FnOnce() -> ResultList + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.error = None;
        self.source = source;
        self.found.clear();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(read());
            ctx.request_repaint();
        });
    }
    fn choices(&self, record: &Subscription) -> Vec<String> {
        let mut list = record.models.clone();
        for id in &self.found {
            if !list.contains(id) {
                list.push(id.clone());
            }
        }
        let q = self.query.trim().to_lowercase();
        list.retain(|id| id.to_lowercase().contains(&q));
        list
    }
    fn toggle(list: &mut Vec<String>, name: &str) {
        let name = name.trim();
        if let Some(i) = list.iter().position(|id| id == name) {
            list.remove(i);
        } else if !name.is_empty() && name.len() <= 128 && !name.chars().any(char::is_control) {
            list.push(name.into());
        }
    }
    pub fn show(&mut self, ui: &mut Ui, entry: &mut Entry, logos: &Logos) -> bool {
        let p = ui.painter().clone();
        let mut g = Grid::new(ui.ctx().content_rect().size(), 54.);
        g.rows -= 1; // Five model choices fit above the form actions at base height.
        if button(ui, area(148., 85. + g.top, 110., 44.), "Back", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            if !self.picking {
                return true;
            }
            self.picking = false;
            self.anchor = 0;
            return false;
        }
        text(&p, 280., 107. + g.top, "Models", 26., WHITE);
        let s = &mut entry.record;
        logos.paint(&p, &s.provider, pos2(164., 172. + g.top), 26.);
        fit(&p, 190., 172. + g.top, 640., &s.name(), 17., WHITE);
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => ui
                    .ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250)),
                result => {
                    self.pending = None;
                    match result.unwrap_or(Err("The operation stopped. Try again.")) {
                        Ok(list) => self.found = list,
                        Err(e) => self.error = Some(e),
                    }
                }
            }
        }
        let mut items = self.choices(s);
        #[cfg(windows)]
        if self.picking {
            items = self
                .hosts
                .iter()
                .map(|h| format!("{}   {}   {}", h.target.to_uppercase(), h.host, h.name))
                .collect();
            text(
                &p,
                148.,
                253. + g.top,
                "Choose a profile for this account. Check the identity before saving.",
                15.,
                WHITE,
            );
        } else if !self.hosts.is_empty()
            && self.pending.is_none()
            && button(
                ui,
                area(622., 85. + g.top, 214., 44.),
                "Remote profiles",
                FIELD,
                MINT,
            )
        {
            self.picking = true;
            self.anchor = 0;
            return false;
        }
        if !self.picking {
            let hint = if self.pending.is_some() {
                "Checking models…"
            } else if self.found.is_empty() && s.provider.eq_ignore_ascii_case("Claude") {
                "Check /model in Claude Code. Add only the models shown for this account."
            } else if self.found.is_empty() {
                "Add models from your account. Plans and trial access can differ."
            } else if s.provider.eq_ignore_ascii_case("Codex") {
                "Codex cache. Availability may have changed."
            } else if s.provider.eq_ignore_ascii_case("Claude") {
                "Claude settings show configured models. Confirm access with /model."
            } else {
                "Listed by Antigravity. Availability depends on this account."
            };
            fit(
                &p,
                148.,
                217. + g.top,
                688.,
                self.error.unwrap_or(hint),
                14.,
                if self.error.is_some() { GOLD } else { GRAY },
            );
            if input(
                ui,
                area(148., 247. + g.top, 530., 46.),
                "Search",
                &mut self.query,
                "Find or add a model",
            ) {
                self.anchor = 0;
                items = self.choices(s);
            }
            let id = self.query.trim();
            if !id.is_empty()
                && id.len() <= 128
                && !s.models.iter().any(|m| m == id)
                && button(
                    ui,
                    area(690., 247. + g.top, 146., 46.),
                    "Add model",
                    FIELD,
                    MINT,
                )
            {
                Self::toggle(&mut s.models, id);
                self.query.clear();
                self.anchor = 0;
                return false;
            }
        }
        let pages = items.len().div_ceil(g.rows).max(1);
        let page = g.page(&mut self.anchor, items.len());
        if items.is_empty() {
            text(
                &p,
                148.,
                353.,
                if self.query.is_empty() {
                    "No models saved"
                } else {
                    "No matching models"
                },
                16.,
                GRAY,
            );
        }
        for (i, id) in items.iter().enumerate().skip(page * g.rows).take(g.rows) {
            let r = area(148., 313. + g.top + 54. * (i % g.rows) as f32, 688., 48.);
            let selected = !self.picking && s.models.contains(id);
            if button(ui, r, "", if selected { SURFACE } else { FIELD }, WHITE) {
                #[cfg(windows)]
                if self.picking {
                    let host = self.hosts[i].clone();
                    self.picking = false;
                    self.query.clear();
                    self.anchor = 0;
                    self.fetch(ui.ctx(), id.clone(), move || host.models());
                    return false;
                }
                Self::toggle(&mut s.models, id);
            }
            fit(&p, 168., r.center().y, 512., id, 15., WHITE);
            label(
                &p,
                815.,
                r.center().y,
                Align2::RIGHT_CENTER,
                if self.picking {
                    "›"
                } else if selected {
                    "Remove"
                } else {
                    "Add"
                },
                14.,
                if selected { GRAY } else { MINT },
            );
        }
        if pages > 1 {
            if button(ui, area(659., 588. + g.bottom, 44., 44.), "‹", FIELD, WHITE) {
                self.anchor = page.saturating_sub(1) * g.rows;
            }
            label(
                &p,
                749.,
                610. + g.bottom,
                Align2::CENTER_CENTER,
                format!("{} / {pages}", page + 1),
                14.,
                WHITE,
            );
            if button(ui, area(792., 588. + g.bottom, 44., 44.), "›", FIELD, WHITE) {
                self.anchor = (page + 1).min(pages - 1) * g.rows;
            }
        }
        if !self.picking {
            fit(
                &p,
                148.,
                609. + g.bottom,
                490.,
                "Return to the form and save the plan to keep changes.",
                14.,
                GRAY,
            );
            fit(
                &p,
                148.,
                651. + g.bottom,
                688.,
                &self.source,
                13.,
                PERIWINKLE,
            );
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_models_are_account_specific() {
        let mut a = Subscription::default();
        let b = Subscription::default();
        let view = Models {
            found: vec!["hydrogen".into()],
            ..Default::default()
        };
        Models::toggle(&mut a.models, "hydrogen");
        Models::toggle(&mut a.models, "pro");
        assert_eq!(view.choices(&a), ["hydrogen", "pro"]);
        assert_eq!(view.choices(&b), ["hydrogen"]);
        Models::toggle(&mut a.models, "pro");
        assert_eq!(a.models, ["hydrogen"]);
        assert!(b.models.is_empty());
    }
}
