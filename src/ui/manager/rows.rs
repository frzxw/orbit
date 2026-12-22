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
        let g = Grid::new(ui.ctx().content_rect().size(), 52.);
        for (i, e) in entries
            .iter()
            .skip(self.page * g.rows)
            .take(g.rows)
            .enumerate()
        {
            let y = 355. + g.top + i as f32 * 52.;
            let b = ui
                .interact(
                    area(29. - g.x, y - 24., 926. + 2. * g.x, 48.),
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
                    (77. - g.x)..=(937. + g.x),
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
                logos.paint(&p, index, pos2(53. - g.x, y), 24.)
            } else {
                label(
                    &p,
                    52. - g.x,
                    y,
                    Align2::CENTER_CENTER,
                    s.provider.chars().next().unwrap_or('?').to_uppercase(),
                    18.,
                    PERIWINKLE,
                );
            }
            fit(&p, 77. - g.x, y, 296. + 0.8 * g.x, &s.name(), 14., WHITE);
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
                text(
                    &p,
                    g.renewal(),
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
                    g.renewal(),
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
                g.status(),
                y,
                format!("{:?}", s.status),
                13.,
                if s.status == Status::Active {
                    MINT
                } else {
                    GRAY
                },
            );
            text(&p, 933. + g.x, y, "›", 18., GRAY);
        }
    }
}
