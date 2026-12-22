//! Find the nearest free vertical interval, falling back to an inner rail
//! when a full-height panel occupies the edge.
pub fn place(
    wanted: f32,
    height: f32,
    top: f32,
    bottom: f32,
    obstacles: &mut [(f32, f32, f32)],
) -> (f32, f32) {
    obstacles.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let half = height * 0.5;
    let mut start = top + half;
    let mut inset = 0_f32;
    let mut best = None;
    let mut distance = f32::INFINITY;
    for &(lo, hi, width) in obstacles
        .iter()
        .chain(std::iter::once(&(bottom, bottom, 0.)))
    {
        if lo - half >= start {
            let y = wanted.clamp(start, lo - half);
            if (y - wanted).abs() < distance {
                distance = (y - wanted).abs();
                best = Some(y)
            }
        }
        start = start.max(hi + half);
        inset = inset.max(width);
    }
    best.map_or_else(
        || {
            (
                inset,
                wanted.clamp(top + half, (bottom - half).max(top + half)),
            )
        },
        |y| (0., y),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nearest_gap_and_full_edge() {
        assert_eq!(
            place(
                500.,
                200.,
                0.,
                1000.,
                &mut [(450., 600., 40.), (350., 460., 55.)]
            ),
            (0., 700.)
        );
        assert_eq!(
            place(500., 560., 0., 1000., &mut [(0., 1000., 80.)]),
            (80., 500.)
        );
        assert_eq!(place(-10., 200., 0., 1000., &mut []), (0., 100.));
    }
}
