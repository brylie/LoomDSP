//! The chord picker as a player meets it: the keys, a screen reader, and
//! a busy engine (p2-modules.md, The chord picker).

use super::*;
use crate::a11y::tree::tile_id;
use crate::grid_edits::{ENGINE_BUSY, NOT_MADE};
use crate::ui_test::Ui;
use crate::{Message, edits::ClickGroup};
use accesskit::Action;
use loom_canvas::CanvasEvent;
use loom_core::{EngineConfig, create_engine};
use loom_ui_core::{Key, Modifiers, UiId};
use std::time::{Duration, Instant};

/// Chord's chords slot.
const SLOT: &str = "chords";
/// The double-click window the canvas reports with a click's release.
const WINDOW: Duration = Duration::from_millis(400);

/// The widget index of Chord's step grid.
fn grid() -> usize {
    loom_modules::note::CHORD
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some(SLOT))
        .unwrap()
}

/// The widget index of Chord's `field` list.
fn list(field: ChordField) -> usize {
    loom_modules::note::CHORD
        .panel
        .widgets
        .iter()
        .position(|w| w.picks_chord() == Some((SLOT, field)))
        .unwrap()
}

/// The UI ID of the `field` list on module `module`'s tile.
fn list_id(module: u32, field: ChordField) -> UiId {
    tile_id(module).with("chord").with(field.word()).with(SLOT)
}

/// The entry in step `step` of Chord `module`'s lane, as the app reads it.
fn entry(app: &App, module: u32, step: usize) -> Option<ChordEntry> {
    let slot = app.chord_grid_slot(ModuleId(module), grid()).unwrap();
    let (pattern, _) = app.chord_grid(ModuleId(module), grid(), slot).unwrap();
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
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "loom.note.chord@1")])"#;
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
    // Module setting, root position, first inversion.
    pick_by_keys(&mut ui, 2);
    let want = chord("A", ChordShape::Minor, Some(1));
    assert_eq!(entry(ui.app(), 1, 2), Some(want));
    assert_eq!(sent(ui.app(), 1, 2), Some(want), "the engine has it");
    assert_eq!(ui.app().session.edits.history.len(), 3);
}

/// An empty cell's Shape list is reached by Tab after Root, is read-only
/// for a screen reader, is named by its step, and says why it has nothing
/// to choose as its value.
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
    assert_eq!(node.value(), Some(NOT_FOR_CONTINUE));
    assert!(!node.offers(Action::Expand));
}

/// The app with one Chord on a stepped clock, in an engine with room for
/// `capacity` commands that plays only when the tape steps, with A minor in
/// step 1, sent and its step ended.
fn chord_app(capacity: usize) -> (App, u32, loom_host_desktop::Tape) {
    let config = EngineConfig {
        command_capacity: capacity,
        ..EngineConfig::default()
    };
    let mut app = crate::tests::app_with_engine(config);
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let mut parts = create_engine(crate::registry(true), config);
    let module = parts.controller.add_module("loom.note.chord").unwrap().0;
    parts.controller.commit().unwrap();
    parts.engine.process(&mut [0.0; 64], &mut [0.0; 64]);
    let tape = crate::tests::start_stepped_engine(&mut app, parts);
    app.chord_edit(module, grid(), 0, 0, Some(chord("A", ChordShape::Minor, None)));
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
    app.chord_edit(module, grid(), 0, 0, Some(chord("C", ChordShape::Maj7, Some(3))));
    window_ends(&mut app);
    app.fill_chord_lists();
    pick(&mut app, module, ChordField::Shape, 0);
    assert_eq!(entry(&app, module, 0), Some(chord("C", ChordShape::Major, Some(2))));
    assert_eq!(app.alerts.status(), "Inversion lowered to second inversion");
    window_ends(&mut app);
    let _ = app.send(Message::Undo);
    assert_eq!(sent(&app, module, 0), Some(chord("C", ChordShape::Maj7, Some(3))));
}

/// Continue on a chord cell clears it and says at once what it plays now.
#[test]
fn continue_says_what_the_cell_plays() {
    let (mut app, module, _tape) = chord_app(64);
    app.chord_edit(module, grid(), 0, 2, Some(chord("D", ChordShape::Major, None)));
    window_ends(&mut app);
    app.session.grid_cells.moved(module, grid(), 0, 2);
    app.fill_chord_lists();
    pick(&mut app, module, ChordField::Root, 0);
    assert_eq!(entry(&app, module, 2), None);
    assert_eq!(app.alerts.status(), "continues A minor");
}
