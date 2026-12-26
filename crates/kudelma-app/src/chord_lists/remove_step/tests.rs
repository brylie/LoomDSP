//! Remove step in a chord cell's menu, through the app and its window.

use super::super::add_step::tests::{B_FLAT_MINOR, grid, plus, state, window};
use super::*;
use crate::Message;
use crate::a11y::tree::tile_id;
use crate::ui_test::Ui;
use accesskit::Action;
use kudelma_ui_core::{Key, Modifiers, UiId};

/// Four chords: B flat minor, F 7, C major, and G major past the end of a
/// row of three steps.
const FOUR: &str = r#"0: Chord(root: Name("Bb"), shape: "minor"), 1: Chord(root: Name("F"), shape: "7"),
    2: Chord(root: Name("C"), shape: "major"), 3: Chord(root: Name("G"), shape: "major")"#;

/// The UI ID of the cell of step `step`.
fn cell(step: u64) -> UiId {
    let lane = tile_id(1).with("grid").with("chords").with("lane").with(0u64);
    lane.with(step)
}

/// The names in the first `steps` cells of the row, as they are written.
fn names(ui: &Ui, steps: usize) -> Vec<Option<String>> {
    (0..steps).map(|step| state(ui, step).1).collect()
}

/// `names` as [`names`] gives them.
fn written(names: &[&str]) -> Vec<Option<String>> {
    names.iter().map(|&name| Some(name.to_owned())).collect()
}

/// The menu's first item takes the step out: the later chords move up, the
/// one past the end too, so "+" brings it back. It says which step went,
/// and one undo takes it all back.
#[test]
fn remove_step_moves_the_later_chords_up_in_one_undo_step() {
    let mut ui = window(3, FOUR);
    ui.a11y_action(&cell(1), Action::ShowContextMenu);
    let menu = ui.app().menu_model().expect("the cell's menu");
    assert_eq!(menu.items[0].label, REMOVE_STEP);
    ui.send(menu.items[0].message.clone().expect("it acts"));
    let _ = ui.redraw();
    assert!(ui.app().overlays.tile_menu().is_none(), "the menu closed");
    assert_eq!(state(&ui, 0).0, 2);
    assert_eq!(names(&ui, 3), written(&["Bbm", "C", "G"]));
    assert_eq!(ui.app().alerts.status(), "Step 2 removed");
    let current = ui.app().session.grid_cell(1, grid()).unwrap();
    assert_eq!(current.step, 1, "the cell that took its place");
    assert_eq!(ui.app().session.edits.history.len(), 1);
    ui.send(Message::Undo);
    assert_eq!(state(&ui, 0).0, 3);
    assert_eq!(names(&ui, 4), written(&["Bbm", "F7", "C", "G"]));
    ui.send(Message::Redo);
    ui.a11y_action(&plus(), Action::Click);
    assert_eq!(state(&ui, 2), (3, Some("G".to_owned())), "the next chord is back");
}

/// Out of the last step, the current cell is the new last one.
#[test]
fn removing_the_last_step_selects_the_one_before() {
    let mut ui = window(3, FOUR);
    ui.app_mut().remove_chord_step(1, grid(), 2);
    assert_eq!(state(&ui, 0).0, 2);
    assert_eq!(ui.app().session.grid_cell(1, grid()).unwrap().step, 1);
}

/// A row of one step keeps it: the item is off and says why.
#[test]
fn the_only_step_cannot_be_removed() {
    let mut ui = window(1, B_FLAT_MINOR);
    ui.a11y_action(&cell(0), Action::ShowContextMenu);
    let menu = ui.app().menu_model().expect("the cell's menu");
    assert_eq!(menu.items[0].label, REMOVE_STEP);
    assert!(menu.items[0].message.is_none());
    assert_eq!(menu.items[0].description.as_deref(), Some(ONLY_STEP));
    ui.app_mut().remove_chord_step(1, grid(), 0);
    assert_eq!(state(&ui, 0), (1, Some("Bbm".to_owned())));
    assert_eq!(ui.app().session.edits.history.len(), 0);
}

/// By keys: the menu key on a cell opens its menu on Remove step, Enter
/// picks it, and the keys are on a cell again.
#[test]
fn the_keys_remove_a_step() {
    let mut ui = window(3, FOUR);
    ui.a11y_action(&cell(2), Action::Focus);
    ui.tap(Key::ContextMenu, Modifiers::NONE);
    let _ = ui.redraw();
    ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(state(&ui, 0).0, 2);
    assert_eq!(names(&ui, 2), written(&["Bbm", "F7"]));
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&cell(1)));
}

/// Moves the pointer to the middle of the node `id`.
fn hover(ui: &mut Ui, id: &UiId) {
    let at = ui.a11y_tree().node_by_id(id).bounds().expect("it has a place");
    let middle = |a: f64, b: f64| ((a + b) / 2.0) as f32;
    ui.move_to(kudelma_ui_core::Point::new(middle(at.x0, at.x1), middle(at.y0, at.y1)));
    let _ = ui.redraw();
}

/// The status line says how to take a chord out over its cell, and how to
/// add one over the "+".
#[test]
fn the_status_line_says_how_to_add_and_remove() {
    let mut ui = window(3, FOUR);
    hover(&mut ui, &cell(1));
    assert_eq!(ui.app().alerts.status(), "Click to select. Right-click to remove.");
    hover(&mut ui, &plus());
    assert_eq!(ui.app().alerts.status(), "Click to add a chord.");
}
