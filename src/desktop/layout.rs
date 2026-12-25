//! Keep window geometry in physical pixels. Use the same transform for input
//! and paint, including the margins around wide and portrait work areas.
use crate::ui;
use egui::{Vec2, vec2};
#[cfg(windows)]
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub fn drag_buffer(size: Vec2, available: Vec2) -> Vec2 {
    ((size / 128.).ceil() * 128.).min(available)
}

#[derive(Default)]
pub struct Layout {
    pub maximized: bool,
    pub normal: Option<Vec2>,
    position: Option<Vec2>,
    pub drag: Option<Drag>,
}
#[derive(Clone, Copy)]
pub struct Drag {
    start: Vec2,
    size: Vec2,
    position: Vec2,
    pub edges: Vec2,
}
#[cfg(windows)]
pub fn work() -> (Vec2, Vec2) {
    let mut area = RECT::default();
    // SAFETY: SPI_GETWORKAREA writes one RECT for the primary monitor.
    unsafe {
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0) == 0 {
            area.right = GetSystemMetrics(SM_CXSCREEN);
            area.bottom = GetSystemMetrics(SM_CYSCREEN);
        }
    }
    (
        vec2(area.left as f32, area.top as f32),
        vec2(
            (area.right - area.left) as f32,
            (area.bottom - area.top) as f32,
        ),
    )
}
/// Work area `(origin, size)` of whichever monitor contains or is nearest to `point`.
#[cfg(windows)]
pub fn monitor_work(point: Vec2) -> (Vec2, Vec2) {
    // SAFETY: MonitorFromPoint and GetMonitorInfoW operate synchronously on stack structs.
    unsafe {
        let hmon = MonitorFromPoint(
            POINT {
                x: point.x.round() as i32,
                y: point.y.round() as i32,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        if !hmon.is_null() {
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut info) != 0 {
                let r = info.rcWork;
                return (
                    vec2(r.left as f32, r.top as f32),
                    vec2((r.right - r.left) as f32, (r.bottom - r.top) as f32),
                );
            }
        }
    }
    work()
}
/// Bounding box `(origin, size)` spanning all connected monitors for cross-screen drag.
#[cfg(windows)]
pub fn virtual_bounds() -> (Vec2, Vec2) {
    // SAFETY: GetSystemMetrics queries read-only system metrics.
    unsafe {
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if w > 0 && h > 0 {
            return (
                vec2(
                    GetSystemMetrics(SM_XVIRTUALSCREEN) as f32,
                    GetSystemMetrics(SM_YVIRTUALSCREEN) as f32,
                ),
                vec2(w as f32, h as f32),
            );
        }
    }
    work()
}
impl Layout {
    pub fn size(&self, available: Vec2, dpi: f32) -> Vec2 {
        if self.maximized {
            return available;
        }
        let scale = dpi
            .min(available.x / ui::SIZE.x)
            .min(available.y / ui::SIZE.y);
        self.normal
            .unwrap_or(ui::SIZE * scale)
            .min(available)
            .round()
    }
    pub fn position(&self, size: Vec2, available: Vec2) -> Vec2 {
        let room = (available - size).max(Vec2::ZERO);
        if self.maximized {
            return Vec2::ZERO;
        }
        self.position
            .unwrap_or(room * 0.5)
            .clamp(Vec2::ZERO, room)
            .round()
    }
    pub fn edges(&self, point: Vec2, size: Vec2, dpi: f32) -> Vec2 {
        if self.maximized {
            return Vec2::ZERO;
        }
        // Rounded corners have almost no opaque pixels inside both edge bands.
        let distances = point.min(size - point);
        let reach = if distances.max_elem() < 24. * dpi {
            24.
        } else {
            9.
        } * dpi;
        let direction = |p: f32, len: f32| {
            if p < reach {
                -1.
            } else if len - p < reach {
                1.
            } else {
                0.
            }
        };
        vec2(direction(point.x, size.x), direction(point.y, size.y))
    }
    pub fn begin(&mut self, start: Vec2, size: Vec2, position: Vec2, edges: Vec2) {
        self.drag = Some(Drag {
            start,
            size,
            position,
            edges,
        });
    }
    pub fn resize(&mut self, pos: Vec2, available: Vec2, dpi: f32) {
        let Some(d) = self.drag else { return };
        let min = (ui::SIZE * 0.76 * dpi.min(1.5)).ceil();
        let mut size = d.size;
        let mut position = d.position;
        for axis in 0..2 {
            let edge = d.edges[axis];
            if edge == 0. {
                continue;
            }
            let end = d.position[axis] + d.size[axis];
            let limit = if edge < 0. {
                end
            } else {
                available[axis] - d.position[axis]
            };
            size[axis] = (d.size[axis] + (pos[axis] - d.start[axis]) * edge)
                .round()
                .max(min[axis])
                .min(limit);
            if edge < 0. {
                position[axis] = end - size[axis];
            }
        }
        self.normal = Some(size);
        self.position = Some(position);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dragging_reuses_storage_without_clipping() {
        let screen = vec2(1920., 1032.);
        let mut previous = Vec2::ZERO;
        let mut allocations = 0;
        for x in 750..=1920 {
            let size = vec2(x as f32, (x as f32 * 0.7).min(screen.y));
            let buffer = drag_buffer(size, screen);
            assert!((buffer - size).min_elem() >= 0. && (buffer - size).max_elem() < 128.);
            assert!((screen - buffer).min_elem() >= 0.);
            if previous != buffer {
                allocations += 1;
                previous = buffer;
            }
        }
        assert!(allocations < 20);
    }

    #[test]
    fn all_corners_anchor_the_opposite_corner() {
        for dpi in [1., 1.25, 1.5, 2.] {
            let work = (vec2(2200., 1350.) * dpi).round();
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    let mut layout = Layout::default();
                    let size = layout.size(work, dpi);
                    let origin = layout.position(size, work);
                    let edges = vec2(x, y);
                    let moving = (edges + Vec2::splat(1.)) * 0.5;
                    let fixed = Vec2::splat(1.) - moving;
                    let point = size * moving - edges * 16. * dpi;
                    assert_eq!(layout.edges(point, size, dpi), edges);
                    layout.begin(origin + point, size, origin, edges);
                    for delta in [
                        vec2(50., 30.),
                        vec2(-68., 10.),
                        Vec2::splat(9999.),
                        Vec2::splat(-9999.),
                    ] {
                        layout.resize(origin + point + edges * delta, work, dpi);
                        let new = layout.size(work, dpi);
                        let top = layout.position(new, work);
                        assert_eq!(top + new * fixed, origin + size * fixed);
                        assert!((work - top - new).min_elem() >= 0.);
                        if delta.x.abs() < 100. {
                            assert_eq!(new, size + delta);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn maximize_and_straight_edges() {
        let mut layout = Layout::default();
        let size = ui::SIZE;
        assert_eq!(layout.edges(vec2(8., 100.), size, 1.), vec2(-1., 0.));
        assert_eq!(layout.edges(vec2(13., 100.), size, 1.), Vec2::ZERO);
        layout.maximized = true;
        assert_eq!(layout.edges(Vec2::ZERO, size, 1.), Vec2::ZERO);
        assert_eq!(layout.size(size * 2., 1.), size * 2.);
    }
}
