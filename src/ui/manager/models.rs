//! The account owner's saved choices are separate from provider suggestions.
use super::*;
use std::sync::mpsc;
type ResultList = Result<Vec<String>, &'static str>;
#[derive(Default)]
pub(super) struct Models {
    query: String,
    page: usize,
    found: Vec<String>,
    error: Option<&'static str>,
    pending: Option<mpsc::Receiver<ResultList>>,
}

/// Ask the linked account's own CLI, wherever that account lives.
fn discover(slot: usize, provider: &str, email: &str) -> ResultList {
    let all = crate::accounts::load()?;
    let record = all
        .get(slot)
        .filter(|r| r["provider"] == provider && r["email"] == email)
        .ok_or("Account changed")?;
    crate::link::models(record)
}

impl Models {
    pub fn new(entry: &Entry, online: bool, ctx: &Context) -> Self {
        let mut view = Self::default();
        if online && let Some(slot) = entry.slot {
            let (provider, email) = (entry.record.provider.clone(), entry.record.email.clone());
            let (tx, rx) = mpsc::channel();
            view.pending = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(discover(slot, &provider, &email));
                ctx.request_repaint();
            });
        }
        view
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
        if button(ui, area(148., 85., 110., 44.), "Back", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            return true;
        }
        text(&p, 280., 107., "Models", 26., WHITE);
        let s = &mut entry.record;
        logos.paint(&p, &s.provider, pos2(164., 172.), 26.);
        fit(&p, 190., 172., 640., &s.name(), 17., WHITE);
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
            217.,
            688.,
            self.error.unwrap_or(hint),
            14.,
            if self.error.is_some() { GOLD } else { GRAY },
        );
        if input(
            ui,
            area(148., 247., 530., 46.),
            "Search",
            &mut self.query,
            "Find or add a model",
        ) {
            self.page = 0;
            items = self.choices(s);
        }
        let id = self.query.trim();
        if !id.is_empty()
            && id.len() <= 128
            && !s.models.iter().any(|m| m == id)
            && button(ui, area(690., 247., 146., 46.), "Add model", FIELD, MINT)
        {
            Self::toggle(&mut s.models, id);
            self.query.clear();
            self.page = 0;
            return false;
        }
        let pages = items.len().div_ceil(5).max(1);
        self.page = self.page.min(pages - 1);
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
        for (i, id) in items.iter().enumerate().skip(self.page * 5).take(5) {
            let r = area(148., 313. + 54. * (i % 5) as f32, 688., 48.);
            let selected = s.models.contains(id);
            if button(ui, r, "", if selected { SURFACE } else { FIELD }, WHITE) {
                Self::toggle(&mut s.models, id);
            }
            fit(&p, 168., r.center().y, 512., id, 15., WHITE);
            label(
                &p,
                815.,
                r.center().y,
                Align2::RIGHT_CENTER,
                if selected { "Remove" } else { "Add" },
                14.,
                if selected { GRAY } else { MINT },
            );
        }
        if pages > 1 {
            if button(ui, area(659., 588., 44., 44.), "‹", FIELD, WHITE) {
                self.page = self.page.saturating_sub(1);
            }
            label(
                &p,
                749.,
                610.,
                Align2::CENTER_CENTER,
                format!("{} / {pages}", self.page + 1),
                14.,
                WHITE,
            );
            if button(ui, area(792., 588., 44., 44.), "›", FIELD, WHITE) {
                self.page = (self.page + 1).min(pages - 1);
            }
        }
        fit(
            &p,
            148.,
            609.,
            490.,
            "Return to the form and save the plan to keep changes.",
            14.,
            GRAY,
        );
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
