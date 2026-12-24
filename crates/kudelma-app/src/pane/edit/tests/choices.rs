//! The lists of a widget in the inspector: what it is shown as, and its
//! controller slot.

use super::*;
use crate::inspector::Inspector;
use crate::pane::edit::choices::ChoiceRow;
use crate::pane::edit::inspect::{ItemRow, ItemRows, Row};
use crate::pane::edit::menu::Command;
use crate::ui_test::announced::Listener;
use kudelma_patch::ModulePath;

/// The rows the inspector shows.
fn rows(ui: &Ui) -> ItemRows {
    match ui.app().inspector_model() {
        Inspector::PanelItem(rows) => rows,
        other => panic!("no item: {other:?}"),
    }
}

/// The list of `row`.
fn list(ui: &Ui, row: Row) -> ChoiceRow {
    let mut rows = rows(ui).rows.into_iter();
    let found = rows.find_map(|item| match item {
        ItemRow::Choice(list) if list.row == row => Some(list),
        _ => None,
    });
    found.expect("the list")
}

/// The choice that the list of `row` shows.
fn chosen(ui: &Ui, row: Row) -> String {
    let list = list(ui, row);
    list.options[list.chosen.expect("a choice")].clone()
}

/// The UI ID of the list of `row`.
fn list_id(ui: &Ui, row: Row) -> UiId {
    rows(ui).row_id(row)
}

/// What a screen reader reads as the value of the list of `row`.
fn value(ui: &mut Ui, row: Row) -> Option<String> {
    let id = list_id(ui, row);
    let tree = ui.a11y_tree();
    tree.node_by_id(&id).value().map(str::to_string)
}

/// Goes by the menu to the list of controller slots of the item `said`.
fn go_to_slot(ui: &mut Ui, said: &str) {
    menus::menu_of(ui, said);
    ui.click_text("Controller slot…");
    let _ = ui.redraw();
}

/// The panel's slots, by the name of the item.
fn slots(ui: &Ui) -> Vec<(String, i64)> {
    let panel = ui.app().session.hierarchy.panel_at(&ModulePath::root());
    let widgets = panel.map(|panel| panel.widgets.clone()).unwrap_or_default();
    let slot = |widget: kudelma_patch::PanelWidget| Some((widget.bind, widget.slot?));
    widgets.into_iter().filter_map(slot).collect()
}

/// Show as is a list of what the menu offers. A choice by the keys is one
/// step, says so, and leaves the keys in the list. Escape on the closed list
/// goes to the item.
#[test]
fn show_as_is_a_list_too() {
    let mut ui = arranged();
    pick(&mut ui, "Cutoff, knob");
    let has = list(&ui, Row::ShowAs);
    assert_eq!(has.options, ["Knob", "Fader", "Horizontal fader", "Number"]);
    assert_eq!(value(&mut ui, Row::ShowAs).as_deref(), Some("Knob"));
    // A scope has two. A button has one, so no list.
    pick(&mut ui, "Wave, scope");
    assert_eq!(list(&ui, Row::ShowAs).options, ["Meter", "Scope"]);
    pick(&mut ui, "Gate, button");
    assert!(rows(&ui).rows.iter().all(|row| row.row() != Row::ShowAs));
    let before = steps(&ui);
    tab_to(&mut ui, "Resonance, knob");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    let id = list_id(&ui, Row::ShowAs);
    assert_eq!(ui.runtime().focused(), Some(&id));
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    // Escape closes the open list, with no choice, and stays.
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!((ui.runtime().focused(), steps(&ui)), (Some(&id), before));
    let mut reader = Listener::starts(&mut ui);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    tap(&mut ui, Key::Down, Modifiers::NONE);
    let _ = reader.hears(&mut ui);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(reader.hears(&mut ui), ["Resonance is now a fader."]);
    assert_eq!(
        (steps(&ui), step_name(&ui)),
        (before + 1, "show Resonance as fader".to_string())
    );
    assert_eq!(value(&mut ui, Row::ShowAs).as_deref(), Some("Fader"));
    assert_eq!(ui.runtime().focused(), Some(&id), "the keys stay in the list");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Resonance, fader");
    assert_eq!(selected(&ui), ["Resonance, fader"]);
}

/// A widget is fixed to a controller slot by its list. A slot that another
/// widget has names it, and moves, in one step that says so.
#[test]
fn a_controller_slot_is_picked() {
    let mut ui = arranged();
    let before = steps(&ui);
    go_to_slot(&mut ui, "Resonance, knob");
    let id = list_id(&ui, Row::Slot);
    assert_eq!(ui.runtime().focused(), Some(&id));
    assert_eq!(selected(&ui), ["Resonance, knob"]);
    let has = list(&ui, Row::Slot);
    let names: Vec<String> = (0..=16)
        .map(|slot| if slot == 0 { "Auto".into() } else { slot.to_string() })
        .collect();
    assert_eq!((has.options, has.chosen), (names, Some(0)));
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    for _ in 0..3 {
        tap(&mut ui, Key::Down, Modifiers::NONE);
    }
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(slots(&ui), [("Resonance".to_string(), 3)]);
    assert_eq!(
        (steps(&ui), step_name(&ui)),
        (before + 1, "change controller slot of Resonance".to_string())
    );
    assert_eq!(value(&mut ui, Row::Slot).as_deref(), Some("3"));
    assert_eq!(ui.runtime().focused(), Some(&id));
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Resonance, knob");

    pick(&mut ui, "Cutoff, knob");
    assert_eq!(list(&ui, Row::Slot).options[3], "3 (Resonance)");
    ui.send(Message::PanelEdit(crate::pane::edit::Message::Chose(Row::Slot, 3)));
    assert_eq!(slots(&ui), [("Cutoff".to_string(), 3)]);
    assert_eq!(status(&ui), "Slot 3 moved from Resonance to Cutoff.");
    assert_eq!(steps(&ui), before + 2);
    // The same choice is no step.
    ui.send(Message::PanelEdit(crate::pane::edit::Message::Chose(Row::Slot, 3)));
    assert_eq!(steps(&ui), before + 2);
    pick(&mut ui, "Resonance, knob");
    assert_eq!(chosen(&ui, Row::Slot), "Auto");
    ui.send(Message::Undo);
    assert_eq!(slots(&ui), [("Resonance".to_string(), 3)], "in one step");
    ui.send(Message::PanelEdit(crate::pane::edit::Message::Chose(Row::Slot, 0)));
    assert!(slots(&ui).is_empty());
}

/// In the smallest window the list of slots scrolls, by the wheel and by the
/// arrows, and the last slot can be picked by both.
#[test]
fn the_last_slot_is_reached_in_the_smallest_window() {
    let min = crate::style::WINDOW_MIN;
    for wheel in [true, false] {
        let mut ui = arranged();
        ui.resize(min.width, min.height);
        let _ = ui.redraw();
        go_to_slot(&mut ui, "Resonance, knob");
        tap(&mut ui, Key::Enter, Modifiers::NONE);
        // An option in view is where a click reaches it.
        let shows = |ui: &mut Ui, text: &str| {
            let place = ui.text(text);
            place.is_some_and(|place| place.y >= 0.0 && place.y + place.height <= min.height)
        };
        assert!(shows(&mut ui, "1"), "the list opens at what is chosen");
        if wheel {
            let at = ui.text("1").expect("the first slot").center();
            ui.move_to(at);
            for _ in 0..20 {
                let down = kudelma_ui_core::ScrollDelta::Lines { x: 0.0, y: -3.0 };
                ui.step(
                    &[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Scrolled(
                        down,
                    ))],
                );
            }
            let last = ui.text("16").expect("the last slot").center();
            assert!(shows(&mut ui, "16"));
            click(&mut ui, last);
        } else {
            for _ in 0..16 {
                tap(&mut ui, Key::Down, Modifiers::NONE);
            }
            assert!(shows(&mut ui, "16"));
            tap(&mut ui, Key::Enter, Modifiers::NONE);
        }
        assert_eq!(slots(&ui), [("Resonance".to_string(), 16)], "wheel: {wheel}");
    }
}

/// A controller slot and another widget make an automatic panel a designed
/// one, and say so. Reset takes them away.
#[test]
fn a_choice_is_the_panels() {
    for (row, index, says) in [(Row::Slot, 2, ""), (Row::ShowAs, 1, "Cutoff is now a fader. ")] {
        let mut ui = derived();
        let designed = |ui: &Ui| ui.app().session.hierarchy.panel_at(&ModulePath::root()).is_some();
        pick(&mut ui, "Cutoff, knob");
        ui.send(Message::PanelEdit(crate::pane::edit::Message::Chose(row, 0)));
        assert!(!designed(&ui), "{row:?}: what it has already");
        ui.send(Message::PanelEdit(crate::pane::edit::Message::Chose(row, index)));
        assert!(designed(&ui), "{row:?}");
        assert_eq!(status(&ui), format!("{says}Panel is now arranged by hand."));
        ui.send(Message::PanelEdit(crate::pane::edit::Message::Command(Command::Reset)));
        let _ = ui.redraw();
        assert!(!designed(&ui));
        assert_eq!(list(&ui, row).chosen, Some(0));
    }
}

/// A choice takes what is typed in another row first, as a step of its own,
/// and then acts on the item as it is called now.
#[test]
fn a_choice_takes_what_is_typed_first() {
    let mut ui = arranged();
    pick(&mut ui, "Cutoff, knob");
    let before = steps(&ui);
    let id = list_id(&ui, Row::Name);
    let at = ui.field(&id);
    click(&mut ui, at);
    ui.tap(Key::Character('a'), Modifiers::platform_shortcut());
    ui.typewrite("Tone");
    ui.send(Message::PanelEdit(crate::pane::edit::Message::Chose(Row::Slot, 5)));
    assert_eq!(slots(&ui), [("Tone".to_string(), 5)]);
    assert_eq!(steps(&ui), before + 2);
    assert_eq!(step_name(&ui), "change controller slot of Tone");
}

/// Only a control on the front panel that MIDI can be learned to has a
/// controller slot: a display has none, and neither has any widget inside.
#[test]
fn what_has_no_controller_slot() {
    let mut ui = arranged();
    let has = |ui: &Ui| rows(ui).rows.iter().any(|row| row.row() == Row::Slot);
    pick(&mut ui, "Wave, scope");
    assert!(!has(&ui));
    menus::menu_of(&mut ui, "Wave, scope");
    assert!(!menus::names(&mut ui).iter().any(|name| name.starts_with("Controller")));
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    crate::pane::tests::go_inside(&mut ui, 1);
    turn_on(&mut ui);
    let first = said(&ui)[0].clone();
    pick(&mut ui, &first);
    assert!(!has(&ui), "{first}");
}

/// Caption… in the menu goes to the caption, with its text selected.
#[test]
fn the_menu_goes_to_the_caption() {
    let mut ui = arranged();
    menus::menu_of(&mut ui, "Cutoff, knob");
    ui.click_text("Caption…");
    let _ = ui.redraw();
    assert_eq!(ui.focused_field(), Some(list_id(&ui, Row::Caption)));
    ui.typewrite("Bright");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Bright, knob");
}

/// A screen reader steps through a list, as it does any other.
#[test]
fn a_screen_reader_steps_the_lists() {
    let mut ui = arranged();
    pick(&mut ui, "Cutoff, knob");
    let id = list_id(&ui, Row::Slot);
    ui.a11y_action(&id, Action::Increment);
    ui.a11y_action(&id, Action::Increment);
    assert_eq!(slots(&ui), [("Cutoff".to_string(), 2)]);
    ui.a11y_action(&id, Action::Decrement);
    assert_eq!(value(&mut ui, Row::Slot).as_deref(), Some("1"));
}
