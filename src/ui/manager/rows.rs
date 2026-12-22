use super::*;
impl Manager {
    pub(super) fn draw_rows(
        &mut self,
        ui: &mut Ui,
        entries: &[Entry],
        logos: &Logos,
        today: NaiveDate,
    ) {
        let p = ui.painter().clone();
        for (i, e) in entries.iter().skip(self.page * PAGE).take(PAGE).enumerate() {
            let y = 355. + i as f32 * 52.;
            let b = ui
                .interact(
                    area(29., y - 24., 926., 48.),
                    Id::new(("subscription", i)),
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
                    77.0..=937.,
                    y - 26.,
                    Stroke::new(1.0_f32, Color32::from_gray(42)),
                );
            }
            let s = &e.record;
            let provider = match s.provider.to_lowercase().as_str() {
                "codex" => Some(0),
                "claude" => Some(4),
                "antigravity" => Some(5),
                _ => None,
            };
            if let Some(index) = provider {
                logos.paint(&p, index, pos2(53., y), 24.)
            } else {
                label(
                    &p,
                    52.,
                    y,
                    Align2::CENTER_CENTER,
                    s.provider.chars().next().unwrap_or('?').to_uppercase(),
                    18.,
                    PERIWINKLE,
                );
            }
            fit(&p, 77., y, 296., &s.name(), 14., WHITE);
            fit(
                &p,
                388.,
                y,
                129.,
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
                    535.,
                    y - 8.,
                    136.,
                    &format!("{} {}", s.currency, billing::money(price.into())),
                    14.,
                    WHITE,
                );
                text(&p, 535., y + 10., format!("{:?}", s.cycle), 12., GRAY);
            } else {
                text(&p, 535., y, "—", 14., GRAY);
            }
            if let Some(date) = s.renewal(today) {
                let days = (date - today).num_days();
                text(
                    &p,
                    682.,
                    y,
                    if days == 0 {
                        "Today".into()
                    } else {
                        date.format("%d %b %Y").to_string()
                    },
                    13.,
                    if days < 7 { GOLD } else { WHITE },
                );
            } else {
                text(
                    &p,
                    682.,
                    y,
                    if s.status == Status::Active {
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
                835.,
                y,
                format!("{:?}", s.status),
                13.,
                if s.status == Status::Active {
                    MINT
                } else {
                    GRAY
                },
            );
            text(&p, 933., y, "›", 18., GRAY);
        }
    }
}
