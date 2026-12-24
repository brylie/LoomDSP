//! In Edit no input of the pane changes a value.

use super::*;
use crate::ui_test::Input;
use kudelma_ui_core::{PointerEvent, ScrollDelta};

/// Every widget of the test modules on the front panel, in Edit.
fn every_kind() -> Ui {
    let path = crate::ui_test::example_path("../../examples/dev/test-widgets.ron");
    let mut app = crate::App::new(crate::Args {
        patch: Some(path),
        test_modules: true,
        ..crate::tests::app_args()
    });
    let modules: Vec<(u32, usize)> = (app.session.controller.graph().nodes())
        .flat_map(|(id, node)| (0..node.descriptor.params.len()).map(move |index| (id.0, index)))
        .collect();
    for (module, index) in modules {
        app.expose(module, index);
    }
    let mut ui = Ui::with_app(app);
    ui.resize(1800.0, 1200.0);
    let _ = ui.redraw();
    toggle(&mut ui);
    turn_on(&mut ui);
    ui
}

/// The values of every parameter in the patch.
fn values(ui: &Ui) -> Vec<(u32, Vec<f32>)> {
    let graph = ui.app().session.controller.graph();
    graph.nodes().map(|(id, node)| (id.0, node.params.to_vec())).collect()
}

/// The test parts the checks of every item are spread over, so the test
/// runner runs them on several cores.
const PARTS: usize = 6;

/// The test parts the key checks are spread over: each item takes nine
/// keys, each with a frame, so they need more parts than the pointer.
const KEY_PARTS: usize = 12;

/// True for the item at `index` in part `part` of `parts`: its index
/// leaves `part` over when divided by `parts`.
fn in_part(index: usize, part: usize, parts: usize) -> bool {
    index % parts == part
}

/// No pointer input on a control of part `part` of [`PARTS`] ([`in_part`]) changes its
/// value, for every kind: a click, a double-click, a drag, a held press, the
/// wheel, and a right-click.
fn pointer_changes_no_value(part: usize) {
    let mut ui = every_kind();
    let before = values(&ui);
    let names = said(&ui);
    assert!(names.len() > 20, "{names:?}");
    let kinds: std::collections::BTreeSet<_> = names.iter().filter_map(|name| name.rsplit_once(", ")).collect();
    let kinds: std::collections::BTreeSet<_> = kinds.into_iter().map(|(_, kind)| kind).collect();
    for kind in ["knob", "fader", "toggle", "button", "select list"] {
        assert!(kinds.contains(kind), "{kind}: {kinds:?}");
    }
    for (_, name) in names
        .into_iter()
        .enumerate()
        .filter(|(index, _)| in_part(*index, part, PARTS))
    {
        let at = place(&mut ui, &name).center();
        if !ui.pane().expect("the pane").bounds.contains(at) {
            pick_scrolled(&mut ui, &name);
            continue;
        }
        // The first click scrolls an item that shows in part into view.
        click(&mut ui, at);
        let at = place(&mut ui, &name).center();
        for _ in 0..3 {
            click(&mut ui, at);
        }
        ui.move_to(at);
        ui.press();
        ui.wait(std::time::Duration::from_secs(1));
        let _ = ui.redraw();
        assert_eq!(values(&ui), before, "{name} held down");
        ui.release();
        let _ = ui.step(&[
            Input::pointer(PointerEvent::Pressed(kudelma_ui_core::PointerButton::Right)),
            Input::pointer(PointerEvent::Released(kudelma_ui_core::PointerButton::Right)),
        ]);
        let _ = ui.redraw();
        assert!(ui.app().overlays.pane_menu().is_some(), "{name}: its menu");
        tap(&mut ui, Key::Escape, Modifiers::NONE);
        // The wheel, last: it scrolls the panel.
        let down = ScrollDelta::Lines { x: 0.0, y: -1.0 };
        let _ = ui.step(&[Input::pointer(PointerEvent::Scrolled(down))]);
        let _ = ui.redraw();
        assert_eq!(values(&ui), before, "{name}");
    }
}

/// [`pointer_changes_no_value`] in parts, and a drag.
mod the_pointer_changes_no_value {
    use super::*;

    const _: () = assert!(PARTS == 6, "one test per part");

    /// The first part of the items.
    #[test]
    fn part_1() {
        pointer_changes_no_value(0);
    }

    /// The second part of the items.
    #[test]
    fn part_2() {
        pointer_changes_no_value(1);
    }

    /// The third part of the items.
    #[test]
    fn part_3() {
        pointer_changes_no_value(2);
    }

    /// The fourth part of the items.
    #[test]
    fn part_4() {
        pointer_changes_no_value(3);
    }

    /// The fifth part of the items.
    #[test]
    fn part_5() {
        pointer_changes_no_value(4);
    }

    /// The sixth part of the items.
    #[test]
    fn part_6() {
        pointer_changes_no_value(5);
    }

    /// A drag moves the item and changes no value.
    #[test]
    fn a_drag() {
        let mut ui = every_kind();
        let before = values(&ui);
        let name = said(&ui)[0].clone();
        drag(&mut ui, &name, (3.0, 2.0));
        assert_eq!(values(&ui), before, "a drag moves the item");
    }
}

/// Focuses an item that does not show, so that the panel scrolls to it, and
/// clicks it twice.
fn pick_scrolled(ui: &mut Ui, name: &str) {
    let id = id_of(ui, name);
    ui.a11y_action(&id, Action::Focus);
    let _ = ui.redraw();
    let at = place(ui, name).center();
    assert!(ui.pane().expect("the pane").bounds.contains(at), "{name} shows");
    let before = values(ui);
    click(ui, at);
    click(ui, at);
    assert_eq!(values(ui), before, "{name}");
}

/// No key on an item of part `part` of [`KEY_PARTS`] ([`in_part`]) changes a value, and a
/// screen reader is offered no action that would.
fn keys_change_no_value(part: usize) {
    let mut ui = every_kind();
    let before = values(&ui);
    let ids: Vec<(String, UiId)> = items(&ui).into_iter().map(|item| (item.said, item.id)).collect();
    for (_, (name, id)) in ids
        .into_iter()
        .enumerate()
        .filter(|(index, _)| in_part(*index, part, KEY_PARTS))
    {
        ui.a11y_action(&id, Action::Focus);
        assert_eq!(focused(&mut ui), name);
        for key in [
            Key::Character('5'),
            Key::Character('-'),
            Key::Home,
            Key::End,
            Key::PageUp,
            Key::PageDown,
            Key::Space,
            Key::Enter,
            Key::Character('0'),
        ] {
            tap(&mut ui, key, Modifiers::NONE);
        }
        assert_eq!(values(&ui), before, "{name}");
        assert!(ui.places().typed.is_none(), "{name}: no field opens");
        let tree = ui.a11y_tree();
        let node = tree.node_by_id(&id);
        for action in [
            Action::Increment,
            Action::Decrement,
            Action::SetValue,
            Action::Expand,
            Action::Collapse,
        ] {
            assert!(!node.offers(action), "{name} {action:?}");
        }
    }
}

/// [`keys_change_no_value`] in parts.
mod keys_and_a_screen_reader_change_no_value {
    use super::*;

    const _: () = assert!(KEY_PARTS == 12, "one test per part");

    /// The first part of the items.
    #[test]
    fn part_1() {
        keys_change_no_value(0);
    }

    /// The second part of the items.
    #[test]
    fn part_2() {
        keys_change_no_value(1);
    }

    /// The third part of the items.
    #[test]
    fn part_3() {
        keys_change_no_value(2);
    }

    /// The fourth part of the items.
    #[test]
    fn part_4() {
        keys_change_no_value(3);
    }

    /// The fifth part of the items.
    #[test]
    fn part_5() {
        keys_change_no_value(4);
    }

    /// The sixth part of the items.
    #[test]
    fn part_6() {
        keys_change_no_value(5);
    }

    /// The seventh part of the items.
    #[test]
    fn part_7() {
        keys_change_no_value(6);
    }

    /// The eighth part of the items.
    #[test]
    fn part_8() {
        keys_change_no_value(7);
    }

    /// The ninth part of the items.
    #[test]
    fn part_9() {
        keys_change_no_value(8);
    }

    /// The tenth part of the items.
    #[test]
    fn part_10() {
        keys_change_no_value(9);
    }

    /// The eleventh part of the items.
    #[test]
    fn part_11() {
        keys_change_no_value(10);
    }

    /// The twelfth part of the items.
    #[test]
    fn part_12() {
        keys_change_no_value(11);
    }
}

/// A screen reader's request that a control took before Edit was turned on,
/// and that comes after, does nothing.
#[test]
fn a_late_request_of_a_screen_reader_does_nothing() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    let tree = ui.a11y_tree();
    let pane = tree.path(&["Panel: Untitled", "Controls", "Filter"]);
    let knob = pane.node("Cutoff").ui_id().expect("a knob").clone();
    turn_on(&mut ui);
    let before = values(&ui);
    let target_node = ui.node_of(&knob);
    for (action, data) in [
        (Action::Increment, None),
        (Action::SetValue, Some(accesskit::ActionData::NumericValue(0.9))),
        (Action::Click, None),
    ] {
        let request = accesskit::ActionRequest {
            action,
            target_tree: accesskit::TreeId::ROOT,
            target_node,
            data,
        };
        let _ = ui.accessibility(kudelma_ui::AccessEvent::Action(request));
        let _ = ui.redraw();
        assert_eq!(values(&ui), before, "{action:?}");
    }
}

/// What would change a value says so once for each time Edit is turned on: a
/// double-click, and a digit.
#[test]
fn what_would_change_a_value_says_so_once() {
    for by_key in [false, true] {
        let mut ui = arranged();
        for round in 0..2 {
            tab_to(&mut ui, "Cutoff, knob");
            for (turn, says) in [(0, NO_VALUES), (1, "")] {
                ui.app_mut().alerts.say("");
                if by_key {
                    tap(&mut ui, Key::Character('5'), Modifiers::NONE);
                } else {
                    let at = hold(&mut ui, "Cutoff, knob");
                    click(&mut ui, at);
                    click(&mut ui, at);
                    ui.wait(std::time::Duration::from_secs(2));
                }
                assert_eq!(status(&ui), says, "{by_key} {round} {turn}");
            }
            for _ in 0..2 {
                turn_off_and_on(&mut ui);
            }
        }
    }
}

/// Turns Edit off when it is on, and on when it is off.
fn turn_off_and_on(ui: &mut Ui) {
    ui.send(Message::PanelEdit(super::super::Message::Toggle));
    let _ = ui.redraw();
}

/// A click in MIDI learn selects the item and arms nothing, and the first one
/// says so.
#[test]
fn a_click_in_midi_learn_arms_nothing() {
    let mut ui = arranged();
    ui.click_text("MIDI learn");
    let _ = ui.redraw();
    assert!(ui.app().session.learn.is_on());
    for (turn, says) in [(0, super::super::NO_LEARN), (1, "")] {
        ui.app_mut().alerts.say("");
        // Two clicks that are no double-click.
        ui.wait(std::time::Duration::from_secs(2));
        pick(&mut ui, "Cutoff, knob");
        assert_eq!(status(&ui), says, "{turn}");
        assert_eq!(selected(&ui), ["Cutoff, knob"]);
        assert!(ui.app().session.learn.armed().is_none());
    }
}

/// A screen reader's Click in MIDI learn selects the item and arms nothing,
/// and the first one says so, as a click of the pointer does.
#[test]
fn a_screen_readers_click_in_midi_learn_arms_nothing() {
    let mut ui = arranged();
    ui.click_text("MIDI learn");
    let _ = ui.redraw();
    assert!(ui.app().session.learn.is_on());
    for (turn, says) in [(0, super::super::NO_LEARN), (1, "")] {
        ui.app_mut().alerts.say("");
        ui.a11y_action(&id_of(&ui, "Cutoff, knob"), Action::Click);
        let _ = ui.redraw();
        assert_eq!(status(&ui), says, "{turn}");
        assert_eq!(selected(&ui), ["Cutoff, knob"]);
        assert!(ui.app().session.learn.armed().is_none());
    }
}

/// What is not the pane's goes on as in Play: a knob on the canvas turns.
#[test]
fn the_canvas_plays_on() {
    let mut ui = arranged();
    let at = ui.control(2, "resonance");
    let before = crate::pane::tests::value(&ui, 2, "resonance");
    ui.drag(at, Point::new(at.x, at.y - 30.0), 4);
    assert!(crate::pane::tests::value(&ui, 2, "resonance") > before);
}
