use super::calendar::{Calendar, DateField};
use super::picker::{Field, Picker};
use super::*;
use billing::fx::Rates;
use std::sync::Arc;
pub(super) struct Editor {
    entry: Entry,
    picker: Option<Picker>,
    models: Option<super::models::Models>,
    // Keep the original input through repeated currency switches.
    custom: Option<(String, String)>,
    rates: Arc<Rates>,
    unavailable: bool,
    calendar: Option<Calendar>,
    start: String,
    renew: String,
    end: String,
    price: String,
    confirm: bool,
    error: String,
}
impl Entry {
    fn list_price(&self, rates: &Rates) -> Option<u64> {
        let s = &self.record;
        let usd = crate::catalog::usd(&s.provider, self.plan(), s.cycle == Cycle::Yearly)?;
        rates.convert(usd, "USD", &s.currency)
    }
}

impl Editor {
    pub(super) fn new(entry: Entry) -> Self {
        let s = &entry.record;
        let rates = Rates::current();
        let list = entry.list_price(&rates);
        Self {
            start: s.started.map(|v| v.to_string()).unwrap_or_default(),
            renew: s.anchor.map(|v| v.to_string()).unwrap_or_default(),
            end: s.ends.map(|v| v.to_string()).unwrap_or_default(),
            price: s.cents.or(list).map(price_text).unwrap_or_default(),
            picker: None,
            models: None,
            custom: s
                .cents
                .filter(|_| s.cents != list || s.currency != "USD")
                .map(|c| (price_text(c), s.currency.clone())),
            rates,
            unavailable: false,
            entry,
            calendar: None,
            confirm: false,
            error: String::new(),
        }
    }
    fn choose(&mut self, field: Field, value: String) {
        let s = &mut self.entry.record;
        match field {
            Field::Provider => {
                if !s.provider.eq_ignore_ascii_case(&value) {
                    s.plan.clear();
                    s.models.clear();
                    self.custom = None;
                }
                s.provider = value;
            }
            Field::Plan => {
                if self
                    .custom
                    .as_ref()
                    .is_some_and(|(price, _)| price.trim().is_empty())
                {
                    self.custom = None;
                }
                s.plan = value;
            }
            Field::Email => {
                s.email = value;
                return;
            }
            Field::Currency => s.currency = value,
            Field::Price => {
                self.price = value;
                self.custom = Some((self.price.clone(), s.currency.clone()));
                self.unavailable = false;
                self.error.clear();
            }
        }
        self.autofill();
    }
    fn autofill(&mut self) {
        let s = &self.entry.record;
        let to = s.currency.trim();
        if to.len() != 3 {
            return;
        }
        self.rates = Rates::current();
        self.unavailable = false;
        self.error.clear();
        if let Some((price, from)) = &self.custom {
            if price.trim().is_empty() || from.trim().eq_ignore_ascii_case(to) {
                self.price.clone_from(price);
                return;
            }
            let converted = billing::amount(price)
                .ok()
                .flatten()
                .and_then(|c| self.rates.convert(c, from, to));
            self.unavailable = converted.is_none();
            self.price = converted.map(price_text).unwrap_or_default();
        } else {
            let list = self.entry.list_price(&self.rates);
            self.unavailable = list.is_none()
                && crate::catalog::usd(&s.provider, self.entry.plan(), s.cycle == Cycle::Yearly)
                    .is_some();
            self.price = list.map(price_text).unwrap_or_default();
        }
    }
    fn reset_price(&mut self) {
        self.custom = None;
        self.autofill();
    }
    fn save(&self, store: &mut Store, delete: bool) -> Result<(), String> {
        let mut items = store.items.clone();
        if delete {
            if let Some(i) = self.entry.index {
                items.remove(i);
            }
        } else {
            if self.unavailable {
                return Err(
                    "Enter a price in this currency or switch back to the original currency."
                        .into(),
                );
            }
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
            s.ends = billing::date(&self.end)?;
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
        online: bool,
    ) -> bool {
        if let Some(panel) = &mut self.models {
            if panel.show(ui, &mut self.entry, logos) {
                self.models = None;
            }
            return false;
        }
        if self.rates.date < Rates::current().date && !self.unavailable {
            self.autofill();
        }
        if let Some(picker) = &mut self.picker {
            if let Some(choice) = picker.show(ui, logos) {
                let field = picker.field;
                self.picker = None;
                if let Some(value) = choice {
                    self.choose(field, value);
                }
                ui.ctx().request_repaint();
            }
            return false;
        }
        let mut pick = None;
        let mut changed = false;
        if let Some(calendar) = &mut self.calendar {
            let field = match calendar.field {
                DateField::Start => &mut self.start,
                DateField::Renewal => &mut self.renew,
                DateField::End => &mut self.end,
            };
            if calendar.show(ui, field) {
                self.calendar = None;
            }
            return false;
        }
        let p = ui.painter().clone();
        if !self.entry.record.provider.trim().is_empty()
            && button(ui, area(656., 81., 180., 44.), "Models", FIELD, MINT)
        {
            self.models = Some(super::models::Models::new(&self.entry, online, ui.ctx()));
            return false;
        }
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
            if typed {
                s.plan.clear();
                s.models.clear();
                self.custom = None;
            }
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
        if typed
            && self
                .custom
                .as_ref()
                .is_some_and(|(price, _)| price.trim().is_empty())
        {
            self.custom = None;
        }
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
        for (x, title, value, hint, which) in [
            (
                148.,
                "Start date",
                &mut self.start,
                "YYYY-MM-DD",
                DateField::Start,
            ),
            (
                499.,
                "First renewal (optional)",
                &mut self.renew,
                "One cycle after start date",
                DateField::Renewal,
            ),
        ] {
            field(ui, x, 315., 252., title, value, hint);
            if button(ui, area(x + 260., 330., 75., 44.), "Choose", FIELD, MINT) {
                self.calendar = Some(Calendar::new(which, value));
            }
        }

        let mut edited_price = false;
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
            #[cfg(windows)]
            if online && field == Field::Currency && (typed || clicked) {
                Rates::refresh();
            }
            if typed {
                if field == Field::Price {
                    edited_price = true;
                } else {
                    changed = true;
                }
            }
            if clicked {
                pick = Some(field)
            }
        }
        if edited_price {
            self.custom = Some((self.price.clone(), s.currency.clone()));
            self.unavailable = false;
            self.error.clear();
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
                changed = true;
            }
        }
        field(
            ui,
            148.,
            477.,
            335.,
            "Notes",
            &mut s.notes,
            "Workspace or renewal details",
        );
        field(
            ui,
            499.,
            477.,
            252.,
            "End date (trial)",
            &mut self.end,
            "YYYY-MM-DD",
        );
        if button(ui, area(759., 492., 75., 44.), "Choose", FIELD, MINT) {
            self.calendar = Some(Calendar::new(DateField::End, &self.end));
        }
        if changed {
            self.autofill();
            ui.ctx().request_repaint();
        }
        let s = &self.entry.record;
        if let Some(field) = pick {
            self.picker = Some(Picker::new(
                field,
                s,
                store,
                names,
                self.entry.detected.as_deref(),
                &self.rates,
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
        } else if self.unavailable {
            text(
                &p,
                148.,
                565.,
                "Conversion unavailable. Enter the amount on your invoice or change currency.",
                13.,
                GOLD,
            );
        } else {
            let list = self.entry.list_price(&self.rates);
            let from = self.custom.as_ref().map_or("USD", |(_, c)| c.trim());
            let converted = !self.price.is_empty() && !from.eq_ignore_ascii_case(s.currency.trim());
            let message = if converted {
                "Converted estimate. Check the amount before saving."
            } else if self.custom.is_some() {
                "Custom price. Check your total before saving."
            } else if list.is_some() {
                "US list price before tax. Edit the amount to apply a discount."
            } else if self.entry.plan().eq_ignore_ascii_case("Business")
                && ["Codex", "ChatGPT"]
                    .iter()
                    .any(|p| s.provider.eq_ignore_ascii_case(p))
            {
                "Choose Business Standard or Business Premium to see the price per seat."
            } else {
                "Enter the amount on your invoice or leave the price blank."
            };
            fit(
                &p,
                148.,
                565.,
                if self.custom.is_some() { 449. } else { 690. },
                message,
                13.,
                GRAY,
            );
            if self.custom.is_some()
                && list.is_some()
                && button(
                    ui,
                    area(610., 546., 226., 38.),
                    "Use list price",
                    FIELD,
                    MINT,
                )
            {
                self.reset_price();
                ui.ctx().request_repaint();
                return false;
            }
        }
        let mut delete = false;
        if self.entry.index.is_some()
            && button(
                ui,
                area(148., 599., 157., 44.),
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
        if button(ui, area(593., 599., 100., 44.), "Cancel", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            return true;
        }
        let save = button(
            ui,
            area(707., 599., 129., 44.),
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

    fn linked(plan: &str) -> Entry {
        Manager::default()
            .entries(&["Claude alex@example.com".into()], &[Some(plan.into())])
            .remove(0)
    }

    #[test]
    fn detected_plan_fills_without_pinning_the_plan_or_saving() {
        let mut editor = Editor::new(linked("Pro"));
        assert_eq!(editor.price, "20.00");
        assert!(editor.entry.record.plan.is_empty());
        assert!(editor.entry.record.cents.is_none());
        editor.choose(Field::Plan, "Max 5x".into());
        assert_eq!(editor.price, "100.00");
        editor.choose(Field::Plan, String::new());
        assert_eq!(editor.price, "20.00");
    }

    #[test]
    fn changing_provider_discards_unrelated_amounts_and_empty_overrides() {
        let mut entry = linked("Pro");
        entry.slot = None;
        entry.detected = None;
        let mut editor = Editor::new(entry);
        editor.choose(Field::Price, "12.00".into());
        editor.choose(Field::Provider, "Kilo Code".into());
        assert!(editor.price.is_empty());
        editor.choose(Field::Plan, "Kilo Pass Pro".into());
        assert_eq!(editor.price, "49.00");
        editor.choose(Field::Price, String::new());
        editor.choose(Field::Plan, "Kilo Pass Expert".into());
        assert_eq!(editor.price, "199.00");
    }
    #[test]
    fn saved_discounts_survive_edits_and_can_be_reset() {
        for amount in [0, 1299] {
            let mut entry = linked("Pro");
            entry.index = Some(0);
            entry.record.cents = Some(amount);
            let mut editor = Editor::new(entry);
            editor.choose(Field::Plan, "Max 5x".into());
            assert_eq!(editor.price, price_text(amount));
            editor.reset_price();
            assert_eq!(editor.price, "100.00");
            editor.choose(Field::Price, "14.99".into());
            editor.choose(Field::Plan, "Pro".into());
            assert_eq!(editor.price, "14.99");
        }
    }

    #[test]
    fn automatic_prices_follow_currency_and_cycle_without_guessing() {
        let mut entry = linked("Pro");
        entry.index = Some(0);
        entry.record.cents = Some(2000);
        let mut editor = Editor::new(entry);
        editor.entry.record.cycle = Cycle::Yearly;
        editor.autofill();
        assert_eq!(editor.price, "200.00");
        editor.choose(Field::Currency, "IDR".into());
        assert_eq!(
            editor.price,
            price_text(editor.rates.convert(20000, "USD", "IDR").unwrap())
        );
        editor.choose(Field::Currency, "usd".into());
        assert_eq!(editor.price, "200.00");
        editor.choose(Field::Plan, "Max 5x".into());
        assert!(editor.price.is_empty());
        editor.choose(Field::Plan, "Free".into());
        assert_eq!(editor.price, "0.00");
        editor.choose(Field::Plan, "Enterprise".into());
        assert!(editor.price.is_empty());
    }

    #[test]
    fn discounts_round_trip_and_unsupported_codes_never_relabel_money() {
        let mut e = Editor::new(linked("Pro"));
        e.choose(Field::Price, "12.99".into());
        for code in ["IDR", "EUR", "JPY", "GBP", "USD"] {
            e.choose(Field::Currency, code.into());
            assert_eq!(
                e.price,
                price_text(e.rates.convert(1299, "USD", code).unwrap())
            );
        }
        e.choose(Field::Currency, "XYZ".into());
        assert!(e.unavailable && e.price.is_empty());
        assert!(e.save(&mut Store::default(), false).is_err());
        e.choose(Field::Currency, "USD".into());
        assert_eq!(e.price, "12.99");
        e.choose(Field::Currency, "IDR".into());
        e.choose(Field::Price, "100000".into());
        e.choose(Field::Currency, "USD".into());
        assert_eq!(
            e.price,
            price_text(e.rates.convert(10000000, "IDR", "USD").unwrap())
        );
        e.reset_price();
        assert_eq!(e.price, "20.00");
    }
}
