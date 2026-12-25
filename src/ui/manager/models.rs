//! The account owner's saved choices are separate from provider suggestions.
use super::*;
use std::sync::mpsc;
const PER_PAGE: usize = 5;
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
        .filter(|r| {
            let same = |key: &str, value: &str| {
                r[key]
                    .as_str()
                    .is_some_and(|v| v.eq_ignore_ascii_case(value))
            };
            same("provider", provider) && same("email", email)
        })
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
        let s = &mut entry.record;
        heading(ui, logos, &s.provider, "Models", &s.name());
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
            536.,
            688.,
            self.error.unwrap_or(hint),
            14.,
            if self.error.is_some() { GOLD } else { GRAY },
        );
        let known = |q: &str| s.models.iter().any(|m| m == q);
        let id = self.query.trim();
        let fresh = !id.is_empty() && id.len() <= 128 && !known(id);
        let (add, left) = if fresh {
            actions(ui, 836., 186., &[("Add model", FIELD, MINT)])
        } else {
            (None, 0.)
        };
        if input(
            ui,
            area(148., 186., if fresh { left - 148. } else { 688. }, 44.),
            "Search",
            &mut self.query,
            "Find or add a model",
        ) {
            self.page = 0;
            items = self.choices(s);
        }
        if add.is_some() {
            Self::toggle(&mut s.models, &self.query);
            self.query.clear();
            self.page = 0;
            return false;
        }
        pages(ui, &mut self.page, items.len().div_ceil(PER_PAGE));
        let shown = items.iter().skip(self.page * PER_PAGE).take(PER_PAGE);
        if items.is_empty() {
            text(
                &p,
                170.,
                276.,
                if self.query.is_empty() {
                    "No models saved"
                } else {
                    "No matching models"
                },
                14.,
                GRAY,
            );
        } else {
            card(&p, 246., 52., shown.len());
        }
        for (i, id) in shown.enumerate() {
            let y = 272. + 52. * i as f32;
            let selected = s.models.contains(id);
            if button(ui, area(152., y - 22., 680., 44.), "", SURFACE, WHITE) {
                Self::toggle(&mut s.models, id);
            }
            fit(&p, 170., y, 512., id, 14., WHITE);
            label(
                &p,
                814.,
                y,
                Align2::RIGHT_CENTER,
                if selected { "Remove" } else { "Add" },
                14.,
                if selected { GRAY } else { MINT },
            );
        }
        fit(
            &p,
            148.,
            562.,
            688.,
            "Return to the form and save the plan to keep changes.",
            13.,
            GRAY,
        );
        let back = [("Back to form", FIELD, WHITE)];
        actions(ui, 836., 599., &back).0.is_some() || ui.input(|i| i.key_pressed(Key::Escape))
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
