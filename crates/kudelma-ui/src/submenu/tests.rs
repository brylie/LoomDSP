use super::in_triangle;
use kudelma_ui_core::{Point, Rect, Size};

/// A submenu 100 wide and 200 high, at x 200 and y 0.
fn submenu_right() -> Rect {
    Rect::new(Point::new(200.0, 0.0), Size::new(100.0, 200.0))
}

/// Inside the triangle from the item toward a submenu at its right, also
/// across the next item down; outside it, straight down the menu, back
/// to the left, or past the submenu's edge.
#[test]
fn the_triangle_points_from_the_item_to_the_submenu() {
    let apex = Point::new(150.0, 20.0);
    let sub = submenu_right();
    assert!(in_triangle(apex, apex, sub), "the apex itself");
    assert!(
        in_triangle(apex, Point::new(180.0, 50.0), sub),
        "down and right, over the next item"
    );
    assert!(
        in_triangle(apex, Point::new(199.0, 190.0), sub),
        "near the bottom corner"
    );
    assert!(
        !in_triangle(apex, Point::new(150.0, 60.0), sub),
        "straight down the menu"
    );
    assert!(!in_triangle(apex, Point::new(120.0, 30.0), sub), "back to the left");
    assert!(
        !in_triangle(apex, Point::new(210.0, 30.0), sub),
        "past the edge, inside the submenu"
    );
}

/// A submenu that opened to the left of its item takes its right edge as
/// the near one.
#[test]
fn a_submenu_at_the_left_mirrors_it() {
    let apex = Point::new(150.0, 20.0);
    let sub = Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 200.0));
    assert!(in_triangle(apex, Point::new(120.0, 50.0), sub), "down and left");
    assert!(!in_triangle(apex, Point::new(150.0, 60.0), sub), "straight down");
    assert!(!in_triangle(apex, Point::new(170.0, 30.0), sub), "away to the right");
}
