use super::*;
pub(super) fn area(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub(super) fn text(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32, c: Color32) {
    label(p, x, y, Align2::LEFT_CENTER, s, size, c)
}
pub(super) fn fit(p: &Painter, x: f32, y: f32, w: f32, s: &str, size: f32, color: Color32) {
    let mut layout = egui::text::LayoutJob::simple_singleline(
        crate::ui::locale::tr(s).into_owned(),
        FontId::new(size, FontFamily::Name("medium".into())),
        color,
    );
    layout.wrap = egui::text::TextWrapping::truncate_at_width(w);
    let galley = p.layout_job(layout);
    p.galley(pos2(x, y - galley.size().y / 2.), galley, color);
}
pub(super) fn button(ui: &mut Ui, r: Rect, title: &str, fill: Color32, ink: Color32) -> bool {
    let b = ui
        .interact(
            Rect::from_center_size(r.center(), r.size().max(Vec2::splat(44.))),
            Id::new(("control", r.left() as i32, r.top() as i32, title)),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    // The press answers at once, before the action finishes.
    let r = if b.is_pointer_button_down_on() {
        r.shrink(1.5)
    } else {
        r
    };
    p.rect_filled(
        r,
        22,
        if b.hovered() {
            fill.lerp_to_gamma(WHITE, 0.10)
        } else {
            fill
        },
    );
    if b.has_focus() {
        p.rect_stroke(r, 22, Stroke::new(1.0_f32, MINT), StrokeKind::Inside);
    }
    label(
        p,
        r.center().x,
        r.center().y,
        Align2::CENTER_CENTER,
        title,
        14.,
        ink,
    );
    b.clicked()
}
pub(super) fn input(ui: &mut Ui, r: Rect, id: &str, s: &mut String, placeholder: &str) -> bool {
    input_with(ui, r, 0., id, s, placeholder)
}
/// `trailing` keeps room inside the field for a control drawn by the caller.
pub(super) fn input_with(
    ui: &mut Ui,
    r: Rect,
    trailing: f32,
    id: &str,
    s: &mut String,
    placeholder: &str,
) -> bool {
    let key = Id::new(("field", id));
    let p = ui.painter();
    let search = id == "Search";
    let radius = if search { 22 } else { 13 };
    p.rect_filled(r, radius, FIELD);
    if search {
        p.circle_stroke(
            r.left_center() + vec2(21., -1.),
            6.,
            Stroke::new(1.6_f32, GRAY),
        );
        p.line_segment(
            [
                r.left_center() + vec2(25., 3.),
                r.left_center() + vec2(30., 8.),
            ],
            Stroke::new(1.6_f32, GRAY),
        );
    }
    if ui.memory(|m| m.has_focus(key)) {
        p.rect_stroke(r, radius, Stroke::new(1.0_f32, MINT), StrokeKind::Inside);
    }
    let mut r = r;
    r.max.x -= trailing;
    if (search || id == "Find provider") && !s.is_empty() {
        let clear = area(r.right() - 44., r.center().y - 22., 44., 44.);
        let b = ui
            .interact(clear, key.with("clear"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let ink = if b.hovered() || b.has_focus() {
            WHITE
        } else {
            GRAY
        };
        p.circle_stroke(clear.center(), 8., Stroke::new(1.3_f32, ink));
        for y in [-3., 3.] {
            let delta = vec2(3., y);
            p.line_segment(
                [clear.center() - delta, clear.center() + delta],
                Stroke::new(1.4_f32, ink),
            );
        }
        if b.clicked() {
            s.clear();
            ui.memory_mut(|mem| mem.request_focus(key));
            return true;
        }
        r.max.x -= 38.;
    }
    if search {
        r.min.x += 29.;
    }
    let r = r.shrink2(vec2(11., 0.));
    let response = ui.place(
        r,
        TextEdit::singleline(s)
            .password(matches!(id, "Authorization code" | "API key"))
            .id(key)
            .font(FontId::new(14., FontFamily::Name("regular".into())))
            .frame(Frame::NONE)
            .text_color(WHITE)
            .margin(Margin::ZERO)
            .min_size(r.size())
            .vertical_align(Align::Center)
            .desired_width(r.width())
            .char_limit(match id {
                "Notes" => 600,
                "Authorization code" | "API key" => 4096,
                _ => 160,
            }),
    );
    if s.is_empty() && !response.has_focus() {
        fit(
            ui.painter(),
            r.left(),
            r.center().y,
            r.width(),
            placeholder,
            14.,
            GRAY,
        );
    }
    response.changed()
}
pub(super) fn field(
    ui: &mut Ui,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    s: &mut String,
    hint: &str,
) -> bool {
    text(ui.painter(), x, y, title, 13., GRAY);
    input(ui, area(x, y + 15., w, 44.), title, s, hint)
}
/// Width that fits the translated title.
pub(super) fn title_width(ui: &Ui, title: &str) -> f32 {
    let font = FontId::new(14., FontFamily::Name("medium".into()));
    let title = crate::ui::locale::tr(title).into_owned();
    let galley = ui.painter().layout_no_wrap(title, font, WHITE);
    (galley.size().x + 44.).ceil().max(100.)
}
/// Buttons from `right` to the left, the last one outermost. Returns the clicked index
/// and the left edge of the group.
pub(super) fn actions(
    ui: &mut Ui,
    right: f32,
    top: f32,
    items: &[(&str, Color32, Color32)],
) -> (Option<usize>, f32) {
    let mut clicked = None;
    let mut x = right;
    for (i, (title, fill, ink)) in items.iter().enumerate().rev() {
        let w = title_width(ui, title);
        x -= w;
        if button(ui, area(x, top, w, 44.), title, *fill, *ink) {
            clicked = Some(i);
        }
        x -= 12.;
    }
    (clicked, x)
}
/// Title block shared by every page of a flow. The body starts at y = 186.
pub(super) fn heading(ui: &Ui, logos: &Logos, mark: &str, title: &str, subtitle: &str) {
    let p = ui.painter();
    let x = if mark.is_empty() {
        148.
    } else {
        logos.paint(p, mark, pos2(163., 110.), 30.);
        192.
    };
    text(p, x, 110., title, 28., WHITE);
    fit(p, 148., 154., 688., subtitle, 14., GRAY);
}
/// Grouped rows on one surface, as in Settings. Returns the top of the next block.
pub(super) fn card(p: &Painter, top: f32, pitch: f32, rows: usize) -> f32 {
    let height = pitch * rows as f32;
    p.rect_filled(area(148., top, 688., height), 22, SURFACE);
    for i in 1..rows {
        p.hline(
            170. ..=814.,
            top + pitch * i as f32,
            Stroke::new(1.0_f32, LINE),
        );
    }
    top + height
}
/// Name and value rows inside a card.
pub(super) fn facts(p: &Painter, top: f32, rows: &[(&str, &str)]) -> f32 {
    let end = card(p, top, 44., rows.len());
    for (i, (name, value)) in rows.iter().enumerate() {
        let y = top + 22. + 44. * i as f32;
        fit(p, 170., y, 150., name, 13., GRAY);
        fit(p, 332., y, 482., value, 14., WHITE);
    }
    end
}
/// Previous and next for lists inside a form page.
pub(super) fn pages(ui: &mut Ui, page: &mut usize, count: usize) {
    *page = (*page).min(count.max(1) - 1);
    if count < 2 {
        return;
    }
    if button(ui, area(148., 599., 44., 44.), "‹", FIELD, WHITE) {
        *page = page.saturating_sub(1);
    }
    if button(ui, area(272., 599., 44., 44.), "›", FIELD, WHITE) {
        *page = (*page + 1).min(count - 1);
    }
    label(
        ui.painter(),
        232.,
        621.,
        Align2::CENTER_CENTER,
        format!("{} / {count}", *page + 1),
        13.,
        WHITE,
    );
}
pub(super) fn meter(p: &Painter, r: Rect, percent: u8, color: Color32) {
    p.rect_filled(r, r.height() / 2., LINE);
    if percent > 0 {
        let mut fill = r;
        fill.max.x = r.left() + (r.width() * f32::from(percent) / 100.).max(r.height());
        p.rect_filled(fill, r.height() / 2., color);
    }
}
pub(super) fn chevron(p: &Painter, c: Pos2, color: Color32) {
    p.add(Shape::line(
        vec![c + vec2(-4.5, -2.), c + vec2(0., 2.5), c + vec2(4.5, -2.)],
        Stroke::new(1.6_f32, color),
    ));
}
/// Drop-down for a closed set of choices. Returns a newly chosen index.
pub(super) fn select(
    ui: &mut Ui,
    r: Rect,
    radius: u8,
    id: &str,
    options: &[&str],
    selected: usize,
) -> Option<usize> {
    let b = ui
        .interact(r, Id::new(("select", id)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let popup = egui::Popup::menu(&b);
    let open = popup.is_open();
    let p = ui.painter();
    let fill = if b.hovered() || open {
        FIELD.lerp_to_gamma(WHITE, 0.10)
    } else {
        FIELD
    };
    p.rect_filled(r, radius, fill);
    if b.has_focus() || open {
        p.rect_stroke(r, radius, Stroke::new(1.0_f32, MINT), StrokeKind::Inside);
    }
    fit(
        p,
        r.left() + 14.,
        r.center().y,
        r.width() - 44.,
        options.get(selected).copied().unwrap_or_default(),
        14.,
        WHITE,
    );
    chevron(p, pos2(r.right() - 20., r.center().y), MINT);
    let mut picked = None;
    let width = r.width().max(190.);
    popup
        .gap(6.)
        .width(width)
        .frame(
            Frame::new()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0_f32, LINE))
                .corner_radius(16)
                .inner_margin(6),
        )
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            egui::ScrollArea::vertical()
                .max_height(300.)
                .show(ui, |ui| {
                    for (i, option) in options.iter().enumerate() {
                        let (r, b) = ui.allocate_exact_size(vec2(width - 14., 38.), Sense::click());
                        let b = b.on_hover_cursor(CursorIcon::PointingHand);
                        let p = ui.painter();
                        if b.hovered() || b.has_focus() {
                            p.rect_filled(r, 11, FIELD.lerp_to_gamma(WHITE, 0.06));
                        }
                        let ink = if i == selected { MINT } else { WHITE };
                        let y = r.center().y;
                        fit(p, r.left() + 12., y, r.width() - 44., option, 14., ink);
                        if i == selected {
                            let c = pos2(r.right() - 18., y);
                            p.add(Shape::line(
                                vec![c + vec2(-5., 0.), c + vec2(-1.5, 3.5), c + vec2(5., -4.)],
                                Stroke::new(1.8_f32, MINT),
                            ));
                        }
                        if b.clicked() {
                            picked = Some(i);
                        }
                    }
                });
        });
    picked.filter(|i| *i != selected)
}
/// Hit area, highlight, divider and arrow of one table row centred on `y`.
pub(super) fn table_row(ui: &mut Ui, id: Id, y: f32, g: Grid, divider: bool) -> bool {
    let b = ui
        .interact(
            area(29. - g.x, y - 24., 926. + 2. * g.x, 48.),
            id,
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    if b.hovered() || b.has_focus() {
        p.rect_filled(b.rect, 17, Color32::from_rgb(36, 40, 46));
        if b.has_focus() {
            p.rect_stroke(b.rect, 17, Stroke::new(1.0_f32, MINT), StrokeKind::Inside);
        }
    }
    if divider {
        p.hline(
            (77. - g.x)..=(937. + g.x),
            y - 26.,
            Stroke::new(1.0_f32, Color32::from_gray(42)),
        );
    }
    text(p, 933. + g.x, y, "›", 18., GRAY);
    b.clicked()
}
/// Count on the left, pages or a hint on the right.
pub(super) fn table_footer(
    ui: &mut Ui,
    anchor: &mut usize,
    total: usize,
    g: Grid,
    count: String,
    hint: &str,
) {
    let y = 671. + g.bottom;
    text(ui.painter(), 36. - g.x, y, count, 13., GRAY);
    let pages = total.div_ceil(g.rows).max(1);
    let page = g.page(anchor, total);
    if pages > 1 {
        if button(ui, area(759. + g.x, y - 22., 44., 44.), "‹", FIELD, WHITE) {
            *anchor = page.saturating_sub(1) * g.rows;
        }
        label(
            ui.painter(),
            855.5 + g.x,
            y,
            Align2::CENTER_CENTER,
            format!("{} / {pages}", page + 1),
            13.,
            WHITE,
        );
        if button(ui, area(908. + g.x, y - 22., 44., 44.), "›", FIELD, WHITE) {
            *anchor = (page + 1).min(pages - 1) * g.rows;
        }
    } else if total > 0 {
        label(
            ui.painter(),
            948. + g.x,
            y,
            Align2::RIGHT_CENTER,
            hint,
            13.,
            GRAY,
        );
    }
}
pub(super) fn brand(p: &Painter, logos: &Logos, x: f32, y: f32) {
    logos.orbit(p, pos2(x + 48., y + 39.), 32.);
    text(p, x + 73., y + 39., "Orbit", 21., WHITE);
}

pub(in crate::ui) fn segments(
    ui: &mut Ui,
    rect: Rect,
    options: &[&str],
    selected: usize,
) -> Option<usize> {
    let p = ui.painter().clone();
    p.rect_filled(rect, 22, FIELD);
    let width = (rect.width() - 8.) / options.len() as f32;
    let id = ui.make_persistent_id(("segmented", rect.top() as i32, rect.left() as i32, options));
    let target = selected as f32;
    let offset = if ui.style().animation_time == 0. {
        target
    } else {
        ui.ctx().animate_value_with_time(id, target, 0.17)
    };
    let segment = |i: f32| {
        area(
            rect.left() + 4. + width * i,
            rect.top() + 4.,
            width,
            rect.height() - 8.,
        )
    };
    let highlight = segment(offset);
    p.rect_filled(highlight, 18, Color32::from_rgb(55, 60, 68));
    p.rect_stroke(
        highlight,
        18,
        Stroke::new(1.0_f32, Color32::from_gray(78)),
        StrokeKind::Inside,
    );
    let mut changed = None;
    for (i, title) in options.iter().enumerate() {
        let r = segment(i as f32);
        let b = ui
            .interact(
                Rect::from_center_size(r.center(), vec2(width, 44.)),
                id.with(i),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if b.has_focus() {
            p.rect_stroke(r, 18, Stroke::new(1.0_f32, MINT), StrokeKind::Inside);
        }
        label(
            &p,
            r.center().x,
            r.center().y,
            Align2::CENTER_CENTER,
            *title,
            14.,
            if i == selected || b.hovered() {
                WHITE
            } else {
                Color32::from_gray(188)
            },
        );
        if b.clicked() {
            changed = Some(i);
        }
    }
    changed
}

pub(super) fn pager(ui: &mut Ui, anchor: &mut usize, total: usize, g: Grid) -> usize {
    let pages = total.div_ceil(g.rows).max(1);
    let page = g.page(anchor, total);
    if pages > 1 {
        if button(
            ui,
            area(762. + g.x, 638. + g.bottom, 44., 44.),
            "‹",
            FIELD,
            WHITE,
        ) {
            *anchor = page.saturating_sub(1) * g.rows;
        }
        label(
            ui.painter(),
            855.5 + g.x,
            660. + g.bottom,
            Align2::CENTER_CENTER,
            format!("{} / {pages}", page + 1),
            13.,
            WHITE,
        );
        if button(
            ui,
            area(905. + g.x, 638. + g.bottom, 44., 44.),
            "›",
            FIELD,
            WHITE,
        ) {
            *anchor = (page + 1).min(pages - 1) * g.rows;
        }
    }
    g.page(anchor, total) * g.rows
}
