//! What a screen reader meets on a step grid: a group of lane groups and
//! cells, each cell with its role, name, place, and value, and actions that
//! edit the pattern as the keys do (panel-widgets.md, Step grid, Screen
//! reader).

use crate::Message;
use crate::ui_test::Ui;
use crate::ui_test::announced::Listener;
use accesskit::{Action, Role, Toggled};
use kudelma_canvas::CanvasEvent;
use kudelma_core::{
    Chord, ChordRoot, ChordShape, ModuleId, NoteName, Pattern, SlotData, Step, data_index, param_index,
};
use kudelma_modules::test_modules;
use kudelma_ui_core::{Key, UiId};
use std::sync::Arc;

/// The lanes of `test.sequence`'s `pattern` grid, top first.
pub(super) const BOTH: usize = 0;
pub(super) const GATE: usize = 1;
pub(super) const VALUE: usize = 2;
pub(super) const CHORD: usize = 3;

/// The UI ID of `test.sequence`'s grid on `slot`, on module 1.
pub(super) fn grid(slot: &str) -> UiId {
    crate::a11y::tree::tile_id(1).with("grid").with(slot)
}

/// The UI ID of a cell of the `pattern` grid.
pub(super) fn cell(lane: usize, step: usize) -> UiId {
    grid("pattern").with("lane").with(lane as u64).with(step as u64)
}

/// A step that is on, at `value`.
fn on(value: f32) -> Step {
    Step {
        on: true,
        value,
        ..Step::DEFAULT
    }
}

/// A window on one `test.sequence`, module 1, whose `pattern` slot holds
/// `pattern`, at 100% zoom with its tile in view.
pub(super) fn sequence(pattern: Pattern) -> Ui {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.sequence@1")])"#;
    let mut app = crate::tests::app_with_text(text);
    let slot = data_index!(test_modules::SEQUENCE, "pattern");
    app.session
        .controller
        .set_data_all(vec![(ModuleId(1), slot, SlotData::Pattern(Arc::new(pattern)))])
        .unwrap();
    let session = &mut app.session;
    session
        .data_widgets
        .refresh(&session.controller, &session.hierarchy, None, &session.lights);
    let mut ui = Ui::with_app(app);
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// A pattern with a little in every lane: a both cell on at 0.75 on step
/// 3, gates on steps 1 and 5, a value of 0.5 on step 6, and B flat major
/// on step 2.
fn filled() -> Pattern {
    let b_flat = Chord {
        root: ChordRoot::Name(NoteName::parse("Bb").unwrap()),
        shape: ChordShape::Major,
        inversion: None,
        octave_spread: None,
    };
    Pattern::empty()
        .with_step(BOTH, 2, on(0.75))
        .and_then(|p| p.with_step(GATE, 0, on(0.0)))
        .and_then(|p| p.with_step(GATE, 4, on(0.0)))
        .and_then(|p| p.with_step(VALUE, 5, Step { on: false, ..on(0.5) }))
        .and_then(|p| p.with_chord(CHORD, 1, Some(b_flat.into())))
        .unwrap()
}

/// The step of lane `lane` that the patch holds now.
pub(super) fn step(ui: &Ui, lane: usize, at: usize) -> Step {
    let node = ui.app().session.controller.graph().node(ModuleId(1)).unwrap();
    let slot = data_index!(test_modules::SEQUENCE, "pattern");
    match node.data(slot) {
        Some(SlotData::Pattern(pattern)) => pattern.step(lane, at),
        _ => Step::DEFAULT,
    }
}

/// The grid is a group named by its slot's label that says Enter goes
/// inside; each lane is a group named by its whole name that sums up its
/// steps and says how many it draws; each cell is named by its lane and its
/// place, with the role and value its lane's form gives it. A chord is said
/// in spoken words.
#[test]
fn a_step_grid_is_a_group_of_lanes_and_cells() {
    let mut ui = sequence(filled());
    let tree = ui.a11y_tree();
    let grid_node = tree.node_by_id(&grid("pattern"));
    assert_eq!(grid_node.role(), Role::Group);
    assert_eq!(grid_node.name(), Some("Steps"), "its slot's label");
    let larger = crate::canvas::access::LARGER_KEYS;
    assert_eq!(
        grid_node.description(),
        Some(format!("Enter goes inside. {larger}").as_str())
    );
    let lanes: Vec<_> = grid_node.children().iter().map(|lane| lane.name()).collect();
    assert_eq!(
        lanes,
        [
            Some("Gate and value"),
            Some("Gate"),
            Some("Value"),
            Some("Chord"),
            Some("Larger view, Steps")
        ],
        "the whole names, never cut, then the expand mark"
    );
    let lane = |at: usize| tree.node_by_id(&grid("pattern").with("lane").with(at as u64));
    assert_eq!(lane(GATE).description(), Some("Steps on: 1, 5 of 16."));
    assert_eq!(lane(VALUE).description(), Some("Values set on 1 of 16 steps."));
    assert_eq!(lane(BOTH).description(), Some("Values set on 1 of 16 steps."));
    assert_eq!(
        lane(CHORD).description(),
        Some("Chords set on 1, rests on 0 of 16 steps.")
    );
    assert_eq!(lane(GATE).size_of_set(), Some(16));
    assert_eq!(lane(GATE).children().len(), 16, "a node per drawn step");

    let gate = tree.node_by_id(&cell(GATE, 4));
    assert_eq!(gate.role(), Role::Switch);
    assert_eq!(gate.name(), Some("Gate, step 5 of 16"));
    assert_eq!(gate.toggled(), Some(Toggled::True));
    assert_eq!(gate.position_in_set(), Some(4));
    assert!(gate.offers(Action::Click) && gate.offers(Action::Focus));
    assert_eq!(tree.node_by_id(&cell(GATE, 1)).toggled(), Some(Toggled::False));

    let value = tree.node_by_id(&cell(VALUE, 5));
    assert_eq!(value.role(), Role::Slider);
    assert_eq!(value.number(), Some(0.5));
    assert_eq!(value.range(), Some((0.0, 1.0)));
    assert_eq!(value.numeric_step(), Some(0.01));
    assert_eq!(
        value.description(),
        Some("0.50"),
        "its text, as every slider's (rule 4)"
    );
    assert!(!value.offers(Action::Click), "a value cell has no gate to flip");
    for action in [Action::Increment, Action::Decrement, Action::SetValue] {
        assert!(value.offers(action), "{action:?}");
    }

    let both = tree.node_by_id(&cell(BOTH, 2));
    assert_eq!(both.role(), Role::Slider);
    assert_eq!(both.number(), Some(0.75));
    assert_eq!(
        both.description(),
        Some("on, 0.75. Press to turn the gate on or off."),
        "the gate first"
    );
    assert!(both.offers(Action::Click) && both.offers(Action::Increment));

    let chord = tree.node_by_id(&cell(CHORD, 1));
    assert_eq!(chord.role(), Role::TextInput, "read-only, so its name is its own");
    assert_eq!(chord.name(), Some("Chord, step 2 of 16"));
    assert_eq!(
        chord.value(),
        Some("B flat major, module setting"),
        "spoken, not written as Bb"
    );
    assert!(chord.offers(Action::Focus), "it can hold the focus");
    assert!(
        !chord.offers(Action::ShowContextMenu),
        "a chord cell has no menu of its own"
    );
    assert_eq!(
        tree.node_by_id(&cell(CHORD, 0)).value(),
        Some("continues B flat major"),
        "an empty cell says what it plays"
    );
    assert!(tree.node_by_id(&cell(GATE, 0)).offers(Action::ShowContextMenu));
}

/// A screen reader speaks a chord cell's own name, its lane and its step,
/// and reads its chord as its value: the adapter takes a label's name from
/// its value, so a label would say only "B flat major".
#[test]
fn a_chord_cell_is_spoken_with_its_lane_and_step() {
    let mut ui = sequence(filled());
    let listener = Listener::starts(&mut ui);
    assert_eq!(
        listener.name_of_value("B flat major, module setting").as_deref(),
        Some("Chord, step 2 of 16")
    );
    assert!(listener.is_read_only("B flat major, module setting"));
}

/// A Rest on a chord lane is read as "rest", by its cell's own name. It is
/// not filled, and its lane counts it as a rest, never as a chord.
#[test]
fn a_rest_is_spoken_with_its_lane_and_step() {
    let rest = filled()
        .with_chord(CHORD, 4, Some(kudelma_core::ChordEntry::Rest))
        .unwrap();
    let mut ui = sequence(rest);
    let tree = ui.a11y_tree();
    let cell = tree.node_by_id(&cell(CHORD, 4));
    assert_eq!(cell.role(), Role::TextInput);
    assert_eq!(cell.value(), Some("rest"));
    let listener = Listener::starts(&mut ui);
    assert_eq!(listener.name_of_value("rest").as_deref(), Some("Chord, step 5 of 16"));
    let lane = tree.node_by_id(&grid("pattern").with("lane").with(CHORD as u64));
    assert_eq!(lane.description(), Some("Chords set on 1, rests on 1 of 16 steps."));
    let views = ui.app().session.data_widgets.views();
    let shown = &views.grid(1, 1).expect("the grid").lanes[CHORD];
    assert!(shown[1].on, "a chord is filled");
    assert!(!shown[4].on, "a Rest is not");
}

/// A grid of one lane is one group, named by its caption, its lane's name:
/// its description gives the lane's summary, then says Enter goes inside.
/// A lane its length makes shorter has a node for each step it plays, and
/// none past them: "of 12" counts them, and step 13 names nothing
/// (panel-widgets.md, Step grid, Cells).
#[test]
fn a_grid_of_one_lane_is_one_group_as_long_as_its_lane() {
    let mut ui = sequence(Pattern::empty());
    let length = param_index!(test_modules::SEQUENCE, "length");
    ui.app_mut()
        .session
        .controller
        .set_param(ModuleId(1), length, 12.0)
        .unwrap();
    let session = &mut ui.app_mut().session;
    session
        .data_widgets
        .refresh(&session.controller, &session.hierarchy, None, &session.lights);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let scale = tree.node_by_id(&grid("scale"));
    assert_eq!(scale.name(), Some("Scale"));
    let larger = crate::canvas::access::LARGER_KEYS;
    assert_eq!(
        scale.description(),
        Some(format!("Steps on: 1, 2, 3 of 12. Enter goes inside. {larger}").as_str()),
        "the slot's default holds steps 1 to 3"
    );
    assert_eq!(scale.size_of_set(), Some(12), "the steps it plays");
    let cells = scale.children();
    assert_eq!(cells.len(), 13, "a node for every step it plays, and the expand mark");
    assert_eq!(cells[11].name(), Some("Scale, step 12 of 12"));
    assert_eq!(cells[11].position_in_set(), Some(11));
    assert!(
        cells[..12].iter().all(|cell| cell.role() == Role::Switch),
        "its cells sit in the grid's group, with no lane group between"
    );
    let scale_cell = |step: u64| grid("scale").with("lane").with(0u64).with(step);
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_widget_ids(&snapshot);
    assert!(ids.find_piece(&scale_cell(11)).is_some());
    assert!(ids.find_piece(&scale_cell(12)).is_none(), "no step past the length");
}

/// A screen reader's Click flips a gate and a both cell's gate, and is an
/// undo step of its own; Increment and Decrement step a value 1% and join
/// one step on one cell, and a second cell is a second step; SetValue keeps
/// a value from 0 to 1; a chord cell does nothing.
#[test]
fn a_screen_reader_edits_cells_as_the_keys_do() {
    let mut ui = sequence(filled());
    let steps = |ui: &Ui| ui.app().session.edits.history.len();
    let before = steps(&ui);
    ui.a11y_action(&cell(GATE, 1), Action::Click);
    assert!(step(&ui, GATE, 1).on, "flipped on");
    assert_eq!(steps(&ui), before + 1, "a Click is a step of its own");

    for _ in 0..3 {
        ui.a11y_action(&cell(VALUE, 5), Action::Increment);
    }
    assert!((step(&ui, VALUE, 5).value - 0.53).abs() < 1e-4, "three steps of 1%");
    ui.a11y_action(&cell(VALUE, 6), Action::Increment);
    assert!((step(&ui, VALUE, 6).value - 0.01).abs() < 1e-4);
    ui.a11y_action(&cell(GATE, 2), Action::Click);
    assert_eq!(
        steps(&ui),
        before + 4,
        "the three presses on one cell are one step, the next cell's another, and the Click a third"
    );

    ui.a11y_set_value(&cell(VALUE, 5), 2.0);
    assert_eq!(step(&ui, VALUE, 5).value, 1.0, "kept at 1");
    ui.a11y_action(&cell(VALUE, 5), Action::Increment);
    assert_eq!(step(&ui, VALUE, 5).value, 1.0, "a value at its end stays");

    ui.a11y_action(&cell(BOTH, 2), Action::Click);
    assert!(!step(&ui, BOTH, 2).on, "the gate flips");
    assert_eq!(step(&ui, BOTH, 2).value, 0.75, "and the value stays");

    let held = steps(&ui);
    ui.a11y_action(&cell(CHORD, 1), Action::Click);
    assert_eq!(steps(&ui), held, "a chord cell takes no edit");
    // The reader's own events: a value cell has no gate to flip, and a
    // chord cell takes no Click.
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_widget_ids(&snapshot);
    for (lane, at) in [(VALUE, 5), (CHORD, 1)] {
        let click = crate::a11y::actions::CanvasRequest {
            id: &cell(lane, at),
            action: Action::Click,
            number: None,
        };
        assert!(
            crate::a11y::actions::canvas_events(&snapshot, &ids, click).is_empty(),
            "lane {lane}"
        );
    }
}

/// Focus on a cell puts the keys inside on it, and the tree reports that
/// cell as focused; a key then moves the focus, and the tree follows. A
/// grab says so in the cell's description.
#[test]
fn focus_on_a_cell_puts_the_keys_inside_on_it() {
    let mut ui = sequence(filled());
    ui.a11y_action(&cell(GATE, 6), Action::Focus);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&cell(GATE, 6)));
    let tap = |ui: &mut Ui, key: Key| {
        let _ = ui.key_down(key, false);
        let _ = ui.key_up(key);
    };
    tap(&mut ui, Key::Space);
    assert!(step(&ui, GATE, 6).on, "Space flips the focused cell");
    tap(&mut ui, Key::Down);
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&cell(VALUE, 6)));
    tap(&mut ui, Key::Enter);
    let said = ui.a11y_tree().focused().description().map(str::to_owned);
    assert_eq!(
        said.as_deref(),
        Some(format!("0.00. Grabbed. {}", kudelma_canvas::GRAB_HINT).as_str()),
        "a grab is said"
    );
    let tree = ui.a11y_tree();
    assert_eq!(
        tree.node_by_id(&cell(VALUE, 5)).description(),
        Some("0.50"),
        "only the grabbed cell says so"
    );
}

/// A grab and a let-go are announced, once each, as numbered polite
/// messages: a reader says no change of description. A grab says the grab
/// hint whole, so the line keeps it. A grab's steps, and a move to another
/// cell, say nothing, and the move gives the line back to the cell's hint.
#[test]
fn a_grab_and_a_let_go_are_announced() {
    use crate::canvas::access::{LET_GO_SAID, grab_words};
    let mut ui = sequence(filled());
    let mut listener = Listener::starts(&mut ui);
    ui.a11y_action(&cell(VALUE, 5), Action::Focus);
    let _ = listener.hears(&mut ui);
    let tap = |ui: &mut Ui, key: Key| {
        let _ = ui.key_down(key, false);
        let _ = ui.key_up(key);
    };
    tap(&mut ui, Key::Enter);
    assert_eq!(
        listener.hears(&mut ui),
        [grab_words(kudelma_canvas::GridAttribute::Value)]
    );
    assert_eq!(
        ui.app().alerts.status(),
        grab_words(kudelma_canvas::GridAttribute::Value),
        "the line shows what is said"
    );
    tap(&mut ui, Key::Up);
    assert_eq!(listener.hears(&mut ui), Vec::<String>::new(), "a step says nothing");
    tap(&mut ui, Key::Enter);
    assert_eq!(listener.hears(&mut ui), [LET_GO_SAID]);
    tap(&mut ui, Key::Enter);
    assert_eq!(
        listener.hears(&mut ui),
        [grab_words(kudelma_canvas::GridAttribute::Value)],
        "a second grab is heard again"
    );
    tap(&mut ui, Key::Escape);
    assert_eq!(listener.hears(&mut ui), [LET_GO_SAID], "Escape lets go too");
    assert_eq!(ui.app().alerts.status(), LET_GO_SAID);
    tap(&mut ui, Key::Left);
    assert_eq!(listener.hears(&mut ui), Vec::<String>::new(), "a move says nothing");
    assert_eq!(
        ui.app().alerts.status(),
        "Enter to change. Delete resets.",
        "the next cell's hint, the same words as before"
    );
    let said = ui
        .a11y_tree()
        .node_by_id(&cell(VALUE, 4))
        .description()
        .map(str::to_owned);
    assert_eq!(said.as_deref(), Some("0.00"), "the description is kept as it was");
}

/// The menu key on a focused cell opens that cell's menu, with its items
/// first, as a right-click on it does; so does a screen reader's
/// ShowContextMenu on the cell. A gate cell's menu starts with its Reset,
/// a both cell's with Set value… and then its Reset.
#[test]
fn a_cell_s_menu_opens_from_the_keys_and_the_reader() {
    let mut ui = sequence(filled());
    ui.a11y_action(&cell(GATE, 4), Action::Focus);
    let _ = ui.redraw();
    let _ = ui.key_down(Key::ContextMenu, false);
    let _ = ui.key_up(Key::ContextMenu);
    let menu = ui.app().menu_model().expect("the tile menu");
    assert_eq!(menu.items[0].label, crate::menus::RESET_CELL);
    ui.send(menu.items[0].message.clone().expect("it acts"));
    assert!(!step(&ui, GATE, 4).on, "the focused cell reset");
    ui.a11y_action(&cell(BOTH, 2), Action::ShowContextMenu);
    let menu = ui.app().menu_model().expect("the tile menu");
    assert_eq!(
        menu.items[0].label,
        crate::menus::SET_CELL,
        "a both cell's menu sets its value"
    );
    assert_eq!(menu.items[1].label, crate::menus::RESET_CELL);
    ui.send(menu.items[1].message.clone().expect("it acts"));
    assert!(!step(&ui, BOTH, 2).on, "the cell the reader named reset");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![1])));
}
