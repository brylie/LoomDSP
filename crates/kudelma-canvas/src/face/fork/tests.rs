use super::*;
use crate::face::{Archetype, FaceView};
use kudelma_style::DARK;
use kudelma_ui::paint::packed;

/// Chance's rows: Trigger and A in the first, B in the second.
const TWO_ROWS: ForkPicture = ForkPicture {
    rows: 2,
    straight: 0,
    turn: 1,
};

/// A fork's layout, 200 units wide, over two port rows.
fn layout() -> FaceLayout {
    let row = DARK.canvas.tile.row;
    let view = FaceView {
        archetype: Archetype::Fork { from: 0, ways: [0, 1] },
        width: 0,
        height: 0,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(10.0, 40.0), Size::new(200.0, row * 2.0)), &view)
}

/// The trunk runs in the first row to the fork; the straight branch goes on
/// to the area's right edge; the curve leaves the fork level and ends level
/// in the second row's middle (module-faces.md, The fork form, The path).
#[test]
fn the_path_forks_once_from_the_first_row_to_the_second() {
    let layout = layout();
    let row = DARK.canvas.tile.row;
    let (top, bottom) = (40.0 + row * 0.5, 40.0 + row * 1.5);
    let fork = 10.0 + 200.0 * FORK_AT;
    let [trunk, straight, curve] = path(&layout, &TWO_ROWS);
    assert_eq!(trunk, vec![Point::new(10.0, top), Point::new(fork, top)]);
    assert_eq!(straight, vec![Point::new(fork, top), Point::new(210.0, top)]);
    assert_eq!(curve.first(), Some(&Point::new(fork, top)));
    let end = curve.last().unwrap();
    assert!((end.x - 210.0).abs() < 1e-3 && (end.y - bottom).abs() < 1e-3, "{end:?}");
    // It only goes down and to the right, so it never turns back.
    for pair in curve.windows(2) {
        assert!(pair[1].x >= pair[0].x && pair[1].y >= pair[0].y, "{pair:?}");
    }
}

/// Dark, the whole path is drawn in the idle grey, with both branches the
/// same width.
#[test]
fn the_still_picture_is_the_whole_path_in_grey() {
    let mut shapes = Vec::new();
    build(&layout(), &TWO_ROWS, &DARK, &mut shapes);
    assert_eq!(shapes.len(), 1 + 1 + PIECES);
    let widths: Vec<f32> = shapes.iter().map(|shape| shape.rect()[3]).collect();
    assert!(widths.iter().all(|&w| w == DARK.faces.fork.line), "{widths:?}");
    assert!(shapes.iter().all(|shape| shape.fill() == packed(DARK.faces.fork.idle)));
}

/// Only the way taken lights, from the fork on: never the trunk. A way
/// fading lights in part.
#[test]
fn only_the_way_taken_lights() {
    let layout = layout();
    let dark = marks(&layout, &TWO_ROWS, &crate::LampsLive::default(), &DARK);
    assert!(dark.is_empty());
    let mut live = crate::LampsLive::default();
    live.fills[0] = 1.0;
    let straight = marks(&layout, &TWO_ROWS, &live, &DARK);
    assert_eq!(straight.len(), 1, "the straight branch alone");
    let fork = 10.0 + 200.0 * FORK_AT;
    let [x, _, wide, _] = straight[0].rect();
    assert!(x + wide > fork, "{:?}", straight[0].rect());
    assert_eq!(straight[0].fill(), packed(DARK.lamp_fill(1.0)));
    live.fills = [0.0; crate::MAX_LAMPS];
    live.fills[1] = 0.5;
    let curve = marks(&layout, &TWO_ROWS, &live, &DARK);
    assert_eq!(curve.len(), PIECES, "the curve alone");
    assert!(curve.iter().all(|shape| shape.fill() == packed(DARK.lamp_fill(0.5))));
}
