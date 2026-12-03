//! Select lists on tiles, as the keyboard, the pointer, and a screen reader
//! meet them (panel-widgets.md, Select list; ui-layer.md, section 7, rules
//! 15 and 32).

use crate::a11y::tree::{list_id, tile_id};
use crate::ui_test::Ui;
use crate::{Message, learn};
use accesskit::{Action, Role};
use loom_core::ModuleId;
use loom_ui_core::{Key, Modifiers, UiId};

/// A window on `sine.ron` with a new module of `kind`, selected.
fn with_module(kind: &str) -> (Ui, u32) {
    let mut ui = Ui::open("sine.ron");
    let id = ui
        .app_mut()
        .session
        .controller
        .add_module(kind)
        .expect("a built-in module");
    ui.app_mut().commit();
    ui.send(Message::Canvas(loom_canvas::CanvasEvent::Select(vec![id.0])));
    let _ = ui.redraw();
    ui.centre_on(id.0);
    (ui, id.0)
}

/// The UI ID of the control for `param` on `module`'s tile.
fn control(module: u32, param: &str) -> UiId {
    tile_id(module).with("param").with(param)
}

/// The stored value of `param`.
fn value(ui: &Ui, module: u32, param: &str) -> f32 {
    let node = ui.app().session.controller.graph().node(ModuleId(module)).unwrap();
    node.params[node.descriptor.param_index(param).unwrap()]
}

/// True while the select `id` says its list is open.
fn is_open(ui: &mut Ui, id: &UiId) -> bool {
    ui.a11y_tree().node_by_id(id).expanded() == Some(true)
}

/// The part that has the focus, as a screen reader hears it.
fn focused(ui: &mut Ui) -> Option<UiId> {
    ui.a11y_tree().focused().ui_id().cloned()
}

/// A tile's list is a combo box that opens: Expand shows a list box the
/// control controls, in the tile, with one option per choice, the chosen one
/// the active descendant. A Click on an option picks it and closes the list,
/// in one undo step, and the focus stays on the control throughout.
#[test]
fn a_tiles_list_opens_and_picks_for_a_screen_reader() {
    let (mut ui, noise) = with_module("loom.osc.noise");
    let id = control(noise, "colour");
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!((node.role(), node.name()), (Role::ComboBox, Some("Colour")));
    assert_eq!((node.value(), node.expanded()), (Some("White"), Some(false)));
    assert!(node.offers(Action::Expand) && !node.offers(Action::Collapse));
    assert!(node.offers(Action::Increment) && node.offers(Action::Focus));
    assert!(!tree.has_part_under(&list_id(&id)), "a closed list has no nodes");

    ui.a11y_action(&id, Action::Expand);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!(node.expanded(), Some(true));
    assert!(node.offers(Action::Collapse) && !node.offers(Action::Expand));
    assert_eq!(node.controls(), [&list_id(&id)]);
    assert_eq!(node.active_descendant(), Some(&list_id(&id).with(0_u64)));
    assert!(tree.node_by_id(&id).is_focused(), "the control has the focus");
    let list = tree.node_by_id(&list_id(&id));
    assert_eq!((list.role(), list.name()), (Role::ListBox, Some("Colour")));
    let in_tile: Vec<_> = tree.node_by_id(&tile_id(noise)).all_children();
    assert!(
        in_tile.iter().any(|child| child.ui_id() == Some(&list_id(&id))),
        "the list is in the tile"
    );
    let options: Vec<_> = list.children();
    let names: Vec<_> = options.iter().filter_map(|option| option.name()).collect();
    assert_eq!(names, ["White", "Pink", "Brown"]);
    for (at, option) in options.iter().enumerate() {
        assert_eq!(option.role(), Role::ListBoxOption);
        assert_eq!(option.is_selected(), at == 0);
        assert!(option.offers(Action::Click) && option.bounds().is_some());
    }

    ui.a11y_action(&list_id(&id).with(2_u64), Action::Click);
    assert_eq!(value(&ui, noise, "colour"), 2.0);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!((node.value(), node.expanded()), (Some("Brown"), Some(false)));
    assert!(node.is_focused(), "the control still has the focus");
    assert!(!tree.has_part_under(&list_id(&id)));
    ui.send(Message::Undo);
    assert_eq!(value(&ui, noise, "colour"), 0.0, "one undo step");
}

/// Collapse closes an open list with no choice, and the highlight a screen
/// reader hears follows the keys.
#[test]
fn collapse_closes_a_tiles_list_with_no_choice() {
    let (mut ui, noise) = with_module("loom.osc.noise");
    let id = control(noise, "colour");
    ui.a11y_action(&id, Action::Expand);
    ui.tap(Key::Down, Modifiers::NONE);
    assert_eq!(
        ui.a11y_tree().node_by_id(&id).active_descendant(),
        Some(&list_id(&id).with(1_u64))
    );
    ui.a11y_action(&id, Action::Collapse);
    assert!(!is_open(&mut ui, &id));
    assert_eq!(value(&ui, noise, "colour"), 0.0);
    assert_eq!(focused(&mut ui), Some(id));
}

/// After Escape, Enter, and Alt with Up the focus is on the control, with
/// the list closed. Escape chooses nothing; the others choose the highlight.
#[test]
fn closing_a_list_by_keys_keeps_the_focus_on_its_control() {
    let (mut ui, noise) = with_module("loom.osc.noise");
    let id = control(noise, "colour");
    for (key, modifiers, chosen) in [
        (Key::Escape, Modifiers::NONE, 0.0),
        (Key::Enter, Modifiers::NONE, 1.0),
        (Key::Up, Modifiers::ALT, 2.0),
    ] {
        ui.a11y_action(&id, Action::Focus);
        ui.tap(Key::Space, Modifiers::NONE);
        assert!(is_open(&mut ui, &id));
        ui.tap(Key::Down, Modifiers::NONE);
        ui.tap(key, modifiers);
        assert!(!is_open(&mut ui, &id), "{key:?}");
        assert_eq!(value(&ui, noise, "colour"), chosen, "{key:?}");
        assert_eq!(focused(&mut ui), Some(id.clone()), "{key:?}");
    }
}

/// Tab in an open list picks the highlighted choice, closes the list, and
/// moves on to the tile's next control.
#[test]
fn tab_in_an_open_list_picks_and_moves_on() {
    let (mut ui, random) = with_module("loom.rand.random");
    let (mode, shape) = (control(random, "mode"), control(random, "shape"));
    ui.a11y_action(&mode, Action::Focus);
    ui.tap(Key::Space, Modifiers::NONE);
    ui.tap(Key::Down, Modifiers::NONE);
    ui.tap(Key::Tab, Modifiers::NONE);
    assert_eq!(value(&ui, random, "mode"), 1.0, "Walk is picked");
    assert!(!is_open(&mut ui, &mode));
    assert_eq!(focused(&mut ui), Some(shape));
}

/// With no pointer, and no Home, End, or Page key (some keyboards have
/// none): Tab to the tile, Enter into its controls, Space, Down and Up, and
/// Enter choose an option, and a closed list steps up and down.
#[test]
fn a_list_is_worked_by_plain_keys_alone() {
    let (mut ui, noise) = with_module("loom.osc.noise");
    let id = control(noise, "colour");
    let none = Modifiers::NONE;
    ui.send(Message::Canvas(loom_canvas::CanvasEvent::Select(Vec::new())));
    let _ = ui.redraw();
    for _ in 0..200 {
        ui.tap(Key::Tab, none);
        if ui.app().session.selection.contains(&noise) {
            break;
        }
    }
    assert!(ui.app().session.selection.contains(&noise), "Tab reaches the tile");
    ui.tap(Key::Enter, none);
    assert_eq!(focused(&mut ui), Some(id.clone()), "Enter goes to its control");
    ui.tap(Key::Space, none);
    assert!(is_open(&mut ui, &id));
    for key in [Key::Down, Key::Down, Key::Up] {
        ui.tap(key, none);
    }
    ui.tap(Key::Enter, none);
    assert_eq!(value(&ui, noise, "colour"), 1.0);
    ui.tap(Key::Up, none);
    assert_eq!(value(&ui, noise, "colour"), 2.0, "a closed list steps up");
    ui.tap(Key::Down, none);
    assert_eq!(value(&ui, noise, "colour"), 1.0, "and down");
    assert!(!is_open(&mut ui, &id));
}

/// MIDI Note's Mode offers the two choices its voice count uses. Picking one
/// in the open list, and stepping the closed list, store that choice's own
/// number, at one voice and at eight.
#[test]
fn a_list_with_choices_by_count_stores_the_choice_it_shows() {
    let (mut ui, note) = with_module("loom.midi.note");
    let id = control(note, "mode");
    for (voices, names, stored) in [
        (1.0, ["Legato", "Retrigger"], [2.0, 3.0]),
        (8.0, ["Oldest", "Quietest"], [0.0, 1.0]),
    ] {
        ui.a11y_set_value(&control(note, "voices"), voices);
        ui.a11y_action(&id, Action::Expand);
        let tree = ui.a11y_tree();
        let shown: Vec<_> = tree
            .node_by_id(&list_id(&id))
            .children()
            .iter()
            .filter_map(|option| option.name().map(str::to_string))
            .collect();
        assert_eq!(shown, names, "{voices} voices");
        ui.a11y_action(&list_id(&id).with(1_u64), Action::Click);
        assert_eq!(value(&ui, note, "mode"), stored[1], "{voices} voices");
        assert_eq!(ui.a11y_tree().node_by_id(&id).value(), Some(names[1]));
        ui.a11y_action(&id, Action::Focus);
        ui.tap(Key::Down, Modifiers::NONE);
        assert_eq!(value(&ui, note, "mode"), stored[0], "{voices} voices");
        ui.tap(Key::Up, Modifiers::NONE);
        assert_eq!(value(&ui, note, "mode"), stored[1], "{voices} voices");
    }
}

/// An inert list, bound to an empty slot, offers nothing to open and says
/// why. A request to open it anyway opens nothing.
#[test]
fn an_inert_list_does_not_open_and_says_why() {
    let (mut ui, noise) = with_module("loom.osc.noise");
    let id = control(noise, "colour");
    let mut scene = ui.app().session.scene.modules().to_vec();
    let tile = scene.iter_mut().find(|tile| tile.id == noise).unwrap();
    tile.panel.widgets[0].inert = true;
    ui.app_mut().session.scene = loom_canvas::Scene::new(scene, Vec::new());
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!(node.role(), Role::ComboBox);
    for action in [Action::Expand, Action::Increment, Action::Click] {
        assert!(!node.offers(action), "{action:?}");
    }
    assert!(node.description().is_some_and(|why| !why.is_empty()), "it says why");
    ui.a11y_action(&id, Action::Expand);
    assert!(!ui.a11y_tree().has_part_under(&list_id(&id)));
}

/// In MIDI learn mode, Space on a list's control, reached by the keys, arms
/// its parameter and opens no list, and a screen reader's Expand opens none.
#[test]
fn midi_learn_by_keys_arms_a_list_and_does_not_open_it() {
    let (mut ui, noise) = with_module("loom.osc.noise");
    let id = control(noise, "colour");
    ui.a11y_action(&id, Action::Focus);
    ui.send(Message::Learn(learn::Message::Toggle));
    let _ = ui.redraw();
    ui.tap(Key::Space, Modifiers::NONE);
    assert!(!is_open(&mut ui, &id));
    assert!(ui.app().session.learn.armed().is_some(), "the parameter is armed");
    ui.a11y_action(&id, Action::Expand);
    assert!(!is_open(&mut ui, &id));
}

/// Alt with Down on a growable tile resizes the tile, as with no list
/// focused, and opens no list (panel-widgets.md, Select list, Keyboard).
#[test]
fn alt_and_an_arrow_on_a_growable_tile_resize_it() {
    let (mut ui, scope) = with_module("loom.display.xy");
    let id = control(scope, "range");
    ui.a11y_action(&id, Action::Focus);
    let height = |ui: &Ui| ui.app().session.scene.module(scope).unwrap().bounds().height;
    let (before, chosen) = (height(&ui), value(&ui, scope, "range"));
    ui.tap(Key::Down, Modifiers::ALT);
    let _ = ui.redraw();
    assert!(height(&ui) > before, "the tile grew");
    assert!(!is_open(&mut ui, &id));
    assert_eq!(value(&ui, scope, "range"), chosen);
}
