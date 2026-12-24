//! Tests for choice lists in the Panel pane (panels.md, The Panel pane, Choice
//! lists).

use super::{FRONT_PANEL, controls_id, focused, go_inside, named, patch, tap, toggle, value};
use crate::a11y::tree::{list_id, tile_id};
use crate::canvas::View;
use crate::ui_test::{Input, Ui};
use crate::{CanvasEvent, Message, Source, style};
use accesskit::{Action, ActionRequest, NodeId, Role, TreeId};
use kudelma_patch::{ItemIndex, ModulePath, Patch};
use kudelma_ui_core::{Key, Modifiers, Point, PointerEvent, ScrollDelta, UiId};

/// Longer than arrow presses take to be a step of their own.
const GROUP: std::time::Duration = std::time::Duration::from_secs(1);

/// The front panel's item for the choice list.
const COLOUR: &str = "Exposed(name: \"Colour\", module: 6, param: \"colour\"),";

/// A patch with a choice list, "Colour", on the front panel: the last item
/// when `last`, or else the one before it.
fn choices(last: bool) -> String {
    let gate = "Exposed(name: \"Gate\", module: 3, param: \"on\"),";
    let items = if last {
        format!("{gate} {COLOUR}")
    } else {
        format!("{COLOUR} {gate}")
    };
    let noise = "PatchModule(id: 6, kind: \"core.osc.noise@1\", position: Some((600.0, 400.0))),";
    patch(false)
        .replace("PatchModule(id: 4,", &format!("{noise} PatchModule(id: 4,"))
        .replace(gate, &items)
}

/// `text` in a window with the pane open, and the UI ID of "Colour" in it.
fn window_on(text: &str) -> (Ui, UiId) {
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(text));
    let _ = ui.redraw();
    toggle(&mut ui);
    let id = colour(&ui);
    (ui, id)
}

/// [`choices`], with "Colour" before the last item, in a window.
fn with_choices() -> (Ui, UiId) {
    window_on(&choices(false))
}

/// The UI ID of "Colour" in the pane.
fn colour(ui: &Ui) -> UiId {
    let (tile, widget) = named(ui.app(), FRONT_PANEL, "Colour");
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_widget_ids(&snapshot);
    ids.get(tile, widget).expect("a UI ID").clone()
}

/// The UI ID of the same list on the module's own tile.
fn on_tile() -> UiId {
    tile_id(6).with("param").with("colour")
}

/// True while the select `id` says its list is open.
fn is_open(ui: &mut Ui, id: &UiId) -> bool {
    ui.a11y_tree().node_by_id(id).expanded() == Some(true)
}

/// The centre of row `at` of the open list of `id`, where a screen reader
/// finds the row.
fn row(ui: &mut Ui, id: &UiId, at: u64) -> Point {
    let tree = ui.a11y_tree();
    let bounds = tree.node_by_id(&list_id(id).with(at)).bounds().expect("a place");
    let centre = |from: f64, to: f64| ((from + to) / 2.0) as f32;
    Point::new(centre(bounds.x0, bounds.x1), centre(bounds.y0, bounds.y1))
}

/// Presses and releases the left button at `at`.
fn click(ui: &mut Ui, at: Point) {
    ui.move_to(at);
    ui.press();
    ui.release();
    let _ = ui.redraw();
}

/// Turns the wheel by `y` pixels over `at`.
fn wheel(ui: &mut Ui, at: Point, y: f32) {
    ui.move_to(at);
    let delta = ScrollDelta::Pixels { x: 0.0, y };
    ui.step(&[Input::pointer(PointerEvent::Scrolled(delta))]);
    let _ = ui.redraw();
}

/// Sends a screen reader's `action` on `node`, also when the tree no longer
/// has it.
fn late(ui: &mut Ui, node: NodeId, action: Action) {
    let _ = ui.accessibility_turn(kudelma_ui::AccessEvent::Action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: node,
        data: None,
    }));
    let _ = ui.redraw();
}

/// Opens the list of `id` with its second choice highlighted, and returns
/// the nodes of its control and of that choice.
fn open_on_second(ui: &mut Ui, id: &UiId) -> (NodeId, NodeId) {
    ui.a11y_action(id, Action::Expand);
    tap(ui, Key::Down, Modifiers::NONE);
    assert!(is_open(ui, id));
    assert!(ui.app().a11y.list.is_some());
    (ui.node_of(id), ui.node_of(&list_id(id).with(1_u64)))
}

/// Checks that neither the list `in_pane` nor the one on the tile is open,
/// after what `how` says.
fn check_gone(ui: &mut Ui, in_pane: &UiId, how: &str) {
    // An update starts by reading which list is open.
    ui.send(Message::Tick);
    assert_eq!(ui.app().a11y.list, None, "{how}");
    let tree = ui.a11y_tree();
    assert!(!tree.has_part_under(&list_id(&on_tile())), "{how}");
    assert!(!tree.has_part_under(&list_id(in_pane)), "{how}");
}

/// A choice list in the pane opens for a screen reader as one on a tile
/// does: Expand moves the focus to it, its list box is in the pane beside
/// it, and a Click on an option picks it in one undo step.
#[test]
fn a_choice_list_in_the_pane_opens_for_a_screen_reader() {
    let (mut ui, id) = with_choices();
    assert_eq!(
        list_id(&id).with(2_u64).to_string(),
        "surface/controls/4294967295/exposed/Colour/list/2"
    );
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!((node.role(), node.name()), (Role::ComboBox, Some("Colour")));
    assert_eq!((node.value(), node.expanded()), (Some("White"), Some(false)));
    assert!(node.offers(Action::Expand));

    ui.a11y_action(&id, Action::Expand);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!(node.expanded(), Some(true));
    assert!(node.is_focused(), "the control has the focus");
    assert_eq!(node.controls(), [&list_id(&id)]);
    assert_eq!(node.active_descendant(), Some(&list_id(&id).with(0_u64)));
    let list = tree.node_by_id(&list_id(&id));
    assert_eq!((list.role(), list.name()), (Role::ListBox, Some("Colour")));
    let in_pane = tree.node_by_id(&controls_id()).children();
    assert!(
        in_pane.iter().any(|child| child.ui_id() == Some(&list_id(&id))),
        "the list is in the pane, beside its control"
    );
    let names: Vec<_> = list.children().iter().filter_map(|option| option.name()).collect();
    assert_eq!(names, ["White", "Pink", "Brown"]);

    ui.a11y_action(&list_id(&id).with(2_u64), Action::Click);
    assert_eq!(value(&ui, 6, "colour"), 2.0);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!((node.value(), node.expanded()), (Some("Brown"), Some(false)));
    assert!(node.is_focused(), "the control still has the focus");
    ui.send(Message::Undo);
    assert_eq!(value(&ui, 6, "colour"), 0.0, "one undo step");
}

/// An open choice list in the pane closes on the first Escape, though the
/// pointer rests on Undo with its hover text showing: the
/// list is a popup that takes Escape at once, as an open select of the
/// runtime's does (ui-layer.md, section 5, rule 11).
#[test]
fn an_open_choice_list_closes_before_pointer_text_hides() {
    let (mut ui, id) = with_choices();
    ui.a11y_action(&id, Action::Focus);
    let undo = crate::toolbar::toolbar_id().with("undo");
    let at = ui.field(&undo);
    ui.move_to(at);
    let _ = ui.redraw();
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert!(is_open(&mut ui, &id));
    let shown = ui.runtime().hover_text().map(|(source, _)| source.clone());
    assert_eq!(shown, Some(undo), "Undo's text shows");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(!is_open(&mut ui, &id), "closed by the first Escape");
    assert_eq!(focused(&mut ui), "Colour");
}

/// Keys in a choice list of the pane: Space opens it, the arrows move the
/// highlight a screen reader hears, Escape chooses nothing and keeps the
/// keys in the pane, and Enter chooses. A press on a row picks it, where
/// the screen reader finds the row.
#[test]
fn a_choice_list_in_the_pane_takes_keys_and_presses() {
    let (mut ui, id) = with_choices();
    ui.a11y_action(&id, Action::Focus);
    let _ = ui.redraw();
    for (key, chosen) in [(Key::Escape, 0.0), (Key::Enter, 1.0)] {
        tap(&mut ui, Key::Space, Modifiers::NONE);
        assert!(is_open(&mut ui, &id), "{key:?}");
        tap(&mut ui, Key::Down, Modifiers::NONE);
        let tree = ui.a11y_tree();
        assert_eq!(
            tree.node_by_id(&id).active_descendant(),
            Some(&list_id(&id).with(1_u64))
        );
        tap(&mut ui, key, Modifiers::NONE);
        assert!(!is_open(&mut ui, &id), "{key:?}");
        assert_eq!(value(&ui, 6, "colour"), chosen, "{key:?}");
        assert_eq!(focused(&mut ui), "Colour", "{key:?}");
    }
    ui.a11y_action(&id, Action::Expand);
    let at = row(&mut ui, &id, 2);
    ui.move_to(at);
    ui.press();
    ui.release();
    let _ = ui.redraw();
    assert_eq!(value(&ui, 6, "colour"), 2.0, "the row pressed");
    assert!(!is_open(&mut ui, &id));
}

/// Collapse closes a list in the pane with no choice, and the keys stay on
/// its control.
#[test]
fn collapse_closes_a_list_in_the_pane_with_no_choice() {
    let (mut ui, id) = with_choices();
    open_on_second(&mut ui, &id);
    let node = ui.a11y_tree();
    let node = node.node_by_id(&id);
    assert!(node.offers(Action::Collapse) && !node.offers(Action::Expand));
    ui.a11y_action(&id, Action::Collapse);
    check_gone(&mut ui, &id, "Collapse");
    assert_eq!(value(&ui, 6, "colour"), 0.0);
    assert_eq!(focused(&mut ui), "Colour");
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert!(node.offers(Action::Expand) && !node.offers(Action::Collapse));
}

/// An inert list in the pane offers nothing to open, and a request to open it
/// anyway opens nothing. Today a patch cannot make one: a role has no parameter
/// with named choices, so an empty slot has no list. The test sets it by hand.
#[test]
fn an_inert_list_in_the_pane_does_not_open() {
    let (mut ui, id) = with_choices();
    let (_, widget) = named(ui.app(), FRONT_PANEL, "Colour");
    let mut tile = ui.app().session.pane.scene.modules()[0].clone();
    tile.panel.widgets[widget].inert = true;
    ui.app_mut().session.pane.scene = kudelma_canvas::Scene::panel(tile);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!(node.role(), Role::ComboBox);
    for action in [Action::Expand, Action::Increment, Action::Click] {
        assert!(!node.offers(action), "{action:?}");
    }
    assert!(node.description().is_some_and(|why| !why.is_empty()), "it says why");
    ui.a11y_action(&id, Action::Expand);
    assert!(!ui.a11y_tree().has_part_under(&list_id(&id)));
    assert_eq!(ui.app().a11y.list, None);
}

/// A closed list in the pane steps in the order the open list shows and stops
/// at the ends. A press is one undo step, and presses in quick succession are
/// one together (undo.md). The panel does not scroll.
#[test]
fn a_closed_list_in_the_pane_steps_one_choice_a_press() {
    let (mut ui, id) = with_choices();
    ui.a11y_action(&id, Action::Focus);
    let _ = ui.redraw();
    let origin = ui.pane().expect("the pane").camera.origin;
    for (next, before) in [(Key::Down, Key::Up), (Key::Right, Key::Left)] {
        for (key, chosen) in [
            (next, 1.0),
            (next, 2.0),
            (next, 2.0),
            (before, 1.0),
            (before, 0.0),
            (before, 0.0),
        ] {
            let (was, steps) = (value(&ui, 6, "colour"), ui.app().session.edits.history.len());
            tap(&mut ui, key, Modifiers::NONE);
            assert_eq!(value(&ui, 6, "colour"), chosen, "{key:?}");
            assert!(!is_open(&mut ui, &id), "{key:?}");
            let _ = ui.wake_after(GROUP);
            let added = ui.app().session.edits.history.len() - steps;
            assert_eq!(added, usize::from(was != chosen), "{key:?}");
            if was != chosen {
                ui.send(Message::Undo);
                assert_eq!(value(&ui, 6, "colour"), was, "{key:?}");
                ui.send(Message::Redo);
                assert_eq!(value(&ui, 6, "colour"), chosen, "{key:?}");
            }
        }
    }
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Down, Modifiers::NONE);
    assert_eq!(value(&ui, 6, "colour"), 2.0);
    ui.send(Message::Undo);
    assert_eq!(value(&ui, 6, "colour"), 0.0, "two quick presses");
    for (action, chosen) in [
        (Action::Increment, 1.0),
        (Action::Increment, 2.0),
        (Action::Decrement, 1.0),
    ] {
        ui.a11y_action(&id, action);
        assert_eq!(value(&ui, 6, "colour"), chosen, "{action:?}");
    }
    assert_eq!(ui.pane().expect("the pane").camera.origin, origin, "no scrolling");
    assert_eq!(focused(&mut ui), "Colour");
}

/// Tab in an open list of the pane picks the highlighted choice, closes the
/// list, and moves on to the next control, or out of the pane after the
/// last. Shift+Tab picks too and moves back.
#[test]
fn tab_in_an_open_list_of_the_pane_picks_and_moves_on() {
    for (last, held, lands) in [
        (false, Modifiers::NONE, Some("Gate")),
        (false, Modifiers::SHIFT, Some("Resonance")),
        (true, Modifiers::NONE, None),
    ] {
        let (mut ui, id) = window_on(&choices(last));
        open_on_second(&mut ui, &id);
        tap(&mut ui, Key::Tab, held);
        assert_eq!(value(&ui, 6, "colour"), 1.0, "{lands:?}: Pink is picked");
        check_gone(&mut ui, &id, "Tab");
        match lands {
            Some(name) => assert_eq!(focused(&mut ui), name),
            None => {
                assert!(!ui.app().view_has_focus(View::Pane), "out of the pane");
                let tabs = ui.runtime().focused().expect("the tabs").clone();
                assert!(tabs.is_under(&crate::tabs::tabs_id()), "{tabs}");
            }
        }
        ui.send(Message::Undo);
        assert_eq!(value(&ui, 6, "colour"), 0.0, "{lands:?}: one undo step");
    }
}

/// What ends a list open in the pane: the pane closes, its level goes, the
/// patch is replaced, or the player presses or moves a screen reader's focus
/// elsewhere. Nothing is chosen, the list is in no tree, and a screen
/// reader's late Click or Collapse does nothing. Opened again, it starts on
/// the choice in use.
#[test]
fn what_ends_a_list_in_the_pane() {
    /// What happens while the list is open.
    type End = fn(&mut Ui);
    let ends: [(&str, End); 8] = [
        ("the pane closed", |ui| {
            ui.send(Message::TogglePane);
        }),
        ("the Panel button", |ui| toggle(ui)),
        ("another level", |ui| go_inside(ui, 1)),
        ("New", |ui| assert!(ui.app_mut().replace(Source::Empty))),
        ("Open", |ui| {
            let same = Patch::from_ron(&choices(false)).expect("the patch");
            assert!(ui.app_mut().replace(Source::Recovered(Box::new(same))));
        }),
        ("a press on the canvas", |ui| {
            let at = ui.control(2, "resonance");
            click(ui, at);
        }),
        ("a press on another control of the pane", |ui| {
            let at = ui.pane_control("Cutoff");
            click(ui, at);
        }),
        ("a screen reader's Focus on the canvas", |ui| {
            ui.a11y_action(&tile_id(2).with("param").with("resonance"), Action::Focus);
        }),
    ];
    for (how, end) in ends {
        let (mut ui, id) = with_choices();
        let (control, second) = open_on_second(&mut ui, &id);
        end(&mut ui);
        // Before anything else reaches the app, a late Click finds no list.
        late(&mut ui, second, Action::Click);
        check_gone(&mut ui, &id, how);
        for (node, action) in [(second, Action::Click), (control, Action::Collapse)] {
            late(&mut ui, node, action);
            check_gone(&mut ui, &id, how);
        }
        if how == "New" {
            continue;
        }
        assert_eq!(value(&ui, 6, "colour"), 0.0, "{how}: nothing is chosen");
        // Back to the front panel, in an open pane: the list is closed.
        ui.send(Message::OpenLevel(ModulePath::root()));
        if ui.pane().is_none() {
            ui.send(Message::TogglePane);
        }
        let _ = ui.redraw();
        check_gone(&mut ui, &id, how);
        let again = colour(&ui);
        ui.a11y_action(&again, Action::Expand);
        let tree = ui.a11y_tree();
        let highlight = tree.node_by_id(&again).active_descendant().cloned();
        assert_eq!(highlight, Some(list_id(&again).with(0_u64)), "{how}: opened again");
    }
}

/// A list on a tile's own control ends in the same ways from the pane: a
/// press there, and a screen reader's Focus there. Only one list is open at a
/// time.
#[test]
fn the_pane_ends_a_list_on_a_tile() {
    for how in ["press", "Focus", "Expand"] {
        let (mut ui, id) = with_choices();
        ui.centre_on(6);
        let tile = on_tile();
        let (_, second) = open_on_second(&mut ui, &tile);
        match how {
            "press" => {
                let at = ui.pane_control("Cutoff");
                click(&mut ui, at);
            }
            "Focus" => ui.a11y_action(&id, Action::Focus),
            _ => ui.a11y_action(&id, Action::Expand),
        }
        let _ = ui.redraw();
        assert!(!is_open(&mut ui, &tile), "{how}");
        assert!(!ui.a11y_tree().has_part_under(&list_id(&tile)), "{how}");
        assert_eq!(value(&ui, 6, "colour"), 0.0, "{how}: nothing is chosen");
        assert_eq!(is_open(&mut ui, &id), how == "Expand", "{how}");
        late(&mut ui, second, Action::Click);
        assert_eq!(value(&ui, 6, "colour"), 0.0, "{how}: a late Click");
        if how == "Expand" {
            ui.a11y_action(&list_id(&id).with(2_u64), Action::Click);
            assert_eq!(value(&ui, 6, "colour"), 2.0, "the pane's list picks");
            // And the other way round.
            ui.a11y_action(&id, Action::Expand);
            ui.a11y_action(&tile, Action::Expand);
            assert!(!is_open(&mut ui, &id) && is_open(&mut ui, &tile));
            ui.a11y_action(&list_id(&tile).with(1_u64), Action::Click);
            assert_eq!(value(&ui, 6, "colour"), 1.0, "the tile's list picks");
        }
    }
}

/// Undo that takes the control of an open list off the panel takes the list
/// away, and so does taking its item off. The keys stay on the pane.
#[test]
fn a_list_goes_with_its_control() {
    for undo in [true, false] {
        let text = choices(true).replace(COLOUR, "");
        let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&text));
        let _ = ui.redraw();
        ui.send(Message::Canvas(CanvasEvent::Select(vec![6])));
        let _ = ui.redraw();
        let row = crate::inspector::ids::row(6, crate::inspector::ids::Kind::Param, "colour");
        crate::surface::app_tests::press(&mut ui, &crate::inspector::ids::expose(&row, false));
        toggle(&mut ui);
        let id = colour(&ui);
        let (_, second) = open_on_second(&mut ui, &id);
        if undo {
            ui.send(Message::Undo);
        } else {
            let item = ui.app().session.hierarchy.exposed_items(FRONT_PANEL).last();
            let ItemIndex(item) = item.map(|(index, _)| index).expect("Colour");
            ui.app_mut().unexpose(FRONT_PANEL.0, item);
        }
        let _ = ui.redraw();
        check_gone(&mut ui, &id, "its control went");
        assert_eq!(focused(&mut ui), "Controls", "undo: {undo}");
        late(&mut ui, second, Action::Click);
        assert_eq!(value(&ui, 6, "colour"), 0.0, "undo: {undo}");
    }
}

/// In a titled frame, a list's open list box is in the frame's group, beside
/// its control.
#[test]
fn a_list_in_a_frame_of_the_pane_is_in_its_group() {
    let panel = r#"panel: Some(Panel(size: (20, 8),
            widgets: [
                Widget(kind: Knob, at: (0, 0), bind: "Cutoff"),
                Widget(kind: Knob, at: (4, 0), bind: "Resonance"),
                Widget(kind: Select, at: (9, 2), bind: "Colour"),
                Widget(kind: Button, at: (0, 4), bind: "Gate"),
            ],
            frames: [Frame(at: (8, 1), size: (8, 6), title: Some("Tone"))],
        )),
    )"#;
    let text = choices(false);
    let text = format!("{}{panel}", text.strip_suffix(')').expect("the end"));
    let (mut ui, id) = window_on(&text);
    ui.a11y_action(&id, Action::Expand);
    let tree = ui.a11y_tree();
    assert!(tree.node_by_id(&id).all_children().is_empty());
    let pane = tree.node_by_id(&controls_id()).children();
    let group = pane.iter().find(|node| node.name() == Some("Tone"));
    let group = group.expect("the frame's group");
    assert_eq!(group.role(), Role::Group);
    let inside: Vec<_> = group
        .children()
        .iter()
        .filter_map(|node| node.ui_id().cloned())
        .collect();
    assert_eq!(inside, [id.clone(), list_id(&id)]);
}

/// On a panel larger than the pane, scrolled to a list low on it, the open
/// list is inside the part beside the scrollbars, a press where a screen
/// reader finds a row picks it, and a wheel step elsewhere or a press in a
/// gutter closes it with no choice.
#[test]
fn a_list_in_a_scrolled_pane_stays_in_it() {
    let panel = r#"panel: Some(Panel(size: (40, 60), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "Cutoff"),
            Widget(kind: Knob, at: (4, 0), bind: "Resonance"),
            Widget(kind: Select, at: (35, 56), bind: "Colour"),
            Widget(kind: Button, at: (8, 0), bind: "Gate"),
        ])),
    )"#;
    let text = choices(false);
    let text = format!("{}{panel}", text.strip_suffix(')').expect("the end"));
    let (mut ui, id) = window_on(&text);
    ui.resize(style::WINDOW_MIN.width, 760.0);
    let _ = ui.redraw();
    let start = ui.pane().expect("the pane").camera.origin;
    let open = |ui: &mut Ui| {
        ui.a11y_action(&id, Action::Expand);
        let _ = ui.redraw();
        assert!(is_open(ui, &id));
    };
    open(&mut ui);
    let pane = ui.pane().expect("the pane");
    assert!(
        pane.camera.origin.x > start.x && pane.camera.origin.y > start.y,
        "scrolled both ways to the list"
    );
    let gutter = kudelma_style::DARK.scroll_gutter();
    let (right, bottom) = (
        pane.bounds.x + pane.bounds.width - gutter,
        pane.bounds.y + pane.bounds.height - gutter,
    );
    let tree = ui.a11y_tree();
    let list = tree.node_by_id(&list_id(&id)).bounds().expect("a place");
    assert!(
        list.x0 as f32 >= pane.bounds.x
            && list.y0 as f32 >= pane.bounds.y
            && list.x1 as f32 <= right
            && list.y1 as f32 <= bottom,
        "{list:?} in {:?}",
        pane.bounds
    );
    for at in [2, 0, 1] {
        let place = row(&mut ui, &id, at);
        click(&mut ui, place);
        assert_eq!(value(&ui, 6, "colour"), at as f32, "row {at}");
        assert!(!is_open(&mut ui, &id));
        open(&mut ui);
    }
    let away = Point::new(pane.bounds.x + 10.0, pane.bounds.y + 10.0);
    let in_gutter = Point::new(right + gutter / 2.0, pane.bounds.y + 20.0);
    for how in ["a wheel step", "a press in a gutter"] {
        if !is_open(&mut ui, &id) {
            open(&mut ui);
        }
        if how == "a wheel step" {
            wheel(&mut ui, away, 20.0);
        } else {
            click(&mut ui, in_gutter);
        }
        check_gone(&mut ui, &id, how);
        assert_eq!(value(&ui, 6, "colour"), 1.0, "{how}: nothing is chosen");
        assert_eq!(focused(&mut ui), "Colour", "{how}: the control keeps the keys");
    }
}
