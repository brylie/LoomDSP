//! What a screen reader meets on a step grid that scrolls: nodes for the
//! steps in view only, the lanes' "showing" clause, and the scrollbar's
//! slider and its actions (panel-widgets.md, Step grid, Scrolling and
//! Screen reader).

use crate::Message;
use crate::ui_test::Ui;
use crate::ui_test::announced::Listener;
use accesskit::{Action, Role};
use kudelma_canvas::CanvasEvent;
use kudelma_core::{ModuleId, param};
use kudelma_modules::{note, test_modules};
use kudelma_ui_core::UiId;

/// The widget index of `test.sequence`'s Rows grid: eight gate lanes, 16
/// steps across, on a slot of 64.
const ROWS: usize = 4;

/// The UI ID of `test.sequence`'s grid on `slot`, on module 1.
fn grid(slot: &str) -> UiId {
    crate::a11y::tree::tile_id(1).with("grid").with(slot)
}

/// The UI ID of the Rows grid's lane `lane`.
fn lane(lane: usize) -> UiId {
    grid("length").with("lane").with(lane as u64)
}

/// The UI ID of the Rows grid's scrollbar.
fn bar() -> UiId {
    grid("length").with("bar")
}

/// A window on one `test.sequence`, module 1, at 100% zoom with its tile
/// in view.
fn sequence() -> Ui {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.sequence@1")])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// The first step in view of grid `widget` on tile 1, as the app keeps it.
fn first(ui: &Ui, widget: usize) -> usize {
    ui.app().session.data_widgets.views().first(1, widget)
}

/// A step out of view has no node; a lane's cells are named and counted
/// with all 64 steps, and its description adds which are in view.
#[test]
fn only_the_steps_in_view_have_nodes() {
    let mut ui = sequence();
    let tree = ui.a11y_tree();
    let row = tree.node_by_id(&lane(0));
    assert_eq!(row.size_of_set(), Some(64));
    assert_eq!(
        row.description(),
        Some("0 of 64 steps on. Showing steps 1 to 16 of 64.")
    );
    let cells = row.children();
    assert_eq!(cells.len(), 16, "a node per step in view");
    assert_eq!(cells[0].name(), Some("Row 1, step 1 of 64"));
    assert!(!tree.has_part_under(&lane(0).with(16u64)), "step 17 is out of view");
    ui.a11y_action(&bar(), Action::ScrollRight);
    let _ = ui.redraw();
    assert_eq!(first(&ui, ROWS), 16);
    let tree = ui.a11y_tree();
    let row = tree.node_by_id(&lane(0));
    assert_eq!(
        row.description(),
        Some("0 of 64 steps on. Showing steps 17 to 32 of 64.")
    );
    let cells = row.children();
    assert_eq!(cells.len(), 16);
    assert_eq!(cells[0].name(), Some("Row 1, step 17 of 64"));
    assert_eq!(cells[0].position_in_set(), Some(16));
    assert!(!tree.has_part_under(&lane(0).with(15u64)), "step 16 is out of view");
    // A step out of view names nothing for an action either.
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_widget_ids(&snapshot);
    assert!(ids.find_piece(&lane(0).with(15u64)).is_none());
    assert!(ids.find_piece(&lane(0).with(16u64)).is_some());
}

/// The scrollbar is a slider of the first step in view, from 1, named for
/// the grid's steps, with no text value, whose description gives the steps
/// in view. It is no
/// focus stop. Increment and Decrement move a step, ScrollRight and
/// ScrollLeft a page, and SetValue shows the step it names first, each kept
/// to the grid's ends; none of them is an undo step.
#[test]
fn the_scrollbar_is_a_slider_of_the_first_step() {
    let mut ui = sequence();
    let history = ui.app().session.edits.history.len();
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&bar());
    assert_eq!(node.role(), Role::Slider);
    assert_eq!(node.name(), Some("Rows steps"));
    assert_eq!(node.description(), Some("Steps 1 to 16 of 64."));
    assert_eq!(node.number(), Some(1.0));
    // No text value: VoiceOver could not step a slider with one (ui-layer.md,
    // section 7, rule 4), so the steps in view are its description.
    assert_eq!(node.value(), None);
    assert_eq!(node.range(), Some((1.0, 49.0)));
    assert_eq!(node.numeric_step(), Some(1.0));
    for action in [
        Action::Increment,
        Action::Decrement,
        Action::SetValue,
        Action::ScrollLeft,
        Action::ScrollRight,
    ] {
        assert!(node.offers(action), "{action:?}");
    }
    assert!(!node.offers(Action::Focus), "no focus stop: the cells reach every step");
    let step = |ui: &mut Ui, action: Action, to: usize| {
        ui.a11y_action(&bar(), action);
        assert_eq!(first(ui, ROWS), to, "{action:?}");
    };
    step(&mut ui, Action::Decrement, 0);
    step(&mut ui, Action::Increment, 1);
    step(&mut ui, Action::ScrollRight, 17);
    step(&mut ui, Action::ScrollLeft, 1);
    step(&mut ui, Action::ScrollLeft, 0);
    ui.a11y_set_value(&bar(), 40.0);
    assert_eq!(first(&ui, ROWS), 39, "step 40 shows first");
    ui.a11y_set_value(&bar(), 100.0);
    assert_eq!(first(&ui, ROWS), 48, "no farther than the last place");
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&bar());
    assert_eq!(node.description(), Some("Steps 49 to 64 of 64."));
    assert_eq!(ui.app().session.edits.history.len(), history, "a scroll is no edit");
}

/// A grid whose steps all fit has no scrollbar node, and its lanes say no
/// "showing" clause.
#[test]
fn a_grid_that_fits_has_no_scrollbar_node() {
    let mut ui = sequence();
    let tree = ui.a11y_tree();
    assert!(!tree.has_part_under(&grid("pattern").with("bar")));
    let gate = tree.node_by_id(&grid("pattern").with("lane").with(1u64));
    assert_eq!(gate.description(), Some("0 of 16 steps on."));
}

/// A screen reader's scroll takes the keys' cell along to the nearest cell
/// in view, and the tree reports that cell as focused.
#[test]
fn a_reader_scroll_takes_the_cell_along() {
    let mut ui = sequence();
    ui.a11y_action(&lane(2).with(3u64), Action::Focus);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&lane(2).with(3u64)));
    ui.a11y_action(&bar(), Action::ScrollRight);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&lane(2).with(16u64)));
    // The grid's current cell went along with it.
    let current = ui.app().session.grid_cell(1, ROWS).expect("a current cell");
    assert_eq!((current.lane, current.step), (2, 16));
}

/// A cell's menu closes when a scroll takes its cell out of view, and
/// stays for a scroll that keeps it.
#[test]
fn a_scroll_closes_the_menu_of_a_cell_it_hides() {
    let mut ui = sequence();
    ui.a11y_action(&lane(0).with(5u64), Action::ShowContextMenu);
    assert_eq!(ui.app().overlays.tile_menu_cell(), Some((0, 5)));
    ui.app_mut().scroll_grid(1, ROWS, 1);
    assert_eq!(first(&ui, ROWS), 1);
    assert_eq!(ui.app().overlays.tile_menu_cell(), Some((0, 5)), "still in view");
    ui.app_mut().scroll_grid(1, ROWS, 16);
    assert_eq!(ui.app().overlays.tile_menu_cell(), None);
}

/// A shorter lane leaves the view no farther than its last steps: Chord's
/// grid, 8 steps across, scrolled to step 49 of 64 shows steps 13 to 20
/// when its length becomes 20, and nothing scrolls once every step fits.
#[test]
fn a_shorter_length_clamps_the_scroll() {
    let text =
        r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.seq.chords@1", params: {"steps": 64.0})])"#;
    let mut app = crate::tests::app_with_text(text);
    let d = app.session.controller.graph().node(ModuleId(1)).unwrap().descriptor;
    let widget = d
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some("chords"))
        .unwrap();
    let steps = param!(note::CHORD_SEQUENCER, "steps").index();
    app.scroll_grid(1, widget, 48);
    assert_eq!(app.session.data_widgets.views().first(1, widget), 48);
    let set_steps = |app: &mut crate::App, value: f32| {
        app.session.controller.set_param(ModuleId(1), steps, value).unwrap();
        let session = &mut app.session;
        session
            .data_widgets
            .refresh(&session.controller, &session.hierarchy, None, &session.lights);
        app.session.data_widgets.views().first(1, widget)
    };
    assert_eq!(set_steps(&mut app, 20.0), 12);
    assert_eq!(set_steps(&mut app, 8.0), 0, "every step fits");
    app.scroll_grid(1, widget, 3);
    assert_eq!(
        app.session.data_widgets.views().first(1, widget),
        0,
        "nowhere to scroll"
    );
}

/// New starts every grid at its first step: the scroll goes with the old
/// patch, even for a module that takes the same ID.
#[test]
fn new_starts_every_grid_at_its_first_step() {
    let mut ui = sequence();
    ui.a11y_action(&bar(), Action::ScrollRight);
    assert_eq!(first(&ui, ROWS), 16);
    let _ = ui.app_mut().send(Message::File(crate::FileAction::New));
    let app = ui.app_mut();
    app.add_module(&test_modules::SEQUENCE, kudelma_ui_core::Point::ORIGIN);
    let (id, _) = app
        .session
        .controller
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == test_modules::SEQUENCE.id)
        .expect("the new sequence");
    assert_eq!(app.session.data_widgets.views().first(id.0, ROWS), 0);
}

/// A pointer's scroll that lets go of a grab says "Let go.", as Escape's
/// let-go does.
#[test]
fn a_let_go_by_a_scroll_is_said() {
    use crate::canvas::access::LET_GO_SAID;
    let mut ui = sequence();
    let mut listener = Listener::starts(&mut ui);
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::GridLetGo));
    assert_eq!(listener.hears(&mut ui), [LET_GO_SAID]);
}

/// A window on one Chord, module 1, with 64 steps, at 100% zoom with its
/// tile in view, and its grid's widget index.
fn chord() -> (Ui, usize) {
    let text =
        r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.seq.chords@1", params: {"steps": 64.0})])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    let widget = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(1))
        .unwrap()
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some("chords"))
        .unwrap();
    (ui, widget)
}

/// The UI ID of step `step` of Chord's one lane.
fn chord_cell(step: usize) -> UiId {
    grid("chords").with("lane").with(0u64).with(step as u64)
}

/// On a grid of one lane, Page Down and Page Up move a page of steps, the
/// steps across, and the view follows; Ctrl+Down and Ctrl+Up (Cmd on a
/// Mac) do the same (panel-widgets.md, Step grid, Keyboard).
#[test]
fn the_page_keys_page_the_steps_of_one_lane() {
    use kudelma_ui_core::{Key, Modifiers};
    let (mut ui, widget) = chord();
    ui.a11y_action(&chord_cell(0), Action::Focus);
    let _ = ui.redraw();
    let focused = |ui: &mut Ui| ui.a11y_tree().focused().ui_id().cloned();
    let command = Modifiers::platform_shortcut();
    for (key, modifiers, step, view) in [
        (Key::PageDown, Modifiers::NONE, 8, 1),
        (Key::PageDown, Modifiers::NONE, 16, 9),
        (Key::PageUp, Modifiers::NONE, 8, 8),
        (Key::Down, command, 16, 9),
        (Key::Up, command, 8, 8),
    ] {
        ui.tap(key, modifiers);
        let _ = ui.redraw();
        assert_eq!(focused(&mut ui), Some(chord_cell(step)), "{key:?}");
        assert_eq!(first(&ui, widget), view, "{key:?}");
    }
}

/// On one lane, a page from within a page of the end lands on the last
/// drawn step, and a page up from near the start on the first, so the
/// Page keys never do nothing short of an end.
#[test]
fn the_page_keys_stop_at_the_ends_of_one_lane() {
    use kudelma_ui_core::{Key, Modifiers};
    let (mut ui, _) = chord();
    ui.a11y_action(&chord_cell(0), Action::Focus);
    let _ = ui.redraw();
    let focused = |ui: &mut Ui| ui.a11y_tree().focused().ui_id().cloned();
    ui.tap(Key::End, Modifiers::NONE);
    let _ = ui.redraw();
    let last = focused(&mut ui).expect("the last step");
    for _ in 0..3 {
        ui.tap(Key::Left, Modifiers::NONE);
    }
    let _ = ui.redraw();
    assert_ne!(focused(&mut ui), Some(last.clone()));
    ui.tap(Key::PageDown, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), Some(last), "Page Down stops on the last step");
    ui.tap(Key::Home, Modifiers::NONE);
    ui.tap(Key::Right, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), Some(chord_cell(1)));
    ui.tap(Key::PageUp, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), Some(chord_cell(0)), "Page Up stops on the first step");
}

/// A scroll that takes the keys' cell along is heard: the reader speaks the
/// new cell's name, as the focus moves to it (panel-widgets.md, Step grid,
/// Scrolling).
#[test]
fn a_scroll_that_moves_the_cell_is_heard() {
    let (mut ui, widget) = chord();
    ui.a11y_action(&chord_cell(3), Action::Focus);
    let _ = ui.redraw();
    let mut listener = Listener::starts(&mut ui);
    ui.a11y_action(&grid("chords").with("bar"), Action::ScrollRight);
    assert_eq!(first(&ui, widget), 8);
    assert_eq!(listener.follows_focus(&mut ui), ["Chords, step 9 of 64"]);
    ui.app_mut().scroll_grid(1, widget, 16);
    assert_eq!(listener.follows_focus(&mut ui), ["Chords, step 17 of 64"]);
}
