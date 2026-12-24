//! Tests for a curve's live position: where its line and ring fall, and
//! where the line meets the curve at a jump.

use super::*;
use kudelma_style::DARK;

/// A rise to the middle, a jump down, and a flat end.
fn data() -> CurveData {
    CurveData {
        points: vec![[0.0, 0.0], [0.5, 1.0], [0.5, 0.2], [1.0, 0.2]],
        bends: vec![0.0; 4],
        line: vec![[0.0, 0.0], [0.5, 1.0], [0.5, 0.2], [1.0, 0.2]],
        words: String::new(),
        flags: Vec::new(),
    }
}

/// A shape's box, as uploaded.
fn rect_of(shape: &Shape) -> Rect {
    let [x, y, width, height] = shape.rect();
    Rect::new(Point::new(x, y), Size::new(width, height))
}

/// The line meets the curve along each piece, and after a jump at the
/// jump's own x, as the module reads it.
#[test]
fn the_height_follows_the_line() {
    let data = data();
    assert_eq!(data.height_at(0.25), Some(0.5));
    assert_eq!(data.height_at(0.5), Some(0.2), "after the jump");
    assert_eq!(data.height_at(0.75), Some(0.2));
    assert_eq!(data.height_at(2.0), Some(0.2), "kept inside the curve");
}

/// The live position draws an upright line through the whole area at its
/// x, and a ring centred where it meets the curve, both in `faces.now`.
#[test]
fn a_position_draws_a_line_and_a_ring() {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(200.0, 120.0));
    let layout = CurveLayout::new(rect, &DARK);
    let shapes = shapes(&data(), &layout, 0.25, &DARK);
    assert_eq!(shapes.len(), 2, "the line and the ring");
    let (line, ring) = (rect_of(&shapes[0]), rect_of(&shapes[1]));
    let area = layout.area();
    let at = layout.to_world([0.25, 0.5]);
    assert!((line.center().x - at.x).abs() < 1e-3);
    assert!((line.y - area.y).abs() < 1e-3 && (line.height - area.height).abs() < 1e-3);
    assert!((ring.center().x - at.x).abs() < 1e-3 && (ring.center().y - at.y).abs() < 1e-3);
    assert_eq!(ring.width, DARK.canvas.controls.curve_now_dot);
    let now = Shape::new(rect, 0.0, DARK.faces.now, Color::TRANSPARENT, 0.0);
    assert_eq!(shapes[0].fill(), now.fill(), "the line is in the colour of now");
}

/// A new position moves the playing generation, which wakes the window at
/// every motion setting, and the same position again moves nothing.
#[test]
fn a_new_position_wakes_the_window_once() {
    let mut values = crate::PanelValues::new();
    let before = values.playing_generation();
    values.set_curve_position(1, 0, Some(0.25));
    let moved = values.playing_generation();
    assert_ne!(moved, before);
    values.set_curve_position(1, 0, Some(0.25));
    assert_eq!(values.playing_generation(), moved);
    values.set_curve_position(1, 0, None);
    assert_ne!(values.playing_generation(), moved);
    assert_eq!(values.curve_positions().count(), 0);
}

/// A snap grid of 4 steps draws 3 upright lines and 3 level ones, inside
/// the curve's area, at its quarters; a bar's grid of 3 beats across and 4
/// steps up draws 11 upright lines and 3 level ones.
#[test]
fn a_snap_grid_draws_its_inner_lines() {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(200.0, 120.0));
    let layout = CurveLayout::new(rect, &DARK);
    let area = layout.area();
    assert_eq!(snap_lines(&layout, [12, 4], &DARK).len(), 11 + 3);
    let lines = snap_lines(&layout, [4, 4], &DARK);
    assert_eq!(lines.len(), 6);
    let first = rect_of(&lines[0]);
    let quarter = layout.to_world([0.25, 0.0]).x;
    assert!((first.center_x() - quarter).abs() < 1e-3, "{first:?}");
    assert_eq!(first.height, area.height);
    let level = rect_of(&lines[3]);
    assert_eq!(level.width, area.width);
    assert!(lines.iter().map(rect_of).all(|line| area.contains(line.center())));
}
