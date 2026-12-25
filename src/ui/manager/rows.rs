use super::*;
impl Manager {
    pub(super) fn draw_rows(
        &mut self,
        ui: &mut Ui,
        entries: &[Entry],
        logos: &Logos,
        today: NaiveDate,
        g: Grid,
        first: usize,
    ) {
        let p = ui.painter().clone();

        for (i, e) in entries.iter().skip(first).take(g.rows).enumerate() {
            let y = 355. + g.top + i as f32 * 52.;
            let b = ui
                .interact(
                    area(29. - g.x, y - 24., 926. + 2. * g.x, 48.),
                    Id::new(("subscription", first + i)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            if b.hovered() || b.has_focus() {
                p.rect_filled(b.rect, 17, Color32::from_rgb(36, 40, 46));
                if b.has_focus() {
                    p.rect_stroke(b.rect, 17, Stroke::new(1.0_f32, MINT), StrokeKind::Inside);
                }
            }
            if b.clicked() {
                self.editor = Some(Editor::new(e.clone()));
            }
            if i > 0 {
                p.hline(
                    (77. - g.x)..=(937. + g.x),
                    y - 26.,
                    Stroke::new(1.0_f32, Color32::from_gray(42)),
                );
            }
            let s = &e.record;
            logos.paint(&p, &s.provider, pos2(53. - g.x, y), 24.);
            fit(
                &p,
                77. - g.x,
                y,
                296. + 0.8 * g.x,
                &format!("{} {}", crate::catalog::canonical(&s.provider), s.email),
                14.,
                WHITE,
            );
            fit(
                &p,
                g.plan(),
                y,
                129. + 0.45 * g.x,
                e.plan(),
                14.,
                if e.plan() == "Set plan" {
                    GRAY
                } else {
                    PERIWINKLE
                },
            );
            if let Some(price) = s.cents {
                fit(
                    &p,
                    g.price(),
                    y - 8.,
                    136. + 0.4 * g.x,
                    &format!("{} {}", s.currency, billing::money(price.into())),
                    14.,
                    WHITE,
                );
                text(&p, g.price(), y + 10., format!("{:?}", s.cycle), 12., GRAY);
            } else {
                text(&p, g.price(), y, "—", 14., GRAY);
            }
            if let Some(date) = s.renewal(today) {
                let days = (date - today).num_days();
                let formatted = if s.ends.is_some() {
                    if days == 0 {
                        "Ends today".into()
                    } else {
                        format!("Ends {}", date.format("%d %b"))
                    }
                } else if days == 0 {
                    "Today".into()
                } else {
                    date.format("%d %b %Y").to_string()
                };
                text(
                    &p,
                    g.renewal(),
                    y,
                    formatted,
                    13.,
                    if days < 7 { GOLD } else { WHITE },
                );
            } else {
                text(
                    &p,
                    g.renewal(),
                    y,
                    if s.ends.is_some_and(|e| e < today) {
                        "Ended"
                    } else if s.status == Status::Active {
                        "Set date"
                    } else {
                        "—"
                    },
                    13.,
                    GRAY,
                );
            }
            text(
                &p,
                g.status(),
                y,
                if s.ends.is_some_and(|e| e < today) {
                    "Ended".into()
                } else if s.ends.is_some() && s.status == Status::Active {
                    "Trial".into()
                } else if s.paid_until.is_some() {
                    "Paid".into()
                } else {
                    format!("{:?}", s.status)
                },
                13.,
                if s.ends.is_some_and(|e| e < today) {
                    GRAY
                } else if s.ends.is_some() && s.status == Status::Active {
                    GOLD
                } else if s.status == Status::Active {
                    MINT
                } else {
                    GRAY
                },
            );
            text(&p, 933. + g.x, y, "›", 18., GRAY);
        }
    }
}
