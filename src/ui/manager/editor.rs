use super::calendar::Calendar;
use super::*;
pub(super) struct Editor {
    entry: Entry,
    calendar: Option<Calendar>,
    start: String,
    renew: String,
    price: String,
    confirm: bool,
    error: String,
}
impl Editor {
    pub(super) fn new(entry: Entry) -> Self {
        let s = &entry.record;
        Self {
            start: s.started.map(|v| v.to_string()).unwrap_or_default(),
            renew: s.anchor.map(|v| v.to_string()).unwrap_or_default(),
            price: s
                .cents
                .map(|c| format!("{}.{:02}", c / 100, c % 100))
                .unwrap_or_default(),
            entry,
            calendar: None,
            confirm: false,
            error: String::new(),
        }
    }
    fn save(&self, store: &mut Store, delete: bool) -> Result<(), String> {
        let mut items = store.items.clone();
        if delete {
            if let Some(i) = self.entry.index {
                items.remove(i);
            }
        } else {
            let mut s = self.entry.record.clone();
            s.provider = s.provider.trim().into();
            s.email = s.email.trim().into();
            s.currency = s.currency.trim().to_uppercase();
            s.plan = s.plan.trim().into();
            s.started = billing::date(&self.start)?;
            s.anchor = billing::date(&self.renew)?;
            s.cents = billing::amount(&self.price)?;
            s.validate()?;
            if let Some(i) = self.entry.index {
                items[i] = s
            } else {
                items.push(s)
            }
        }
        store.save(items)
    }
    pub(super) fn show(&mut self, ui: &mut Ui, store: &mut Store, names: &[String; 6]) -> bool {
        if let Some(calendar) = &mut self.calendar {
            let field = if calendar.renewal {
                &mut self.renew
            } else {
                &mut self.start
            };
            if calendar.show(ui, field) {
                self.calendar = None;
            }
            return false;
        }
        let p = ui.painter().clone();
        let linked = self.entry.slot.is_some();
        let s = &mut self.entry.record;
        text(
            &p,
            148.,
            103.,
            if linked || self.entry.index.is_some() {
                "Edit subscription"
            } else {
                "New subscription"
            },
            28.,
            WHITE,
        );
        if linked {
            text(&p, 148., 153., "Linked account", 13., GRAY);
            fit(&p, 148., 185., 690., &s.name(), 16., WHITE);
        } else {
            field(
                ui,
                148.,
                153.,
                228.,
                "Provider",
                &mut s.provider,
                "e.g. Cursor",
            );
            field(
                ui,
                392.,
                153.,
                444.,
                "Account email",
                &mut s.email,
                "name@example.com",
            );
        }
        field(
            ui,
            148.,
            234.,
            335.,
            "Plan",
            &mut s.plan,
            self.entry
                .detected
                .as_ref()
                .map(|s| format!("Automatic ({s})"))
                .as_deref()
                .unwrap_or("e.g. Pro"),
        );
        text(&p, 499., 234., "Status", 13., GRAY);
        let states = [Status::Active, Status::Paused, Status::Cancelled];
        if let Some(i) = segments(
            ui,
            area(499., 249., 337., 44.),
            &["Active", "Paused", "Cancelled"],
            states.iter().position(|v| *v == s.status).unwrap_or(0),
        ) {
            s.status = states[i];
        }
        for (x, title, value, hint, renewal) in [
            (148., "Start date", &mut self.start, "YYYY-MM-DD", false),
            (
                499.,
                "First renewal (optional)",
                &mut self.renew,
                "Start date + one cycle",
                true,
            ),
        ] {
            field(ui, x, 315., 252., title, value, hint);
            if button(ui, area(x + 260., 330., 75., 44.), "Pick", FIELD, MINT) {
                self.calendar = Some(Calendar::new(renewal, value));
            }
        }
        field(
            ui,
            148.,
            396.,
            193.,
            "Price per cycle",
            &mut self.price,
            "Not set",
        );
        field(ui, 357., 396., 126., "Currency", &mut s.currency, "USD");
        text(&p, 499., 396., "Billing cycle", 13., GRAY);
        if let Some(i) = segments(
            ui,
            area(499., 411., 337., 44.),
            &["Monthly", "Yearly"],
            usize::from(s.cycle == Cycle::Yearly),
        ) {
            s.cycle = [Cycle::Monthly, Cycle::Yearly][i];
        }
        field(
            ui,
            148.,
            477.,
            688.,
            "Notes",
            &mut s.notes,
            "Workspace or renewal details",
        );
        if !self.error.is_empty() {
            fit(&p, 148., 565., 690., &self.error, 13., RED);
        } else if self.confirm {
            text(
                &p,
                148.,
                565.,
                if linked {
                    "Remove saved details? The connected account stays linked."
                } else {
                    "Delete this subscription from Orbit?"
                },
                13.,
                RED,
            );
        } else {
            text(
                &p,
                148.,
                565.,
                "Changes only affect Orbit. Manage actual billing with the provider.",
                13.,
                GRAY,
            );
        }
        let mut delete = false;
        if self.entry.index.is_some()
            && button(
                ui,
                area(148., 599., 157., 42.),
                if self.confirm {
                    "Confirm removal"
                } else if linked {
                    "Reset details"
                } else {
                    "Delete"
                },
                FIELD,
                RED,
            )
        {
            if self.confirm {
                delete = true
            } else {
                self.confirm = true;
                self.error.clear();
            }
        }
        if button(ui, area(593., 599., 100., 42.), "Cancel", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            return true;
        }
        let save = button(ui, area(707., 599., 129., 42.), "Save", MINT, BG);
        if save || delete {
            if !delete
                && !linked
                && names.iter().any(|name| {
                    name.eq_ignore_ascii_case(&format!("{} {}", s.provider.trim(), s.email.trim()))
                })
            {
                self.error = "This account is connected. Edit its existing row instead.".into();
                return false;
            }
            match self.save(store, delete) {
                Ok(()) => return true,
                Err(e) => self.error = e,
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn override_and_reset_do_not_change_linked_identity() {
        let names = crate::providers::names(true);
        let mut manager = Manager::default();
        let plans = std::array::from_fn(|_| Some("Business".to_string()));
        let mut entry = manager.entries(&names, &plans).remove(0);
        entry.record.plan = "Custom".into();
        Editor::new(entry).save(&mut manager.store, false).unwrap();
        assert_eq!(manager.override_plan(&names[0]), Some("Custom"));
        let entries = manager.entries(&names, &plans);
        assert_eq!(entries.len(), 6);
        Editor::new(entries[0].clone())
            .save(&mut manager.store, true)
            .unwrap();
        assert_eq!(manager.entries(&names, &plans)[0].plan(), "Business");
    }
}
