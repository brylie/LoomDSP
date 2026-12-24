use super::*;

/// A tile that fits only off centre stays fully visible, including at a
/// negative patch position. Half-grid ties go up and left.
#[test]
fn nearest_visible_grid_corner() {
    let g = kudelma_canvas::GRID;
    let view = Rect::new(Point::new(-2.5 * g, -2.5 * g), Size::new(6.0 * g, 6.0 * g));
    assert_eq!(nearest_free(view, Size::new(g, g), vec![]), Point::ORIGIN);
    assert_eq!(
        nearest_free(view, Size::new(5.0 * g, 5.0 * g), vec![]),
        Point::new(-2.0 * g, -2.0 * g)
    );
}

/// Even when every visible grid point is blocked, the new tile has
/// clearance. Top wins the tie between the nearest right and lower spots.
#[test]
fn a_full_view_still_leaves_the_ports_clear() {
    let g = kudelma_canvas::GRID;
    let view = Rect::new(Point::ORIGIN, Size::new(4.0 * g, 4.0 * g));
    let tile = Size::new(2.0 * g, 2.0 * g);
    assert_eq!(nearest_free(view, tile, vec![view]), Point::new(5.0 * g, 2.0 * g));
}
