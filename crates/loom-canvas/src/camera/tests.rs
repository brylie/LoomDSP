use super::*;

fn close(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3
}

#[test]
fn round_trip() {
    let camera = Camera {
        origin: Point::new(-50.0, 20.0),
        zoom: 1.7,
    };
    let p = Point::new(123.0, -45.0);
    assert!(close(camera.to_world(camera.to_screen(p)), p));
}

#[test]
fn zoom_keeps_anchor() {
    let mut camera = Camera::default();
    let screen = Point::new(300.0, 200.0);
    let before = camera.to_world(screen);
    camera.zoom_at(screen, 1.5);
    assert!(close(camera.to_world(screen), before));
    assert!((camera.zoom - 1.5).abs() < 1e-6);
}

/// `zoom_to` sets the zoom exactly and keeps the point under the
/// anchor in place, from any zoom.
#[test]
fn zoom_to_sets_the_zoom_about_the_anchor() {
    for start in [MIN_ZOOM, 0.37, 1.0, 2.9, MAX_ZOOM] {
        let mut camera = Camera {
            origin: Point::new(-80.0, 35.0),
            zoom: start,
        };
        let screen = Point::new(250.0, 120.0);
        let before = camera.to_world(screen);
        camera.zoom_to(screen, 1.0);
        assert_eq!(camera.zoom, 1.0, "from {start}");
        assert!(close(camera.to_world(screen), before), "from {start}");
    }
}

#[test]
fn zoom_is_clamped() {
    let mut camera = Camera::default();
    camera.zoom_at(Point::ORIGIN, 1000.0);
    assert_eq!(camera.zoom, MAX_ZOOM);
}

/// Explicit framing can fit a patch wider than the manual zoom range.
#[test]
fn frame_fits_everything() {
    let mut camera = Camera::default();
    let world = Rect::new(Point::new(0.0, 0.0), Size::new(40_000.0, 1000.0));
    let size = Size::new(1000.0, 800.0);
    camera.frame(world, size);
    let visible = camera.visible(size);
    assert!(visible.x <= world.x && visible.y <= world.y);
    assert!(visible.x + visible.width >= world.x + world.width);
    assert!(visible.y + visible.height >= world.y + world.height);
}

/// A patch that fits at the readable zoom is framed as before.
#[test]
fn readable_framing_fits_a_small_patch_as_before() {
    let world = Rect::new(Point::new(10.0, 20.0), Size::new(600.0, 300.0));
    let size = Size::new(1000.0, 800.0);
    let mut fitted = Camera::default();
    fitted.frame(world, size);
    let mut readable = Camera::default();
    readable.frame_readable(world, size, 0.8);
    assert_eq!(readable, fitted);
}

/// A patch too wide to fit stays at the readable zoom and shows its
/// left edge at the margin. Its height fits, so it is centred
/// vertically.
#[test]
fn readable_framing_shows_the_left_edge_of_a_wide_patch() {
    let world = Rect::new(Point::new(-100.0, 0.0), Size::new(3000.0, 400.0));
    let size = Size::new(1000.0, 800.0);
    let mut camera = Camera::default();
    camera.frame_readable(world, size, 0.8);
    assert_eq!(camera.zoom, 0.8);
    let left = camera.to_screen(Point::new(world.x, world.center_y()));
    assert!((left.x - FRAME_MARGIN).abs() < 1e-3);
    assert!((left.y - size.height / 2.0).abs() < 1e-3);
}

/// A patch also too tall shows its top-left corner at the margin.
#[test]
fn readable_framing_shows_the_top_of_a_tall_patch() {
    let world = Rect::new(Point::new(0.0, 50.0), Size::new(3000.0, 3000.0));
    let size = Size::new(1000.0, 800.0);
    let mut camera = Camera::default();
    camera.frame_readable(world, size, 0.8);
    let corner = camera.to_screen(Point::new(world.x, world.y));
    assert!(close(corner, Point::new(FRAME_MARGIN, FRAME_MARGIN)));
}

/// A view 800 by 600 at the widget's top-left, and a camera at rest at
/// zoom 1, for the reveal tests.
fn at_rest() -> (Camera, Rect) {
    (Camera::default(), Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)))
}

/// A tile already shown whole does not move the camera, also one that
/// touches the view's edge inside the margin.
#[test]
fn a_shown_tile_does_not_pan() {
    let (mut camera, view) = at_rest();
    for tile in [
        Rect::new(Point::new(100.0, 100.0), Size::new(200.0, 150.0)),
        Rect::new(Point::ORIGIN, Size::new(200.0, 150.0)),
    ] {
        assert!(!camera.reveal(tile, tile, view, REVEAL_MARGIN));
        assert_eq!(camera, Camera::default());
    }
}

/// A tile partly past the right and bottom edges pans just enough to show
/// it whole, inside the margin, and the zoom stays.
#[test]
fn a_tile_past_the_edge_pans_the_least_distance() {
    let (mut camera, view) = at_rest();
    camera.zoom = 2.0;
    // At zoom 2 the view shows world 0..400 by 0..300.
    let tile = Rect::new(Point::new(350.0, 280.0), Size::new(100.0, 50.0));
    assert!(camera.reveal(tile, tile, view, REVEAL_MARGIN));
    assert_eq!(camera.zoom, 2.0, "never zooms");
    let right = camera.to_screen(Point::new(tile.x + tile.width, tile.y + tile.height));
    assert!((right.x - (800.0 - REVEAL_MARGIN)).abs() < 1e-3, "{right:?}");
    assert!((right.y - (600.0 - REVEAL_MARGIN)).abs() < 1e-3, "{right:?}");
}

/// A tile above and left of the view pans to show its top-left corner at
/// the margin.
#[test]
fn a_tile_before_the_view_pans_to_its_start() {
    let (mut camera, view) = at_rest();
    camera.origin = Point::new(500.0, 500.0);
    let tile = Rect::new(Point::new(400.0, 450.0), Size::new(120.0, 80.0));
    assert!(camera.reveal(tile, tile, view, REVEAL_MARGIN));
    assert!(close(
        camera.to_screen(tile.position()),
        Point::new(REVEAL_MARGIN, REVEAL_MARGIN)
    ));
}

/// A tile taller than the view shows its top at the margin; a focused part
/// near its bottom that this would hide is shown instead, by the least pan.
#[test]
fn a_tile_bigger_than_the_view_shows_its_start_or_the_part() {
    let (mut camera, view) = at_rest();
    let tile = Rect::new(Point::new(100.0, 1000.0), Size::new(200.0, 900.0));
    assert!(camera.reveal(tile, tile, view, REVEAL_MARGIN));
    assert!((camera.to_screen(tile.position()).y - REVEAL_MARGIN).abs() < 1e-3);

    let (mut camera, view) = at_rest();
    let knob = Rect::new(Point::new(120.0, 1800.0), Size::new(40.0, 40.0));
    assert!(camera.reveal(tile, knob, view, REVEAL_MARGIN));
    let bottom = camera.to_screen(Point::new(knob.x, knob.y + knob.height));
    assert!((bottom.y - (600.0 - REVEAL_MARGIN)).abs() < 1e-3, "{bottom:?}");
}

/// One tile opens centred, at the largest zoom where it fits between the
/// two limits (visual-system.md, One module at a time).
#[test]
fn one_tile_fits_between_the_two_zooms() {
    let view = Size::new(800.0, 600.0);
    let (least, most) = (crate::input::DEFAULT_ZOOM, 2.0);
    let mut camera = Camera::default();

    let small = Rect::new(Point::new(30.0, 50.0), Size::new(100.0, 80.0));
    camera.fit_between(small, view, least, most);
    assert_eq!(camera.zoom, most, "a small tile stops at the largest zoom");
    assert!(close(camera.to_screen(small.center()), Point::new(400.0, 300.0)));

    // 720 by 520 pixels of room: the height decides.
    let between = Rect::new(Point::ORIGIN, Size::new(400.0, 400.0));
    camera.fit_between(between, view, least, most);
    assert!((camera.zoom - 520.0 / 400.0).abs() < 1e-4, "{}", camera.zoom);
    assert!(close(camera.to_screen(between.center()), Point::new(400.0, 300.0)));
}

/// A tile too tall for the smallest zoom keeps its header in view, and is
/// still centred from left to right.
#[test]
fn a_tile_too_tall_to_fit_shows_its_header() {
    let view = Size::new(800.0, 600.0);
    let least = crate::input::DEFAULT_ZOOM;
    let tall = Rect::new(Point::new(100.0, 70.0), Size::new(200.0, 4000.0));
    let mut camera = Camera::default();
    camera.fit_between(tall, view, least, 2.0);
    assert_eq!(camera.zoom, least);
    let top = camera.to_screen(tall.position());
    assert!((top.y - FRAME_MARGIN).abs() < 1e-3, "{top:?}");
    assert!((camera.to_screen(tall.center()).x - 400.0).abs() < 1e-3);
}

/// Opening a patch never zooms in past the default zoom, or out past the
/// Reduced edge, where port labels are 7.5 px on screen; framing with F or
/// Home never zooms in past the default zoom and has no lower bound
/// (visual-system.md, Default zoom; panels.md, Explicit framing).
#[test]
fn opening_and_framing_keep_to_their_zooms() {
    let view = Size::new(800.0, 600.0);
    let small = Rect::new(Point::ORIGIN, Size::new(100.0, 80.0));
    let huge = Rect::new(Point::ORIGIN, Size::new(20_000.0, 900.0));
    let mut camera = Camera::default();
    camera.frame_readable(small, view, crate::input::READABLE_ZOOM);
    assert_eq!(camera.zoom, crate::input::DEFAULT_ZOOM);
    camera.frame_readable(huge, view, crate::input::READABLE_ZOOM);
    assert_eq!(camera.zoom, crate::input::READABLE_ZOOM);
    camera.frame(small, view);
    assert_eq!(camera.zoom, crate::input::DEFAULT_ZOOM);
    camera.frame(huge, view);
    assert!(camera.zoom < crate::input::READABLE_ZOOM);
}
