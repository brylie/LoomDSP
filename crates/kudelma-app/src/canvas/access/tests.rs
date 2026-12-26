//! Tests for the words a step grid's nodes say: a lane's summary and a
//! grid's description (panel-widgets.md, Step grid, Screen reader).

use super::*;
use kudelma_canvas::{GridCell, GridData, GridLaneView};

/// One lane of `form` named `label`, with a cell for each of `cells`.
fn one_lane(label: &str, form: LaneForm, cells: Vec<GridCell>) -> (GridView, GridCells) {
    let view = GridView {
        layout: Default::default(),
        lanes: vec![GridLaneView {
            label: label.to_owned(),
            form,
            kind: None,
        }],
        across: 16,
        steps: 16,
        larger: false,
        notes: kudelma_canvas::NoteSet::No,
        names: kudelma_canvas::LABEL_UNITS,
        scrolls: false,
        picker: false,
        under_face: false,
        adds: false,
    };
    let data = GridData {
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
            sounding: None,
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
/// first. A grid of more lanes only says how to go inside. Each ends with
/// the keys of the larger view, but in that view.
#[test]
fn a_one_lane_grid_says_its_lane_first() {
    let (view, cells) = one_lane("Gate", LaneForm::Gates, gates(16, |step| step % 4 == 0));
    assert_eq!(
        grid_description("Gate", &view, Some(&cells)),
        format!("Steps on: 1, 5, 9, 13 of 16. Enter goes inside. {LARGER_KEYS}")
    );
    assert_eq!(
        grid_description("Rhythm", &view, Some(&cells)),
        format!("Gate. Steps on: 1, 5, 9, 13 of 16. Enter goes inside. {LARGER_KEYS}")
    );
    let mut two = view.clone();
    two.lanes.push(two.lanes[0].clone());
    assert_eq!(
        grid_description("Rhythm", &two, Some(&cells)),
        format!("Enter goes inside. {LARGER_KEYS}")
    );
    // Inside the larger view no key opens one.
    assert_eq!(grid_description("Rhythm", &two.enlarged(), Some(&cells)), "");
}

/// A grab is said, and a let-go only on the same cell: a lane made shorter
/// under a grab lets go and moves the keys, and the reader then says the
/// new cell. A move, and leaving the grid, say nothing.
#[test]
fn a_grab_is_said_and_a_let_go_only_on_its_cell() {
    use kudelma_canvas::FocusedCell;
    let at = |step, grab| {
        Some(FocusedCell {
            lane: 0,
            step,
            grab,
            shows: kudelma_canvas::GridAttribute::Value,
            crossing: false,
        })
    };
    assert_eq!(
        grab_said(at(3, false), at(3, true)),
        Some(grab_words(kudelma_canvas::GridAttribute::Value))
    );
    assert_eq!(
        grab_words(kudelma_canvas::GridAttribute::Value),
        format!("Grabbed. {}", kudelma_canvas::GRAB_HINT),
        "every word of the grab hint"
    );
    assert_eq!(grab_said(at(3, true), at(3, false)).as_deref(), Some(LET_GO_SAID));
    assert_eq!(grab_said(at(3, true), at(1, false)), None, "a shorter lane");
    assert_eq!(grab_said(at(3, false), at(4, false)), None, "a move");
    assert_eq!(grab_said(at(3, true), None), None, "Tab leaves");
    assert_eq!(grab_said(None, at(3, false)), None, "Enter goes inside");
}

/// The larger view's readout says the cell, what it holds, and only the
/// attributes that are not at their defaults.
#[test]
fn a_readout_adds_only_the_attributes_that_are_set() {
    let mut cells = gates(16, |step| step == 4);
    cells[5].chance = 0.5;
    cells[5].accent = true;
    let (view, cells) = one_lane("Snare", LaneForm::Gates, cells);
    let said = |step| cell_readout(&view, &cells, 0, step);
    assert_eq!(said(4).as_deref(), Some("Snare, step 5 of 16, on"));
    let set = said(5).expect("a cell");
    assert!(set.starts_with("Snare, step 6 of 16, off, chance 50%, accent"), "{set}");
    assert!(!set.contains("repeat"), "{set}");
    assert_eq!(said(16), None, "no such step");
}

/// A grid whose cells are partials never says "step": not in a cell's name,
/// the readout, a lane's summary, what is in view, or its scrollbar.
#[test]
fn a_grid_of_partials_never_says_step() {
    let cells = |form, count| {
        let (mut view, mut cells) = one_lane("Level", form, vec![GridCell::new(true, 0.75); count]);
        view.scrolls = true;
        cells.data.unit = kudelma_canvas::GridUnit::Partial;
        (view, cells)
    };
    let (view, mut values) = cells(LaneForm::Values, 64);
    values.first = 16;
    assert_eq!(cell_name("Level", &values.data, 0, 2), "Level, partial 3 of 64");
    assert_eq!(
        cell_readout(&view, &values, 0, 2).as_deref(),
        Some("Level, partial 3 of 64, 0.75")
    );
    assert_eq!(grid_text(&view, &values), "Level: Values set on 64 of 64 partials.");
    assert_eq!(
        showing(&values, 16, 0).as_deref(),
        Some("Showing partials 17 to 32 of 64")
    );
    assert_eq!(bar_words(&values, 16), "Partials 17 to 32 of 64");
    assert_eq!(bar_name("Levels", values.data.unit), "Levels partials");
    values.first = 64;
    assert_eq!(showing(&values, 16, 0).as_deref(), Some("No partials in view"));
    let (_, few) = cells(LaneForm::Gates, 2);
    assert_eq!(lane_summary(LaneForm::Gates, &few, 0), "Partials on: 1, 2 of 2");
    let (_, many) = cells(LaneForm::Gates, 12);
    assert_eq!(lane_summary(LaneForm::Gates, &many, 0), "12 of 12 partials on");
}
