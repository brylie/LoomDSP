use super::*;

/// A free spot keeps the corner beside the anchor, with the input at
/// the anchor's height when that lies on the grid.
#[test]
fn places_beside_the_anchor() {
    let anchor = Point::new(132.0, 30.0);
    let corner = place(&loom_modules::display::SCOPE, anchor, &[]);
    // Three grid units right, and the first input's row as near the
    // anchor's height as the grid allows.
    let g = loom_canvas::GRID;
    assert_eq!(corner, Point::new(12.0 * g, -g));
    let input = corner.y + loom_canvas::HEADER + loom_canvas::ROW * 0.5;
    assert!((input - anchor.y).abs() <= g * 0.5, "{input}");
}

/// A tile in the way pushes the new module down, in steps of 2 grid
/// units, until nothing overlaps.
#[test]
fn moves_down_past_tiles() {
    let anchor = Point::new(132.0, 30.0);
    let blocker = Rect::new(Point::new(200.0, 0.0), Size::new(132.0, 60.0));
    let corner = place(&loom_modules::display::METER, anchor, &[blocker]);
    let g = loom_canvas::GRID;
    assert_eq!(corner, Point::new(12.0 * g, 5.0 * g));
    let descriptor = &loom_modules::display::METER;
    let (width, height) = crate::scene::default_panel_size(descriptor);
    let size = tile_size(1, 1, width, height);
    assert!(!blocker.intersects(Rect::new(corner, size)));
}

/// Tiles stacked below each other push the module past all of them.
#[test]
fn moves_down_past_a_stack_of_tiles() {
    let anchor = Point::new(132.0, 30.0);
    let column = |y: f32| Rect::new(Point::new(200.0, y), Size::new(132.0, 60.0));
    let tiles = [column(0.0), column(60.0), column(120.0)];
    let corner = place(&loom_modules::display::METER, anchor, &tiles);
    let g = loom_canvas::GRID;
    assert_eq!(corner, Point::new(12.0 * g, 13.0 * g));
}

/// Far from the origin, where f32 cannot add a step, placing still ends.
#[test]
fn placing_far_away_ends() {
    let anchor = Point::new(132.0, 1.0e9);
    let blocker = Rect::new(Point::new(150.0, 1.0e9 - 100.0), Size::new(132.0, 400.0));
    let corner = place(&loom_modules::display::SCOPE, anchor, &[blocker]);
    assert!(corner.y.is_finite());
}

/// Add meter places a tile by its default 3-wide size, so a tile that only a
/// meter with its history showing would reach does not push it down.
#[test]
fn add_meter_uses_the_plain_meter_size() {
    let anchor = Point::new(132.0, 30.0);
    let free = place(&loom_modules::display::METER, anchor, &[]);
    let (width, height) = crate::scene::default_panel_size(&loom_modules::display::METER);
    let size = tile_size(1, 1, width, height);
    let beyond = Rect::new(Point::new(free.x + size.width + 4.0, 0.0), Size::new(100.0, 400.0));
    assert_eq!(place(&loom_modules::display::METER, anchor, &[beyond]), free);
}
