//! The first chord of a Chord Sequencer the player adds.

use super::super::add_step::tests::{state, window};
use super::*;
use crate::ui_test::Ui;

/// A Chord Sequencer the player adds has C major in its first step and
/// nothing after it, in the add's own undo step.
#[test]
fn a_new_chord_sequencer_starts_with_c_major() {
    let mut ui = Ui::with_app(crate::tests::app_with_text("Patch(version: 1, modules: [])"));
    let place = kudelma_ui_core::Point::new(0.0, 0.0);
    ui.app_mut().add_module(&note::CHORD_SEQUENCER, place);
    let app = ui.app();
    let graph = app.session.controller.graph();
    let mut added = graph
        .nodes()
        .filter(|(_, node)| node.descriptor.id == note::CHORD_SEQUENCER.id);
    let (_, node) = added.next().expect("it is added");
    let Some(SlotData::Pattern(pattern)) = node.data(CHORDS.index()) else {
        panic!("its row is written");
    };
    let first = pattern.chord(0, 0).and_then(|entry| entry.chord()).expect("a chord");
    assert_eq!(chord_words::cell_lines(&first), Some(("C".to_owned(), String::new())));
    assert!((1..Pattern::MAX_STEPS).all(|step| pattern.chord(0, step).is_none()));
    assert_eq!(app.session.edits.history.len(), 1);
}

/// A file whose Chord Sequencer has an empty row opens with it empty, as it
/// sounded when it was saved.
#[test]
fn an_empty_row_in_a_file_stays_empty() {
    let ui = window(4, "");
    assert!((0..4).all(|step| state(&ui, step).1.is_none()));
}
