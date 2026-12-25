//! What a screen reader and the keys meet on a step grid in an attribute
//! view: each cell is its attribute, says it in words with its gate, and
//! changes it as the keys do (panel-widgets.md, Step grid, Step
//! attributes).

use super::grid::{BOTH, CHORD, GATE, cell, grid, sequence, step};
use crate::Message;
use crate::canvas::access::CHORDS_HAVE_NO_ATTRIBUTES;
use crate::ui_test::Ui;
use accesskit::{Action, Role, Toggled};
use kudelma_canvas::GridAttribute;
use kudelma_core::{Pattern, Step};
use kudelma_modules::test_modules;
use kudelma_ui_core::{Key, Modifiers};

/// A pattern with the gate lane's first step off, at a chance of 0.5 and
/// a repeat of 2, and the both lane's third step on.
fn marked() -> Pattern {
    let off = Step {
        chance: 0.5,
        repeat: 2,
        ..Step::DEFAULT
    };
    let on = Step {
        on: true,
        value: 0.75,
        ..Step::DEFAULT
    };
    Pattern::empty()
        .with_step(GATE, 0, off)
        .and_then(|p| p.with_step(BOTH, 2, on))
        .unwrap()
}

/// The widget index of the pattern grid.
fn pattern_grid() -> usize {
    let widgets = test_modules::SEQUENCE.panel.widgets;
    widgets.iter().position(|w| w.data_slot() == Some("pattern")).unwrap()
}

/// Makes the pattern grid on module 1 show `attribute`, as its picker
/// does.
fn show(ui: &mut Ui, attribute: GridAttribute) {
    let picker = test_modules::SEQUENCE
        .panel
        .widgets
        .iter()
        .position(|w| w.shows_grid() == Some("pattern"))
        .unwrap();
    ui.app_mut().pick_app_list(1, picker, attribute.index(), 0);
    assert_eq!(ui.app().session.data_widgets.shown(1, pattern_grid()), attribute);
    let _ = ui.redraw();
}

/// Each view makes a cell its attribute: a chance a slider from 0 to 1, a
/// repeat a slider from 1 to 4, an accent a switch, each saying its words
/// and ", gate off" for an off gate. A chord lane keeps its chords and says
/// it has no attributes.
#[test]
fn a_cell_is_the_attribute_its_grid_shows() {
    let mut ui = sequence(marked());
    show(&mut ui, GridAttribute::Chance);
    let tree = ui.a11y_tree();
    let chance = tree.node_by_id(&cell(GATE, 0));
    assert_eq!(chance.role(), Role::Slider);
    assert_eq!(chance.number(), Some(0.5));
    assert_eq!(chance.range(), Some((0.0, 1.0)));
    assert_eq!(chance.description(), Some("chance 50%, gate off"));
    assert_eq!(
        tree.node_by_id(&cell(BOTH, 2)).description(),
        Some("chance 100%"),
        "an on gate says no gate"
    );
    let chords = tree.node_by_id(&grid("pattern").with("lane").with(CHORD as u64));
    assert!(
        chords
            .description()
            .is_some_and(|said| said.ends_with(CHORDS_HAVE_NO_ATTRIBUTES))
    );
    assert_eq!(
        tree.node_by_id(&cell(CHORD, 0)).role(),
        Role::TextInput,
        "a chord stays"
    );

    show(&mut ui, GridAttribute::Repeat);
    let tree = ui.a11y_tree();
    let repeat = tree.node_by_id(&cell(GATE, 0));
    assert_eq!(repeat.number(), Some(2.0));
    assert_eq!(repeat.range(), Some((1.0, 4.0)));
    assert_eq!(repeat.numeric_step(), Some(1.0));
    assert_eq!(repeat.description(), Some("repeat 2 times, gate off"));
    assert_eq!(
        tree.node_by_id(&cell(GATE, 1)).description(),
        Some("repeat 1 time, gate off")
    );

    show(&mut ui, GridAttribute::Accent);
    let tree = ui.a11y_tree();
    let accent = tree.node_by_id(&cell(GATE, 0));
    assert_eq!(accent.role(), Role::Switch);
    assert_eq!(accent.toggled(), Some(Toggled::False));
    assert_eq!(accent.description(), Some("accent off, gate off"));

    show(&mut ui, GridAttribute::Value);
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&cell(GATE, 0)).description(), None, "the Value view");
    let chords = tree.node_by_id(&grid("pattern").with("lane").with(CHORD as u64));
    assert!(
        !chords
            .description()
            .is_some_and(|said| said.contains(CHORDS_HAVE_NO_ATTRIBUTES))
    );
}

/// A screen reader's actions change the shown attribute and leave the
/// rest of the step: Increment moves a chance 1% and a repeat one stop,
/// SetValue takes a repeat as its number, and Click flips an accent.
#[test]
fn a_screen_reader_edits_the_shown_attribute() {
    let mut ui = sequence(marked());
    show(&mut ui, GridAttribute::Chance);
    ui.a11y_action(&cell(GATE, 0), Action::Increment);
    assert_eq!(step(&ui, GATE, 0).chance, 0.51);
    ui.a11y_set_value(&cell(GATE, 0), 0.25);
    assert_eq!(step(&ui, GATE, 0).chance, 0.25);
    assert!(!step(&ui, GATE, 0).on, "the gate stays");

    show(&mut ui, GridAttribute::Repeat);
    ui.a11y_set_value(&cell(GATE, 0), 3.0);
    assert_eq!(step(&ui, GATE, 0).repeat, 3);
    ui.a11y_action(&cell(GATE, 0), Action::Increment);
    assert_eq!(step(&ui, GATE, 0).repeat, 4);
    let steps = ui.app().session.edits.history.len();
    ui.a11y_action(&cell(GATE, 0), Action::Increment);
    assert_eq!(step(&ui, GATE, 0).repeat, 4, "4 is the most");
    assert_eq!(ui.app().session.edits.history.len(), steps, "no step at the end");

    show(&mut ui, GridAttribute::Accent);
    ui.a11y_action(&cell(GATE, 0), Action::Click);
    assert!(step(&ui, GATE, 0).accent);
    assert!(!step(&ui, GATE, 0).on, "the gate stays");
    assert_eq!(step(&ui, GATE, 0).repeat, 4, "the repeat stays");
}

/// In the Repeat view a grabbed cell moves by whole stops: Up and Down one
/// stop, Page Up to 4 and Page Down to 1, as do Ctrl+Up and Ctrl+Down
/// (Cmd on a Mac), and the grab says those keys.
#[test]
fn the_keys_move_a_repeat_by_whole_stops() {
    let mut ui = sequence(marked());
    show(&mut ui, GridAttribute::Repeat);
    ui.a11y_action(&cell(GATE, 0), Action::Focus);
    let _ = ui.redraw();
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(
        ui.app().alerts.status(),
        crate::canvas::access::grab_words(GridAttribute::Repeat)
    );
    let mut key = |key: Key, modifiers: Modifiers| {
        let _ = ui.tap(key, modifiers);
        let _ = ui.redraw();
        step(&ui, GATE, 0).repeat
    };
    let (plain, command) = (Modifiers::NONE, Modifiers::platform_shortcut());
    assert_eq!(key(Key::Up, plain), 3);
    assert_eq!(key(Key::PageDown, plain), 1);
    assert_eq!(key(Key::Down, plain), 1, "1 is the least");
    assert_eq!(key(Key::PageUp, plain), 4);
    assert_eq!(key(Key::Down, command), 1, "as Page Down");
    assert_eq!(key(Key::Up, command), 4, "as Page Up");
}

/// The cell menu's reset brings back the shown attribute alone.
#[test]
fn the_menu_resets_the_shown_attribute() {
    let mut ui = sequence(marked());
    show(&mut ui, GridAttribute::Chance);
    ui.send(Message::GridReset {
        tile: 1,
        widget: pattern_grid(),
        lane: GATE,
        step: Some(0),
    });
    assert_eq!(step(&ui, GATE, 0).chance, 1.0);
    assert_eq!(step(&ui, GATE, 0).repeat, 2, "the repeat stays");
}

/// A cell's menu follows the shown attribute: in the Chance and Repeat
/// views a gate cell has Set value… first, and in the Accent view a cell
/// has its reset alone.
#[test]
fn a_cell_s_menu_follows_the_shown_attribute() {
    let mut ui = sequence(marked());
    let first = |ui: &mut Ui, attribute| {
        show(ui, attribute);
        ui.a11y_action(&cell(GATE, 0), Action::ShowContextMenu);
        let label = ui.app().menu_model().expect("the tile menu").items[0].label.clone();
        ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![1])));
        label
    };
    assert_eq!(first(&mut ui, GridAttribute::Chance), crate::menus::SET_CELL);
    assert_eq!(first(&mut ui, GridAttribute::Repeat), crate::menus::SET_CELL);
    assert_eq!(first(&mut ui, GridAttribute::Accent), crate::menus::RESET_CELL);
    assert_eq!(first(&mut ui, GridAttribute::Value), crate::menus::RESET_CELL);
}

/// Tab from a grabbed cell in the Repeat view gives the line back: the
/// repeat's grab words do not stay once the keys have left the grid.
#[test]
fn tab_from_a_repeat_grab_uncovers_the_line() {
    let mut ui = sequence(marked());
    show(&mut ui, GridAttribute::Repeat);
    ui.a11y_action(&cell(GATE, 0), Action::Focus);
    let _ = ui.redraw();
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let grabbed = crate::canvas::access::grab_words(GridAttribute::Repeat);
    assert_eq!(ui.app().alerts.status(), grabbed);
    let _ = ui.tap(Key::Tab, Modifiers::NONE);
    let _ = ui.redraw();
    assert_ne!(ui.app().alerts.status(), grabbed, "the grab words go");
}
