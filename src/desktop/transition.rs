//! Move one layered HWND along a reversible curve. Keep the source display list
//! only while it fades, and rasterize both layouts at the destination DPI.
use crate::ui;
use egui::{
    emath::TSTransform,
    epaint::{ClippedShape, shape_transform::adjust_colors},
    *,
};
use std::time::Instant;

pub struct Transition {
    start: Instant,
    source: Vec<ClippedShape>,
    source_scale: f32,
    left: bool,
}
pub struct Frame {
    pub size: Vec2,
    pub dock: f32,
    pub done: bool,
}
fn ease(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Transition {
    pub fn new(source: Vec<ClippedShape>, source_scale: f32, left: bool) -> Self {
        Self {
            source,
            source_scale,
            left,
            start: Instant::now(),
        }
    }
    pub fn frame(
        &self,
        target: &mut Vec<ClippedShape>,
        manager: bool,
        scale: f32,
        layout: Vec2,
        widget: Vec2,
        gap: f32,
    ) -> Frame {
        let left = self.left;
        let progress =
            (self.start.elapsed().as_secs_f32() / if manager { 0.29 } else { 0.255 }).min(1.);
        // A gentle lead followed by a longer deceleration. Preserve both
        // endpoint velocities when reversing the direction of travel.
        let progress = progress * (1.35 - 0.35 * progress);
        let phase = if manager { 1. - progress } else { progress };
        let t = ease(phase);
        let (ms, ws) = if manager {
            (scale, self.source_scale)
        } else {
            (self.source_scale, scale)
        };
        let size = layout * ms * (1. - t) + widget * ws * t;
        let frame = Frame {
            size,
            dock: t,
            done: progress >= 1.,
        };
        if frame.done {
            return frame;
        }
        let rect = Rect::from_min_size(Pos2::ZERO, size / scale);
        let dest = std::mem::take(target);
        let (first, last) = if manager {
            (&dest, &self.source)
        } else {
            (&self.source, &dest)
        };
        let unit = egui::lerp(ms..=ws, t) / scale;
        let radius = (egui::lerp(30.0..=24., t) * unit).round() as u8;
        let detached = ui::detachment(gap);
        let edge = (30. * unit * (1. - ease((phase - 0.55) / 0.37))).round() as u8;
        let edge = edge.max((radius as f32 * detached).round() as u8);
        let inset = 19. * unit * t;
        let body = rect.shrink2(vec2(0., inset));
        let corners = if left {
            CornerRadius {
                nw: edge,
                sw: edge,
                ne: radius,
                se: radius,
            }
        } else {
            CornerRadius {
                nw: radius,
                sw: radius,
                ne: edge,
                se: edge,
            }
        };
        target.push(ClippedShape {
            clip_rect: rect,
            shape: Shape::rect_filled(body, corners, Color32::BLACK),
        });
        let shoulders = ease((phase - 0.82) / 0.18) * (1. - detached);
        if shoulders > 0. {
            for bottom in [false, true] {
                let mesh = ui::shoulder(rect, inset, scale, bottom, left);
                let mut shape = Shape::mesh(mesh);
                fade(&mut shape, shoulders);
                target.push(ClippedShape {
                    clip_rect: rect,
                    shape,
                });
            }
        }
        // Text and logos keep their aspect ratio. The body alone changes shape.
        let mut paint = |list: &[ClippedShape], layout: Vec2, opacity: f32| {
            if opacity <= 0. {
                return;
            }
            let zoom = (rect.width() / layout.x).min(rect.height() / layout.y);
            let transform = TSTransform::new(rect.center().to_vec2() - layout * zoom * 0.5, zoom);
            for item in list {
                let mut item = item.clone();
                item.transform(transform);
                item.clip_rect = item.clip_rect.intersect(body);
                fade(&mut item.shape, opacity);
                target.push(item);
            }
        };
        paint(first, layout, 1. - ease((phase - 0.05) / 0.58));
        paint(last, widget, ease((phase - 0.35) / 0.59));
        frame
    }
}
fn fade(shape: &mut Shape, alpha: f32) {
    adjust_colors(shape, move |c| {
        if *c != Color32::PLACEHOLDER {
            *c = c.gamma_multiply(alpha);
        }
    });
}
