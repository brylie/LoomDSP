//! Where the focus goes in Edit, and what it stays on.

use super::*;
use crate::pane::edit::{arrange_id, frame_id, label_id, menu::Command};

/// Sends a command of Edit, as a menu does.
fn command(ui: &mut Ui, command: Command) {
    ui.send(Message::PanelEdit(super::super::Message::Command(command)));
    let _ = ui.redraw();
}

/// Tab goes through Edit, Arrange, Label, and Frame, the items in reading
/// order, and the grip, and then out to the right column. Shift+Tab goes the
/// same way back.
#[test]
fn tab_goes_through_the_header_the_items_and_the_grip() {
    let mut ui = arranged();
    ui.send(Message::EnterPane { back: false });
    let _ = ui.redraw();
    let order = [
        "Edit panel",
        "Arrange",
        "Add label",
        "Add frame",
        "Filter, frame",
        "Cutoff, knob",
        "Resonance, knob",
        "Gate, button",
        "Wave, scope",
        "Voice one, label",
        "Panel size",
    ];
    for name in order {
        assert_eq!(focused(&mut ui), name);
        tap(&mut ui, Key::Tab, Modifiers::NONE);
    }
    let tabs = ui.runtime().focused().expect("the tabs").clone();
    assert!(tabs.is_under(&crate::tabs::tabs_id()), "{tabs}");
    for name in order.into_iter().rev() {
        tap(&mut ui, Key::Tab, Modifiers::SHIFT);
        assert_eq!(focused(&mut ui), name);
    }
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert!(ui.app().view_has_focus(View::Canvas));
}

/// Ctrl+Tab leaves the pane, and comes back to the item that had the focus.
#[test]
fn ctrl_tab_comes_back_to_the_item() {
    let mut ui = arranged();
    tab_to(&mut ui, "Gate, button");
    tap(&mut ui, Key::Tab, Modifiers::CONTROL);
    assert!(!ui.app().view_has_focus(View::Pane));
    for _ in 0..4 {
        if !ui.app().view_has_focus(View::Pane) {
            tap(&mut ui, Key::Tab, Modifiers::CONTROL);
        }
    }
    assert_eq!(focused(&mut ui), "Gate, button");
}

/// The focus and the selection stay on their item when the reading order
/// changes, also for two frames with one title, and through Undo and Redo.
#[test]
fn the_focus_stays_on_its_item() {
    let twins = r#"panel: Some(Panel(
            size: (40, 20),
            widgets: [
                Widget(kind: Knob, at: (21, 2), bind: "Cutoff"),
                Widget(kind: Knob, at: (1, 2), bind: "Resonance"),
                Widget(kind: Button, at: (32, 0), bind: "Gate"),
                Widget(kind: Scope, at: (30, 12), bind: "Wave"),
            ],
            frames: [
                Frame(at: (0, 0), size: (8, 6), title: Some("Twin")),
                Frame(at: (20, 0), size: (8, 6), title: Some("Twin")),
            ],
        )),
    )"#;
    let mut ui = open(&with_panel(&patch(false), twins));
    turn_on(&mut ui);
    let id = items(&ui)
        .into_iter()
        .filter(|item| item.said == "Twin, frame")
        .nth(1)
        .expect("a second frame")
        .id;
    ui.a11y_action(&id, Action::Click);
    let place = |ui: &Ui| {
        let chosen: Vec<_> = items(ui).into_iter().filter(|item| item.selected).collect();
        assert_eq!(chosen.len(), 1);
        assert_eq!(chosen[0].id, id);
        chosen[0].area.0
    };
    assert_eq!(place(&ui), 20);
    // Down, and past the other by its left side: it is the second to last now.
    for _ in 0..2 {
        step(&mut ui, Key::Down, Modifiers::SHIFT);
    }
    for _ in 0..2 {
        step(&mut ui, Key::Left, Modifiers::SHIFT);
    }
    assert_eq!(place(&ui), 0);
    for (message, x) in [(Message::Undo, 10), (Message::Undo, 20), (Message::Redo, 10)] {
        ui.send(message);
        let _ = ui.redraw();
        assert_eq!(place(&ui), x);
        assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&id));
    }
}

/// After Group the new frame has the focus, after Ungroup the first widget it
/// held, and after a refusal it stays.
#[test]
fn the_focus_after_group_and_ungroup() {
    let mut ui = arranged();
    tab_to(&mut ui, "Gate, button");
    tap(&mut ui, Key::Space, Modifiers::NONE);
    command(&mut ui, Command::Ungroup);
    assert_eq!(status(&ui), "Select a frame");
    assert_eq!(focused(&mut ui), "Gate, button", "a refusal");
    command(&mut ui, Command::Group);
    assert_eq!(focused(&mut ui), "Group, frame");
    assert_eq!(selected(&ui), ["Group, frame"]);
    command(&mut ui, Command::Ungroup);
    assert_eq!(status(&ui), "Ungrouped: 1 frame removed, its controls kept.");
    assert_eq!(focused(&mut ui), "Gate, button", "what it held");
    assert_eq!(said(&ui).len(), 6);
}

/// Label and Frame add an item, which is selected, and give the keys to its
/// field in the inspector, whose text is selected. Enter takes the text, and
/// Escape leaves it as it was: both go to the item.
#[test]
fn the_palette_goes_to_the_field_and_back() {
    for (button, says, added) in [
        (label_id(), "Label added. Type its text.", "Label, label"),
        (frame_id(), "Frame added. Type its title.", "Group, frame"),
    ] {
        for keep in [true, false] {
            let mut ui = arranged();
            let before = steps(&ui);
            ui.app_mut().right_tab = crate::matrix::Tab::Matrix;
            ui.a11y_action(&button, Action::Focus);
            tap(&mut ui, Key::Enter, Modifiers::NONE);
            assert_eq!(status(&ui), says);
            assert_eq!(steps(&ui), before + 1);
            assert_eq!(selected(&ui), [added]);
            let field = ui.focused_field().expect("the field has the keys");
            assert!(field.is_under(&crate::inspector::panel::inspector_id()), "{field}");
            ui.typewrite("Echo");
            let word = added.rsplit_once(", ").expect("a kind").1;
            let (key, now) = if keep {
                (Key::Enter, format!("Echo, {word}"))
            } else {
                (Key::Escape, added.to_string())
            };
            tap(&mut ui, key, Modifiers::NONE);
            assert_eq!(focused(&mut ui), now);
            assert!(said(&ui).contains(&now), "{:?}", said(&ui));
            assert_eq!(selected(&ui), [now.as_str()]);
            assert_eq!(steps(&ui), before + if keep { 2 } else { 1 });
        }
    }
}

/// Delete gives the focus to the next item, the last one to the one before,
/// and with none to the pane itself.
#[test]
fn the_focus_after_delete() {
    let mut ui = arranged();
    tab_to(&mut ui, "Wave, scope");
    tap(&mut ui, Key::Delete, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Voice one, label");
    tap(&mut ui, Key::Delete, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Gate, button");
    for left in ["Resonance, knob", "Cutoff, knob", "Filter, frame", "Controls"] {
        tap(&mut ui, Key::Delete, Modifiers::NONE);
        assert_eq!(focused(&mut ui), left);
    }
    assert!(ui.app().view_has_focus(View::Pane));
    assert!(said(&ui).is_empty());
}

/// Anything else that takes the focused item leaves the focus on the pane
/// itself: here the module that the widget shows is deleted on the canvas.
#[test]
fn the_focus_after_the_item_goes_another_way() {
    let mut ui = arranged();
    tab_to(&mut ui, "Gate, button");
    ui.send(Message::Canvas(CanvasEvent::Delete(vec![3])));
    let _ = ui.redraw();
    assert!(!said(&ui).contains(&"Gate, button".to_string()));
    assert_eq!(focused(&mut ui), "Controls");
}

/// A menu that closes gives the focus back to what it was opened from, also
/// after a command of it, and Reset keeps the widget by its name.
#[test]
fn the_focus_after_a_menu() {
    let mut ui = arranged();
    tab_to(&mut ui, "Gate, button");
    tap(&mut ui, Key::Enter, ALT);
    assert!(ui.app().overlays.pane_menu().is_some());
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Gate, button");
    assert!(selected(&ui).is_empty(), "a menu selects nothing");
    for key in [Key::Escape, Key::Enter] {
        ui.a11y_action(&arrange_id(), Action::Focus);
        tap(&mut ui, Key::Enter, Modifiers::NONE);
        // The last item, which is on only with a selection.
        tap(&mut ui, Key::Up, Modifiers::NONE);
        tap(&mut ui, Key::Up, Modifiers::NONE);
        assert_eq!(focused(&mut ui), "Select all");
        tap(&mut ui, key, Modifiers::NONE);
        assert_eq!(ui.runtime().focused(), Some(&arrange_id()));
    }
    tab_to(&mut ui, "Gate, button");
    command(&mut ui, Command::Reset);
    assert_eq!(focused(&mut ui), "Gate, button");
    assert!(ui.app().session.hierarchy.panel_at(&ui.app().session.level).is_none());
}

/// A press on a button of the header gives it the keys, with no ring. So
/// with a tile selected on the canvas, Space after it plays nothing, and an
/// arrow moves no tile. A menu that closes gives the keys back to Arrange.
#[test]
fn a_press_on_the_header_takes_the_keys() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    ui.a11y_action(&crate::canvas::canvas_id(), Action::Focus);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    let still = |ui: &Ui| {
        let session = &ui.app().session;
        let (module, run) = crate::transport_run(&session.controller).expect("a Transport");
        let node = session.controller.graph().node(module).expect("a node");
        (node.params[run].to_bits(), session.positions.clone())
    };
    // The canvas plays and stops by Space, which is what must not happen.
    let playing = still(&ui);
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert_ne!(still(&ui), playing, "Space plays or stops on the canvas");
    let before = still(&ui);
    for (button, name) in [(edit_id(), "Edit panel"), (arrange_id(), "Arrange")] {
        click_on(&mut ui, &button);
        if button == arrange_id() {
            assert!(ui.app().overlays.pane_menu().is_some(), "Arrange opened");
            assert_eq!(ui.app().overlays.menu_highlight(), None, "by the pointer");
            tap(&mut ui, Key::Escape, Modifiers::NONE);
        } else {
            assert_eq!(ui.runtime().focus_ring(), None, "no ring after a press");
        }
        assert_eq!(focused(&mut ui), name);
        tap(&mut ui, Key::Right, Modifiers::NONE);
        assert_eq!(still(&ui), before, "{name}");
    }
    // Space presses the button that has the keys, and nothing else.
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert!(ui.app().overlays.pane_menu().is_some(), "Space opened Arrange");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    click_on(&mut ui, &edit_id());
    assert!(!ui.app().panel_edited());
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert!(ui.app().panel_edited(), "Space turned Edit on");
    assert_eq!(still(&ui), before);
}

/// With the keys on the pane itself and items selected, the status line says
/// what the arrows do to them, and it goes with the selection. The keys get
/// there by Escape on a header button, and by Shift and a click beside them.
#[test]
fn the_status_line_says_that_arrows_move_the_selection() {
    const HINT: &str = "Arrows move the selection. Escape clears it";
    for by_keys in [true, false] {
        let mut ui = arranged();
        pick(&mut ui, "Gate, button");
        assert_ne!(status(&ui), HINT, "an item has the keys");
        if by_keys {
            while focused(&mut ui) != "Arrange" {
                tap(&mut ui, Key::Tab, Modifiers::SHIFT);
            }
            assert_ne!(status(&ui), HINT, "a button has the keys");
            tap(&mut ui, Key::Escape, Modifiers::NONE);
        } else {
            let label = place(&mut ui, "Voice one, label");
            let _ = ui.hold(Modifiers::SHIFT);
            click(&mut ui, Point::new(label.x, label.y + 60.0));
            let _ = ui.hold(Modifiers::NONE);
        }
        assert_eq!(focused(&mut ui), "Controls");
        assert_eq!(selected(&ui), ["Gate, button"]);
        assert_eq!(status(&ui), HINT);
        tap(&mut ui, Key::Escape, Modifiers::NONE);
        assert!(selected(&ui).is_empty());
        assert_eq!(ui.app().alerts.canvas_hint, None);
    }
}

/// On a panel larger than its pane, the line goes from what the arrows do
/// with nothing selected to what they do to a selection, and back.
#[test]
fn the_hint_of_the_pane_follows_the_selection() {
    use crate::alerts::CanvasHint;
    let mut ui = arranged();
    ui.resize(crate::style::WINDOW_MIN.width, 260.0);
    tab_to(&mut ui, "Arrange");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Controls");
    assert_eq!(ui.app().alerts.canvas_hint, Some(CanvasHint::Panel));
    shortcut(&mut ui, 'a');
    assert!(!selected(&ui).is_empty());
    assert_ne!(
        ui.app().alerts.canvas_hint,
        Some(CanvasHint::Panel),
        "they move items now"
    );
}

/// With MIDI learn on, Escape follows Edit's list first: the selection goes,
/// then Edit. Then it goes to the pane, and then MIDI learn ends.
#[test]
fn escape_follows_edit_before_midi_learn() {
    let mut ui = arranged();
    ui.send(Message::Learn(crate::learn::Message::Toggle));
    pick(&mut ui, "Gate, button");
    let mut steps = Vec::new();
    for _ in 0..4 {
        tap(&mut ui, Key::Escape, Modifiers::NONE);
        let app = ui.app();
        let state = (app.panel_edited(), app.session.learn.is_on());
        steps.push((state, focused(&mut ui)));
        assert!(!ui.app().panel_edited() || selected(&ui).is_empty());
    }
    let step = |edit, learn, focus: &str| ((edit, learn), focus.to_string());
    let expected = [
        step(true, true, "Gate, button"),
        step(false, true, "Edit panel"),
        step(false, true, "Controls"),
        step(false, false, "Controls"),
    ];
    assert_eq!(steps, expected);
}
