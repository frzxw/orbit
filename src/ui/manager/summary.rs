use super::*;
impl Manager {
    pub(super) fn summary(
        &mut self,
        ui: &mut Ui,
        entries: &[Entry],
        today: NaiveDate,
        _online: bool,
    ) {
        let g = Grid::subscriptions(ui.ctx().content_rect().size());
        let p = ui.painter().clone();
        let mut currencies: Vec<_> = entries
            .iter()
            .filter(|e| e.record.cents.is_some())
            .map(|e| e.record.currency.clone())
            .collect();
        currencies.sort();
        currencies.dedup();
        if self.currency.is_empty() {
            self.currency = currencies.first().cloned().unwrap_or("USD".into());
        }
        for code in super::picker::CURRENCIES {
            if !currencies.iter().any(|v| v == code) {
                currencies.push(code.to_string());
            }
        }
        let index = currencies
            .iter()
            .position(|v| v == &self.currency)
            .unwrap_or_default();
        let rates = billing::fx::Rates::current();
        let mut count = 0;
        let mut skipped = 0;
        let mut converted = false;
        let mut annual = 0u128;
        for e in entries {
            let s = &e.record;
            if let Some(cost) = s.yearly(today) {
                if let Some(value) = rates.convert(cost, &s.currency, &self.currency) {
                    annual += u128::from(value);
                    count += 1;
                    converted |= s.currency != self.currency;
                } else {
                    skipped += 1;
                }
            }
        }
        p.rect_filled(
            area(24. - g.x, 78. + g.top, 936. + 2. * g.x, 132.),
            22,
            SURFACE,
        );
        for x in [313. - g.x / 3., 599. + g.x / 3.] {
            p.vline(
                x,
                (99. + g.top)..=(189. + g.top),
                Stroke::new(1.0_f32, LINE),
            );
        }
        for (x, title, total) in [
            (48. - g.x, "Monthly average", (annual + 6) / 12),
            (337. - g.x / 3., "Annual cost", annual),
        ] {
            text(&p, x, 105. + g.top, title, 14., GRAY);
            let val = if count == 0 {
                "—".into()
            } else {
                billing::money(total)
            };
            fit(
                &p,
                x,
                144. + g.top,
                244. + g.x * 2. / 3.,
                &val,
                if val.len() > 12 { 22. } else { 32. },
                WHITE,
            );
        }
        if count + skipped > 0 {
            if button(
                ui,
                area(48. - g.x, 169. + g.top, 82., 30.),
                &format!("{}  ›", self.currency),
                FIELD,
                MINT,
            ) {
                #[cfg(windows)]
                if _online {
                    billing::fx::Rates::refresh();
                }
                self.currency = currencies[(index + 1) % currencies.len()].clone();
            }
        } else {
            text(&p, 48. - g.x, 183. + g.top, &self.currency, 14., MINT);
        }
        if converted {
            text(
                &p,
                140. - g.x,
                183. + g.top,
                format!("ECB · {}", rates.date),
                12.,
                GRAY,
            );
        }
        text(
            &p,
            337. - g.x / 3.,
            183. + g.top,
            match count {
                _ if skipped > 0 => format!("{count} included · {skipped} unavailable"),
                0 => "No active plans priced".into(),
                1 => "1 active plan".into(),
                n => format!("{n} active plans"),
            },
            13.,
            if skipped > 0 { GOLD } else { GRAY },
        );
        let mut week = [0usize; 7];
        for d in entries.iter().filter_map(|e| e.record.renewal(today)) {
            if let Some(count) = week.get_mut((d - today).num_days() as usize) {
                *count += 1;
            }
        }
        let due = week.iter().sum::<usize>();
        text(&p, 623. + g.x / 3., 105. + g.top, "Next 7 days", 14., GRAY);
        label(
            &p,
            934. + g.x,
            105. + g.top,
            Align2::RIGHT_CENTER,
            format!("{due} renewal{}", if due == 1 { "" } else { "s" }),
            13.,
            if due > 0 { MINT } else { GRAY },
        );
        for (i, count) in week.iter().enumerate() {
            let d = today + chrono::Days::new(i as u64);
            let x = 641. + g.x / 3. + (46. + g.x / 9.) * i as f32;
            label(
                &p,
                x,
                139. + g.top,
                Align2::CENTER_CENTER,
                d.format("%a"),
                12.,
                GRAY,
            );
            let center = pos2(x, 174. + g.top);
            if *count > 0 {
                p.circle_filled(center, 16., MINT);
            }
            if i == 0 {
                p.circle_stroke(center, 18., Stroke::new(1.0_f32, WHITE));
            }
            label(
                &p,
                x,
                center.y,
                Align2::CENTER_CENTER,
                d.format("%-d"),
                14.,
                if *count > 0 { BG } else { WHITE },
            );
        }
    }
}
