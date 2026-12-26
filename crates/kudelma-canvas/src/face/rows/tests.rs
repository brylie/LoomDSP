//! The rows form's picture (module-faces.md, The rows form).

use super::*;
use crate::face::{Archetype, FaceView};
use kudelma_style::DARK;

/// Growing Pattern's face, 16 by 14 grid units, the squares' band over its
/// rows.
fn layout() -> FaceLayout {
    let grid = DARK.canvas.tile.grid;
    let view = FaceView {
        bars_below: 0,
        archetype: Archetype::Rows { band: 3 },
        width: 16,
        height: 14,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    FaceLayout::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(16.0 * grid, 14.0 * grid)),
        &view,
    )
}

/// The shapes of `picture`.
fn drawn(picture: &RowsPicture, full: bool) -> Vec<Shape> {
    let mut shapes = Vec::new();
    build(&layout(), picture, full, &DARK, &mut shapes);
    shapes
}

/// The newest row stands at the bottom, each older one just above it, and
/// every step stays inside the plot, at every number of steps.
#[test]
fn the_newest_row_is_at_the_bottom() {
    let layout = layout();
    let plot = layout.plot;
    let band = 3.0 * DARK.canvas.tile.grid;
    assert!(layout.fits && plot.y >= band, "the rows stand under the squares' band");
    for steps in 1..=32 {
        for age in 0..ROWS {
            for step in 0..steps {
                let at = cell(&layout, steps, age, step, &DARK);
                assert!(at.x >= plot.x && at.x + at.width <= plot.x + plot.width + 1e-3);
                assert!(at.y >= plot.y && at.y + at.height <= plot.y + plot.height + 1e-3);
            }
        }
        let y = |age| cell(&layout, steps, age, 0, &DARK).y;
        assert!((1..ROWS).all(|age| y(age) < y(age - 1)));
    }
}

/// At 32 steps a step is still wider than the gap beside it by far, so the
/// row reads (design-intent: check that 32 steps still read).
#[test]
fn a_step_of_32_is_wide_enough_to_read() {
    let at = |step| cell(&layout(), 32, 0, step, &DARK);
    let gap = at(1).x - (at(0).x + at(0).width);
    assert!(at(0).width >= 6.0, "{}", at(0).width);
    assert!(at(0).width >= gap * 4.0, "{} and {gap}", at(0).width);
}

/// The row that plays shows every step, the rows before it their live steps
/// only, and the reduced zoom step only live steps.
#[test]
fn older_rows_show_their_live_steps_only() {
    let picture = RowsPicture {
        steps: 8,
        rows: vec![0b0000_0101, 0b0000_0010],
    };
    assert_eq!(drawn(&picture, true).len(), 8 + 1);
    assert_eq!(drawn(&picture, false).len(), 2 + 1);
    assert!(drawn(&RowsPicture::default(), true).is_empty());
}

/// The step that plays is white when it is live and dim when it is a rest,
/// and there is no mark before the first step or past the row.
#[test]
fn the_playhead_shows_on_a_rest_too() {
    let picture = RowsPicture {
        steps: 4,
        rows: vec![0b0001],
    };
    // A shape has no equality, so its fields stand in as text.
    let text = |shape: Shape| format!("{shape:?}");
    let mark = |step| mark(&layout(), &picture, step, &DARK).map(text);
    let white = |step| text(filled(cell(&layout(), 4, 0, step, &DARK), DARK.faces.now, &DARK));
    assert_eq!(mark(1), Some(white(0)));
    assert!(mark(2).is_some_and(|rest| rest != white(1)));
    assert_eq!(mark(0), None);
    assert_eq!(mark(5), None);
}
