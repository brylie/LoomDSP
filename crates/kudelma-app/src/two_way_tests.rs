//! Two-way boxes on tiles, as the pointer, the keyboard, and a screen
//! reader meet them, on `test.two-way` and on Shift Register
//! (panel-widgets.md, Two-way box).

use crate::Message;
use crate::a11y::tree::tile_id;
use crate::ui_test::{Ui, key_press, key_released};
use accesskit::{Action, Role};
use kudelma_core::{ModuleId, param};
use kudelma_modules::logic::SHIFT_REGISTER;
use kudelma_modules::test_modules::TWO_WAY;
use kudelma_ui_core::{Key, Modifiers, UiId};

/// A window on `sine.ron` with a `test.two-way` module, selected and in
/// view.
fn with_two_way() -> (Ui, u32) {
    let mut ui = Ui::open("sine.ron");
    let id = ui
        .app_mut()
        .session
        .controller
        .add_module(&TWO_WAY)
        .expect("a test module");
    ui.app_mut().commit();
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![id.0])));
    let _ = ui.redraw();
    ui.centre_on(id.0);
    (ui, id.0)
}

/// The UI ID of the two-way box for Time mode.
fn time_mode(module: u32) -> UiId {
    tile_id(module).with("param").with("time_mode")
}

/// Clicks the middle of the Time mode box on the canvas.
fn click(ui: &mut Ui, module: u32) {
    let at = ui.control(module, "time_mode");
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.redraw();
}

/// The stored value of Time mode.
fn stored(ui: &Ui, module: u32) -> f32 {
    let node = ui.app().session.controller.graph().node(ModuleId(module)).unwrap();
    node.params[param!(TWO_WAY, "time_mode").index()]
}

/// A click on a two-way box changes to the other choice at once, with no
/// list, and one undo puts it back.
#[test]
fn a_click_changes_to_the_other_choice_in_one_undo_step() {
    let (mut ui, module) = with_two_way();
    let id = time_mode(module);
    click(&mut ui, module);
    assert_eq!(stored(&ui, module), 1.0, "Notes");
    assert_eq!(ui.a11y_tree().node_by_id(&id).expanded(), None, "no list opens");
    let _ = ui.app_mut().send(Message::Undo);
    assert_eq!(stored(&ui, module), 0.0, "one undo is back to Seconds");
}

/// A double-click is two changes, which ends where it began: it does not
/// reset to the default, as other controls do.
#[test]
fn a_double_click_changes_twice_and_does_not_reset() {
    let (mut ui, module) = with_two_way();
    click(&mut ui, module);
    let at = ui.control(module, "time_mode");
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.press();
    let _ = ui.release();
    assert_eq!(stored(&ui, module), 1.0, "three clicks: Notes, not the default");
}

/// Focused, Down and Right pick the second choice and Up and Left the first,
/// stopping at the ends; Space and Enter change to the other choice, and a
/// held key changes it once.
#[test]
fn the_keys_set_its_ends_and_space_changes_it_once() {
    let (mut ui, module) = with_two_way();
    let id = time_mode(module);
    ui.a11y_action(&id, Action::Focus);
    let none = Modifiers::NONE;
    for (key, now) in [
        (Key::Down, 1.0),
        (Key::Down, 1.0),
        (Key::Up, 0.0),
        (Key::Up, 0.0),
        (Key::Right, 1.0),
        (Key::Left, 0.0),
    ] {
        let _ = ui.tap(key, none);
        assert_eq!(stored(&ui, module), now, "{key:?}");
    }
    let _ = ui.tap(Key::Space, none);
    assert_eq!(stored(&ui, module), 1.0, "Space");
    let _ = ui.tap(Key::Enter, none);
    assert_eq!(stored(&ui, module), 0.0, "Enter");
    let _ = ui.step(&[key_press(Key::Space, none, None, false)]);
    for _ in 0..3 {
        let _ = ui.step(&[key_press(Key::Space, none, None, true)]);
    }
    let _ = ui.step(&[key_released(Key::Space, none)]);
    assert_eq!(stored(&ui, module), 1.0, "a held Space changes it once");
}

/// A screen reader meets a button named by its caption and choice, "Time
/// mode: Seconds", with "Press for Notes." as its description and no
/// pressed state. A Click changes it, and its name follows.
#[test]
fn a_screen_reader_meets_a_button_whose_name_follows_the_choice() {
    let (mut ui, module) = with_two_way();
    let id = time_mode(module);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!((node.role(), node.name()), (Role::Button, Some("Time mode: Seconds")));
    assert_eq!(node.description(), Some("Press for Notes."));
    assert_eq!(node.toggled(), None, "no pressed state");
    assert!(node.offers(Action::Click) && !node.offers(Action::Expand));
    assert!(node.children().is_empty(), "no options inside");

    ui.a11y_action(&id, Action::Click);
    assert_eq!(stored(&ui, module), 1.0);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!(node.name(), Some("Time mode: Notes"));
    assert_eq!(node.description(), Some("Press for Seconds."));
}

/// A sub-patch whose tile exposes a `test.two-way` module's Time mode.
const EXPOSED: &str = r#"Patch(
    version: 1,
    subpatches: {
        "timing": SubPatch(
            metadata: Metadata(name: "Timing"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in")),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
                PatchModule(id: 9, kind: "test.two-way@1"),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (9, "in")),
                PatchCable(from: (9, "out"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "Time mode", module: 9, param: "time_mode")],
        ),
    },
    modules: [
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("timing")),
    ],
)"#;

/// On a surface a two-way box is the same control as on its tile: drawn
/// as one, and a click there changes the choice inside in one undo step
/// (panel-widgets.md, Two-way box, On a surface).
#[test]
fn a_click_on_a_surface_changes_the_choice_as_on_its_tile() {
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(EXPOSED));
    ui.resize(1400.0, 1200.0);
    let _ = ui.redraw();
    ui.centre_on(2);
    let shown = |ui: &Ui| ui.app().session.values.get(2, 0).map(|value| value.position);
    let kind = &ui.app().session.scene.module(2).expect("the tile").panel.widgets[0].kind;
    assert!(
        matches!(kind, kudelma_canvas::WidgetViewKind::TwoWay { .. }),
        "{kind:?}"
    );
    assert_eq!(shown(&ui), Some(0.0), "Seconds");
    let rect = ui
        .app()
        .session
        .scene
        .module(2)
        .and_then(|m| m.widget_bounds(0))
        .expect("the box");
    let at = ui.canvas().to_window(rect.center());
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.redraw();
    assert_eq!(shown(&ui), Some(1.0), "Notes");
    let _ = ui.app_mut().send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(shown(&ui), Some(0.0), "one undo is back to Seconds");
}

/// A second click at the same point on Shift Register's Source flips it
/// back, close to either end of the box: Change hides on Input, and no
/// control in Source's row moves (logic-and-gate-tools.md, Shift Register,
/// Panel).
#[test]
fn a_second_click_at_the_same_point_flips_source_back() {
    let mut ui = Ui::open("sine.ron");
    let module = ui
        .app_mut()
        .session
        .controller
        .add_module(&SHIFT_REGISTER)
        .expect("a built-in module");
    ui.app_mut().commit();
    let _ = ui.redraw();
    ui.centre_on(module.0);
    let source = |ui: &Ui| {
        let node = ui.app().session.controller.graph().node(module).unwrap();
        node.params[param!(SHIFT_REGISTER, "source").index()]
    };
    // Where the row's three controls stand on the canvas.
    let row = |ui: &Ui| {
        ["mode", "source", "length"].map(|name| {
            let index = SHIFT_REGISTER.panel.widgets.iter().position(|w| w.binds(name));
            let tile = ui.app().session.scene.module(module.0).expect("the tile");
            tile.widget_bounds(index.expect("on the panel")).expect("shown")
        })
    };
    let still = row(&ui);
    for share in [0.05, 0.95] {
        let rect = still[1];
        let point = kudelma_ui_core::Point::new(rect.x + rect.width * share, rect.center().y);
        let at = ui.canvas().to_window(point);
        let _ = ui.move_to(at);
        for expected in [1.0, 0.0] {
            let _ = ui.press();
            let _ = ui.release();
            let _ = ui.redraw();
            assert_eq!(source(&ui), expected, "at {share} of the box");
            assert_eq!(row(&ui), still, "the row stays");
        }
    }
}
