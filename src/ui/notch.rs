use egui::*;
pub const OPEN: Vec2 = vec2(520., 560.);
const CLOSED: Vec2 = vec2(48., 276.);
/// How far the liquid still reaches from the screen edge to the pill.
const REACH: f32 = 44.;

#[derive(Default)]
pub(super) struct Motion {
    progress: f32,
    previous: Option<f64>,
    previous_y: Option<(f32, f64)>,
    stretch: f32,
    previous_gap: f32,
    landed: Option<f64>,
}

impl Motion {
    pub fn expanded() -> Self {
        Self {
            progress: 1.,
            ..Default::default()
        }
    }

    // Integrate the time parameter, so changing direction retraces the same curve.
    fn advance(&mut self, open: bool, now: f64) -> f32 {
        let dt = (now - self.previous.replace(now).unwrap_or(now)).clamp(0., 0.032) as f32;
        self.progress = (self.progress + if open { dt / 0.255 } else { -dt / 0.215 }).clamp(0., 1.);
        let t = self.progress;
        // Symmetric easing keeps the same outline on direction changes.
        let smooth = t * t * (3. - 2. * t);
        smooth * 0.65 + t * t * t * (10. - 15. * t + 6. * t * t) * 0.35
    }

    // Filter vertical velocity independently of the expansion timeline.
    pub fn stretch(&mut self, ctx: &Context, y: f32) -> f32 {
        let now = ctx.input(|i| i.time);
        let Some((last, then)) = self.previous_y.replace((y, now)) else {
            return 0.;
        };
        if ctx.global_style().animation_time == 0. {
            self.stretch = 0.;
        } else {
            let dt = ((now - then) as f32).clamp(0.001, 0.05);
            let speed = ((y - last) / dt / 1100.).clamp(-1., 1.);
            self.stretch += (speed - self.stretch) * (1. - (-dt / 0.055).exp());
            if self.stretch.abs() > 0.006 {
                ctx.request_repaint()
            } else {
                self.stretch = 0.;
            }
        }
        self.stretch
    }

    /// A short damped wobble each time the widget lands on a screen edge.
    pub fn splash(&mut self, ctx: &Context, gap: f32) -> f32 {
        let now = ctx.input(|i| i.time);
        if std::mem::replace(&mut self.previous_gap, gap) > 0.5 && gap <= 0.5 {
            self.landed = Some(now);
        }
        let Some(age) = self.landed.map(|at| (now - at) as f32) else {
            return 0.;
        };
        if age >= 0.6 || gap > 0.5 || ctx.global_style().animation_time == 0. {
            self.landed = None;
            return 0.;
        }
        ctx.request_repaint();
        (-7. * age).exp() * (24. * age).sin()
    }

    pub fn update(&mut self, ctx: &Context, open: bool) -> f32 {
        if ctx.global_style().animation_time == 0. {
            self.progress = if open { 1. } else { 0. };
            return self.progress;
        }
        let t = self.advance(open, ctx.input(|i| i.time));
        if self.progress != if open { 1. } else { 0. } {
            ctx.request_repaint();
        }
        t.clamp(0., 1.)
    }
}
pub const PAGE: usize = 6;
pub fn size(count: usize, compact: bool) -> Vec2 {
    let missing = (PAGE - count.clamp(1, PAGE)) as f32;
    if compact {
        CLOSED - vec2(0., 40. * missing)
    } else {
        OPEN - vec2(0., 62. * missing)
    }
}
fn bounds(t: f32, count: usize, left: bool) -> Rect {
    let open = size(count, false);
    let closed = size(count, true);
    let size = closed + (open - closed) * t;
    let x = if left {
        size.x / 2.
    } else {
        open.x - size.x / 2.
    };
    Rect::from_center_size(pos2(x, open.y / 2.), size)
}

/// Only the small pill has room inside the window to stay connected to the edge.
pub fn bridged(t: f32, gap: f32) -> bool {
    t < 0.02 && gap > 0.5 && gap < REACH
}

/// Liquid neck from the screen edge to the floating pill. It thins as the gap grows.
fn neck(body: Rect, edge: f32, gap: f32, scale: f32, left: bool) -> Mesh {
    let k = (gap / REACH).clamp(0., 1.);
    let sign = if left { 1. } else { -1. };
    let half = body.height() * 0.5;
    // Full height at contact so no slit opens, nothing at full reach so it never pops in.
    let at_edge = (half + 14. * (1. - k)) * (1. - k * k);
    let at_pill = half * (1. - k.powi(4));
    let waist = half * (1. - k * k).powf(1.3);
    let control = 2. * waist - (at_edge + at_pill) * 0.5;
    // Reach under the pill so its rounded corners never leave a seam.
    let end = edge + sign * (gap + 12.);
    let mid = edge + sign * gap * 0.5;
    let mut mesh = Mesh::default();
    const N: u32 = 20;
    for i in 0..=N {
        let u = i as f32 / N as f32;
        let bezier =
            |a: f32, b: f32, c: f32| a * (1. - u) * (1. - u) + b * 2. * u * (1. - u) + c * u * u;
        let x = bezier(edge, mid, end);
        let h = bezier(at_edge, control, at_pill).max(0.);
        let soft = 0.5 / scale;
        let y = body.center().y;
        // Below one physical pixel the core closes and fades, so it never crosses over itself.
        let core = (h - soft).max(0.);
        let ink = Color32::from_black_alpha(((h / soft).min(1.) * 255.) as u8);
        for (offset, color) in [
            (-h - soft, Color32::TRANSPARENT),
            (-core, ink),
            (core, ink),
            (h + soft, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(pos2(x, y + offset), color);
        }
        if i > 0 {
            let row = 4 * i;
            for band in 0..3 {
                let (a, b) = (row - 4 + band, row + band);
                mesh.add_triangle(a, b, b + 1);
                mesh.add_triangle(a, b + 1, a + 1);
            }
        }
    }
    mesh
}

pub fn detachment(gap: f32) -> f32 {
    let t = (gap / 30.).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(super) fn paint(
    p: &Painter,
    t: f32,
    count: usize,
    gap: f32,
    wobble: Vec2,
    left: bool,
    grab: f32,
) -> Rect {
    // Landing splash across the edge, drag stretch along it.
    let (splash, stretch) = (wobble.x, wobble.y);
    let docked = bounds(t, count, left);
    let linked = bridged(t, gap);
    let inward = if left { 1. } else { -1. };
    let rect = if linked {
        docked.translate(vec2(inward * gap, 0.))
    } else {
        docked
    };
    let lift = detachment(gap).max(grab * 0.55);
    let inset = 14. + 5. * t;
    let mut body = rect.shrink2(vec2(0., inset));
    // The trailing end lags behind the content. Never scale glyphs or icons.
    let travel = inset * 0.68;
    body.min.y -= stretch.max(0.) * travel;
    body.max.y += (-stretch).max(0.) * travel;
    // On landing the drop spreads along the edge and thins, then springs back.
    body = body.expand2(vec2(0., 8. * splash));
    if left {
        body.max.x -= 6. * splash;
    } else {
        body.min.x += 6. * splash;
    }
    let outer = 14. + 10. * t + lift * 8.;
    let inner = (outer * ((lift - 0.25) / 0.75).max(0.)).round() as u8;
    let corners = if left {
        CornerRadius {
            nw: inner,
            sw: inner,
            ne: outer.round() as u8,
            se: outer.round() as u8,
        }
    } else {
        CornerRadius {
            nw: outer.round() as u8,
            sw: outer.round() as u8,
            ne: inner,
            se: inner,
        }
    };
    if left {
        body.min.x -= 2. * (1. - lift);
    } else {
        body.max.x += 2. * (1. - lift);
    }
    if linked {
        let edge = if left { docked.left() } else { docked.right() };
        let scale = p.ctx().pixels_per_point();
        p.add(Shape::mesh(neck(body, edge, gap, scale, left)));
    }
    p.rect_filled(body, corners, Color32::BLACK);
    let shoulder_size = inset * (1. - (lift * 4.).min(1.)) * (1. + 0.9 * splash);
    if shoulder_size > 0.1 && !linked {
        let edge = Rect::from_min_max(
            pos2(rect.left(), body.top() - shoulder_size),
            pos2(rect.right(), body.bottom() + shoulder_size),
        );
        for bottom in [false, true] {
            p.add(Shape::mesh(shoulder(
                edge,
                shoulder_size,
                p.ctx().pixels_per_point(),
                bottom,
                left,
            )));
        }
    }
    rect
}
pub fn shoulder(rect: Rect, r: f32, scale: f32, bottom: bool, left: bool) -> Mesh {
    let h = rect.height();
    let mut mesh = Mesh::default();
    let point = |x, y| pos2(x, rect.top() + if bottom { h - y } else { y });
    let edge = if left { rect.left() } else { rect.right() };
    let sign = if left { -1. } else { 1. };
    mesh.colored_vertex(point(edge + sign, r + 1.), Color32::BLACK);
    // Concave shoulders meet the panel and display at tangent endpoints.
    const N: u32 = 24;
    for i in 0..=N {
        let u = i as f32 / N as f32;
        let x = edge - sign * r * u * u;
        let y = r * u * (2. - u);
        let n = vec2(sign * (1. - u), -u).normalized() * (0.5 / scale);
        mesh.colored_vertex(point(x + n.x, y + n.y), Color32::TRANSPARENT);
        mesh.colored_vertex(point(x - n.x, y - n.y), Color32::BLACK);
        if i > 0 {
            let j = 2 * i;
            mesh.add_triangle(0, j, j + 2);
            mesh.add_triangle(j - 1, j, j + 1);
            mesh.add_triangle(j, j + 1, j + 2);
        }
    }
    mesh.colored_vertex(point(edge - sign * r, r + 1.), Color32::BLACK);
    mesh.add_triangle(0, 2 * N + 2, 2 * N + 3);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rounding_follows_the_gap_and_reverses_without_a_jump() {
        assert_eq!(detachment(-1.), 0.);
        assert_eq!(detachment(0.), 0.);
        assert_eq!(detachment(15.), 0.5);
        assert_eq!(detachment(50.), 1.);
        for x in 1..=30 {
            assert!(detachment(x as f32) >= detachment((x - 1) as f32));
        }
    }
    #[test]
    fn liquid_links_only_a_nearby_pill_and_splashes_on_landing() {
        assert!(bridged(0., 20.));
        assert!(!bridged(0., 0.));
        assert!(!bridged(0., REACH));
        assert!(!bridged(1., 20.));
        let ctx = Context::default();
        let mut motion = Motion::default();
        let mut at = |time, gap| {
            let mut value = 0.;
            let input = RawInput {
                time: Some(time),
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| value = motion.splash(ui.ctx(), gap));
            value
        };
        assert_eq!(at(0., 30.), 0.);
        assert_eq!(at(0.1, 0.), 0.);
        assert!(at(0.15, 0.) > 0.3);
        assert_eq!(at(1., 0.), 0.);
    }

    #[test]
    fn disabled_animation_snaps_to_both_endpoints() {
        let ctx = Context::default();
        ctx.global_style_mut(|style| style.animation_time = 0.);
        let mut motion = Motion::expanded();
        assert_eq!(motion.update(&ctx, false), 0.);
        assert_eq!(motion.update(&ctx, true), 1.);
    }

    #[test]
    fn page_height_tracks_visible_rows() {
        assert_eq!(size(3, false).y, 374.);
        assert_eq!(size(3, true).y, 156.);
        for count in 0..=PAGE {
            for left in [false, true] {
                let open = bounds(1., count, left);
                let pill = bounds(0., count, left);
                assert_eq!(open.center().y, pill.center().y);
                assert_eq!(open.height(), 188. + 62. * count.max(1) as f32);
                assert_eq!(pill.height(), 36. + 40. * count.max(1) as f32);
                if left {
                    assert_eq!(pill.left(), 0.);
                } else {
                    assert_eq!(pill.right(), OPEN.x);
                }
            }
        }
    }
    #[test]
    fn anchored_during_reversal() {
        let mut motion = Motion::default();
        for i in 0..100 {
            let t = motion.advance(!(12..22).contains(&i), i as f64 / 60.);
            let rect = bounds(t, PAGE, false);
            assert!((rect.right() - OPEN.x).abs() < 0.001);
            assert!((rect.center().y - OPEN.y / 2.).abs() < 0.001);
            let left_rect = bounds(t, PAGE, true);
            assert!(left_rect.left().abs() < 0.001);
            assert!((0.0..=1.00001).contains(&t));
        }
        assert_eq!(motion.progress, 1.);
    }
}
