use super::*;
use chrono::{Datelike, Months};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DateField {
    Start,
    Renewal,
    End,
}

pub(super) struct Calendar {
    pub field: DateField,
    month: NaiveDate,
}
impl Calendar {
    pub fn new(field: DateField, value: &str) -> Self {
        let date = value
            .parse::<NaiveDate>()
            .unwrap_or_else(|_| Local::now().date_naive());
        Self {
            field,
            month: date.with_day(1).unwrap(),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, value: &mut String) -> bool {
        let today = Local::now().date_naive();
        let p = ui.painter().clone();
        p.rect_filled(area(293., 94., 398., 510.), 28, SURFACE);
        text(
            &p,
            332.,
            132.,
            match self.field {
                DateField::Start => "Start date",
                DateField::Renewal => "First renewal",
                DateField::End => "End date (trial)",
            },
            20.,
            WHITE,
        );
        text(&p, 332., 186., self.month.format("%B %Y"), 17., WHITE);
        if button(ui, area(559., 164., 44., 44.), "‹", FIELD, WHITE) {
            self.month = self
                .month
                .checked_sub_months(Months::new(1))
                .unwrap_or(self.month);
        }
        if button(ui, area(610., 164., 44., 44.), "›", FIELD, WHITE) {
            self.month = self
                .month
                .checked_add_months(Months::new(1))
                .unwrap_or(self.month);
        }
        for (i, day) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
            .iter()
            .enumerate()
        {
            label(
                &p,
                354. + 46. * i as f32,
                235.,
                Align2::CENTER_CENTER,
                day,
                13.,
                GRAY,
            );
        }
        let offset = self.month.weekday().num_days_from_monday();
        for n in 1..=31 {
            let Some(date) = self.month.with_day(n) else {
                break;
            };
            let i = offset + n - 1;
            let r = area(
                332. + 46. * (i % 7) as f32,
                257. + 44. * (i / 7) as f32,
                44.,
                44.,
            );
            let selected = *value == date.to_string();
            if button(
                ui,
                r,
                &n.to_string(),
                if selected { MINT } else { SURFACE },
                if selected {
                    BG
                } else if date == today {
                    MINT
                } else {
                    WHITE
                },
            ) {
                *value = date.to_string();
                return true;
            }
        }
        if button(ui, area(332., 537., 93., 44.), "Clear", FIELD, WHITE) {
            value.clear();
            return true;
        }
        if button(ui, area(435., 537., 99., 44.), "Today", FIELD, MINT) {
            *value = today.to_string();
            return true;
        }
        button(ui, area(544., 537., 110., 44.), "Cancel", FIELD, WHITE)
            || ui.input(|i| i.key_pressed(Key::Escape))
    }
}
