//! The center stays fixed for forms. Tables use the space around it.
use super::{PAGE, SIZE};
use egui::Vec2;

#[cfg(any(windows, test, feature = "portable-ui"))]
pub fn zoom(window: Vec2, dpi: f32, choice: f32) -> f32 {
    let fit = (window / SIZE).min_elem();
    // Let the type grow one step. Larger windows get more columns and rows.
    fit.min(dpi * if choice == 0. { 1.125 } else { choice })
}

#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub x: f32,
    pub top: f32,
    pub bottom: f32,
    pub rows: usize,
}
impl Grid {
    pub fn new(size: Vec2, pitch: f32) -> Self {
        let extra = (size - SIZE).max(Vec2::ZERO);
        let height = extra.y.min(560.);
        let rows = (height / pitch).floor() as usize;
        let top = -height * 0.5;
        Self {
            x: (extra.x * 0.5).min(216.),
            top,
            bottom: top + rows as f32 * pitch,
            rows: PAGE + rows,
        }
    }
    pub fn for_count(self, count: usize, pitch: f32) -> Self {
        if self.x > 0. || self.top < 0. {
            self.fit_rows(count.max(3), pitch)
        } else {
            self
        }
    }
    pub fn fit_rows(mut self, count: usize, pitch: f32) -> Self {
        self.bottom -= self.rows.saturating_sub(count) as f32 * pitch;
        self
    }
    pub fn height(self) -> f32 {
        self.bottom - self.top
    }
    pub fn plan(self) -> f32 {
        388. - self.x * 0.2
    }
    pub fn price(self) -> f32 {
        535. + self.x * 0.25
    }
    pub fn renewal(self) -> f32 {
        682. + self.x * 0.65
    }
    pub fn status(self) -> f32 {
        835. + self.x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;
    #[test]
    fn short_table_footer_stays_in_place_on_resize() {
        for width in [0., 1., 400.] {
            for count in [1, 3, 5, 6, 20] {
                let g = Grid::new(SIZE + vec2(width, 0.), 52.).fit_rows(count, 52.);
                assert_eq!(314. + g.height(), 2. + 52. * count.min(PAGE) as f32);
            }
        }
    }
    #[test]
    fn bounded_type_and_whole_rows() {
        for dpi in [1., 1.25, 1.5, 2.] {
            for size in [
                SIZE,
                vec2(748., 536.),
                vec2(1366., 728.),
                vec2(1920., 1032.),
                vec2(3840., 2112.),
                vec2(960., 1600.),
            ] {
                let z = zoom(size, dpi, 0.);
                for choice in [0.85, 1., 1.15, 1.3] {
                    let scale = zoom(size, dpi, choice);
                    assert!((size / scale - SIZE).min_elem() >= -0.001);
                    assert!(scale <= dpi * choice);
                }
                let logical = size / z;
                assert!(z <= dpi * 1.125 && (logical - SIZE).min_elem() >= -0.001);
                for pitch in [52., 56., 72.] {
                    let g = Grid::new(logical, pitch);
                    assert!((g.height() - (g.rows - PAGE) as f32 * pitch).abs() < 0.001);
                    assert!(
                        2. * g.x + SIZE.x <= logical.x + 0.001
                            && 2. * g.bottom + SIZE.y <= logical.y + 0.001
                    );
                    assert!(g.price() - g.plan() >= 147. && g.renewal() - g.price() >= 147.);
                }
            }
        }
        let full = vec2(1920., 1032.);
        let g = Grid::new(full / zoom(full, 1., 0.), 52.);
        assert!(g.rows >= 10 && g.x > 150.);
    }
}
