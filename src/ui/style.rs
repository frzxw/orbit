use egui::*;
pub(super) const WHITE: Color32 = Color32::from_rgb(244, 243, 239);
pub(super) const GRAY: Color32 = Color32::from_rgb(171, 176, 184);
pub(super) const MINT: Color32 = Color32::from_rgb(119, 226, 199);
pub(super) const PERIWINKLE: Color32 = Color32::from_rgb(165, 191, 255);
pub(super) const SURFACE: Color32 = Color32::from_rgb(21, 23, 26);
pub(super) const FIELD: Color32 = Color32::from_rgb(30, 33, 38);
pub(super) const LINE: Color32 = Color32::from_rgb(54, 58, 65);
pub(super) const GOLD: Color32 = Color32::from_rgb(255, 197, 123);
pub(super) const RED: Color32 = Color32::from_rgb(255, 147, 141);
pub(super) fn label(
    p: &Painter,
    x: f32,
    y: f32,
    a: Align2,
    s: impl ToString,
    size: f32,
    c: Color32,
) {
    p.text(
        pos2(x, y),
        a,
        super::locale::tr(&s.to_string()).as_ref(),
        FontId::new(
            size,
            FontFamily::Name(
                if size >= 18. {
                    "strong"
                } else if size >= 14. || size <= 11. {
                    "medium"
                } else {
                    "regular"
                }
                .into(),
            ),
        ),
        c,
    );
}
pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (
            "regular",
            include_bytes!("../../assets/fonts/Regular.ttf").as_slice(),
        ),
        (
            "medium",
            include_bytes!("../../assets/fonts/Medium.ttf").as_slice(),
        ),
        (
            "strong",
            include_bytes!("../../assets/fonts/SemiBold.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        fonts
            .families
            .insert(FontFamily::Name(name.into()), vec![name.into()]);
    }
    ctx.set_fonts(fonts);
}

/// `left` mirrors the collapse arrow, so it points at the edge the widget returns to.
pub(super) fn icon(p: &Painter, center: Pos2, index: usize, hover: bool, left: bool) {
    let stroke = Stroke::new(1.6_f32, if hover { WHITE } else { GRAY });
    if hover {
        p.circle_filled(center, 14., Color32::from_gray(37));
    }
    let line = |a: Vec2, b: Vec2| p.line_segment([center + a, center + b], stroke);
    match index {
        0 => {
            let points = (0..=32)
                .map(|k| center + Vec2::angled(-0.8 - k as f32 * 0.16) * 6.)
                .collect();
            p.add(Shape::line(points, stroke));
            line(vec2(4.7, -6.), vec2(4.7, -3.6));
            line(vec2(4.7, -3.6), vec2(0.3, -3.6));
        }
        1 => {
            let x = if left { -2.5 } else { 2.5 };
            line(vec2(-x, -5.), vec2(x, 0.));
            line(vec2(x, 0.), vec2(-x, 5.));
        }
        _ => {
            line(vec2(-4.5, -4.5), vec2(4.5, 4.5));
            line(vec2(4.5, -4.5), vec2(-4.5, 4.5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(color: Color32) -> f32 {
        let [r, g, b, _] = color.to_array().map(|v| {
            let s = v as f32 / 255.;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
    #[test]
    fn normal_text_and_semantic_colors_remain_readable() {
        for bg in [
            Color32::BLACK,
            SURFACE,
            FIELD,
            Color32::from_rgb(36, 40, 46),
        ] {
            for fg in [WHITE, GRAY, MINT, PERIWINKLE, GOLD, RED] {
                let ratio = (luminance(fg) + 0.05) / (luminance(bg) + 0.05);
                assert!(ratio >= 4.5, "{fg:?} on {bg:?} has contrast {ratio}");
            }
        }
    }
}
