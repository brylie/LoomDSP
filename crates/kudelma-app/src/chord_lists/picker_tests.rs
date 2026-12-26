//! The chord picker as a player meets it: the keys, a screen reader, and
//! a busy engine (p2-modules.md, The chord picker).

use super::*;
use crate::a11y::tree::tile_id;
use crate::grid_edits::{ENGINE_BUSY, NOT_MADE};
use crate::ui_test::Ui;
use crate::{Message, edits::ClickGroup};
use accesskit::Action;
use kudelma_canvas::CanvasEvent;
use kudelma_core::{EngineConfig, create_engine, data, input, output, param, param_index};
use kudelma_modules::{math, note, pitch};
use kudelma_ui_core::{Key, Modifiers, UiId};
use std::time::{Duration, Instant};

/// Chord's chords slot.
const SLOT: &str = "chords";
/// The double-click window the canvas reports with a click's release.
const WINDOW: Duration = Duration::from_millis(400);

/// The widget index of Chord's step grid.
fn grid() -> usize {
    note::CHORD_SEQUENCER
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some(SLOT))
        .unwrap()
}

/// The widget index of Chord's `field` list.
fn list(field: ChordField) -> usize {
    note::CHORD_SEQUENCER
        .panel
        .widgets
        .iter()
        .position(|w| w.picks_chord() == Some((SLOT, field)))
        .unwrap()
}

/// [`scale_notes`] with the Scale and Tuning module's `active` display as
/// it reads now.
fn live_scale_notes(controller: &kudelma_core::Controller, chord: ModuleId) -> usize {
    let active = (controller.graph().scale_module()).map_or(0.0, |id| active_scale(controller, id));
    scale_notes(controller, chord, active)
}

/// The UI ID of the `field` list on module `module`'s tile.
fn list_id(module: u32, field: ChordField) -> UiId {
    tile_id(module).with("chord").with(field.word()).with(SLOT)
}

/// The UI ID of option `index` of the open `field` list on module 1's
/// tile, as the tree names it now: an app list's options carry its
/// generation before their index.
fn option_id(ui: &mut Ui, field: ChordField, index: usize) -> UiId {
    let list = crate::a11y::tree::list_id(&list_id(1, field));
    let tail = format!("/{index}");
    let depth = list.to_string().matches('/').count() + 2;
    (ui.a11y_tree().parts_under(&list).into_iter())
        .find(|id| {
            let text = id.to_string();
            text.ends_with(&tail) && text.matches('/').count() == depth
        })
        .expect("the list is open")
}

/// The entry in step `step` of Chord `module`'s lane, as the app reads it.
fn entry(app: &App, module: u32, step: usize) -> Option<ChordEntry> {
    let slot = app.chord_grid_slot(ModuleId(module), grid()).unwrap();
    let (pattern, _) = app.chord_grid(ModuleId(module), grid(), slot, 0).unwrap();
    pattern.chord(0, step)
}

/// The entry in step `step` as the graph holds it: what the engine plays.
fn sent(app: &App, module: u32, step: usize) -> Option<ChordEntry> {
    let node = app.session.controller.graph().node(ModuleId(module)).unwrap();
    let slot = node.descriptor.data_index(SLOT).unwrap();
    match node.data(slot) {
        Some(SlotData::Pattern(pattern)) => pattern.chord(0, step),
        _ => None,
    }
}

/// A chord of the note `root` and `shape` with `inversion`.
fn chord(root: &str, shape: ChordShape, inversion: Option<u8>) -> ChordEntry {
    ChordEntry::Chord(Chord {
        root: ChordRoot::Name(NoteName::parse(root).unwrap()),
        shape,
        inversion,
        octave_spread: None,
    })
}

/// A window on one Chord, module 1, at 100% zoom with its tile in view.
fn chord_window() -> Ui {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.seq.chords@1")])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// The part that has the focus, as a screen reader hears it.
fn focused(ui: &mut Ui) -> Option<UiId> {
    ui.a11y_tree().focused().ui_id().cloned()
}

/// Taps `pressed` with no modifier, and draws the frame after it, as the
/// window does.
fn key(ui: &mut Ui, pressed: Key) {
    ui.tap(pressed, Modifiers::NONE);
    let _ = ui.redraw();
}

/// Opens the focused list with Space, moves `down` choices down, and picks
/// with Enter.
fn pick_by_keys(ui: &mut Ui, down: usize) {
    key(ui, Key::Space);
    for _ in 0..down {
        key(ui, Key::Down);
    }
    key(ui, Key::Enter);
}

/// The criterion, by keys alone: into the grid, Right twice to step 3, then
/// Tab to each list in turn to pick A, minor, and first inversion. The
/// pattern the engine plays holds A minor in first inversion at step 3, in
/// three undo steps.
#[test]
fn the_keys_alone_write_a_minor_first_inversion_at_step_3() {
    let mut ui = chord_window();
    ui.send(Message::Canvas(CanvasEvent::Select(Vec::new())));
    let _ = ui.redraw();
    for _ in 0..200 {
        key(&mut ui, Key::Tab);
        if ui.app().session.selection.contains(&1) {
            break;
        }
    }
    key(&mut ui, Key::Enter);
    let cells = tile_id(1).with("grid").with(SLOT);
    for _ in 0..20 {
        if focused(&mut ui).is_some_and(|id| id.is_under(&cells)) {
            break;
        }
        key(&mut ui, Key::Tab);
    }
    assert!(
        focused(&mut ui).is_some_and(|id| id.is_under(&cells)),
        "Tab reaches the grid"
    );
    // Enter goes inside, to step 1.
    key(&mut ui, Key::Enter);
    key(&mut ui, Key::Right);
    key(&mut ui, Key::Right);
    let current = ui.app().session.grid_cell(1, grid()).expect("a current cell");
    assert_eq!((current.lane, current.step), (0, 2));
    key(&mut ui, Key::Tab);
    assert_eq!(focused(&mut ui), Some(list_id(1, ChordField::Root)));
    assert_eq!(
        ui.a11y_tree().node_by_id(&list_id(1, ChordField::Root)).name(),
        Some("Root, step 3")
    );
    // Continue, Rest, C, C#, D, Eb, E, F, F#, G, Ab, A: eleven down.
    pick_by_keys(&mut ui, 11);
    key(&mut ui, Key::Tab);
    assert_eq!(focused(&mut ui), Some(list_id(1, ChordField::Shape)));
    // Major, then minor.
    pick_by_keys(&mut ui, 1);
    key(&mut ui, Key::Tab);
    assert_eq!(focused(&mut ui), Some(list_id(1, ChordField::Inversion)));
    // Auto, root position, first inversion.
    pick_by_keys(&mut ui, 2);
    let want = chord("A", ChordShape::Minor, Some(1));
    assert_eq!(entry(ui.app(), 1, 2), Some(want));
    assert_eq!(sent(ui.app(), 1, 2), Some(want), "the engine has it");
    assert_eq!(ui.app().session.edits.history.len(), 3);
}

/// An empty cell's Shape list is reached by Tab after Root, is read-only
/// for a screen reader, is named by its step, shows "Not used" as its
/// value, and says why as its description.
#[test]
fn an_inert_list_is_read_only_and_named_by_its_step() {
    let mut ui = chord_window();
    let id = list_id(1, ChordField::Shape);
    ui.a11y_action(&list_id(1, ChordField::Root), Action::Focus);
    let _ = ui.redraw();
    key(&mut ui, Key::Tab);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert!(node.is_focused());
    assert!(node.is_read_only() && !node.is_disabled());
    assert_eq!(node.name(), Some("Shape, step 1"));
    assert_eq!(node.value(), Some(NOT_USED));
    assert_eq!(node.description(), Some(WHY_NO_CHORD));
    // It opens nothing, so it reports no expanded state at all.
    assert_eq!(node.expanded(), None);
    assert!(!node.offers(Action::Expand));
}

/// The app with one Chord on a stepped clock, in an engine with room for
/// `capacity` commands that plays only when the tape steps, with A minor in
/// step 1, sent and its step ended.
fn chord_app(capacity: usize) -> (App, u32, kudelma_host_desktop::Tape) {
    let config = EngineConfig {
        command_capacity: capacity,
        ..EngineConfig::default()
    };
    let mut app = crate::tests::app_with_engine(config);
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let mut parts = create_engine(crate::registry(true), config);
    let module = parts.controller.add_module(&note::CHORD_SEQUENCER).unwrap().0;
    parts.controller.commit().unwrap();
    parts.engine.process(&mut [0.0; 64], &mut [0.0; 64]);
    let tape = crate::tests::start_stepped_engine(&mut app, parts);
    app.chord_edit(module, grid(), 0, 0, |_, _| {
        Some(Some(chord("A", ChordShape::Minor, None)))
    });
    window_ends(&mut app);
    app.fill_chord_lists();
    assert_eq!(app.session.edits.history.len(), 1);
    (app, module, tape)
}

/// Ends the double-click window of the last click.
fn window_ends(app: &mut App) {
    app.clock.advance(WINDOW);
    let at = app.clock.now();
    let _ = app.send(Message::Canvas(CanvasEvent::EditGroupDue { at }));
}

/// Fills the engine's command queue.
fn fill_queue(app: &mut App) {
    while app.session.controller.set_running(false).is_ok() {}
}

/// Picks `choice` in Chord `module`'s `field` list, as its open list does.
fn pick(app: &mut App, module: u32, field: ChordField, choice: usize) {
    let generation = app.session.chord_lists.published[&(module, list(field))].generation;
    app.pick_chord(module, list(field), choice, generation);
}

/// The Root list's choice for the note `name`.
fn root_choice(name: &str) -> usize {
    2 + ROOT_NAMES.iter().position(|&known| known == name).unwrap()
}

/// On a full queue, a Delete waits, and a pick on the same grid at once
/// builds on it and joins its step: once the engine drains, both are in
/// the pattern, as one undo step, and nothing says a change was lost
/// (ruling 1, Q-A).
#[test]
fn delete_then_a_pick_on_a_full_queue_join_one_step() {
    let (mut app, module, tape) = chord_app(4);
    fill_queue(&mut app);
    app.clear_chord_cell(module, grid(), 0, 0);
    assert_eq!(entry(&app, module, 0), None, "the Delete waits, and shows");
    assert!(app.alerts.kept().iter().any(|kept| kept.text == ENGINE_BUSY));
    // The cleared cell's Root list says Continue; pick C at step 2.
    app.session.grid_cells.moved(module, grid(), 0, 1);
    app.fill_chord_lists();
    pick(&mut app, module, ChordField::Root, root_choice("C"));
    assert_eq!(entry(&app, module, 0), None, "the Delete is kept");
    assert!(entry(&app, module, 1).is_some());
    assert_ne!(app.alerts.status(), NOT_MADE);
    tape.step(64);
    let _ = app.send(Message::RetryCommit(app.generation));
    assert_eq!(sent(&app, module, 0), None, "both are sent");
    assert_eq!(sent(&app, module, 1), Some(chord("C", ChordShape::Major, None)));
    window_ends(&mut app);
    assert_eq!(app.session.edits.click_group(), ClickGroup::Closed);
    assert_eq!(app.session.edits.history.len(), 2, "one step for both");
    assert_ne!(app.alerts.status(), NOT_MADE);
    // Undo takes both back.
    let _ = app.send(Message::Undo);
    assert_eq!(sent(&app, module, 0), Some(chord("A", ChordShape::Minor, None)));
    assert_eq!(sent(&app, module, 1), None);
}

/// On a full queue, Down on a closed chord list of the same grid joins a
/// waiting Delete as a pick in the list does: the arrow starts no step of
/// its own, which would give the Delete up, it still says its choice, and
/// both reach the engine as one undo step.
#[test]
fn an_arrow_on_a_full_queue_joins_a_waiting_delete() {
    let (app, module, tape) = chord_app(4);
    let mut ui = Ui::with_app(app);
    ui.centre_on(module);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    fill_queue(ui.app_mut());
    ui.app_mut().clear_chord_cell(module, grid(), 0, 0);
    ui.app_mut().session.grid_cells.moved(module, grid(), 0, 1);
    ui.app_mut().fill_chord_lists();
    let _ = ui.redraw();
    let root = list_id(module, ChordField::Root);
    ui.a11y_action(&root, Action::Focus);
    let _ = ui.redraw();
    key(&mut ui, Key::Down);
    let picked = entry(ui.app(), module, 1);
    assert!(picked.is_some(), "Down wrote step 2");
    assert_eq!(ui.app().alerts.status(), "rest", "the arrow says its choice");
    assert_eq!(entry(ui.app(), module, 0), None, "the Delete is kept");
    tape.step(64);
    let generation = ui.app().generation;
    let _ = ui.app_mut().send(Message::RetryCommit(generation));
    assert_eq!(sent(ui.app(), module, 0), None, "both are sent");
    assert_eq!(sent(ui.app(), module, 1), picked);
    window_ends(ui.app_mut());
    assert_eq!(ui.app().session.edits.history.len(), 2, "one step for both");
}

/// With the queue full, a press on the "+" changes nothing. With room for the
/// longer row alone, the chord of the new step waits, and once the engine
/// drains it has both, as one undo step, and undo takes both back.
#[test]
fn a_press_on_the_plus_on_a_full_queue_leaves_no_half() {
    let (mut app, module, tape) = chord_app(4);
    let steps = param!(note::CHORD_SEQUENCER, "steps").index();
    let length = |app: &App| {
        let node = app.session.controller.graph().node(ModuleId(module)).unwrap();
        node.params[steps]
    };
    let before = length(&app);
    fill_queue(&mut app);
    app.add_chord_step(crate::canvas::View::Canvas, module, grid());
    window_ends(&mut app);
    assert_eq!((length(&app), entry(&app, module, 4)), (before, None));
    assert_eq!(app.session.edits.history.len(), 1, "no step for nothing");
    assert_ne!(app.alerts.status(), "", "the status line says why");
    tape.step(64);
    // Three of the queue's four places: the length takes the last.
    for _ in 0..3 {
        app.session.controller.set_running(true).unwrap();
    }
    app.add_chord_step(crate::canvas::View::Canvas, module, grid());
    assert!(app.session.controller.set_running(true).is_err(), "the queue is full");
    assert_eq!(sent(&app, module, 4), None, "the chord waits");
    tape.step(64);
    let _ = app.send(Message::RetryCommit(app.generation));
    window_ends(&mut app);
    assert_eq!(length(&app), before + 1.0);
    assert_eq!(sent(&app, module, 4), Some(chord("A", ChordShape::Minor, None)));
    assert_eq!(app.session.edits.history.len(), 2, "one step for both");
    let _ = app.send(Message::Undo);
    assert_eq!((length(&app), sent(&app, module, 4)), (before, None));
}

/// With room in the queue, a Delete and a pick are two undo steps.
#[test]
fn delete_then_a_pick_with_room_are_two_steps() {
    let (mut app, module, _tape) = chord_app(64);
    app.clear_chord_cell(module, grid(), 0, 0);
    assert_eq!(app.alerts.status(), "Cleared, plays nothing, no chord before it");
    app.session.grid_cells.moved(module, grid(), 0, 1);
    app.fill_chord_lists();
    pick(&mut app, module, ChordField::Root, root_choice("C"));
    window_ends(&mut app);
    assert_eq!(sent(&app, module, 0), None);
    assert_eq!(sent(&app, module, 1), Some(chord("C", ChordShape::Major, None)));
    assert_eq!(app.session.edits.history.len(), 3, "A minor, the Delete, the pick");
}

/// An edit of something else while a Delete waits gives the Delete up and
/// says so, as any other edit does.
#[test]
fn an_edit_elsewhere_gives_up_a_waiting_delete() {
    let (mut app, module, _tape) = chord_app(4);
    fill_queue(&mut app);
    app.clear_chord_cell(module, grid(), 0, 0);
    app.edit(|app| {
        app.session
            .controller
            .set_label(ModuleId(module), Some("Chords".into()));
    });
    assert_eq!(app.alerts.status(), NOT_MADE);
    assert_eq!(entry(&app, module, 0), Some(chord("A", ChordShape::Minor, None)));
    let root = &app.session.chord_lists.published[&(module, list(ChordField::Root))];
    assert_eq!(root.state.text, "A", "the Root list offers the cell as it is again");
}

/// A pick while an inspector slider's drag is still open is a step of
/// its own: the drag closes first, so Undo takes back the pick alone.
#[test]
fn a_pick_during_a_slider_drag_is_a_step_of_its_own() {
    let (mut app, module, _tape) = chord_app(64);
    let octave = param!(note::CHORD_SEQUENCER, "octave").index();
    app.start_slider_edit();
    app.set_param(module, octave, 1.0);
    pick(&mut app, module, ChordField::Root, root_choice("C"));
    assert!(!app.session.edits.slider_gesture_open(), "the drag closed first");
    window_ends(&mut app);
    assert_eq!(app.session.edits.history.len(), 3, "A minor, the drag, the pick");
    let _ = app.send(Message::Undo);
    assert_eq!(sent(&app, module, 0), Some(chord("A", ChordShape::Minor, None)));
    let value = app.session.controller.graph().node(ModuleId(module)).unwrap().params[octave];
    assert_eq!(value, 1.0, "the drag's step stays");
}

/// Delete on an empty cell has nothing to clear: it edits nothing and
/// says nothing.
#[test]
fn delete_on_an_empty_cell_does_nothing() {
    let (mut app, module, _tape) = chord_app(64);
    let said = app.alerts.status().to_owned();
    app.clear_chord_cell(module, grid(), 0, 3);
    assert_eq!(app.session.edits.history.len(), 1);
    assert_eq!(app.alerts.status(), said);
}

/// A pick from a list that changed while it was open is dropped: here the
/// current cell moved, which leaves the Root list's choices as they were
/// (ruling 13).
#[test]
fn a_pick_from_a_list_that_changed_is_dropped() {
    let (mut app, module, _tape) = chord_app(64);
    let opened = app.session.chord_lists.published[&(module, list(ChordField::Root))].generation;
    app.session.grid_cells.moved(module, grid(), 0, 2);
    app.fill_chord_lists();
    app.pick_chord(module, list(ChordField::Root), root_choice("C"), opened);
    assert_eq!(entry(&app, module, 2), None, "the stale pick is dropped");
    assert_eq!(app.session.edits.history.len(), 1);
    // The same pick from the list as it is now is made.
    pick(&mut app, module, ChordField::Root, root_choice("C"));
    assert_eq!(entry(&app, module, 2), Some(chord("C", ChordShape::Minor, None)));
}

/// A smaller shape lowers the inversion and says so; Undo brings back
/// both (ruling 12).
#[test]
fn a_smaller_shape_lowers_the_inversion_and_says_so() {
    let (mut app, module, _tape) = chord_app(64);
    app.chord_edit(module, grid(), 0, 0, |_, _| {
        Some(Some(chord("C", ChordShape::Maj7, Some(3))))
    });
    window_ends(&mut app);
    app.fill_chord_lists();
    pick(&mut app, module, ChordField::Shape, 0);
    assert_eq!(entry(&app, module, 0), Some(chord("C", ChordShape::Major, Some(2))));
    assert_eq!(app.alerts.status(), "Inversion lowered to second inversion");
    window_ends(&mut app);
    let _ = app.send(Message::Undo);
    assert_eq!(sent(&app, module, 0), Some(chord("C", ChordShape::Maj7, Some(3))));
}

/// Continue on a chord cell clears it and says at once what it plays now,
/// in Delete's words.
#[test]
fn continue_says_what_the_cell_plays() {
    let (mut app, module, _tape) = chord_app(64);
    app.chord_edit(module, grid(), 0, 2, |_, _| {
        Some(Some(chord("D", ChordShape::Major, None)))
    });
    window_ends(&mut app);
    app.session.grid_cells.moved(module, grid(), 0, 2);
    app.fill_chord_lists();
    pick(&mut app, module, ChordField::Root, 0);
    assert_eq!(entry(&app, module, 2), None);
    assert_eq!(app.alerts.status(), "Cleared, continues A minor");
}

/// Writes `entry` into step `step` of the Chord in `ui`, as one pick, and
/// makes `at` the grid's current cell.
fn write(ui: &mut Ui, step: usize, entry: Option<ChordEntry>, at: usize) {
    let app = ui.app_mut();
    app.chord_edit(1, grid(), 0, step, |_, _| Some(entry));
    app.session.grid_cells.moved(1, grid(), 0, at);
    app.fill_chord_lists();
    let _ = ui.redraw();
}

/// The three lists' values, as a screen reader hears them.
fn read_lists(ui: &mut Ui) -> [String; 3] {
    let tree = ui.a11y_tree();
    ChordField::ALL.map(|field| {
        tree.node_by_id(&list_id(1, field))
            .value()
            .unwrap_or_default()
            .to_owned()
    })
}

/// A screen reader hears each kind of cell through its three lists: a
/// scale step, a scale shape on a name, "Auto", Continue, Rest,
/// and an inert list's reason; and its actions pick as the keys do
/// (p2-modules.md, The chord picker).
#[test]
fn a_screen_reader_reads_each_kind_of_cell_in_the_lists() {
    let mut ui = chord_window();
    let degree = ChordEntry::Chord(Chord {
        root: ChordRoot::Degree(4),
        shape: ChordShape::Scale3,
        inversion: Some(0),
        octave_spread: None,
    });
    write(&mut ui, 0, Some(degree), 0);
    assert_eq!(read_lists(&mut ui), ["Scale step 4", "Scale triad", "Root position"]);
    write(&mut ui, 1, Some(chord("D", ChordShape::Scale7, None)), 1);
    assert_eq!(read_lists(&mut ui), ["D", "Scale seventh", "Auto"]);
    write(&mut ui, 2, Some(ChordEntry::Rest), 2);
    assert_eq!(read_lists(&mut ui), ["Rest", NOT_USED, NOT_USED]);
    ui.app_mut().session.grid_cells.moved(1, grid(), 0, 3);
    ui.app_mut().fill_chord_lists();
    assert_eq!(read_lists(&mut ui), ["Continue", NOT_USED, NOT_USED]);
    // The reader's Expand and a Click on an option pick, as the keys do.
    let root = list_id(1, ChordField::Root);
    ui.a11y_action(&root, Action::Expand);
    let option = option_id(&mut ui, ChordField::Root, root_choice("E"));
    ui.a11y_action(&option, Action::Click);
    let _ = ui.redraw();
    assert_eq!(entry(ui.app(), 1, 3), Some(chord("E", ChordShape::Major, None)));
}

/// Continue by keys clears the cell, says at once what it plays now, as
/// Delete does, and keeps the focus on Root.
#[test]
fn continue_by_keys_says_what_plays_and_keeps_the_focus() {
    let mut ui = chord_window();
    write(&mut ui, 0, Some(chord("A", ChordShape::Minor, None)), 1);
    write(&mut ui, 1, Some(chord("D", ChordShape::Major, None)), 1);
    let root = list_id(1, ChordField::Root);
    ui.a11y_action(&root, Action::Focus);
    let _ = ui.redraw();
    // From D, up to the top: Continue.
    key(&mut ui, Key::Space);
    key(&mut ui, Key::Home);
    key(&mut ui, Key::Enter);
    assert_eq!(entry(ui.app(), 1, 1), None);
    assert_eq!(ui.app().alerts.status(), "Cleared, continues A minor");
    assert_eq!(focused(&mut ui), Some(root));
}

/// Arrows on a closed Root list step and edit at once, each step said;
/// passing Continue and Rest keeps the shape of the chord before the cell,
/// and the steps on one cell and list join one undo step, while a step on
/// another list is one of its own. Alt with Down opens the list.
#[test]
fn arrows_on_a_closed_list_edit_join_one_step_and_keep_the_shape() {
    let mut ui = chord_window();
    write(&mut ui, 0, Some(chord("A", ChordShape::Minor, Some(1))), 1);
    let before = ui.app().session.edits.history.len();
    let root = list_id(1, ChordField::Root);
    ui.a11y_action(&root, Action::Focus);
    let _ = ui.redraw();
    key(&mut ui, Key::Down);
    assert_eq!(entry(ui.app(), 1, 1), Some(ChordEntry::Rest));
    assert_eq!(ui.app().alerts.status(), "rest");
    // Rest, then C up to A: ten more.
    for _ in 0..10 {
        key(&mut ui, Key::Down);
    }
    assert_eq!(entry(ui.app(), 1, 1), Some(chord("A", ChordShape::Minor, Some(1))));
    assert_eq!(ui.app().alerts.status(), "A");
    // Another key closes the arrows' step: one step for all eleven.
    key(&mut ui, Key::Tab);
    assert_eq!(ui.app().session.edits.history.len(), before + 1);
    // An arrow on another field is a step of its own.
    key(&mut ui, Key::Down);
    assert_eq!(ui.app().alerts.status(), "diminished");
    key(&mut ui, Key::Tab);
    assert_eq!(ui.app().session.edits.history.len(), before + 2);
    ui.a11y_action(&root, Action::Focus);
    ui.tap(Key::Down, Modifiers::ALT);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().node_by_id(&root).expanded(), Some(true));
}

/// A new Chord's empty grid asks for a root for its selected step in the
/// empty row under its cells, above its caption and the lists' captions,
/// and its description says where; a chord ends both.
#[test]
fn an_empty_grid_asks_for_a_chord() {
    let mut ui = chord_window();
    let grid_id = tile_id(1).with("grid").with(SLOT);
    let placed = |ui: &mut Ui| -> Vec<(String, f32)> {
        (ui.view_text(crate::canvas::View::Canvas, &[])
            .expect("the canvas")
            .into_iter())
        .filter_map(|painted| match painted {
            kudelma_ui::paint::testing::Painted::Text { text, run } => Some((text, run.anchor.y)),
            _ => None,
        })
        .collect()
    };
    let texts = |ui: &mut Ui| -> Vec<String> { placed(ui).into_iter().map(|(text, _)| text).collect() };
    let at = |ui: &mut Ui, text: &str| placed(ui).into_iter().find(|(t, _)| t == text).map(|(_, y)| y);
    let prompt = at(&mut ui, &kudelma_canvas::chord_prompt(0)).unwrap_or_else(|| panic!("{:?}", texts(&mut ui)));
    assert_eq!(kudelma_canvas::chord_prompt(0), "Pick a root for step 1");
    let caption = at(&mut ui, "Chords").expect("the grid's own caption");
    let root = at(&mut ui, "Root").expect("the Root list's caption");
    assert!(prompt < caption && caption < root, "{prompt} {caption} {root}");
    // The prompt names the selected step.
    ui.app_mut().session.grid_cells.moved(1, grid(), 0, 3);
    ui.app_mut().fill_chord_lists();
    assert!(texts(&mut ui).contains(&"Pick a root for step 4".to_owned()));
    let said = |ui: &mut Ui| {
        ui.a11y_tree()
            .node_by_id(&grid_id)
            .description()
            .unwrap_or_default()
            .to_owned()
    };
    assert!(
        said(&mut ui).contains(kudelma_canvas::CHORD_LISTS_HINT),
        "{}",
        said(&mut ui)
    );
    write(&mut ui, 0, Some(chord("A", ChordShape::Minor, None)), 0);
    assert!(!texts(&mut ui).iter().any(|text| text.starts_with("Pick a root")));
    assert!(!said(&mut ui).contains(kudelma_canvas::CHORD_LISTS_HINT));
    for line in ["A", "m"] {
        assert!(texts(&mut ui).iter().any(|text| text == line), "the cell's {line}");
    }
}

/// A lane edited through every list saves and loads back unchanged.
#[test]
fn a_lane_edited_by_the_lists_saves_and_loads_unchanged() {
    let (mut app, module, _tape) = chord_app(64);
    app.session.grid_cells.moved(module, grid(), 0, 2);
    app.fill_chord_lists();
    pick(&mut app, module, ChordField::Root, root_choice("Bb"));
    pick(&mut app, module, ChordField::Shape, 7);
    // Auto, root position, first, then second inversion.
    pick(&mut app, module, ChordField::Inversion, 3);
    app.session.grid_cells.moved(module, grid(), 0, 3);
    app.fill_chord_lists();
    pick(&mut app, module, ChordField::Root, 1);
    window_ends(&mut app);
    let text = app.current_patch().to_ron().unwrap();
    let loaded = crate::tests::app_with_text(&text);
    // The Chord's lines, byte for byte: loading adds a transport after it.
    let chord_lines = |text: &str| {
        text[text.find("PatchModule(id: 1").unwrap()..]
            .split(['\n'])
            .take_while(|line| !line.starts_with("        PatchModule(") && !line.starts_with("    ],"))
            .collect::<Vec<_>>()
            .join("\n")
            .trim_end_matches(['\n', ' ', ']', ','])
            .to_owned()
    };
    assert_eq!(
        chord_lines(&loaded.current_patch().to_ron().unwrap()),
        chord_lines(&text)
    );
    assert_eq!(entry(&loaded, module, 3), Some(ChordEntry::Rest));
    assert_eq!(entry(&loaded, module, 2), Some(chord("Bb", ChordShape::Maj7, Some(2))));
}

/// The Root list counts its scale steps in the scale the module plays in:
/// twelve with no Scale module, the patch's scale while the `scale`
/// setting is Patch (its first scale, before the engine has run), and the
/// module's own scale while it is Own (ruling 2).
#[test]
fn the_root_list_counts_the_scale_the_module_plays_in() {
    let count = |modules: &str| {
        let text = format!("Patch(version: 1, modules: [{modules}])");
        let app = crate::tests::app_with_text(&text);
        live_scale_notes(&app.session.controller, kudelma_core::ModuleId(1))
    };
    let chord = r#"PatchModule(id: 1, kind: "core.seq.chords@1")"#;
    let pentatonic = r#"PatchModule(id: 2, kind: "core.pitch.scale@1", data: {
        "scales": Pattern(lanes: [Steps(on: [0, 3, 5, 7, 10])]),
    })"#;
    assert_eq!(count(chord), 12, "no Scale module: twelve equal steps");
    assert_eq!(count(&format!("{chord}, {pentatonic}")), 5, "the patch's scale");
    let own = r#"PatchModule(id: 1, kind: "core.seq.chords@1", params: {"scale": "Own"}, data: {
        "scale": Pattern(lanes: [Steps(on: [0, 2, 4, 5, 7, 9, 11])]),
    })"#;
    assert_eq!(count(&format!("{own}, {pentatonic}")), 7, "its own scale");
}

/// A chord list names no reset, so a double-click on any of the three
/// changes nothing and adds no undo step: Delete on the cell is the clear
/// (panel-widgets.md, App list; ruling 14).
#[test]
fn a_double_click_on_a_chord_list_changes_nothing() {
    let mut ui = chord_window();
    write(&mut ui, 0, Some(chord("A", ChordShape::Minor, Some(1))), 0);
    let before = ui.app().session.edits.history.len();
    for field in ChordField::ALL {
        let index = (note::CHORD_SEQUENCER.panel.widgets.iter())
            .position(|w| w.picks_chord() == Some((SLOT, field)))
            .unwrap();
        let rect = ui.app().session.scene.module(1).unwrap().widget_bounds(index).unwrap();
        let at = ui.canvas().to_window(rect.center());
        let _ = ui.move_to(at);
        for _ in 0..2 {
            let _ = ui.press();
            let _ = ui.release();
        }
        let _ = ui.tap(Key::Escape, Modifiers::NONE);
        let _ = ui.redraw();
        assert_eq!(
            entry(ui.app(), 1, 0),
            Some(chord("A", ChordShape::Minor, Some(1))),
            "{field:?}"
        );
        assert_eq!(ui.app().session.edits.history.len(), before, "{field:?}: no undo step");
    }
}

/// A sync where nothing the lists are worked out from changed builds no
/// choices, moves no list's generation, and moves neither the scene's nor
/// the panel values' generation. A turned knob on the Chord does not move
/// the scene's either, so it rebuilds no tile.
#[test]
fn a_sync_with_nothing_new_rebuilds_no_list() {
    let mut ui = chord_window();
    write(&mut ui, 0, Some(chord("A", ChordShape::Minor, None)), 0);
    let lists = |app: &App| {
        let mut lists: Vec<_> = (app.session.chord_lists.published.iter())
            .map(|(key, list)| (*key, list.generation, list.state.choices.as_ptr()))
            .collect();
        lists.sort_by_key(|(key, ..)| *key);
        lists
    };
    let app = ui.app_mut();
    app.refresh_values();
    let before = (
        lists(app),
        app.session.scene.generation(),
        app.session.values.steady_generation(),
    );
    app.refresh_values();
    app.fill_chord_lists();
    let after = (
        lists(app),
        app.session.scene.generation(),
        app.session.values.steady_generation(),
    );
    assert_eq!(after, before, "nothing built again");
    // A turned knob moves the values, not the scene, and not the lists.
    let octave = tile_id(1).with("param").with("octave");
    ui.a11y_action(&octave, Action::Increment);
    let _ = ui.redraw();
    let app = ui.app_mut();
    app.refresh_values();
    assert_eq!(lists(app), before.0, "the lists keep their choices and generations");
    assert_eq!(app.session.scene.generation(), before.1, "no tile rebuilt");
    assert_ne!(app.session.values.steady_generation(), before.2, "the knob turned");
    // A cell move gives the lists new choices, a frame, and a reader's
    // nodes, and builds no tile, scene, or grid picture: the choices are
    // painted as text, so nothing built keys on them. The controls build
    // once, as on a knob turn.
    let scene = ui.app().session.scene.generation();
    let lists_at = ui.app().session.scene.lists_generation();
    let counts = kudelma_canvas::stats::RenderCounts::this_thread();
    ui.send(Message::Canvas(CanvasEvent::GridCurrent {
        module: 1,
        widget: grid(),
        lane: 0,
        step: 2,
    }));
    let _ = ui.redraw();
    let after = kudelma_canvas::stats::RenderCounts::this_thread();
    assert_eq!(read_lists(&mut ui)[0], "Continue", "the lists follow the cell");
    assert_eq!(ui.app().session.scene.generation(), scene, "no tile rebuilt");
    assert_ne!(ui.app().session.scene.lists_generation(), lists_at, "the lists changed");
    assert_eq!(after.scene_builds, counts.scene_builds, "{counts:?} -> {after:?}");
    assert_eq!(after.data_builds, counts.data_builds, "{counts:?} -> {after:?}");
    // The list's new text moves the panel values, so the controls build
    // once, as a knob turn's do.
    assert_eq!(
        after.control_builds,
        counts.control_builds + 1,
        "{counts:?} -> {after:?}"
    );
}

/// A closed chord list shows the text the app gives it, not its choice's
/// name: a read-only list's reason, and a spelling no choice holds (A#,
/// whose choice is Bb).
#[test]
fn a_closed_list_shows_the_app_s_text() {
    let mut ui = chord_window();
    let painted = |ui: &mut Ui| -> Vec<String> {
        (ui.view_text(crate::canvas::View::Canvas, &[])
            .expect("the canvas")
            .into_iter())
        .filter_map(|painted| match painted {
            kudelma_ui::paint::testing::Painted::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect()
    };
    let shown = painted(&mut ui);
    assert_eq!(shown.iter().filter(|text| *text == NOT_USED).count(), 2, "{shown:?}");
    assert!(!shown.iter().any(|text| text == "Major" || text == "Auto"), "{shown:?}");
    write(&mut ui, 0, Some(chord("A#", ChordShape::Major, None)), 0);
    let shown = painted(&mut ui);
    assert!(shown.iter().any(|text| text == "A#"), "{shown:?}");
}

/// A scale of the seven classes of C major, as the Scale module's
/// `scales` data holds it.
fn major_scale() -> Pattern {
    let on = kudelma_core::Step {
        on: true,
        ..kudelma_core::Step::DEFAULT
    };
    Pattern::empty()
        .with_steps(0, &[0, 2, 4, 5, 7, 9, 11].map(|class| (class, on)))
        .unwrap()
}

/// An open Root list whose rows change closes at once with the focus on
/// the list, because its cell moves or because the scale it counts in
/// changes; the next Space opens the new rows and makes no edit, and a
/// pick there lands, never dropped (review A1).
#[test]
fn an_open_list_closes_when_its_rows_change() {
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 1, kind: "core.seq.chords@1"),
        PatchModule(id: 2, kind: "core.pitch.scale@1", data: {
            "scales": Pattern(lanes: [Steps(on: [0, 3, 5, 7, 10])]),
        }),
    ])"#;
    for cause in ["the cell moves", "the scale changes"] {
        let mut ui = Ui::with_app(crate::tests::app_with_text(text));
        ui.centre_on(1);
        ui.zoom_canvas(1.0);
        let _ = ui.redraw();
        write(&mut ui, 0, Some(chord("A", ChordShape::Minor, None)), 0);
        let root = list_id(1, ChordField::Root);
        ui.a11y_action(&root, Action::Focus);
        let _ = ui.redraw();
        key(&mut ui, Key::Space);
        let open = |ui: &mut Ui| ui.a11y_tree().node_by_id(&list_id(1, ChordField::Root)).expanded();
        assert_eq!(open(&mut ui), Some(true), "{cause}");
        if cause == "the cell moves" {
            ui.send(Message::Canvas(CanvasEvent::GridCurrent {
                module: 1,
                widget: grid(),
                lane: 0,
                step: 2,
            }));
        } else {
            let scale = ModuleId(2);
            let slot = data!(pitch::SCALE, "scales").index();
            (ui.app_mut().session.controller)
                .set_data_all(vec![(scale, slot, SlotData::Pattern(Arc::new(major_scale())))])
                .unwrap();
            ui.app_mut().refresh_values();
        }
        let _ = ui.redraw();
        assert_eq!(open(&mut ui), Some(false), "closed with the new rows: {cause}");
        assert_eq!(
            focused(&mut ui),
            Some(root.clone()),
            "the focus stays on the list: {cause}"
        );
        // Space opens the new rows and edits nothing: on a list left open,
        // it would pick and close.
        let before = ui.app().session.edits.history.len();
        key(&mut ui, Key::Space);
        assert_eq!(open(&mut ui), Some(true), "Space opens the new rows: {cause}");
        assert_eq!(ui.app().session.edits.history.len(), before, "no edit: {cause}");
        // Down from the cell's choice, then Enter, lands.
        key(&mut ui, Key::Down);
        key(&mut ui, Key::Enter);
        assert_eq!(
            ui.app().session.edits.history.len(),
            before + 1,
            "the pick lands: {cause}"
        );
    }
}

/// A screen reader's Click on an option from a tree before the list's
/// rows changed is dropped, even after the list opens again with new
/// rows: the option it names is gone. A Click on the same row of the new
/// tree lands (panel-widgets.md, App list; CodeRabbit on #1093).
#[test]
fn a_click_from_a_lagging_tree_is_dropped_after_a_reopen() {
    let mut ui = chord_window();
    write(&mut ui, 0, Some(chord("A", ChordShape::Minor, None)), 0);
    let root = list_id(1, ChordField::Root);
    ui.a11y_action(&root, Action::Focus);
    let _ = ui.redraw();
    key(&mut ui, Key::Space);
    let highlighted = |ui: &mut Ui| {
        ui.a11y_tree()
            .node_by_id(&list_id(1, ChordField::Root))
            .active_descendant()
            .cloned()
    };
    // The node a screen reader sees highlighted: A, the cell's root.
    let seen = highlighted(&mut ui).expect("the open list highlights the cell's choice");
    let old = ui.node_of(&seen);
    // The cell moves: the list closes, and Space opens the new rows.
    ui.send(Message::Canvas(CanvasEvent::GridCurrent {
        module: 1,
        widget: grid(),
        lane: 0,
        step: 1,
    }));
    let _ = ui.redraw();
    key(&mut ui, Key::Space);
    // Down to Rest, a row that edits the empty cell.
    key(&mut ui, Key::Down);
    let new = highlighted(&mut ui).expect("the list is open again");
    let before = ui.app().session.edits.history.len();
    // A Click on the node it saw, from a tree that lags: the request names
    // that node, which is not in the tree now.
    let request = accesskit::ActionRequest {
        action: Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: old,
        data: None,
    };
    let _ = ui.accessibility(kudelma_ui::AccessEvent::Action(request));
    let _ = ui.redraw();
    assert_eq!(
        ui.app().session.edits.history.len(),
        before,
        "the old option picks nothing"
    );
    assert_eq!(entry(ui.app(), 1, 1), None, "step 2 is still empty");
    ui.a11y_action(&new, Action::Click);
    let _ = ui.redraw();
    assert_eq!(ui.app().session.edits.history.len(), before + 1, "the new option lands");
}

/// The kept count is worked out from the `active` reading kept beside
/// it, not from a second read of the engine's display, so the count and
/// its key always come from one reading, even when the active scale moves
/// away and back between syncs (CodeRabbit on #1093).
#[test]
fn the_scale_count_comes_from_the_reading_it_is_kept_with() {
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 1, kind: "core.seq.chords@1"),
        PatchModule(id: 2, kind: "core.pitch.scale@1", params: {"scales": 2.0}, data: {
            "scales": Pattern(lanes: [Steps(on: [0, 3, 5, 7, 10]), Steps(on: [0, 2, 4, 5, 7, 9, 11])]),
        }),
    ])"#;
    let app = crate::tests::app_with_text(text);
    let controller = &app.session.controller;
    let chord = ModuleId(1);
    assert_eq!(live_scale_notes(controller, chord), 5, "the live display: scale 1");
    assert_eq!(scale_notes(controller, chord, 1.0), 5, "a reading of scale 1");
    assert_eq!(scale_notes(controller, chord, 2.0), 7, "a reading of scale 2");
}

/// The kept scale count follows each thing it is worked out from: the
/// Scale module's scales, and the Chord's `scale` setting. A sync after
/// each change gives the Root list the new count of scale steps (review
/// A2).
#[test]
fn the_kept_scale_count_follows_its_inputs() {
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 1, kind: "core.seq.chords@1"),
        PatchModule(id: 2, kind: "core.pitch.scale@1", data: {
            "scales": Pattern(lanes: [Steps(on: [0, 3, 5, 7, 10])]),
        }),
    ])"#;
    let mut app = crate::tests::app_with_text(text);
    let root_count = |app: &mut App| {
        app.refresh_values();
        let root = (note::CHORD_SEQUENCER.panel.widgets.iter())
            .position(|w| w.picks_chord() == Some((SLOT, ChordField::Root)))
            .unwrap();
        app.session.chord_lists.published[&(1, root)].state.choices.len() - 2 - 12
    };
    assert_eq!(root_count(&mut app), 5, "the patch's pentatonic scale");
    // The Scale module's scales change: seven notes.
    let scale = ModuleId(2);
    let slot = data!(pitch::SCALE, "scales").index();
    (app.session.controller)
        .set_data_all(vec![(scale, slot, SlotData::Pattern(Arc::new(major_scale())))])
        .unwrap();
    assert_eq!(root_count(&mut app), 7, "the new scale");
    // The Chord's own scale, every class in by default: twelve.
    let own = param_index!(note::CHORD_SEQUENCER, "scale");
    app.session.controller.set_param(ModuleId(1), own, 1.0).unwrap();
    assert_eq!(root_count(&mut app), 12, "its own scale");
}

/// A scale that a cable switches, while no tile is on screen and neither
/// the cell nor the playing step moves, reaches the Root list: the watched
/// `active` readout moves, so the watcher sends it, and the lights' sync
/// refills the lists (CodeRabbit on #1093).
#[test]
fn a_scale_switched_off_screen_reaches_the_root_list() {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let chord = c.add_module(&note::CHORD_SEQUENCER).unwrap();
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let select = c.add_module(&math::CONSTANT).unwrap();
    c.set(scale, param!(pitch::SCALE, "scales"), 2.0).unwrap();
    c.set(scale, param!(pitch::SCALE, "mode"), 1.0).unwrap();
    let on = kudelma_core::Step {
        on: true,
        ..kudelma_core::Step::DEFAULT
    };
    let scales = (Pattern::empty().with_steps(0, &[0, 3, 5, 7, 10].map(|class| (class, on))))
        .and_then(|pattern| pattern.with_steps(1, &[0, 2, 4, 5, 7, 9, 11].map(|class| (class, on))))
        .unwrap();
    let slot = data!(pitch::SCALE, "scales").index();
    c.set_data_all(vec![(scale, slot, SlotData::Pattern(Arc::new(scales)))])
        .unwrap();
    c.connect_ports(
        select,
        output!(math::CONSTANT, "out"),
        scale,
        input!(pitch::SCALE, "select"),
    )
    .unwrap();
    app.commit();
    assert!(app.visible_owners().is_empty(), "no tile on screen");
    let root = (note::CHORD_SEQUENCER.panel.widgets.iter())
        .position(|w| w.picks_chord() == Some((SLOT, ChordField::Root)))
        .unwrap();
    let root_count = |app: &App| app.session.chord_lists.published[&(chord.0, root)].state.choices.len() - 2 - 12;
    let watch = app.watched_lights().expect("the active scale is watched");
    let mut tracker = crate::lights::Tracker::default();
    let mut deliver = |app: &mut App, now: Instant| {
        app.process(480);
        let readings: Vec<f32> = watch.read().iter().map(|&(_, r)| r).collect();
        // As the watcher does: a change is sent, then marked as shown.
        let Some(change) = tracker.read(&watch.lights, &readings, now) else {
            return false;
        };
        tracker.sent(&change);
        let _ = app.send(Message::Lights(change.snapshot));
        true
    };
    let now = Instant::now();
    assert!(deliver(&mut app, now), "the first readings are sent");
    assert_eq!(root_count(&app), 5, "the first scale");
    assert!(
        !deliver(&mut app, now + Duration::from_secs(1)),
        "nothing moved, nothing is sent"
    );
    let cell = |app: &App| app.session.chord_lists.published[&(chord.0, root)].cell;
    let before = cell(&app);

    (app.session.controller)
        .set(select, param!(math::CONSTANT, "value"), 0.75)
        .unwrap();
    assert!(
        deliver(&mut app, now + Duration::from_secs(2)),
        "the active scale moved"
    );
    assert_eq!(root_count(&app), 7, "the second scale reaches the Root list");
    assert_eq!(cell(&app), before, "the cell did not move");
}

/// Tab from anywhere on the canvas to the Chord's grid, then Enter: the
/// keys go inside, on step 1.
fn into_grid(ui: &mut Ui) {
    ui.send(Message::Canvas(CanvasEvent::Select(Vec::new())));
    let _ = ui.redraw();
    for _ in 0..200 {
        key(ui, Key::Tab);
        if ui.app().session.selection.contains(&1) {
            break;
        }
    }
    key(ui, Key::Enter);
    let cells = tile_id(1).with("grid").with(SLOT);
    for _ in 0..20 {
        if focused(ui).is_some_and(|id| id.is_under(&cells)) {
            break;
        }
        key(ui, Key::Tab);
    }
    key(ui, Key::Enter);
}

/// The focus stays on the list after a pick in its open list (the APG
/// select-only combobox), and a Tab pick moves it on to the next list, as
/// the pattern's Tab does (panel-widgets.md, Select list).
#[test]
fn a_pick_keeps_the_focus_on_the_list_and_tab_moves_on() {
    let mut ui = chord_window();
    let root = list_id(1, ChordField::Root);
    ui.a11y_action(&root, Action::Focus);
    let _ = ui.redraw();
    pick_by_keys(&mut ui, 3);
    let first = entry(ui.app(), 1, 0);
    assert!(first.is_some(), "the pick wrote a chord");
    assert_eq!(focused(&mut ui), Some(root.clone()), "after a pick in the list");
    key(&mut ui, Key::Space);
    key(&mut ui, Key::Down);
    key(&mut ui, Key::Tab);
    let tabbed = entry(ui.app(), 1, 0);
    assert!(tabbed.is_some() && tabbed != first, "Tab wrote the highlighted root");
    assert_eq!(ui.a11y_tree().node_by_id(&root).expanded(), Some(false));
    assert_eq!(
        focused(&mut ui),
        Some(list_id(1, ChordField::Shape)),
        "Tab picks and moves on"
    );
}

/// What a screen reader is told as the cell moves five steps in a row
/// (panel-widgets.md, Step grid): the focus moves to each cell, and the
/// lists' names follow the cell in the same updates. The runtime holds
/// back only live values (ui-layer.md, section 7, rule 7); the lists are
/// none, so their changes are not held, and none is announced.
#[test]
fn a_fast_cell_move_renames_the_lists_and_announces_nothing() {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.seq.chords@1", params: {"steps": 8.0})])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    write(&mut ui, 0, Some(chord("A", ChordShape::Minor, None)), 0);
    let mut reader = crate::ui_test::announced::Listener::starts(&mut ui);
    into_grid(&mut ui);
    let _ = reader.told(&mut ui);
    for _ in 0..5 {
        key(&mut ui, Key::Right);
    }
    let (said, focus, changed) = reader.told(&mut ui);
    assert!(
        !said.iter().any(|words| words.contains("step")),
        "no list is announced: {said:?}"
    );
    assert_eq!(focus.len(), 5, "{focus:?}");
    assert!(focus.iter().all(|name| name.starts_with("Chords, step")), "{focus:?}");
    for step in 2..=6 {
        let named = format!("Root, step {step} = ");
        assert!(
            changed.iter().any(|change| change.starts_with(&named)),
            "{named} in {changed:?}"
        );
    }
}

/// A Continue pick tells a reader three things: the status line's polite
/// message, "Cleared, continues A minor", the focus back on the Root list
/// from the closed list's choice, and the list's new value. Whether a
/// reader speaks the value is its own choice: the window sends it as a
/// value change, not a message.
#[test]
fn a_continue_pick_sends_one_message_and_one_value_change() {
    let mut ui = chord_window();
    write(&mut ui, 0, Some(chord("A", ChordShape::Minor, None)), 1);
    write(&mut ui, 1, Some(chord("D", ChordShape::Major, None)), 1);
    let root = list_id(1, ChordField::Root);
    ui.a11y_action(&root, Action::Focus);
    let _ = ui.redraw();
    let mut reader = crate::ui_test::announced::Listener::starts(&mut ui);
    key(&mut ui, Key::Space);
    key(&mut ui, Key::Home);
    let _ = reader.told(&mut ui);
    key(&mut ui, Key::Enter);
    let (said, focus, changed) = reader.told(&mut ui);
    assert_eq!(said, ["Cleared, continues A minor"]);
    // The list closes, and the focus is back on the list from its
    // highlighted choice: a reader hears the list's name once more.
    assert_eq!(focus, ["Root, step 2"]);
    assert!(changed.contains(&"Root, step 2 = Continue".to_owned()), "{changed:?}");
}
