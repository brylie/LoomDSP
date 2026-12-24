//! Tests for app lists: a step grid's attribute picker picks by the keys,
//! the pointer, and a screen reader, in learn mode too, and its choice is
//! view state that Undo leaves and New resets (panel-widgets.md, App list,
//! and Step grid, Step attributes).

use crate::Message;
use crate::ui_test::Ui;
use accesskit::{Action, Role};
use kudelma_canvas::GridAttribute;
use kudelma_modules::test_modules::SEQUENCE;
use kudelma_ui_core::{Key, Modifiers, UiId};

/// The widget index of `test.sequence`'s step grid on its pattern slot.
fn pattern_grid() -> usize {
    let widgets = SEQUENCE.panel.widgets;
    widgets.iter().position(|w| w.data_slot() == Some("pattern")).unwrap()
}

/// The UI ID of the attribute picker above the pattern grid, on module 1.
fn picker() -> UiId {
    crate::a11y::tree::tile_id(1).with("show").with("pattern")
}

/// The UI ID of the pattern grid on module 1.
fn grid() -> UiId {
    crate::a11y::tree::tile_id(1).with("grid").with("pattern")
}

/// A window on one `test.sequence`, module 1, at 100% zoom with its tile
/// in view.
fn sequence() -> Ui {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.sequence@1")])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// What the pattern grid shows now.
fn shown(ui: &Ui) -> GridAttribute {
    ui.app().session.data_widgets.shown(1, pattern_grid())
}

/// The picker is a combo box named Show whose value is the choice. A
/// screen reader's Increment picks the next attribute, and the grid shows
/// it.
#[test]
fn a_screen_reader_picks_an_attribute() {
    let mut ui = sequence();
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&picker());
    assert_eq!(node.role(), Role::ComboBox);
    assert_eq!(node.name(), Some("Show"));
    assert_eq!(node.value(), Some("Value"));
    ui.a11y_action(&picker(), Action::Increment);
    let _ = ui.redraw();
    assert_eq!(shown(&ui), GridAttribute::Chance);
    assert_eq!(ui.a11y_tree().node_by_id(&picker()).value(), Some("Chance"));
}

/// A pick is no edit: Undo leaves the choice and undoes nothing, and the
/// patch is not changed.
#[test]
fn undo_leaves_the_choice() {
    let mut ui = sequence();
    let steps = |ui: &Ui| ui.app().session.edits.history.len();
    let before = steps(&ui);
    ui.a11y_action(&picker(), Action::Increment);
    assert_eq!(shown(&ui), GridAttribute::Chance);
    assert_eq!(steps(&ui), before, "no undo step");
    assert!(!ui.app().unsaved(), "the patch is not changed");
    ui.send(Message::Undo);
    assert_eq!(shown(&ui), GridAttribute::Chance);
}

/// New starts every grid at Value.
#[test]
fn new_resets_the_choice() {
    let mut ui = sequence();
    ui.a11y_action(&picker(), Action::Increment);
    assert_eq!(shown(&ui), GridAttribute::Chance);
    ui.send(Message::File(crate::FileAction::New));
    assert_eq!(shown(&ui), GridAttribute::Value);
}

/// The picker is a Tab stop before its grid.
#[test]
fn tab_goes_from_the_picker_to_the_grid() {
    let mut ui = sequence();
    ui.a11y_action(&picker(), Action::Focus);
    let _ = ui.redraw();
    let focused = |ui: &mut Ui| ui.a11y_tree().focused().ui_id().cloned();
    assert_eq!(focused(&mut ui), Some(picker()));
    ui.tap(Key::Tab, Modifiers::NONE);
    let _ = ui.redraw();
    let now = focused(&mut ui).expect("a focus");
    assert!(now.is_under(&grid()) || now == grid(), "{now}");
}

/// The picker's list keys are a select list's (panel-widgets.md, Select
/// list, Keyboard): Enter opens it, Escape closes it with no change, and
/// the focus stays on the picker; Alt with Down opens it too, with no
/// change, as the WAI-ARIA select-only combobox pattern gives it.
#[test]
fn enter_opens_the_picker_and_escape_closes_it_on_the_picker() {
    let mut ui = sequence();
    ui.a11y_action(&picker(), Action::Focus);
    let _ = ui.redraw();
    let expanded = |ui: &mut Ui| ui.a11y_tree().node_by_id(&picker()).expanded();
    assert_eq!(expanded(&mut ui), Some(false));
    ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(expanded(&mut ui), Some(true), "Enter opens");
    ui.tap(Key::Escape, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(expanded(&mut ui), Some(false), "Escape closes");
    assert_eq!(shown(&ui), GridAttribute::Value, "with no change");
    assert_eq!(ui.a11y_tree().focused().ui_id().cloned(), Some(picker()));
    ui.tap(Key::Down, Modifiers::ALT);
    let _ = ui.redraw();
    assert_eq!(expanded(&mut ui), Some(true), "Alt and Down open");
    assert_eq!(shown(&ui), GridAttribute::Value, "with no change");
    assert_eq!(ui.a11y_tree().focused().ui_id().cloned(), Some(picker()));
}

/// In MIDI learn mode the picker picks as usual and arms nothing, by the
/// keys and by a screen reader.
#[test]
fn learn_mode_picks_and_arms_nothing() {
    let mut ui = sequence();
    ui.a11y_action(&picker(), Action::Focus);
    ui.send(Message::Learn(crate::learn::Message::Toggle));
    let _ = ui.redraw();
    ui.tap(Key::Down, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(shown(&ui), GridAttribute::Chance);
    ui.a11y_action(&picker(), Action::Increment);
    assert_eq!(shown(&ui), GridAttribute::Repeat);
    ui.tap(Key::Space, Modifiers::NONE);
    let _ = ui.redraw();
    assert!(ui.app().session.learn.armed().is_none(), "nothing is armed");
}

/// A double-click on the picker resets it to Value.
#[test]
fn a_double_click_resets_the_picker() {
    let mut ui = sequence();
    ui.a11y_action(&picker(), Action::Increment);
    ui.a11y_action(&picker(), Action::Increment);
    assert_eq!(shown(&ui), GridAttribute::Repeat);
    let index = SEQUENCE
        .panel
        .widgets
        .iter()
        .position(|w| w.shows_grid() == Some("pattern"))
        .unwrap();
    let rect = ui.app().session.scene.module(1).unwrap().widget_bounds(index).unwrap();
    let at = ui.canvas().to_window(rect.center());
    let _ = ui.move_to(at);
    for _ in 0..2 {
        let _ = ui.press();
        let _ = ui.release();
    }
    let _ = ui.tap(Key::Escape, Modifiers::NONE);
    assert_eq!(shown(&ui), GridAttribute::Value);
}
