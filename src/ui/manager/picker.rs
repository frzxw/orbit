pub(super) const CURRENCIES: [&str; 10] = [
    "USD", "IDR", "EUR", "GBP", "SGD", "AUD", "CAD", "JPY", "INR", "MYR",
];
use super::*;

use crate::catalog::{BILLING, CATALOG, MONITORED, MORE_BILLING};
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Field {
    Provider,
    Email,
    Plan,
    Currency,
    Price,
}
impl Field {
    fn title(self) -> &'static str {
        match self {
            Self::Provider => "Provider",
            Self::Email => "Account email",
            Self::Plan => "Plan",
            Self::Currency => "Currency",
            Self::Price => "Price per cycle",
        }
    }
    pub fn input(self, ui: &mut Ui, r: Rect, value: &mut String, hint: &str) -> (bool, bool) {
        let title = self.title();
        text(ui.painter(), r.left(), r.top() - 15., title, 13., GRAY);
        let changed = input_with(ui, r, 38., title, value, hint);
        let arrow = area(r.right() - 44., r.top(), 44., 44.);
        let b = ui
            .interact(arrow, Id::new(("suggestions", title)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let active = b.hovered() || b.has_focus();
        chevron(
            ui.painter(),
            arrow.center(),
            if active { WHITE } else { MINT },
        );
        if b.has_focus() {
            let ring = arrow.shrink(4.);
            ui.painter()
                .rect_stroke(ring, 10, Stroke::new(1.0_f32, MINT), StrokeKind::Inside);
        }
        let clicked = b.clicked();
        (changed, clicked)
    }
}

pub(super) struct Picker {
    pub field: Field,
    options: Vec<String>,
    visible_count: usize,
    prices: Vec<Option<u64>>,
    annual: bool,
    anchor: usize,
    query: String,
    metered: bool,
    selected_currency: String,
}
impl Picker {
    pub fn new(
        field: Field,
        s: &Subscription,
        store: &Store,
        names: &[String],
        detected: Option<&str>,
        rates: &billing::fx::Rates,
    ) -> Self {
        let mut options = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut add = |v: &str| {
            if !v.is_empty() && seen.insert(v.to_ascii_lowercase()) {
                options.push(v.to_owned())
            }
        };
        let annual = s.cycle == Cycle::Yearly;
        let effective_plan = if s.plan.trim().is_empty() {
            detected.unwrap_or_default()
        } else {
            &s.plan
        };
        match field {
            Field::Provider => {
                for name in MONITORED.iter().chain(BILLING).chain(MORE_BILLING) {
                    add(name)
                }
                for item in &store.items {
                    add(crate::catalog::canonical(&item.provider));
                }
            }
            Field::Plan => {
                if let Some(plan) = detected {
                    add(plan)
                }
                for plan in CATALOG
                    .iter()
                    .find(|(name, _)| {
                        crate::catalog::canonical(&s.provider).eq_ignore_ascii_case(name)
                    })
                    .map_or(&["Free", "Pro", "Team", "Enterprise"][..], |(_, plans)| {
                        *plans
                    })
                {
                    add(plan)
                }
            }
            Field::Currency => {
                for c in CURRENCIES.into_iter().chain(rates.codes()) {
                    add(c)
                }
                add(&s.currency);
            }
            Field::Email => {
                for (_, email) in names.iter().filter_map(|n| n.rsplit_once(' ')) {
                    add(email)
                }
            }
            Field::Price => {
                if let Some(cents) = crate::catalog::usd(&s.provider, effective_plan, annual)
                    .and_then(|c| rates.convert(c, "USD", &s.currency))
                {
                    add(&price_text(cents));
                }
                add("0.00");
            }
        }
        for item in store.items.iter().rev() {
            match field {
                Field::Email => add(&item.email),
                Field::Currency => add(&item.currency),
                Field::Plan if s.provider.trim().eq_ignore_ascii_case(&item.provider) => {
                    add(&item.plan)
                }
                Field::Price
                    if s.currency.eq_ignore_ascii_case(&item.currency)
                        && s.cycle == item.cycle
                        && s.provider.trim().eq_ignore_ascii_case(&item.provider)
                        && effective_plan.trim().eq_ignore_ascii_case(&item.plan) =>
                {
                    if let Some(c) = item.cents {
                        add(&price_text(c))
                    }
                }
                _ => {}
            }
        }
        // Keep the browse order stable. Search also covers less common tools.
        let visible_count = options.len();
        if field == Field::Provider {
            for &(name, _) in CATALOG {
                if seen.insert(name.to_ascii_lowercase()) {
                    options.push(name.to_owned());
                }
            }
        }
        let prices = if field == Field::Plan {
            options
                .iter()
                .map(|plan| crate::catalog::usd(&s.provider, plan, annual))
                .collect()
        } else {
            Vec::new()
        };
        Self {
            visible_count,
            prices,
            annual,
            field,
            options,
            anchor: 0,
            query: String::new(),
            selected_currency: s.currency.clone(),
            metered: s.provider.trim().eq_ignore_ascii_case("InstaBox"),
        }
    }
    fn matches(&self) -> impl Iterator<Item = &String> + Clone {
        let query = crate::catalog::canonical(&self.query).to_lowercase();
        let limit = if query.is_empty() {
            self.visible_count
        } else {
            self.options.len()
        };
        self.options[..limit]
            .iter()
            .filter(move |value| query.is_empty() || value.to_lowercase().contains(&query))
    }
    pub fn show(&mut self, ui: &mut Ui, logos: &Logos) -> Option<Option<String>> {
        let p = ui.painter().clone();
        let currency = self.field == Field::Currency;
        let mut g = Grid::new(
            ui.ctx().content_rect().size(),
            if currency { 55. } else { 61. },
        );
        g.rows = if currency {
            (g.rows + 1) * 5
        } else {
            g.rows * 2
        };
        text(&p, 148., 110. + g.top, self.field.title(), 28., WHITE);
        text(
            &p,
            148.,
            154. + g.top,
            match self.field {
                Field::Plan | Field::Price if self.metered => {
                    "Base fees only. Enter the invoice total to include usage."
                }
                Field::Currency => "Select a currency or search by code.",
                Field::Price => "Choose a price for this plan or type the amount on your invoice.",
                Field::Plan if self.annual => {
                    "US prices for a full year before tax. You can edit the amount."
                }
                Field::Plan => "Monthly US prices before tax. You can edit the amount.",
                Field::Email if self.options.is_empty() => {
                    "No saved emails yet. Enter an address in the form to reuse it later."
                }
                _ => "Choose a suggestion or return to the form to enter your own.",
            },
            14.,
            GRAY,
        );

        if (self.field == Field::Provider || currency)
            && input(
                ui,
                area(486., 88. + g.top, 350., 44.),
                "Find provider",
                &mut self.query,
                if currency {
                    "Find currency"
                } else {
                    "Find provider"
                },
            )
        {
            self.anchor = 0;
        }
        let mut anchor = self.anchor;
        let matches = self.matches();
        let total = matches.clone().count();
        if self.field == Field::Provider && total == 0 {
            text(
                &p,
                148.,
                218. + g.top,
                "No matches. Enter a custom provider in the form.",
                15.,
                WHITE,
            );
        }
        if currency && total == 0 {
            text(&p, 148., 218. + g.top, "No matching currency", 15., GRAY);
        }
        let size = g.rows;
        let page = g.page(&mut anchor, total);
        for (i, value) in matches.skip(page * size).take(size).enumerate() {
            if currency {
                let r = area(
                    148. + 140. * (i % 5) as f32,
                    190. + g.top + 55. * (i / 5) as f32,
                    128.,
                    46.,
                );
                let (bg, fg) = if value.eq_ignore_ascii_case(&self.selected_currency) {
                    (MINT, BG)
                } else {
                    (FIELD, WHITE)
                };
                if button(ui, r, value, bg, fg) {
                    return Some(Some(value.clone()));
                }
                continue;
            }
            let r = area(
                148. + 350. * (i % 2) as f32,
                190. + g.top + 61. * (i / 2) as f32,
                338.,
                48.,
            );
            if button(ui, r, "", FIELD, WHITE) {
                return Some(Some(value.clone()));
            }
            let offset = if self.field == Field::Provider {
                logos.paint(&p, value, r.left_center() + vec2(27., 0.), 22.);
                30.
            } else {
                0.
            };
            let mut width = 300. - offset;
            if self.field == Field::Provider {
                let live = MONITORED.contains(&value.as_str());
                width -= 108.;
                label(
                    &p,
                    r.right() - 19.,
                    r.center().y,
                    Align2::RIGHT_CENTER,
                    if live { "Live quota" } else { "Billing" },
                    13.,
                    if live { MINT } else { GRAY },
                );
            }
            if let Some(Some(cents)) = self.prices.get(page * size + i) {
                width -= 90.;
                label(
                    &p,
                    r.right() - 19.,
                    r.center().y,
                    Align2::RIGHT_CENTER,
                    format!("${}", price_text(*cents)),
                    14.,
                    MINT,
                );
            }
            fit(
                &p,
                r.left() + 19. + offset,
                r.center().y,
                width,
                value,
                15.,
                WHITE,
            );
        }
        self.anchor = anchor;
        if total > size {
            label(
                &p,
                492.,
                612. + g.bottom,
                Align2::CENTER_CENTER,
                format!("{} / {}", page + 1, total.div_ceil(size)),
                14.,
                GRAY,
            );
        }
        if page > 0
            && button(
                ui,
                area(148., 590. + g.bottom, 110., 44.),
                "Previous",
                FIELD,
                WHITE,
            )
        {
            self.anchor = (page - 1) * size
        }
        if (page + 1) * size < total
            && button(
                ui,
                area(270., 590. + g.bottom, 100., 44.),
                "Next",
                FIELD,
                WHITE,
            )
        {
            self.anchor = (page + 1) * size
        }
        if button(
            ui,
            area(710., 590. + g.bottom, 126., 44.),
            if currency { "Back" } else { "Back to form" },
            FIELD,
            WHITE,
        ) || ui.input(|i| i.key_pressed(Key::Escape))
        {
            return Some(None);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn billing_catalog_includes_custom_names_without_creating_quota_connections() {
        let mut store = Store::default();
        for name in ["Studio credits", "studio credits", "Cursor"] {
            store.items.push(Subscription {
                provider: name.into(),
                ..Default::default()
            });
        }
        let mut picker = Picker::new(
            Field::Provider,
            &Subscription::default(),
            &store,
            &[],
            None,
            &billing::fx::Rates::current(),
        );
        assert_eq!(
            picker.matches().count(),
            MONITORED.len() + BILLING.len() + MORE_BILLING.len() + 1
        );
        assert!(picker.options.contains(&"Studio credits".to_owned()));
        assert!(!picker.matches().any(|name| name == "Pi"));
        assert_eq!(picker.options.len(), CATALOG.len() + 1);
        picker.query = "  bEDrock ".into();
        assert_eq!(picker.matches().collect::<Vec<_>>(), ["Amazon Bedrock"]);
        picker.query = "Cursor".into();
        assert_eq!(picker.matches().collect::<Vec<_>>(), ["Grok Build"]);
        for name in MONITORED.iter().chain(BILLING).chain(MORE_BILLING) {
            assert!(picker.options.iter().any(|option| option == name));
        }
        assert!(!MONITORED.contains(&"Midjourney"));
    }
    #[test]
    fn currency_picker_covers_quotes_and_custom_invoices() {
        let rates = billing::fx::Rates::current();
        let mut store = Store::default();
        store.items.push(Subscription {
            currency: "XYZ".into(),
            ..Default::default()
        });
        let mut picker = Picker::new(
            Field::Currency,
            &Subscription::default(),
            &store,
            &[],
            None,
            &rates,
        );
        assert_eq!(picker.matches().count(), rates.codes().count() + 1);
        picker.query = "iDr".into();
        assert_eq!(picker.matches().collect::<Vec<_>>(), ["IDR"]);
    }
    #[test]
    fn list_price_precedes_saved_discounts_and_excludes_other_plans() {
        let s = Subscription {
            provider: "Claude".into(),
            ..Default::default()
        };
        let mut store = Store::default();
        for (plan, cents) in [("Pro", 1299), ("Max 5x", 5000)] {
            store.items.push(Subscription {
                plan: plan.into(),
                cents: Some(cents),
                ..s.clone()
            });
        }
        let picker = Picker::new(
            Field::Price,
            &s,
            &store,
            &[],
            Some("Pro"),
            &billing::fx::Rates::current(),
        );
        assert_eq!(picker.options, ["20.00", "0.00", "12.99"]);
    }
}
