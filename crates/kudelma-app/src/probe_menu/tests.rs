use super::*;

/// The wished corner is beside the anchor, with the input at
/// the anchor's height when that lies on the grid.
#[test]
fn places_beside_the_anchor() {
    let anchor = Point::new(132.0, 30.0);
    let corner = beside(anchor);
    // Three grid units right, and the first input's row as near the
    // anchor's height as the grid allows.
    let g = kudelma_canvas::GRID;
    assert_eq!(corner, Point::new(10.0 * g, -g));
    let input = corner.y + kudelma_canvas::HEADER + kudelma_canvas::ROW * 0.5;
    assert!((input - anchor.y).abs() <= g * 0.5, "{input}");
}

/// Far from the origin, where f32 cannot add a step, the place is finite.
#[test]
fn placing_far_away_is_finite() {
    assert!(beside(Point::new(132.0, 1.0e9)).y.is_finite());
}
