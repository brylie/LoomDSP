//! Tests for buttons held down (panels.md, What a press on a button holds).

use crate::canvas::View;
use crate::pane::tests::{CONTROL_SHIFT, open, toggle, value};
use crate::ui_test::Ui;
use crate::{CanvasEvent, Message};
use kudelma_core::{ModuleId, param};
use kudelma_modules::ui;
use kudelma_ui_core::{Key, Modifiers, Point};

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
        let held = graph.nodes().filter(|(_, node)| node.descriptor.id == ui::BUTTON.id);
        held.map(|(id, node)| (id, node.params[param!(ui::BUTTON, "hold").index()]))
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

/// The Keyboard alone on a patch, drawn, with the Keys widget on screen.
fn keyboard() -> Ui {
    let patch = crate::module_view::hollow(&ui::KEYBOARD);
    let app = crate::module_sheet::open(patch, crate::preferences::ReducedMotion::Off).expect("the Keyboard opens");
    let mut ui = Ui::with_app(app);
    ui.centre_on(KEYS_MODULE);
    let _ = ui.redraw();
    ui
}

/// The Keyboard's module ID in [`keyboard`].
const KEYS_MODULE: u32 = crate::module_view::MODULE;

/// Where key `key` is drawn, in the window: the middle of its free part,
/// below the black keys for a white key.
fn key_point(ui: &mut Ui, key: usize) -> Point {
    let rect = ui
        .app()
        .session
        .scene
        .module(KEYS_MODULE)
        .and_then(|m| m.widget_bounds(0))
        .expect("the keys are drawn");
    let body = kudelma_canvas::key_rect(rect, key, crate::canvas::canvas_style());
    let y = if [1, 3, 6, 8, 10].contains(&key) {
        body.y + body.height * 0.5
    } else {
        body.y + body.height - 6.0
    };
    ui.canvas().to_window(Point::new(body.center_x(), y))
}

/// The hold of key `key`, counted from 1 as the parameters are named.
fn key(ui: &Ui, key: usize) -> f32 {
    value(ui, KEYS_MODULE, &format!("key{key}"))
}

/// A press holds the key under it until the pointer is let go, and a drag
/// moves the hold from key to key (panel-widgets.md, Keys).
#[test]
fn a_press_holds_a_key_and_a_drag_moves_the_hold() {
    let mut ui = keyboard();
    let c = key_point(&mut ui, 0);
    let d = key_point(&mut ui, 2);
    ui.move_to(c);
    ui.press();
    let _ = ui.redraw();
    assert_eq!(key(&ui, 1), 1.0, "C is held");
    ui.move_to(d);
    let _ = ui.redraw();
    assert_eq!((key(&ui, 1), key(&ui, 3)), (0.0, 1.0), "the hold moved to D");
    ui.release();
    let _ = ui.redraw();
    assert_eq!(key(&ui, 3), 0.0, "letting go releases D");
    let keys = ui.app().session.values.get(KEYS_MODULE, 0).and_then(|v| v.keys.clone());
    assert_eq!(keys.map(|k| k.c_name), Some("C4".to_string()));
}

/// Shift-click latches a key past the pointer's release; Backspace lets
/// go of the latched keys, and so does Panic (panel-widgets.md, Keys).
#[test]
fn shift_click_latches_a_key_until_backspace_or_panic() {
    let mut ui = keyboard();
    let e = key_point(&mut ui, 4);
    ui.move_to(e);
    let _ = ui.hold(Modifiers::SHIFT);
    ui.press();
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 5), 1.0, "E stays down");
    let latched = ui.app().session.values.get(KEYS_MODULE, 0).and_then(|v| v.keys.clone());
    assert_eq!(latched.map(|k| k.latched), Some(1 << 4), "E is drawn latched");
    let _ = ui.tap(Key::Backspace, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 5), 0.0, "Backspace lets go of it");

    ui.move_to(e);
    let _ = ui.hold(Modifiers::SHIFT);
    ui.press();
    ui.release();
    let _ = ui.hold(Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 5), 1.0);
    ui.send(Message::Panic);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 5), 0.0, "Panic lets go of it");
}

/// On the focused keys, Right moves the key Space plays, Space held plays
/// it until it comes up, Enter latches it, and Up raises the octave by one
/// undo step (panel-widgets.md, Keys).
#[test]
fn the_keys_play_from_the_keyboard() {
    let mut ui = keyboard();
    let c = key_point(&mut ui, 0);
    ui.move_to(c);
    ui.press();
    ui.release();
    let _ = ui.redraw();
    let _ = ui.tap(Key::Right, Modifiers::NONE);
    let _ = ui.key_down(Key::Space, false);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 2), 1.0, "Space holds C sharp");
    let _ = ui.key_down(Key::Space, true);
    let _ = ui.key_up(Key::Space);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 2), 0.0, "and lets go as it comes up");
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 2), 1.0, "Enter latches it");
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 2), 0.0, "and Enter again lets go");
    let _ = ui.tap(Key::Up, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(value(&ui, KEYS_MODULE, "octave"), 1.0, "Up raises the octave");
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(value(&ui, KEYS_MODULE, "octave"), 0.0, "one undo step lowers it");
}

/// In learn mode a press on the keys, Space, Enter, and Up hold, latch,
/// move, and arm nothing, and the status line over them says they cannot
/// be learned
/// (panel-widgets.md, Keys).
#[test]
fn in_learn_mode_the_keys_say_they_cannot_be_learned() {
    let mut ui = keyboard();
    ui.send(Message::Learn(crate::learn::Message::Toggle));
    let c = key_point(&mut ui, 0);
    ui.move_to(c);
    assert_eq!(ui.app().alerts.status(), kudelma_canvas::KEYS_LEARN_HINT);
    ui.press();
    let _ = ui.redraw();
    assert_eq!(key(&ui, 1), 0.0, "nothing is held");
    assert!(ui.app().session.learn.armed().is_none(), "nothing is armed");
    ui.release();
    // The press put the keys on C; Space, Enter, and Up do nothing there.
    let _ = ui.key_down(Key::Space, false);
    let _ = ui.key_up(Key::Space);
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.tap(Key::Up, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 1), 0.0, "Space and Enter play nothing");
    assert_eq!(value(&ui, KEYS_MODULE, "octave"), 0.0, "Up moves no octave");
    assert!(ui.app().session.learn.armed().is_none(), "nothing is armed");
}

/// Keys held and latched build the panel's picture once: frames after it
/// move no value generation, so no GPU data is rebuilt each frame
/// (CONTRIBUTING.md, Working on the canvas and app).
#[test]
fn held_keys_build_no_new_picture_each_frame() {
    let mut ui = keyboard();
    let c = key_point(&mut ui, 0);
    ui.move_to(c);
    ui.press();
    let _ = ui.redraw();
    let e = key_point(&mut ui, 4);
    ui.move_to(e);
    let _ = ui.redraw();
    ui.release();
    ui.send(Message::Canvas(CanvasEvent::KeyLatch {
        module: KEYS_MODULE,
        widget: 0,
        key: 7,
    }));
    let _ = ui.redraw();
    let _ = ui.redraw();
    let before = ui.app().session.values.generation();
    for _ in 0..3 {
        let _ = ui.redraw();
    }
    assert_eq!(key(&ui, 8), 1.0, "G stays latched");
    assert_eq!(
        ui.app().session.values.generation(),
        before,
        "no frame moves the values"
    );
}

/// A key latched in another octave still holds its place: after Up, a
/// press or Space on it plays nothing new and lets go of nothing, its fill
/// is dimmed, and Enter releases the latch (panel-widgets.md, Keys, One
/// hold per key place).
#[test]
fn a_key_latched_in_another_octave_holds_its_place() {
    let mut ui = keyboard();
    let c = key_point(&mut ui, 0);
    ui.move_to(c);
    ui.press();
    ui.release();
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.tap(Key::Up, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 1), 1.0, "C4 is latched");
    let keys = |ui: &Ui| {
        ui.app()
            .session
            .values
            .get(KEYS_MODULE, 0)
            .and_then(|v| v.keys.clone())
            .expect("the keys")
    };
    assert!(keys(&ui).is_away(0), "its fill says it sounds in another octave");
    ui.move_to(c);
    ui.press();
    ui.release();
    let _ = ui.key_down(Key::Space, false);
    let _ = ui.key_up(Key::Space);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 1), 1.0, "a press and Space leave the latch");
    assert!(keys(&ui).is_latched(0) && keys(&ui).is_away(0));
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(key(&ui, 1), 0.0, "Enter lets go of it");
}
