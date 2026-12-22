use super::*;

use crate::catalog::{CATALOG, CODING};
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
        let mut left = r;
        left.max.x -= 46.;
        text(ui.painter(), r.left(), r.top() - 15., title, 13., GRAY);
        let changed = input(ui, left, title, value, hint);
        let arrow = area(r.right() - 44., r.top(), 44., 44.);
        let clicked = button(ui, arrow, "", FIELD, WHITE);
        let c = arrow.center();
        ui.painter().add(Shape::line(
            vec![c + vec2(-5., -2.), c + vec2(0., 3.), c + vec2(5., -2.)],
            Stroke::new(1.6_f32, MINT),
        ));
        (changed, clicked)
    }
}

pub(super) struct Picker {
    pub field: Field,
    options: Vec<String>,
    page: usize,
    all: bool,
}
impl Picker {
    pub fn new(
        field: Field,
        s: &Subscription,
        store: &Store,
        names: &[String],
        detected: Option<&str>,
    ) -> Self {
        let mut options = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut add = |v: &str| {
            if !v.is_empty() && seen.insert(v.to_ascii_lowercase()) {
                options.push(v.to_owned())
            }
        };
        match field {
            Field::Provider => {
                for name in CODING {
                    add(name)
                }
                for item in &store.items {
                    add(crate::catalog::canonical(&item.provider))
                }
                for (name, _) in CATALOG {
                    add(name)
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
                for c in [
                    "USD", "IDR", "EUR", "GBP", "SGD", "AUD", "CAD", "JPY", "INR", "MYR",
                ] {
                    add(c)
                }
            }
            Field::Email => {
                for (_, email) in names.iter().filter_map(|n| n.split_once(' ')) {
                    add(email)
                }
            }
            Field::Price => add("0.00"),
        }
        for item in store.items.iter().rev() {
            match field {
                Field::Provider => add(crate::catalog::canonical(&item.provider)),
                Field::Email => add(&item.email),
                Field::Currency => add(&item.currency),
                Field::Plan if s.provider.trim().eq_ignore_ascii_case(&item.provider) => {
                    add(&item.plan)
                }
                Field::Price
                    if s.currency.eq_ignore_ascii_case(&item.currency) && s.cycle == item.cycle =>
                {
                    if let Some(c) = item.cents {
                        add(&format!("{}.{:02}", c / 100, c % 100))
                    }
                }
                _ => {}
            }
        }
        Self {
            field,
            options,
            page: 0,
            all: false,
        }
    }
    pub fn show(&mut self, ui: &mut Ui, logos: &Logos) -> Option<Option<String>> {
        let p = ui.painter().clone();
        text(&p, 148., 110., self.field.title(), 28., WHITE);
        text(
            &p,
            148.,
            154.,
            match self.field {
                Field::Price => {
                    "Saved prices for this currency and billing cycle. You can also type a price."
                }
                Field::Email if self.options.is_empty() => {
                    "No saved emails yet. Enter an address in the form to reuse it later."
                }
                _ => "Choose a suggestion or return to the form to enter your own.",
            },
            14.,
            GRAY,
        );
        if self.field == Field::Provider
            && let Some(i) = segments(
                ui,
                area(525., 89., 311., 44.),
                &["Coding", "All providers"],
                usize::from(self.all),
            )
        {
            self.all = i == 1;
            self.page = 0;
        }
        let total = if self.field == Field::Provider && !self.all {
            CODING.len()
        } else {
            self.options.len()
        };
        for (i, value) in self.options[..total]
            .iter()
            .skip(self.page * 12)
            .take(12)
            .enumerate()
        {
            let r = area(
                148. + 350. * (i % 2) as f32,
                190. + 61. * (i / 2) as f32,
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
            fit(
                &p,
                r.left() + 19. + offset,
                r.center().y,
                300. - offset,
                value,
                15.,
                WHITE,
            );
        }
        if self.page > 0 && button(ui, area(148., 590., 110., 44.), "Previous", FIELD, WHITE) {
            self.page -= 1
        }
        if (self.page + 1) * 12 < total
            && button(ui, area(270., 590., 100., 44.), "Next", FIELD, WHITE)
        {
            self.page += 1
        }
        if button(
            ui,
            area(710., 590., 126., 44.),
            "Back to form",
            FIELD,
            WHITE,
        ) || ui.input(|i| i.key_pressed(Key::Escape))
        {
            return Some(None);
        }
        None
    }
}
