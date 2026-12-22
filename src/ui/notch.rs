use egui::*;
pub const OPEN: Vec2 = vec2(520., 560.);
const CLOSED: Vec2 = vec2(48., 276.);

#[derive(Default)]
pub(super) struct Motion {
    progress: f32,
    previous: Option<f64>,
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
fn bounds(t: f32, count: usize) -> Rect {
    let open = size(count, false);
    let closed = size(count, true);
    let size = closed + (open - closed) * t;
    Rect::from_center_size(pos2(open.x - size.x / 2., open.y / 2.), size)
}

pub(super) fn paint(p: &Painter, t: f32, count: usize) -> Rect {
    let rect = bounds(t, count);
    let r = 6. + 13. * t;
    let w = rect.right();

    let outer = (14. + 10. * t).round() as u8;
    let corners = CornerRadius {
        nw: outer,
        sw: outer,
        ne: 0,
        se: 0,
    };
    p.rect_filled(
        Rect::from_min_max(
            pos2(rect.left(), rect.top() + r),
            pos2(w + 2., rect.bottom() - r),
        ),
        corners,
        Color32::BLACK,
    );
    for bottom in [false, true] {
        p.add(Shape::mesh(shoulder(
            rect,
            r,
            p.ctx().pixels_per_point(),
            bottom,
        )));
    }
    rect
}
pub fn shoulder(rect: Rect, r: f32, scale: f32, bottom: bool) -> Mesh {
    let h = rect.height();
    let w = rect.right();
    let mut mesh = Mesh::default();
    let point = |x, y| pos2(x, rect.top() + if bottom { h - y } else { y });
    mesh.colored_vertex(point(w + 1., r + 1.), Color32::BLACK);
    // Concave shoulders meet the panel and display at tangent endpoints.
    const N: u32 = 24;
    for i in 0..=N {
        let u = i as f32 / N as f32;
        let x = w - r * u * u;
        let y = r * u * (2. - u);
        let n = vec2(1. - u, -u).normalized() * (0.5 / scale);
        mesh.colored_vertex(point(x + n.x, y + n.y), Color32::TRANSPARENT);
        mesh.colored_vertex(point(x - n.x, y - n.y), Color32::BLACK);
        if i > 0 {
            let j = 2 * i;
            mesh.add_triangle(0, j, j + 2);
            mesh.add_triangle(j - 1, j, j + 1);
            mesh.add_triangle(j, j + 1, j + 2);
        }
    }
    mesh.colored_vertex(point(w - r, r + 1.), Color32::BLACK);
    mesh.add_triangle(0, 2 * N + 2, 2 * N + 3);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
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
            let open = bounds(1., count);
            let pill = bounds(0., count);
            assert_eq!(open.center().y, pill.center().y);
            assert_eq!(open.height(), 188. + 62. * count.max(1) as f32);
            assert_eq!(pill.height(), 36. + 40. * count.max(1) as f32);
        }
    }
    #[test]
    fn anchored_during_reversal() {
        let mut motion = Motion::default();
        for i in 0..100 {
            let t = motion.advance(!(12..22).contains(&i), i as f64 / 60.);
            let rect = bounds(t, PAGE);
            assert!((rect.right() - OPEN.x).abs() < 0.001);
            assert!((rect.center().y - OPEN.y / 2.).abs() < 0.001);
            assert!((0.0..=1.00001).contains(&t));
        }
        assert_eq!(motion.progress, 1.);
    }
}
