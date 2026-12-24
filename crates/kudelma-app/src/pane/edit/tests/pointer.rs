//! Selecting, moving, and resizing with the pointer.

use super::*;

/// A click selects an item alone, Shift adds and takes away, and a click on
/// an empty place clears the selection and gives the pane itself the keys.
#[test]
fn clicks_select() {
    let mut ui = arranged();
    pick(&mut ui, "Cutoff, knob");
    assert_eq!(selected(&ui), ["Cutoff, knob"]);
    assert_eq!(focused(&mut ui), "Cutoff, knob");
    pick(&mut ui, "Filter, frame");
    assert_eq!(selected(&ui), ["Filter, frame"]);
    add(&mut ui, "Voice one, label");
    assert_eq!(status(&ui), "2 items selected");
    add(&mut ui, "Gate, button");
    assert_eq!(status(&ui), "3 items selected");
    add(&mut ui, "Filter, frame");
    assert_eq!(selected(&ui), ["Gate, button", "Voice one, label"]);
    assert_eq!(status(&ui), "2 items selected");
    let unit = unit(&mut ui);
    let frame = place(&mut ui, "Filter, frame");
    let empty = Point::new(frame.x + frame.width / 2.0, frame.y + frame.height + 3.0 * unit);
    click(&mut ui, empty);
    assert!(selected(&ui).is_empty());
    assert_eq!(focused(&mut ui), "Controls");
    assert!(ui.app().view_has_focus(View::Pane));
}

/// The status line never keeps an old count: a click on an item, on an empty
/// place, and Escape put the new one in its place. With another line there,
/// they say nothing.
#[test]
fn the_line_keeps_no_old_count() {
    let two = |ui: &mut Ui| {
        pick(ui, "Cutoff, knob");
        add(ui, "Gate, button");
        assert_eq!(status(ui), "2 items selected");
    };
    let mut ui = arranged();
    let line = status(&ui);
    pick(&mut ui, "Filter, frame");
    assert_eq!(status(&ui), line, "a click alone says nothing");
    two(&mut ui);
    pick(&mut ui, "Filter, frame");
    assert_eq!(status(&ui), "1 item selected");
    two(&mut ui);
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(status(&ui), "Nothing selected");
    two(&mut ui);
    let unit = unit(&mut ui);
    let frame = place(&mut ui, "Filter, frame");
    let empty = Point::new(frame.x + frame.width / 2.0, frame.y + frame.height + 3.0 * unit);
    click(&mut ui, empty);
    assert_eq!(status(&ui), "Nothing selected");
}

/// A drag on an empty place, which a frame's inside is, selects the items
/// wholly inside the rectangle, and focuses the first of them.
#[test]
fn a_rectangle_selects() {
    let mut ui = arranged();
    let unit = unit(&mut ui);
    let (first, last) = (place(&mut ui, "Cutoff, knob"), place(&mut ui, "Resonance, knob"));
    // It starts clear of the frame's border, and can end anywhere.
    let from = Point::new(last.x + last.width + unit * 0.5, last.y - unit * 0.3);
    let to = Point::new(first.x - unit * 0.5, first.y + first.height + unit * 0.5);
    ui.drag(from, to, 5);
    let _ = ui.redraw();
    assert_eq!(selected(&ui), ["Cutoff, knob", "Resonance, knob"]);
    assert_eq!(status(&ui), "2 items selected");
    assert_eq!(focused(&mut ui), "Cutoff, knob");
}

/// The click and the drag leave the canvas's selection as it is, and a tile
/// selected on the canvas leaves nothing selected in the pane.
#[test]
fn the_two_selections() {
    let mut ui = arranged();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    drag(&mut ui, "Cutoff, knob", (4.0, 0.0));
    assert_eq!(selected(&ui), ["Cutoff, knob"]);
    assert_eq!(ui.app().session.selection, [4].into());
    // The tile that is selected already, again.
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    assert!(selected(&ui).is_empty());
    pick(&mut ui, "Cutoff, knob");
    ui.send(Message::Canvas(CanvasEvent::Select(Vec::new())));
    let _ = ui.redraw();
    assert_eq!(selected(&ui), ["Cutoff, knob"], "nothing was selected there");
    // A tile that a command selects.
    ui.app_mut().session.selection = [2].into();
    ui.send(Message::PanelEdit(super::super::Message::Arrange { reader: false }));
    let _ = ui.redraw();
    assert!(selected(&ui).is_empty());
}

/// A drag moves the item by whole units, as one step of Undo, and says where
/// it is, once.
#[test]
fn a_drag_moves_by_whole_units() {
    let mut ui = arranged();
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    let before = steps(&ui);
    drag(&mut ui, "Gate, button", (0.4, 4.4));
    assert_eq!(area(&ui, "Gate, button"), (12, 4, 6, 3));
    assert_eq!(steps(&ui), before + 1);
    assert_eq!(step_name(&ui), "move Gate");
    assert_eq!(listener.hears(&mut ui), ["Gate, column 13, row 5, 5 of 6"]);
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(area(&ui, "Gate, button").1, 0);
}

/// A drag of an item that is not selected moves it alone, and of one in the
/// selection moves them all. A frame moves with what is in it.
#[test]
fn a_drag_moves_the_selection() {
    let mut ui = arranged();
    pick(&mut ui, "Gate, button");
    add(&mut ui, "Voice one, label");
    drag(&mut ui, "Voice one, label", (0.0, 1.0));
    assert_eq!(area(&ui, "Gate, button").1, 1);
    assert_eq!(area(&ui, "Voice one, label").1, 9);
    assert_eq!(status(&ui), "2 items, column 13, row 2");
    drag(&mut ui, "Filter, frame", (1.0, 1.0));
    assert_eq!(selected(&ui), ["Filter, frame"]);
    assert_eq!(area(&ui, "Cutoff, knob"), (2, 3, 3, 3));
    assert_eq!(area(&ui, "Gate, button").1, 1, "what was selected before stays");
    assert_eq!(status(&ui), "Filter, column 2, row 2, 1 of 6");
}

/// Escape during a drag puts the panel back, with nothing to undo, and what
/// was said stays.
#[test]
fn escape_takes_a_drag_back() {
    let mut ui = arranged();
    let before = steps(&ui);
    let from = hold(&mut ui, "Gate, button");
    let unit = unit(&mut ui);
    ui.move_to(from);
    ui.press();
    ui.move_to(Point::new(from.x, from.y + 4.0 * unit));
    let _ = ui.redraw();
    assert_eq!(area(&ui, "Gate, button").1, 4);
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(area(&ui, "Gate, button").1, 0);
    assert!(ui.app().panel_edited(), "Escape ended the drag alone");
    assert_eq!(selected(&ui), ["Gate, button"]);
    ui.move_to(Point::new(from.x, from.y + 6.0 * unit));
    ui.release();
    let _ = ui.redraw();
    assert_eq!(area(&ui, "Gate, button").1, 0);
    assert_eq!(steps(&ui), before);
}

/// The drag of a derived panel is one step with the change to a designed
/// one, says both at once, and Escape leaves the panel derived.
#[test]
fn the_first_drag_makes_the_panel_a_designed_one() {
    let mut ui = derived();
    let derived = |ui: &Ui| ui.app().session.hierarchy.panel_at(&ui.app().session.level).is_none();
    let before = steps(&ui);
    let from = hold(&mut ui, "Gate, button");
    let unit = unit(&mut ui);
    ui.move_to(from);
    ui.press();
    ui.move_to(Point::new(from.x, from.y + 5.0 * unit));
    let _ = ui.redraw();
    assert!(!derived(&ui));
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    ui.release();
    let _ = ui.redraw();
    assert!(derived(&ui));
    assert_eq!(steps(&ui), before);
    drag(&mut ui, "Gate, button", (0.0, 5.0));
    assert_eq!(steps(&ui), before + 1);
    assert!(
        status(&ui).ends_with("3 of 3. Panel is now arranged by hand."),
        "{}",
        status(&ui)
    );
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert!(derived(&ui));
}

/// The path of the pointer does not matter: a drag over another widget and
/// back to where it began moves nothing and leaves no step. It stays on its
/// item where the item's place in the reading order changes.
#[test]
fn the_path_of_a_drag_does_not_matter() {
    let mut ui = arranged();
    let before = (steps(&ui), items(&ui));
    let from = hold(&mut ui, "Gate, button");
    let unit = unit(&mut ui);
    ui.move_to(from);
    ui.press();
    let mut orders = Vec::new();
    for (x, y) in [(5.0, 1.0), (-9.0, 3.0), (2.0, 6.0), (0.0, 0.0)] {
        ui.move_to(Point::new(from.x + x * unit, from.y + y * unit));
        let _ = ui.redraw();
        assert_eq!(selected(&ui), ["Gate, button"]);
        orders.push(said(&ui).iter().position(|item| item == "Gate, button"));
    }
    orders.sort_unstable();
    orders.dedup();
    assert!(orders.len() > 1, "its place in the reading order changed");
    ui.release();
    let _ = ui.redraw();
    assert_eq!(steps(&ui), before.0);
    let places = |items: &[crate::snapshot::EditItemShown]| items.iter().map(|item| item.area).collect::<Vec<_>>();
    assert_eq!(places(&items(&ui)), places(&before.1));
}

/// Another change ends a drag first, as its own step: Undo takes the drag
/// back, and an expose comes after it.
#[test]
fn another_change_ends_a_drag_first() {
    for undo in [true, false] {
        let mut ui = arranged();
        let before = steps(&ui);
        let from = hold(&mut ui, "Gate, button");
        let unit = unit(&mut ui);
        ui.move_to(from);
        ui.press();
        ui.move_to(Point::new(from.x, from.y + 4.0 * unit));
        let _ = ui.redraw();
        if undo {
            ui.send(Message::Undo);
            let _ = ui.redraw();
            assert_eq!(area(&ui, "Gate, button").1, 0);
        } else {
            ui.app_mut().expose(4, 0);
            let _ = ui.redraw();
            assert_eq!(steps(&ui), before + 2, "the drag, and the expose");
        }
        let now = area(&ui, "Gate, button");
        ui.move_to(Point::new(from.x, from.y + 7.0 * unit));
        ui.release();
        let _ = ui.redraw();
        assert_eq!(area(&ui, "Gate, button"), now, "the drag has ended");
    }
}

/// Undo's hint names the drag only while it has changed the panel: one that
/// has not moved its item yet leaves nothing to take back.
#[test]
fn undo_names_a_drag_that_has_moved_something() {
    let mut ui = arranged();
    let from = hold(&mut ui, "Gate, button");
    let unit = unit(&mut ui);
    let undo = |ui: &Ui| ui.app().undo_hint().ok();
    assert_eq!(undo(&ui), None);
    ui.move_to(from);
    ui.press();
    ui.move_to(Point::new(from.x, from.y + 4.0 * unit));
    let _ = ui.redraw();
    assert_eq!(undo(&ui).as_deref(), Some("Undo: the panel edit"));
    ui.move_to(Point::new(from.x + 1.0, from.y));
    let _ = ui.redraw();
    assert!(ui.app().panel_change_open());
    assert_eq!(undo(&ui), None, "it is back where it was");
    ui.release();
    assert_eq!(steps(&ui), 0);
}

/// The button of a drag that comes up after the drag has ended leaves a held
/// arrow alone.
#[test]
fn a_button_that_comes_up_late_leaves_the_arrow() {
    let mut ui = arranged();
    tab_to(&mut ui, "Gate, button");
    let from = hold(&mut ui, "Gate, button");
    let unit = unit(&mut ui);
    ui.move_to(from);
    ui.press();
    ui.move_to(Point::new(from.x, from.y + 4.0 * unit));
    let _ = ui.redraw();
    let _ = ui.key_down(Key::Right, false);
    let before = steps(&ui);
    ui.release();
    let _ = ui.redraw();
    assert!(ui.app().panel_change_open(), "the key is still down");
    let _ = ui.key_down(Key::Right, true);
    let _ = ui.key_up(Key::Right);
    rest(&mut ui);
    assert_eq!(steps(&ui), before + 1, "one step for the key");
}

/// The pane keeps its width during a drag that makes the panel wider.
#[test]
fn the_pane_keeps_its_width_during_a_drag() {
    let mut ui = derived();
    let width = |ui: &mut Ui| ui.pane().expect("the pane").bounds.width;
    let before = width(&mut ui);
    let from = hold(&mut ui, "Gate, button");
    let unit = unit(&mut ui);
    ui.move_to(from);
    ui.press();
    ui.move_to(Point::new(from.x + 30.0 * unit, from.y));
    let _ = ui.redraw();
    assert!(area(&ui, "Gate, button").0 > 20);
    assert_eq!(width(&mut ui), before);
    ui.release();
    let _ = ui.redraw();
    assert!(width(&mut ui) > before);
}

/// The grip of a selected item that grows resizes it, and the panel's grip
/// the panel. A frame that takes a widget in says so.
#[test]
fn grips_resize() {
    let mut ui = arranged();
    pick(&mut ui, "Wave, scope");
    let scope = place(&mut ui, "Wave, scope");
    let unit = unit(&mut ui);
    let corner = Point::new(scope.x + scope.width - 4.0, scope.y + scope.height - 4.0);
    ui.drag(corner, Point::new(corner.x + 2.0 * unit, corner.y + 1.0 * unit), 4);
    let _ = ui.redraw();
    assert_eq!(area(&ui, "Wave, scope"), (19, 0, 11, 7));
    assert_eq!(status(&ui), "Wave, 11 by 7");
    assert_eq!(step_name(&ui), "resize Wave");
    pick(&mut ui, "Filter, frame");
    let frame = place(&mut ui, "Filter, frame");
    let corner = Point::new(frame.x + frame.width - 4.0, frame.y + frame.height - 4.0);
    ui.drag(corner, Point::new(corner.x + 8.0 * unit, corner.y), 6);
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Filter, 18 by 6. Filter: 1 more control");
}

/// The panel's grip makes the panel larger, and a click on it opens its menu.
#[test]
fn the_panels_grip() {
    let mut ui = arranged();
    let tile = kudelma_patch::FRONT_PANEL.0;
    let size = super::super::size_id(tile);
    let grip = |ui: &mut Ui| {
        let bounds = kudelma_canvas::panel_grip(&ui.app().session.pane.scene, ui.app().pane_zoom()).expect("a grip");
        ui.pane().expect("the pane").rect_to_window(bounds)
    };
    let at = grip(&mut ui).center();
    let unit = unit(&mut ui);
    ui.drag(at, Point::new(at.x + 3.0 * unit, at.y + 2.0 * unit), 4);
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Panel size 33 by 14");
    assert_eq!(step_name(&ui), "resize panel");
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&size));
    let at = grip(&mut ui).center();
    click(&mut ui, at);
    assert!(ui.app().overlays.pane_menu().is_some());
    ui.click_text("Narrower");
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Panel size 32 by 14");
}

/// A drop that is refused puts the items back and says why, and leaves no
/// step.
#[test]
fn a_refused_drop_moves_nothing() {
    let panel = r#"panel: Some(Panel(size: (64, 64), widgets: [
            Widget(kind: Scope, at: (0, 0), bind: "Wave", size: Some((64, 60))),
            Widget(kind: Knob, at: (0, 60), bind: "Cutoff"),
            Widget(kind: Knob, at: (4, 60), bind: "Resonance"),
            Widget(kind: Button, at: (8, 60), bind: "Gate"),
        ], frames: [Frame(at: (20, 60), size: (44, 4))])),
    )"#;
    let mut ui = open(&with_panel(&patch(false), panel));
    turn_on(&mut ui);
    let before = (steps(&ui), area(&ui, "Wave, scope"));
    pick(&mut ui, "Wave, scope");
    tap(&mut ui, Key::Down, Modifiers::NONE);
    assert_eq!(status(&ui), "No room below");
    drag(&mut ui, "Wave, scope", (2.0, 0.0));
    assert_eq!((steps(&ui), area(&ui, "Wave, scope")), before);
}
