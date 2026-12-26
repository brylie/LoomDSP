//! The "+" cell of the Chord Sequencer, through the app and its window.

use super::*;
use crate::Message;
use crate::a11y::tree::tile_id;
use crate::ui_test::Ui;
use accesskit::Action;
use kudelma_canvas::CanvasEvent;
use kudelma_ui_core::{Key, Modifiers, Point, UiId};

/// The Chord Sequencer's `steps` parameter.
const STEPS: ParamKey = param!(note::CHORD_SEQUENCER, "steps");

/// A window on one Chord Sequencer, module 1, of `steps` steps with
/// `chords`, the text of its slot, at 100% zoom with its tile in view.
pub(in crate::chord_lists) fn window(steps: usize, chords: &str) -> Ui {
    let text = format!(
        r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.seq.chords@1",
            params: {{"steps": {steps}.0}}, data: {{"chords": Pattern(lanes: [Chords(chords: {{{chords}}})])}}),
            PatchModule(id: 2, kind: "core.clock.transport@1", position: Some((0.0, 900.0)))])"#
    );
    let mut ui = Ui::with_app(crate::tests::app_with_text(&text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// B flat minor in step 1, and nothing after it.
pub(in crate::chord_lists) const B_FLAT_MINOR: &str = r#"0: Chord(root: Name("Bb"), shape: "minor")"#;

/// The index of the Chord Sequencer's grid on its panel.
pub(in crate::chord_lists) fn grid() -> usize {
    let widgets = note::CHORD_SEQUENCER.panel.widgets;
    widgets.iter().position(|w| w.data_slot() == Some("chords")).unwrap()
}

/// The UI ID of the "+" cell.
pub(in crate::chord_lists) fn plus() -> UiId {
    tile_id(1).with("grid").with("chords").with("add")
}

/// The UI ID of the Root list.
fn root_list() -> UiId {
    tile_id(1).with("chord").with(ChordField::Root.word()).with("chords")
}

/// How many steps module 1 has, and the chord in step `step`, as written.
pub(in crate::chord_lists) fn state(ui: &Ui, step: usize) -> (usize, Option<String>) {
    let app = ui.app();
    let slot = app.chord_grid_slot(ModuleId(1), grid()).unwrap();
    let (pattern, steps) = app.chord_grid(ModuleId(1), grid(), slot, 0).unwrap();
    let chord = pattern.chord(0, step).and_then(|entry| entry.chord());
    let words = chord.and_then(|chord| chord_words::cell_lines(&chord));
    (steps, words.map(|(root, shape)| format!("{root}{shape}")))
}

/// The part that has the focus.
fn focused(ui: &mut Ui) -> Option<UiId> {
    let _ = ui.redraw();
    ui.a11y_tree().focused().ui_id().cloned()
}

/// A press adds a step with a copy of the last chord, makes it the selected
/// cell, and gives the keys to the Root list. One undo takes all of it back.
#[test]
fn a_press_adds_a_copy_of_the_last_chord_in_one_undo_step() {
    let mut ui = window(4, B_FLAT_MINOR);
    ui.a11y_action(&plus(), Action::Click);
    assert_eq!(state(&ui, 4), (5, Some("Bbm".to_owned())));
    let current = ui.app().session.grid_cell(1, grid()).unwrap();
    assert_eq!((current.lane, current.step), (0, 4));
    assert_eq!(focused(&mut ui), Some(root_list()));
    assert_eq!(
        ui.a11y_tree().node_by_id(&root_list()).name(),
        Some("Root, step 5"),
        "the list sets the new step"
    );
    assert_eq!(ui.app().session.edits.history.len(), 1);
    ui.send(Message::Undo);
    assert_eq!(state(&ui, 4), (4, None));
    ui.send(Message::Redo);
    assert_eq!(state(&ui, 4), (5, Some("Bbm".to_owned())));
}

/// A chord kept from before Steps was lowered stays as it was.
#[test]
fn a_chord_kept_past_the_end_comes_back() {
    let chords = r#"0: Chord(root: Name("Bb"), shape: "minor"), 2: Chord(root: Name("F"), shape: "7")"#;
    let mut ui = window(2, chords);
    ui.a11y_action(&plus(), Action::Click);
    assert_eq!(state(&ui, 2), (3, Some("F7".to_owned())));
    assert_eq!(ui.app().session.edits.history.len(), 1);
}

/// In a lane with no chord, the new step is empty.
#[test]
fn a_lane_with_no_chord_gets_an_empty_step() {
    let mut ui = window(4, "");
    ui.a11y_action(&plus(), Action::Click);
    assert_eq!(state(&ui, 4), (5, None));
    assert_eq!(focused(&mut ui), Some(root_list()));
}

/// By keys: Right from the last cell reaches the "+", Left goes back, and
/// Enter on it adds a step. The reader hears a button that names the step.
#[test]
fn the_keys_reach_the_plus_after_the_last_cell() {
    let mut ui = window(2, B_FLAT_MINOR);
    let cell = |step: u64| {
        tile_id(1)
            .with("grid")
            .with("chords")
            .with("lane")
            .with(0u64)
            .with(step)
    };
    ui.a11y_action(&cell(1), Action::Focus);
    let key = |ui: &mut Ui, pressed| {
        ui.tap(pressed, Modifiers::NONE);
        focused(ui)
    };
    assert_eq!(key(&mut ui, Key::Right), Some(plus()));
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&plus());
    assert_eq!(
        (node.name(), node.description()),
        (Some("Add chord"), Some("Adds step 3."))
    );
    assert_eq!(key(&mut ui, Key::Right), Some(plus()), "nothing is past it");
    assert_eq!(key(&mut ui, Key::Left), Some(cell(1)));
    key(&mut ui, Key::Right);
    assert_eq!(key(&mut ui, Key::Enter), Some(root_list()));
    assert_eq!(state(&ui, 2), (3, Some("Bbm".to_owned())));
}

/// From eight steps on, the new step scrolls into view and the "+" keeps
/// its place. At the highest number of steps it is gone.
#[test]
fn the_plus_keeps_its_place_and_ends_at_the_most_steps() {
    let mut ui = window(8, B_FLAT_MINOR);
    // How far right of the grid's left edge it is: the view may pan to show
    // the Root list, and the grid with it.
    let place = |ui: &mut Ui| {
        let tree = ui.a11y_tree();
        let left = |id: &UiId| tree.node_by_id(id).bounds().unwrap().x0;
        left(&plus()) - left(&tile_id(1).with("grid").with("chords"))
    };
    let before = place(&mut ui);
    ui.a11y_action(&plus(), Action::Click);
    let _ = ui.redraw();
    assert_eq!(ui.app().session.data_widgets.views().first(1, grid()), 1);
    assert!((place(&mut ui) - before).abs() < 0.01);
    let most = note::CHORD_SEQUENCER.params[STEPS.index()].max;
    let mut full = window(most as usize, B_FLAT_MINOR);
    let cells = tile_id(1).with("grid").with("chords");
    assert!(
        full.a11y_tree()
            .parts_under(&cells)
            .contains(&cells.clone().with("expand"))
    );
    assert!(
        !full.a11y_tree().parts_under(&cells).contains(&plus()),
        "no step can be added"
    );
}

/// A press in the Panel pane adds a step too, and the keys stay there.
#[test]
fn a_press_in_the_panel_pane_adds_a_step() {
    let mut ui = window(4, B_FLAT_MINOR);
    let event = CanvasEvent::AddStep {
        module: 1,
        widget: grid(),
    };
    ui.app_mut().pane_open = true;
    ui.app_mut().pane_event(event);
    assert_eq!(state(&ui, 4), (5, Some("Bbm".to_owned())));
}

/// Clicks the middle of the "+", where a screen reader is told it is.
fn click(ui: &mut Ui) {
    let at = ui
        .a11y_tree()
        .node_by_id(&plus())
        .bounds()
        .expect("the plus has a place");
    let middle = Point::new(((at.x0 + at.x1) / 2.0) as f32, ((at.y0 + at.y1) / 2.0) as f32);
    ui.move_to(middle);
    ui.press();
    ui.release();
    let _ = ui.redraw();
}

/// A click with the pointer in the middle of the "+" adds a step.
#[test]
fn a_click_on_the_plus_adds_a_step() {
    let mut ui = window(4, B_FLAT_MINOR);
    click(&mut ui);
    assert_eq!(state(&ui, 4), (5, Some("Bbm".to_owned())));
    assert_eq!(focused(&mut ui), Some(root_list()));
    // The next one is where the new step ended.
    click(&mut ui);
    assert_eq!(state(&ui, 5), (6, Some("Bbm".to_owned())));
    assert_eq!(ui.app().session.edits.history.len(), 2, "each click is one undo step");
}

/// Enter held down on the "+" adds one step, and its repeats do not open
/// the Root list the keys moved to.
#[test]
fn a_held_enter_adds_one_step() {
    let mut ui = window(2, B_FLAT_MINOR);
    ui.a11y_action(&plus(), Action::Focus);
    assert_eq!(focused(&mut ui), Some(plus()));
    ui.key_down(Key::Enter, false);
    let _ = ui.redraw();
    for _ in 0..3 {
        ui.key_down(Key::Enter, true);
        let _ = ui.redraw();
    }
    ui.key_up(Key::Enter);
    assert_eq!(state(&ui, 2), (3, Some("Bbm".to_owned())));
    assert_eq!(focused(&mut ui), Some(root_list()));
    assert_ne!(ui.a11y_tree().node_by_id(&root_list()).expanded(), Some(true));
}

/// The new step copies the last chord of the lane, over a step that
/// continues it and a rest after it.
#[test]
fn the_last_chord_is_found_over_a_continued_step_and_a_rest() {
    let mut ui = window(4, r#"0: Chord(root: Name("Bb"), shape: "minor"), 2: Rest"#);
    ui.a11y_action(&plus(), Action::Click);
    assert_eq!(state(&ui, 4), (5, Some("Bbm".to_owned())));
}
