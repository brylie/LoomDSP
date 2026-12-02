//! The chrome's worked-out sizes.

use crate::DARK;

/// The gutter is the thumb and an inset on each side, and a content's
/// right padding gives it up, never going below none.
#[test]
fn the_scroll_gutter_is_the_thumb_and_its_insets() {
    let scroll = DARK.chrome.scroll;
    assert_eq!(DARK.scroll_gutter(), scroll.width + 2.0 * scroll.inset);
    assert_eq!(DARK.scroll_right(20.0), 20.0 - DARK.scroll_gutter());
    assert_eq!(DARK.scroll_right(1.0), 0.0);
}

/// The steps' edges are the tokens' quotients, with no rounding, and the
/// default zoom is the Full edge itself: 9/11, with one wheel step out
/// (1.15) at Reduced.
#[test]
fn the_default_zoom_is_the_full_edge() {
    let zooms = DARK.detail_zooms();
    assert_eq!(zooms.full, 9.0 / 11.0);
    assert_eq!(zooms.reduced, 7.5 / 11.0);
    assert_eq!(zooms.title, 6.5 / 13.0);
    assert_eq!(zooms.icon, 8.0 / 16.0);
    assert_eq!(DARK.default_zoom().to_bits(), zooms.full.to_bits());
    let out = DARK.default_zoom() / 1.15;
    assert!(out < zooms.full && out >= zooms.reduced, "{out}");
}

/// A label starts past the activity ring, its gap, the focus ring, and
/// the inset: 15.5 from a circle's centre.
#[test]
fn a_label_starts_inside_the_focus_ring() {
    assert_eq!(DARK.label_start(crate::JackShape::Circle), 9.5 + 2.0 + 2.0 + 2.0);
    for shape in crate::JackShape::ALL {
        assert!(DARK.label_start(shape) > DARK.activity_ring(shape) * 0.5);
    }
}

/// An input's box runs from past its jack's ring to 2 px short of the
/// middle, 2 px in from the row's top and bottom; an output's mirrors it.
#[test]
fn a_rows_box_follows_the_one_formula() {
    use crate::JackShape;
    use loom_ui_core::Point;
    let jack = Point::new(0.0, 13.0);
    let input = DARK.row_box(JackShape::Circle, jack, 100.0, 26.0, 1.0);
    assert_eq!(input.x, 9.5 + 2.0);
    assert_eq!(input.x + input.width, 98.0);
    assert_eq!((input.y, input.height), (2.0, 22.0));
    let output = DARK.row_box(JackShape::Circle, Point::new(200.0, 13.0), 100.0, 26.0, 1.0);
    assert_eq!(output.x, 102.0);
    assert_eq!(output.x + output.width, 200.0 - 11.5);
    let far = DARK.row_box(JackShape::Square, jack, 100.0, 4.0, 4.0);
    assert!(far.height >= 0.0 && far.width >= 0.0);
}
