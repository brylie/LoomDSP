//! Tests for the words a step grid's nodes say: a lane's summary and a
//! grid's description (panel-widgets.md, Step grid, Screen reader).

use super::*;
use loom_canvas::{GridCell, GridData, GridLaneView};

/// One lane of `form` named `label`, with a cell for each of `cells`.
fn one_lane(label: &str, form: LaneForm, cells: Vec<GridCell>) -> (GridView, GridCells) {
    let view = GridView {
        lanes: vec![GridLaneView {
            label: label.to_owned(),
            form,
        }],
        across: 16,
        scrolls: false,
        picker: false,
    };
    let data = GridData {
        steps: vec![cells.len()],
        lanes: vec![cells],
        chords: vec![Vec::new()],
        ..GridData::default()
    };
    (
        view,
        GridCells {
            data,
            spoken: Vec::new(),
            first: 0,
        },
    )
}

/// `count` cells, the gate of each on where `on` says.
fn gates(count: usize, on: impl Fn(usize) -> bool) -> Vec<GridCell> {
    (0..count).map(|step| GridCell::new(on(step), 0.0)).collect()
}

/// A gate lane lists up to 8 steps on, one by one, counted from 1; with
/// none on, or more than 8, it gives the count.
#[test]
fn a_gate_lane_lists_its_steps_on_up_to_eight() {
    let summary = |cells| {
        let (view, cells) = one_lane("Gate", LaneForm::Gates, cells);
        lane_summary(view.lanes[0].form, &cells, 0)
    };
    assert_eq!(summary(gates(16, |step| step % 4 == 0)), "Steps on: 1, 5, 9, 13 of 16");
    assert_eq!(
        summary(gates(16, |step| step < 8)),
        "Steps on: 1, 2, 3, 4, 5, 6, 7, 8 of 16"
    );
    assert_eq!(summary(gates(16, |step| step < 9)), "9 of 16 steps on");
    assert_eq!(summary(gates(12, |_| false)), "0 of 12 steps on");
}

/// A value lane counts the steps whose value is above 0, whatever their
/// gate.
#[test]
fn a_value_lane_counts_values_above_zero() {
    let cells = [0.0, 0.01, 0.5, 0.0]
        .into_iter()
        .map(|value| GridCell::new(false, value))
        .collect();
    let (_, cells) = one_lane("Level", LaneForm::Values, cells);
    assert_eq!(lane_summary(LaneForm::Values, &cells, 0), "Values set on 2 of 4 steps");
}

/// A grid of one lane says its lane's summary, then how to go inside; named
/// by its slot's label rather than by its lane, it says the lane's name
/// first. A grid of more lanes only says how to go inside.
#[test]
fn a_one_lane_grid_says_its_lane_first() {
    let (view, cells) = one_lane("Gate", LaneForm::Gates, gates(16, |step| step % 4 == 0));
    assert_eq!(
        grid_description("Gate", &view, Some(&cells)),
        "Steps on: 1, 5, 9, 13 of 16. Enter goes inside."
    );
    assert_eq!(
        grid_description("Rhythm", &view, Some(&cells)),
        "Gate. Steps on: 1, 5, 9, 13 of 16. Enter goes inside."
    );
    let mut two = view.clone();
    two.lanes.push(two.lanes[0].clone());
    assert_eq!(grid_description("Rhythm", &two, Some(&cells)), "Enter goes inside.");
}

/// A grab is said, and a let-go only on the same cell: a lane made shorter
/// under a grab lets go and moves the keys, and the reader then says the
/// new cell. A move, and leaving the grid, say nothing.
#[test]
fn a_grab_is_said_and_a_let_go_only_on_its_cell() {
    use loom_canvas::FocusedCell;
    let at = |step, grab| {
        Some(FocusedCell {
            lane: 0,
            step,
            grab,
            shows: loom_canvas::GridAttribute::Value,
        })
    };
    assert_eq!(
        grab_said(at(3, false), at(3, true)),
        Some(grab_words(loom_canvas::GridAttribute::Value))
    );
    assert_eq!(
        grab_words(loom_canvas::GridAttribute::Value),
        format!("Grabbed. {}", loom_canvas::GRAB_HINT),
        "every word of the grab hint"
    );
    assert_eq!(grab_said(at(3, true), at(3, false)).as_deref(), Some(LET_GO_SAID));
    assert_eq!(grab_said(at(3, true), at(1, false)), None, "a shorter lane");
    assert_eq!(grab_said(at(3, false), at(4, false)), None, "a move");
    assert_eq!(grab_said(at(3, true), None), None, "Tab leaves");
    assert_eq!(grab_said(None, at(3, false)), None, "Enter goes inside");
}
