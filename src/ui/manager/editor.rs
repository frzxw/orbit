use super::calendar::Calendar;
use super::picker::{Field, Picker};
use super::*;
pub(super) struct Editor {
    entry: Entry,
    picker: Option<Picker>,
    manual_cost: bool,
    list_price: bool,
    filled: bool,
    calendar: Option<Calendar>,
    start: String,
    renew: String,
    price: String,
    confirm: bool,
    error: String,
}
impl Editor {
    pub(super) fn provider(&mut self, name: String) {
        self.entry.record.provider = name;
    }
    pub(super) fn new(entry: Entry) -> Self {
        let s = &entry.record;
        Self {
            start: s.started.map(|v| v.to_string()).unwrap_or_default(),
            renew: s.anchor.map(|v| v.to_string()).unwrap_or_default(),
            price: s
                .cents
                .map(|c| format!("{}.{:02}", c / 100, c % 100))
                .unwrap_or_default(),
            picker: None,
            manual_cost: entry.index.is_some(),
            list_price: false,
            filled: false,
            entry,
            calendar: None,
            confirm: false,
            error: String::new(),
        }
    }
    fn choose(&mut self, field: Field, value: String, store: &Store) {
        let s = &mut self.entry.record;
        match field {
            Field::Provider => {
                if !s.provider.eq_ignore_ascii_case(&value) {
                    s.plan.clear();
                }
                s.provider = value;
            }
            Field::Plan => s.plan = value,
            Field::Email => {
                s.email = value;
                return;
            }
            Field::Currency => {
                if self.filled && !self.manual_cost && value != s.currency {
                    self.price.clear();
                    self.filled = false;
                    self.list_price = false;
                }
                s.currency = value;
                self.manual_cost = true;
                return;
            }
            Field::Price => {
                self.price = value;
                self.manual_cost = true;
                return;
            }
        }
        self.autofill(store);
    }
    fn autofill(&mut self, store: &Store) {
        if self.manual_cost {
            return;
        }
        let s = &mut self.entry.record;
        if self.filled {
            self.price.clear();
            s.currency = "USD".into();
            if !self.list_price {
                s.cycle = Cycle::Monthly;
            }
            self.list_price = false;
            self.filled = false;
        }
        if s.plan.trim().is_empty() {
            return;
        }
        if let Some(item) = store.items.iter().rev().find(|i| {
            i.provider.eq_ignore_ascii_case(s.provider.trim())
                && i.plan.eq_ignore_ascii_case(s.plan.trim())
                && i.cents.is_some()
        }) {
            let c = item.cents.unwrap_or_default();
            self.price = format!("{}.{:02}", c / 100, c % 100);
            s.currency.clone_from(&item.currency);
            s.cycle = item.cycle;
            self.filled = true;
        } else {
            self.suggest_list_price();
        }
    }
    fn suggest_list_price(&mut self) {
        let s = &self.entry.record;
        if self.manual_cost || s.currency != "USD" {
            return;
        }
        let cents = crate::catalog::usd(&s.provider, &s.plan, s.cycle == Cycle::Yearly);
        self.price = cents
            .map(|c| format!("{}.{:02}", c / 100, c % 100))
            .unwrap_or_default();
        self.list_price = cents.is_some();
        self.filled = self.list_price;
    }
    fn save(&self, store: &mut Store, delete: bool) -> Result<(), String> {
        let mut items = store.items.clone();
        if delete {
            if let Some(i) = self.entry.index {
                items.remove(i);
            }
        } else {
            let mut s = self.entry.record.clone();
            let original = self.entry.index.and_then(|i| items.get(i));
            let same = original.is_some_and(|old| {
                old.provider.eq_ignore_ascii_case(s.provider.trim())
                    && old.email.eq_ignore_ascii_case(s.email.trim())
            });
            if !same {
                s.provider = crate::catalog::canonical(&s.provider).into();
                if items.iter().enumerate().any(|(i, other)| {
                    Some(i) != self.entry.index
                        && crate::catalog::canonical(&other.provider)
                            .eq_ignore_ascii_case(&s.provider)
                        && other.email.eq_ignore_ascii_case(s.email.trim())
                }) {
                    return Err(
                        "This provider and email already exist. Edit the saved subscription."
                            .into(),
                    );
                }
            }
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
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        store: &mut Store,
        names: &[String],
        logos: &Logos,
    ) -> bool {
        if let Some(picker) = &mut self.picker {
            if let Some(choice) = picker.show(ui, logos) {
                let field = picker.field;
                self.picker = None;
                if let Some(value) = choice {
                    self.choose(field, value, store);
                }
                ui.ctx().request_repaint();
            }
            return false;
        }
        let mut pick = None;
        let mut changed = false;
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
            let (typed, clicked) = Field::Provider.input(
                ui,
                area(148., 168., 228., 44.),
                &mut s.provider,
                "Select or type",
            );
            changed = typed;
            if clicked {
                pick = Some(Field::Provider)
            }
            if Field::Email
                .input(
                    ui,
                    area(392., 168., 444., 44.),
                    &mut s.email,
                    "name@example.com",
                )
                .1
            {
                pick = Some(Field::Email)
            }
        }
        let (typed, clicked) = Field::Plan.input(
            ui,
            area(148., 249., 335., 44.),
            &mut s.plan,
            self.entry
                .detected
                .as_ref()
                .map(|s| format!("Automatic ({s})"))
                .as_deref()
                .unwrap_or("Select or type"),
        );
        changed |= typed;
        if clicked {
            pick = Some(Field::Plan)
        }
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
                "One cycle after start date",
                true,
            ),
        ] {
            field(ui, x, 315., 252., title, value, hint);
            if button(ui, area(x + 260., 330., 75., 44.), "Choose", FIELD, MINT) {
                self.calendar = Some(Calendar::new(renewal, value));
            }
        }
        let mut clear_price = false;
        for (field, r, value, hint) in [
            (
                Field::Price,
                area(148., 411., 193., 44.),
                &mut self.price,
                "Not set",
            ),
            (
                Field::Currency,
                area(357., 411., 126., 44.),
                &mut s.currency,
                "USD",
            ),
        ] {
            let (typed, clicked) = field.input(ui, r, value, hint);
            if typed && field == Field::Currency && self.filled && !self.manual_cost {
                self.filled = false;
                self.list_price = false;
                clear_price = true;
            }
            self.manual_cost |= typed;
            if clicked {
                pick = Some(field)
            }
        }
        if clear_price {
            self.price.clear();
        }
        text(&p, 499., 396., "Billing cycle", 13., GRAY);
        if let Some(i) = segments(
            ui,
            area(499., 411., 337., 44.),
            &["Monthly", "Yearly"],
            usize::from(s.cycle == Cycle::Yearly),
        ) {
            let cycle = [Cycle::Monthly, Cycle::Yearly][i];
            if s.cycle != cycle {
                s.cycle = cycle;
                if !self.manual_cost {
                    self.price.clear();
                    self.filled = false;
                    self.list_price = false;
                    if s.currency == "USD"
                        && let Some(c) =
                            crate::catalog::usd(&s.provider, &s.plan, cycle == Cycle::Yearly)
                    {
                        self.price = format!("{}.{:02}", c / 100, c % 100);
                        self.list_price = true;
                        self.filled = true;
                    }
                }
            }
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
        if let Some(field) = pick {
            self.picker = Some(Picker::new(
                field,
                s,
                store,
                names,
                self.entry.detected.as_deref(),
            ));
            self.confirm = false;
            ui.ctx().request_repaint();
            return false;
        }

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
                if self.list_price && !self.manual_cost {
                    "US list price for one user. Check your currency, tax and discounts before saving."
                } else if self.filled && !self.manual_cost {
                    "Billing copied from a saved plan. Check the price and cycle before saving."
                } else {
                    "Orbit saves these details on this PC. Manage payments with your provider."
                },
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
                    if linked {
                        "Remove details"
                    } else {
                        "Delete subscription"
                    }
                } else if linked {
                    "Reset details"
                } else {
                    "Delete subscription"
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
        let save = button(
            ui,
            area(707., 599., 129., 42.),
            if self.entry.index.is_some() {
                "Save changes"
            } else {
                "Save plan"
            },
            MINT,
            BG,
        );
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
        if changed {
            self.autofill(store);
            ui.ctx().request_repaint();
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
        let plans = vec![Some("Business".to_string()); names.len()];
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

    #[test]
    fn suggestions_respect_provider_and_manual_billing() {
        let names = crate::providers::names(true);
        let mut manager = Manager::default();
        let mut editor = Editor::new(manager.entries(&names, &vec![None; names.len()]).remove(0));
        manager.store.items.push(Subscription {
            provider: "Claude".into(),
            plan: "Pro".into(),
            cents: Some(1299),
            currency: "EUR".into(),
            cycle: Cycle::Yearly,
            ..Default::default()
        });
        editor.choose(Field::Plan, "Pro".into(), &manager.store);
        assert_eq!(editor.price, "");
        editor.choose(Field::Provider, "Claude".into(), &manager.store);
        editor.choose(Field::Plan, "Pro".into(), &manager.store);
        assert_eq!(editor.price, "12.99");
        assert_eq!(editor.entry.record.currency, "EUR");
        assert_eq!(editor.entry.record.cycle, Cycle::Yearly);
        editor.choose(Field::Plan, "Team".into(), &manager.store);
        assert!(editor.price.is_empty());
        editor.choose(Field::Price, "14.99".into(), &manager.store);
        editor.choose(Field::Plan, "Pro".into(), &manager.store);
        assert_eq!(editor.price, "14.99");
    }
}
