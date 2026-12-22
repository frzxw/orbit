//! Keep window geometry in physical pixels. Use the same transform for input
//! and paint, including the margins around wide and portrait work areas.
use crate::ui;
use egui::{Vec2, vec2};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

#[derive(Default)]
pub struct Layout {
    pub maximized: bool,
    pub normal: Option<Vec2>,
    pub drag: Option<(Vec2, Vec2, Vec2)>,
}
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
    pub fn edges(&self, point: Vec2, size: Vec2, dpi: f32) -> Vec2 {
        if self.maximized {
            return Vec2::ZERO;
        }
        let edge = |v: f32, max: f32| {
            if v < 9. * dpi {
                -1.
            } else if max - v < 9. * dpi {
                1.
            } else {
                0.
            }
        };
        vec2(edge(point.x, size.x), edge(point.y, size.y))
    }
    pub fn resize(&mut self, pos: Vec2, available: Vec2, dpi: f32) {
        if let Some((origin, size, edges)) = self.drag {
            let delta = (pos - origin) * edges * 2.;
            self.normal = Some(
                (size + delta)
                    .max(ui::SIZE * 0.76 * dpi.min(1.5))
                    .min(available),
            );
        }
    }
}
