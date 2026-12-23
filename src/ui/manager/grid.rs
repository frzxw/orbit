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
        let height = extra.y;
        let rows = (height / pitch).floor() as usize;
        let top = -height * 0.5;
        Self {
            x: (extra.x * 0.5).min(216.),
            top,
            bottom: -top,
            rows: PAGE + rows,
        }
    }
    pub fn subscriptions(size: Vec2) -> Self {
        Self::new(size, 52.)
    }

    /// Store a row index across resizes. Recomputing it from the old page number
    /// loses the user's place whenever the window crosses a row boundary.
    pub fn page(self, anchor: &mut usize, total: usize) -> usize {
        *anchor = (*anchor).min(total.saturating_sub(1));
        *anchor / self.rows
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
    fn subscriptions_fill_available_height_without_clipping_rows() {
        for height in [0., 1., 51., 52., 320., 1080., 1600.] {
            let grid = Grid::subscriptions(SIZE + vec2(0., height));
            assert_eq!(grid.height(), height);
            let gap = 314. + height - grid.rows as f32 * 52.;
            assert!((2. ..54.).contains(&gap));
        }
    }
    #[test]
    fn every_pixel_keeps_tables_and_footers_aligned() {
        for pitch in [52., 54., 56., 61., 72., 80.] {
            let mut anchor = 37;
            for n in 0..4000 {
                let h = n as f32 * 0.5;
                let g = Grid::new(SIZE + vec2(1., h), pitch);
                assert_eq!(g.height(), h);
                assert_eq!(g.bottom, h * 0.5);
                let first = g.page(&mut anchor, 80) * g.rows;
                assert!((first..first + g.rows).contains(&37));
                assert!((g.rows - PAGE) as f32 * pitch <= h);
            }
            let g = Grid::new(SIZE, pitch);
            assert_eq!(g.page(&mut anchor, 80), 6);
            assert_eq!(g.page(&mut anchor, 3), 0);
            assert_eq!(g.page(&mut anchor, 0), 0);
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
                    let remainder = g.height() - (g.rows - PAGE) as f32 * pitch;
                    assert!((0. ..pitch).contains(&remainder));
                    assert_eq!(g.top, -g.bottom);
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
