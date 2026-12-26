//! Where a step grid's "+" cell is, and when it is there.

use crate::data_view::{CELL_UNITS, GridCell, GridData, GridLaneView, GridLayout, GridView, LaneForm, NoteSet};
use crate::scene::GRID;
use kudelma_ui_core::Point;

/// A chord grid of eight steps across with a "+" cell.
fn view() -> GridView {
    GridView {
        lanes: vec![GridLaneView {
            label: "Chords".into(),
            form: LaneForm::Chords,
            kind: None,
        }],
        across: 8,
        steps: 64,
        scrolls: true,
        picker: true,
        layout: GridLayout::Rows,
        names: crate::data_view::LABEL_UNITS,
        larger: false,
        notes: NoteSet::No,
        under_face: false,
        adds: true,
    }
}

/// The data of `steps` steps, which can have one more if `adds`.
fn data(steps: usize, adds: bool) -> GridData {
    GridData {
        lanes: vec![vec![GridCell::new(false, 0.0); steps]],
        adds,
        ..GridData::default()
    }
}

/// The "+" stands right after the last step, and from eight steps on in the
/// ninth place, inside the grid's own width.
#[test]
fn the_plus_follows_the_last_step_and_then_keeps_its_place() {
    let (view, origin) = (view(), Point::new(100.0, 50.0));
    let side = f32::from(CELL_UNITS) * GRID;
    for (steps, column) in [(1, 1.0), (4, 4.0), (7, 7.0), (8, 8.0), (9, 8.0), (63, 8.0)] {
        let plus = view.add_step(origin, &data(steps, true)).expect("a step can be added");
        assert_eq!((plus.x, plus.width), (origin.x + column * side, side), "{steps} steps");
        assert!(plus.x + plus.width <= origin.x + f32::from(view.size().0) * GRID);
    }
    assert_eq!(view.size().0, 9 * CELL_UNITS);
}

/// No "+" when the lane cannot be longer, on a grid that asks for none, and
/// in the larger view.
#[test]
fn the_plus_is_there_only_while_a_step_can_be_added() {
    let origin = Point::ORIGIN;
    assert_eq!(view().add_step(origin, &data(64, false)), None);
    let without = GridView { adds: false, ..view() };
    assert_eq!(without.add_step(origin, &data(4, true)), None);
    assert_eq!(view().enlarged().add_step(origin, &data(4, true)), None);
}
