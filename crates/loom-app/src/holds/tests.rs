//! Tests for buttons held down (panels.md, What a press on a button holds).

use crate::canvas::View;
use crate::pane::tests::{CONTROL_SHIFT, open, toggle, value};
use crate::ui_test::Ui;
use crate::{CanvasEvent, Message};
use loom_core::ModuleId;
use loom_ui_core::{Key, Modifiers, Point};

/// A way for the keys to leave a view, with its name.
type Way = (&'static str, fn(&mut Ui));

/// The level of the button's hold.
fn held(ui: &Ui) -> f32 {
    value(ui, 3, "hold")
}

/// Gives the keys to the pane's Gate button and holds `key` on it.
fn hold_in_pane(ui: &mut Ui, key: Key) {
    ui.send(Message::EnterPane { back: true });
    let _ = ui.redraw();
    let _ = ui.key_down(key, false);
    let _ = ui.redraw();
    assert_eq!(held(ui), 1.0, "the key holds the button");
}

/// Space or Enter held on a button in the pane lets go when the keys leave
/// the pane, by each way out, though the key comes up elsewhere.
#[test]
fn a_key_held_in_the_pane_lets_go_as_the_keys_leave() {
    let ways: [Way; 5] = [
        ("Escape", |ui| {
            // The first hides the Panel button's hover text, where the
            // pointer rests (ui-layer.md, section 5, rule 11); the next two
            // leave the control and then the pane.
            for _ in 0..3 {
                let _ = ui.tap(Key::Escape, Modifiers::NONE);
                let _ = ui.redraw();
            }
        }),
        ("Ctrl+Tab", |ui| {
            let _ = ui.tap(Key::Tab, Modifiers::CONTROL);
        }),
        ("Ctrl+Shift+Tab", |ui| {
            let _ = ui.tap(Key::Tab, CONTROL_SHIFT);
        }),
        ("Tab", |ui| {
            let _ = ui.tap(Key::Tab, Modifiers::NONE);
        }),
        ("a click on the canvas", |ui| {
            let canvas = ui.canvas().bounds;
            ui.move_to(Point::new(canvas.x + 8.0, canvas.y + 8.0));
            ui.press();
            ui.release();
        }),
    ];
    for key in [Key::Space, Key::Enter] {
        for (name, leave) in ways {
            let mut ui = open();
            hold_in_pane(&mut ui, key);
            leave(&mut ui);
            let _ = ui.redraw();
            assert!(!ui.app().view_has_focus(View::Pane), "{name} leaves the pane");
            assert_eq!(held(&ui), 0.0, "{name} lets go");
            let _ = ui.key_up(key);
            let _ = ui.redraw();
            assert_eq!(held(&ui), 0.0, "{name}: the key that comes up later does nothing");
        }
    }
}

/// The other way: a key held on a button on the canvas lets go when the keys
/// go to the pane, by a click there and by Ctrl+Tab.
#[test]
fn a_key_held_on_the_canvas_lets_go_as_the_keys_leave() {
    let ways: [Way; 2] = [
        ("Ctrl+Tab", |ui| {
            let _ = ui.tap(Key::Tab, Modifiers::CONTROL);
        }),
        ("a click in the pane", |ui| {
            let at = ui.pane_control("Cutoff");
            ui.move_to(at);
            ui.press();
            ui.release();
        }),
    ];
    for (name, leave) in ways {
        let mut ui = open();
        let at = ui.control(3, "on");
        ui.move_to(at);
        ui.press();
        ui.release();
        let _ = ui.redraw();
        let _ = ui.key_down(Key::Space, false);
        let _ = ui.redraw();
        assert_eq!(held(&ui), 1.0, "the key holds the button");
        leave(&mut ui);
        let _ = ui.redraw();
        assert!(ui.app().view_has_focus(View::Pane), "{name} goes to the pane");
        assert_eq!(held(&ui), 0.0, "{name} lets go");
        let _ = ui.key_up(Key::Space);
        let _ = ui.redraw();
        assert_eq!(held(&ui), 0.0);
    }
}

/// Presses the pane's last control, the button, with the pointer, and leaves
/// it down.
fn press_gate(ui: &mut Ui) {
    let last = ui.app().session.pane.scene.modules()[0].panel.widgets.last();
    let label = last.expect("a control").label.clone();
    let at = ui.pane_control(&label);
    ui.move_to(at);
    ui.press();
    let _ = ui.redraw();
    assert_eq!(held(ui), 1.0);
}

/// Unexposes `param` of `module` by its inspector button, or exposes it.
fn toggle_exposed(ui: &mut Ui, module: u32, param: &str) {
    ui.send(Message::Canvas(CanvasEvent::Select(vec![module])));
    let _ = ui.redraw();
    let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, param);
    crate::surface::app_tests::press(ui, &crate::inspector::ids::expose(&row, false));
}

/// Undo takes a held button off the panel: the note ends.
#[test]
fn a_button_that_goes_off_the_panel_lets_go() {
    let mut ui = open();
    toggle_exposed(&mut ui, 3, "on");
    toggle_exposed(&mut ui, 3, "on");
    press_gate(&mut ui);
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(held(&ui), 0.0);
    ui.release();
    let _ = ui.redraw();
    assert_eq!(held(&ui), 0.0);
}

/// Unexpose, while a key holds the button in the pane, ends the note.
#[test]
fn unexposing_a_held_button_lets_go() {
    let mut ui = open();
    hold_in_pane(&mut ui, Key::Space);
    toggle_exposed(&mut ui, 3, "on");
    let _ = ui.key_up(Key::Space);
    let _ = ui.redraw();
    assert_eq!(held(&ui), 0.0);
}

/// Undo takes another item off the panel, so the held button is at another
/// place there. The note ends, and no other control moves.
#[test]
fn a_button_that_moves_on_the_panel_lets_go() {
    let mut ui = open();
    toggle_exposed(&mut ui, 2, "resonance");
    press_gate(&mut ui);
    ui.send(Message::Undo);
    let _ = ui.redraw();
    let before = (value(&ui, 2, "cutoff"), value(&ui, 2, "resonance"));
    ui.release();
    let _ = ui.redraw();
    assert_eq!(held(&ui), 0.0);
    assert_eq!((value(&ui, 2, "cutoff"), value(&ui, 2, "resonance")), before);
}

/// Undo takes the sub-patch away whose panel the pane shows, with a button
/// of it held: the note ends.
#[test]
fn undoing_the_sub_patch_of_a_held_button_lets_go() {
    let mut ui = open();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![3])));
    ui.send(Message::MakeSubPatch(3));
    let _ = ui.redraw();
    let made = *ui.app().session.selection.first().expect("the new sub-patch");
    ui.send(Message::OpenTile(made));
    let _ = ui.redraw();
    assert!(!ui.app().session.level.is_root());
    let gate = ui.app().session.pane.scene.modules()[0].panel.widgets[0].label.clone();
    let at = ui.pane_control(&gate);
    ui.move_to(at);
    ui.press();
    let _ = ui.redraw();
    let hold = |ui: &Ui| {
        let graph = ui.app().session.controller.graph();
        let held = graph
            .nodes()
            .filter(|(_, node)| node.descriptor.id == "loom.control.button");
        held.map(|(id, node)| (id, node.params[node.descriptor.param_index("hold").expect("a hold")]))
            .collect::<Vec<(ModuleId, f32)>>()
    };
    assert_eq!(hold(&ui).len(), 1);
    assert_eq!(hold(&ui)[0].1, 1.0);
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert!(ui.app().session.level.is_root());
    assert_eq!(hold(&ui)[0].1, 0.0);
    ui.release();
    let _ = ui.redraw();
    assert_eq!(hold(&ui)[0].1, 0.0);
}

/// One button held by the pointer in the pane and by a key on the canvas
/// stays down until both let go.
#[test]
fn a_button_held_in_two_views_stays_down_until_both_let_go() {
    let mut ui = open();
    press_gate(&mut ui);
    let press = CanvasEvent::ButtonPressed { module: 3, widget: 0 };
    ui.send(Message::Canvas(press));
    ui.release();
    let _ = ui.redraw();
    assert_eq!(held(&ui), 1.0, "the canvas still holds it");
    ui.send(Message::Canvas(CanvasEvent::ButtonReleased { module: 3, widget: 0 }));
    assert_eq!(held(&ui), 0.0);
}

/// Closing the pane lets go of what a key holds there.
#[test]
fn closing_the_pane_lets_go_of_a_held_key() {
    let mut ui = open();
    hold_in_pane(&mut ui, Key::Space);
    toggle(&mut ui);
    assert_eq!(held(&ui), 0.0);
    let _ = ui.key_up(Key::Space);
    let _ = ui.redraw();
    assert_eq!(held(&ui), 0.0);
}
