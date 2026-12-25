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
