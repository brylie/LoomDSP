//! Tests for a step grid's edits: what each edit makes of the pattern, the
//! undo step a press holds, the sends, and the waits for room
//! (panel-widgets.md, Step grid, Pointer; undo.md, Gestures).

use super::*;
use crate::Message;
use crate::edits::ArrowEvent;
use kudelma_canvas::CanvasEvent;
use kudelma_core::{EngineConfig, create_engine, data_index, param, param_index};
use kudelma_modules::test_modules;
use std::collections::BTreeMap;

/// The slot of `test.sequence` that its first grid shows.
const PATTERN: usize = 2;
/// The grid of that slot: the second widget, after its attribute picker.
const GRID: usize = 1;
/// Its lanes: both a gate and a value, a gate, a value, and chords.
const BOTH: usize = 0;
const GATE: usize = 1;
const VALUE: usize = 2;
const CHORD: usize = 3;
/// The double-click window the canvas reports with a click's release.
const WINDOW: Duration = Duration::from_millis(400);

/// A pattern with steps set on lane `lane`.
fn pattern_with(lane: usize, steps: &[(usize, Step)]) -> Pattern {
    let lanes = (0..4)
        .map(|l| kudelma_core::Lane::Steps(if l == lane { vec![Step::DEFAULT; 16] } else { Vec::new() }))
        .collect();
    let (base, _) = Pattern::new(lanes, Vec::new());
    base.with_steps(lane, steps).unwrap()
}

/// An edit on a gate sets each step of the run and leaves the rest of each
/// step alone; one that changes nothing makes no pattern.
#[test]
fn a_set_changes_each_step_of_its_run() {
    let accented = Step {
        accent: true,
        ..Step::DEFAULT
    };
    let pattern = pattern_with(GATE, &[(3, accented)]);
    let set = GridEdit::Set {
        lane: GATE,
        steps: 2..=4,
        on: true,
    };
    let painted = edited(&pattern, &Pattern::empty(), &set, GridAttribute::Value, false).unwrap();
    assert!((2..=4).all(|step| painted.step(GATE, step).on));
    assert!(painted.step(GATE, 3).accent, "the rest of the step stays");
    assert!(!painted.step(GATE, 5).on);
    assert!(
        edited(&painted, &Pattern::empty(), &set, GridAttribute::Value, false).is_none(),
        "painted again"
    );
}

/// An edit made in an attribute view writes that attribute alone: a value
/// sets the chance, or the repeat at its nearest stop, a gate sets the
/// accent, and a draw sets the chance along its run. A repeat that rounds
/// to the stop it holds makes no pattern.
#[test]
fn an_edit_writes_the_attribute_its_grid_shows() {
    let pattern = pattern_with(
        GATE,
        &[(
            1,
            Step {
                on: true,
                value: 0.4,
                ..Step::DEFAULT
            },
        )],
    );
    let value = |value| GridEdit::Value {
        lane: GATE,
        step: 1,
        value,
    };
    let empty = Pattern::empty();
    let chance = edited(&pattern, &empty, &value(0.25), GridAttribute::Chance, false).unwrap();
    assert_eq!(
        chance.step(GATE, 1),
        Step {
            chance: 0.25,
            ..pattern.step(GATE, 1)
        },
        "the chance alone"
    );
    let repeat = edited(&pattern, &empty, &value(0.4), GridAttribute::Repeat, false).unwrap();
    assert_eq!(repeat.step(GATE, 1).repeat, 2, "the nearest stop");
    assert_eq!(repeat.step(GATE, 1).value, 0.4, "the value stays");
    assert!(
        edited(&repeat, &empty, &value(0.45), GridAttribute::Repeat, false).is_none(),
        "the same stop"
    );
    let set = GridEdit::Set {
        lane: GATE,
        steps: 1..=2,
        on: true,
    };
    let accent = edited(&pattern, &empty, &set, GridAttribute::Accent, false).unwrap();
    assert!(accent.step(GATE, 1).accent && accent.step(GATE, 2).accent);
    assert!(!accent.step(GATE, 2).on, "the gate stays");
    let draw = GridEdit::Draw {
        lane: GATE,
        from: (0, 0.0),
        to: (2, 1.0),
    };
    let drawn = edited(&pattern, &empty, &draw, GridAttribute::Chance, false).unwrap();
    let chances: Vec<f32> = (0..3).map(|step| drawn.step(GATE, step).chance).collect();
    assert_eq!(chances, [0.0, 0.5, 1.0]);
    assert!(drawn.step(GATE, 1).on, "the gate stays");
}

/// A reset in an attribute view brings back that attribute alone, from
/// the slot's default; the Value view's reset leaves the attributes.
#[test]
fn a_reset_brings_back_the_shown_attribute_alone() {
    let set = Step {
        on: true,
        value: 0.6,
        chance: 0.3,
        repeat: 3,
        accent: true,
    };
    let pattern = pattern_with(GATE, &[(4, set)]);
    let default = pattern_with(
        GATE,
        &[(
            4,
            Step {
                chance: 0.9,
                ..Step::DEFAULT
            },
        )],
    );
    let reset = GridEdit::Reset { lane: GATE, step: 4 };
    let after = |shows| edited(&pattern, &default, &reset, shows, false).unwrap().step(GATE, 4);
    assert_eq!(after(GridAttribute::Chance), Step { chance: 0.9, ..set });
    assert_eq!(after(GridAttribute::Repeat), Step { repeat: 1, ..set });
    assert_eq!(after(GridAttribute::Accent), Step { accent: false, ..set });
    assert_eq!(
        after(GridAttribute::Value),
        Step {
            on: false,
            value: 0.0,
            ..set
        }
    );
}

/// A value edit sets the value alone, kept between 0 and 1.
#[test]
fn a_value_is_kept_in_range() {
    let pattern = pattern_with(VALUE, &[]);
    let value = |value| GridEdit::Value {
        lane: VALUE,
        step: 1,
        value,
    };
    let edited_to = |value| {
        let set = GridEdit::Value {
            lane: VALUE,
            step: 1,
            value,
        };
        edited(&pattern, &Pattern::empty(), &set, GridAttribute::Value, false)
    };
    assert_eq!(edited_to(0.25).unwrap().step(VALUE, 1).value, 0.25);
    assert_eq!(edited_to(1.5).unwrap().step(VALUE, 1).value, 1.0);
    assert!(
        edited(&pattern, &Pattern::empty(), &value(0.0), GridAttribute::Value, false).is_none(),
        "no change"
    );
}

/// An Alt-draw sets the steps between its ends on a straight line, so a
/// fast move leaves no gap, whichever way it goes.
#[test]
fn a_draw_fills_the_steps_between_its_ends() {
    let pattern = pattern_with(VALUE, &[]);
    for (from, to) in [((2, 0.0), (6, 1.0)), ((6, 1.0), (2, 0.0))] {
        let draw = GridEdit::Draw { lane: VALUE, from, to };
        let drawn = edited(&pattern, &Pattern::empty(), &draw, GridAttribute::Value, false).unwrap();
        let values: Vec<f32> = (2..=6).map(|step| drawn.step(VALUE, step).value).collect();
        assert_eq!(values, [0.0, 0.25, 0.5, 0.75, 1.0]);
    }
}

/// A reset gives the step its default's gate and value, and keeps its
/// chance, repeat, and accent.
#[test]
fn a_reset_keeps_what_the_cell_does_not_show() {
    let set = Step {
        on: true,
        value: 0.8,
        chance: 0.5,
        repeat: 3,
        accent: true,
    };
    let pattern = pattern_with(BOTH, &[(4, set)]);
    let default = pattern_with(
        BOTH,
        &[(
            4,
            Step {
                value: 0.2,
                ..Step::DEFAULT
            },
        )],
    );
    let reset = edited(
        &pattern,
        &default,
        &GridEdit::Reset { lane: BOTH, step: 4 },
        GridAttribute::Value,
        false,
    )
    .unwrap();
    assert_eq!(
        reset.step(BOTH, 4),
        Step {
            on: false,
            value: 0.2,
            ..set
        }
    );
}

/// The app with one `test.sequence`, on a stepped clock, in an engine with
/// room for `capacity` commands that plays only when the tape steps.
fn sequence_app(capacity: usize) -> (App, ModuleId, kudelma_host_desktop::Tape) {
    let config = EngineConfig {
        command_capacity: capacity,
        ..EngineConfig::default()
    };
    let mut app = crate::tests::app_with_engine(config);
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let mut parts = create_engine(crate::registry(true), config);
    let module = parts.controller.add_module(&test_modules::SEQUENCE).unwrap();
    parts.controller.commit().unwrap();
    parts.engine.process(&mut [0.0; 64], &mut [0.0; 64]);
    let tape = crate::tests::start_stepped_engine(&mut app, parts);
    (app, module, tape)
}

/// The cell `step` of lane `lane` of `module`'s first grid.
fn cell(module: ModuleId, lane: usize, step: usize) -> GridCell {
    GridCell {
        tile: module.0,
        widget: GRID,
        lane,
        step,
    }
}

/// Sends a canvas event, and returns the effects the app left unrun.
fn canvas(app: &mut App, event: CanvasEvent) -> kudelma_ui::Effects<Message> {
    app.send(Message::Canvas(event))
}

/// A press on `cell`, as the canvas reports it.
fn press(app: &mut App, cell: GridCell, again: bool) {
    let _ = canvas(
        app,
        CanvasEvent::GridPress {
            module: cell.tile,
            widget: cell.widget,
            lane: cell.lane,
            step: cell.step,
            again,
        },
    );
}

/// An edit of the grid of `module`; returns the effects left unrun.
fn grid_edit(app: &mut App, module: ModuleId, edit: GridEdit, moving: bool) -> kudelma_ui::Effects<Message> {
    canvas(
        app,
        CanvasEvent::GridEdit {
            module: module.0,
            widget: GRID,
            edit,
            moving,
            shows: GridAttribute::Value,
        },
    )
}

/// The release of a press on the grid of `module`.
fn release(app: &mut App, module: ModuleId, moved: bool) {
    let _ = canvas(
        app,
        CanvasEvent::GridRelease {
            module: module.0,
            widget: GRID,
            moved,
            hold_for: WINDOW,
        },
    );
}

/// A click that flips gate step `step`: a press, its flip, and the release.
fn click_gate(app: &mut App, module: ModuleId, step: usize, again: bool) {
    press(app, cell(module, GATE, step), again);
    let edit = if again {
        GridEdit::Reset { lane: GATE, step }
    } else {
        let on = !pattern(app, module).step(GATE, step).on;
        GridEdit::Set {
            lane: GATE,
            steps: step..=step,
            on,
        }
    };
    let _ = grid_edit(app, module, edit, false);
    release(app, module, false);
}

/// The click window's end, as the canvas reports its deadline.
fn window_ends(app: &mut App) {
    app.clock.advance(WINDOW);
    let at = app.clock.now();
    let _ = canvas(app, CanvasEvent::EditGroupDue { at });
}

/// The pattern the graph holds for `module`'s pattern slot: its own, or
/// the default it plays.
fn pattern(app: &App, module: ModuleId) -> Arc<Pattern> {
    let node = app.session.controller.graph().node(module).unwrap();
    match node.data(PATTERN) {
        Some(SlotData::Pattern(pattern)) => pattern.clone(),
        _ => Arc::new(Pattern::empty()),
    }
}

/// True when the effects ask for a send after the next frame.
fn asks_send(effects: kudelma_ui::Effects<Message>) -> bool {
    effects
        .into_iter()
        .any(|effect| matches!(effect, kudelma_ui::Effect::AfterDraw(Message::SendGrid)))
}

/// Fills the engine's command queue.
fn fill_queue(app: &mut App) {
    while app.session.controller.set_running(false).is_ok() {}
}

/// True while the status line keeps the busy warning.
fn busy(app: &App) -> bool {
    app.alerts.kept().iter().any(|kept| kept.text == ENGINE_BUSY)
}

/// Whether `module`'s first grid draws the gate of `step` in `lane` on.
fn drawn_on(app: &App, module: ModuleId, lane: usize, step: usize) -> bool {
    let grid = app.session.data_widgets.views().grid(module.0, GRID).expect("the grid");
    grid.lanes[lane][step].on
}

/// A click sends its flip at once and holds its step for the double-click
/// window: Undo then sends and takes back the flip, and the window's end
/// records it as one step (undo.md, Gestures).
#[test]
fn a_click_holds_its_step_through_the_window() {
    let (mut app, module, _tape) = sequence_app(64);
    click_gate(&mut app, module, 2, false);
    assert!(pattern(&app, module).step(GATE, 2).on, "sent at release");
    assert_eq!(app.session.edits.history.len(), 0, "the step is open");
    assert_eq!(app.undo_hint().unwrap(), "Undo: the step grid edit");
    window_ends(&mut app);
    assert_eq!(app.session.edits.history.len(), 1);
    // Undo inside the window takes the flip back too.
    click_gate(&mut app, module, 5, false);
    app.undo();
    assert!(!pattern(&app, module).step(GATE, 5).on);
    assert!(pattern(&app, module).step(GATE, 2).on);
    assert_eq!(app.session.edits.history.len(), 2);
}

/// A double-click on a cell is one step: the flip, then the reset. On a
/// cell at its default the two cancel out, and no step is left.
#[test]
fn a_double_click_is_one_step() {
    let (mut app, module, _tape) = sequence_app(64);
    click_gate(&mut app, module, 3, false);
    click_gate(&mut app, module, 3, true);
    assert_eq!(app.session.edits.history.len(), 0, "back where it began");
    assert_eq!(
        app.session.edits.click_group(),
        ClickGroup::Closed,
        "the release ends it"
    );
    // A cell turned on in a step of its own: the double-click turns it off
    // and resets it, one step.
    click_gate(&mut app, module, 3, false);
    window_ends(&mut app);
    click_gate(&mut app, module, 3, false);
    click_gate(&mut app, module, 3, true);
    assert_eq!(app.session.edits.history.len(), 2);
    assert!(!pattern(&app, module).step(GATE, 3).on, "reset");
    app.undo();
    assert!(pattern(&app, module).step(GATE, 3).on, "one undo takes both");
}

/// A click on one cell, then on another inside the window, is two steps.
#[test]
fn a_click_on_another_cell_is_a_step_of_its_own() {
    let (mut app, module, _tape) = sequence_app(64);
    click_gate(&mut app, module, 3, false);
    click_gate(&mut app, module, 4, false);
    window_ends(&mut app);
    assert_eq!(app.session.edits.history.len(), 2);
}

/// An inspector slider moved inside a click's window ends the click's step
/// first, so the slider's drag is one step of its own.
#[test]
fn a_slider_inside_the_window_is_its_own_step() {
    let (mut app, module, _tape) = sequence_app(64);
    let length = param!(test_modules::SEQUENCE, "length").index();
    click_gate(&mut app, module, 3, false);
    app.start_slider_edit();
    app.set_param(module.0, length, 8.0);
    app.set_param(module.0, length, 9.0);
    app.close_slider_gesture();
    assert_eq!(app.session.edits.history.len(), 2);
    app.undo();
    assert!(pattern(&app, module).step(GATE, 3).on, "the slider's step alone");
}

/// While the pointer is down, Undo waits, as during a knob's drag.
#[test]
fn undo_waits_during_a_drag() {
    let (mut app, module, _tape) = sequence_app(64);
    press(&mut app, cell(module, VALUE, 1), false);
    assert_eq!(app.undo_hint(), Err(crate::editing::HistoryBlock::EditOpen));
    release(&mut app, module, true);
    assert!(app.undo_hint().is_err(), "nothing changed, so no step");
    assert_eq!(app.session.edits.history.len(), 0);
}

/// A drag sends its newest pattern once per frame, after the frame: the
/// grid draws each move at once.
#[test]
fn a_drag_sends_once_per_frame() {
    let (mut app, module, _tape) = sequence_app(64);
    press(&mut app, cell(module, VALUE, 1), false);
    let free = app.session.controller.free_commands();
    let value = |value| GridEdit::Value {
        lane: VALUE,
        step: 1,
        value,
    };
    assert!(asks_send(grid_edit(&mut app, module, value(0.25), true)));
    assert!(
        !asks_send(grid_edit(&mut app, module, value(0.5), true)),
        "once a frame"
    );
    assert_eq!(pattern(&app, module).step(VALUE, 1).value, 0.0, "not sent yet");
    assert_eq!(app.session.controller.free_commands(), free, "nothing queued");
    let shown = app.session.data_widgets.views().grid(module.0, GRID).unwrap();
    assert_eq!(shown.lanes[VALUE][1].value, 0.5, "drawn at once");
    let _ = app.send(Message::SendGrid);
    assert_eq!(pattern(&app, module).step(VALUE, 1).value, 0.5);
    assert_eq!(app.session.controller.free_commands(), free - 1, "one send a frame");
    assert!(
        asks_send(grid_edit(&mut app, module, value(0.75), true)),
        "the next frame"
    );
    release(&mut app, module, true);
    assert_eq!(pattern(&app, module).step(VALUE, 1).value, 0.75, "sent at release");
    assert_eq!(app.session.edits.history.len(), 1);
}

/// Escape during a drag puts the slot back as the press found it, with
/// the text from a newer build, and records no step.
#[test]
fn escape_puts_the_slot_back() {
    let (mut app, module, _tape) = sequence_app(64);
    let raw = kudelma_core::RawData::default();
    let entries = BTreeMap::from([("pattern".to_string(), raw.clone())]);
    app.session.controller.set_raw_data(module, entries).unwrap();
    press(&mut app, cell(module, GATE, 1), false);
    let paint = GridEdit::Set {
        lane: GATE,
        steps: 1..=4,
        on: true,
    };
    let _ = grid_edit(&mut app, module, paint, true);
    let _ = app.send(Message::SendGrid);
    fn node(app: &App, module: ModuleId) -> &kudelma_core::Node {
        app.session.controller.graph().node(module).unwrap()
    }
    assert!(node(&app, module).raw_data.is_empty(), "a send takes the old text away");
    let _ = canvas(
        &mut app,
        CanvasEvent::GridCancel {
            module: module.0,
            widget: GRID,
        },
    );
    assert_eq!(node(&app, module).data(PATTERN), Some(&SlotData::Empty));
    assert_eq!(node(&app, module).raw_data.get("pattern"), Some(&raw));
    assert_eq!(app.session.edits.history.len(), 0);
}

/// An edit's send takes the slot's text from a newer build away, and Undo
/// brings it back.
#[test]
fn undo_brings_the_old_text_back() {
    let (mut app, module, _tape) = sequence_app(64);
    let entries = BTreeMap::from([("pattern".to_string(), kudelma_core::RawData::default())]);
    app.session.controller.set_raw_data(module, entries.clone()).unwrap();
    click_gate(&mut app, module, 0, false);
    window_ends(&mut app);
    let raw = |app: &App| app.session.controller.graph().node(module).unwrap().raw_data.clone();
    assert!(raw(&app).is_empty());
    app.undo();
    assert_eq!(raw(&app), entries);
}

/// An edit with no press, as a menu item makes, is sent at once as one
/// step.
#[test]
fn an_edit_with_no_press_is_one_step() {
    let (mut app, module, _tape) = sequence_app(64);
    let flip = GridEdit::Set {
        lane: GATE,
        steps: 6..=6,
        on: true,
    };
    assert!(!asks_send(grid_edit(&mut app, module, flip, false)));
    assert!(pattern(&app, module).step(GATE, 6).on);
    assert_eq!(app.session.edits.history.len(), 1);
    assert_eq!(app.session.edits.click_group(), ClickGroup::Closed);
}

/// A slot at its default edits from the default it plays: flipping one
/// scale step keeps the others on.
#[test]
fn an_edit_starts_from_the_played_default() {
    let (mut app, module, _tape) = sequence_app(64);
    let _ = canvas(
        &mut app,
        CanvasEvent::GridEdit {
            module: module.0,
            widget: 2,
            edit: GridEdit::Set {
                lane: 0,
                steps: 5..=5,
                on: true,
            },
            moving: false,
            shows: GridAttribute::Value,
        },
    );
    let node = app.session.controller.graph().node(module).unwrap();
    let Some(SlotData::Pattern(scale)) = node.data(3) else {
        panic!("the scale slot holds the edit");
    };
    let on: Vec<usize> = (0..16).filter(|&step| scale.step(0, step).on).collect();
    assert_eq!(on, [0, 1, 2, 5]);
}

/// A click whose pattern finds no room holds its step and says the engine
/// is busy; Undo names the step. Once the engine makes room, the retry
/// sends it, the step ends, and the line clears.
#[test]
fn a_click_waits_for_room() {
    let (mut app, module, tape) = sequence_app(4);
    fill_queue(&mut app);
    click_gate(&mut app, module, 2, false);
    assert!(!pattern(&app, module).step(GATE, 2).on, "not sent");
    assert!(busy(&app), "said at once after a release");
    window_ends(&mut app);
    assert!(
        matches!(app.session.edits.click_group(), ClickGroup::Held { due: None, .. }),
        "the value holds the step"
    );
    assert_eq!(app.undo_hint().unwrap(), "Undo: the step grid edit");
    app.retry_waiting_sends();
    assert!(app.session.grid.waiting(), "no retry before the engine drains");
    tape.step(64);
    let _ = app.send(Message::RetryCommit(app.generation));
    assert!(pattern(&app, module).step(GATE, 2).on);
    assert_eq!(app.session.edits.history.len(), 1);
    assert_eq!(app.session.edits.click_group(), ClickGroup::Closed);
    assert!(!busy(&app));
}

/// Another edit while a click's pattern waits tries it once more, then
/// gives it up and says so; the other edit is a step of its own.
#[test]
fn another_edit_gives_up_a_waiting_pattern() {
    let (mut app, module, _tape) = sequence_app(4);
    fill_queue(&mut app);
    click_gate(&mut app, module, 2, false);
    app.edit(|app| {
        app.session.controller.set_label(module, Some("Seq".into()));
    });
    assert_eq!(app.alerts.status(), NOT_MADE);
    assert!(!busy(&app));
    assert!(!pattern(&app, module).step(GATE, 2).on);
    assert!(!drawn_on(&app, module, GATE, 2), "the grid shows what plays");
    assert_eq!(app.session.edits.click_group(), ClickGroup::Closed);
    assert_eq!(app.session.edits.history.len(), 1, "the label's step alone");
}

/// Sends a canvas event as one update of a turn, and sets the status
/// line's hint at its end, as the runtime's update does.
fn canvas_update(app: &mut App, event: CanvasEvent) {
    let _ = canvas(app, event);
    app.refresh_expose_hint();
}

/// A refusal said when a key's step gives up a waiting value keeps the
/// line, and is spoken, through the next moves of the keys: only the
/// grid's own words give the line back to the keys' hint (ui-layer.md,
/// section 7, rule 33; WCAG 2.2, SC 4.1.3). An edit that gives up a
/// waiting pattern while the queue is still full waits itself, so the busy
/// warning takes the line there.
#[test]
fn a_refusal_keeps_the_line_through_the_moves_after_it() {
    let (mut app, module, _tape) = sequence_app(4);
    app.session.grid.hint = Some(kudelma_canvas::VALUE_KEYS_HINT);
    let at = |step| kudelma_canvas::FocusedCell {
        lane: VALUE,
        step,
        ..Default::default()
    };
    canvas_update(&mut app, CanvasEvent::CellFocused(Some(at(1))));
    assert_eq!(app.alerts.status(), kudelma_canvas::VALUE_KEYS_HINT);
    let now = app.clock.now();
    app.arrow_event(ArrowEvent::Step(now));
    fill_queue(&mut app);
    let value = GridEdit::Value {
        lane: VALUE,
        step: 1,
        value: 0.5,
    };
    let _ = grid_edit(&mut app, module, value, false);
    app.arrow_event(ArrowEvent::End);
    app.refresh_expose_hint();
    assert_eq!(app.alerts.status(), NOT_MADE);
    // The next moves of the keys, each an update of its own.
    for step in [2, 3] {
        canvas_update(&mut app, CanvasEvent::CellFocused(Some(at(step))));
        assert_eq!(app.alerts.status(), NOT_MADE, "a move keeps it");
        assert!(app.alerts.spoken().is_some(), "and it is spoken");
    }
}

/// During a drag, a refusal of one frame says nothing; one that lasts
/// 250 ms says the engine is busy.
#[test]
fn a_drag_says_it_waits_only_after_a_while() {
    let (mut app, module, _tape) = sequence_app(4);
    press(&mut app, cell(module, VALUE, 1), false);
    fill_queue(&mut app);
    let value = GridEdit::Value {
        lane: VALUE,
        step: 1,
        value: 0.5,
    };
    let _ = grid_edit(&mut app, module, value, true);
    let _ = app.send(Message::SendGrid);
    assert!(app.session.grid.waiting());
    assert!(!busy(&app), "one frame says nothing");
    assert_eq!(app.grid_group_due(), Some(app.clock.now() + LIVE_BUSY_AFTER));
    app.clock.advance(LIVE_BUSY_AFTER);
    let at = app.clock.now();
    let _ = canvas(&mut app, CanvasEvent::EditGroupDue { at });
    assert!(busy(&app));
    assert_eq!(app.undo_hint(), Err(crate::editing::HistoryBlock::EditOpen));
}

/// An edit inside a held arrow key's step waits inside that step: Undo
/// stays disabled while the key is down, and the step's end tries the
/// value once more.
#[test]
fn a_value_waiting_inside_a_key_s_step_keeps_undo_waiting() {
    let (mut app, module, _tape) = sequence_app(4);
    let now = app.clock.now();
    app.arrow_event(ArrowEvent::Step(now));
    fill_queue(&mut app);
    let value = GridEdit::Value {
        lane: VALUE,
        step: 1,
        value: 0.5,
    };
    let _ = grid_edit(&mut app, module, value, false);
    assert!(app.session.grid.waiting());
    assert_eq!(app.session.edits.click_group(), ClickGroup::Closed);
    assert_eq!(app.undo_hint(), Err(crate::editing::HistoryBlock::EditOpen));
    assert!(busy(&app));
    app.arrow_event(ArrowEvent::End);
    assert_eq!(app.alerts.status(), NOT_MADE);
    assert!(!app.session.grid.waiting());
}

/// The busy line stays while either the graph's commit or a pattern
/// waits, and clears when neither does.
#[test]
fn the_busy_line_is_shared_by_both_waits() {
    let (mut app, module, tape) = sequence_app(4);
    fill_queue(&mut app);
    click_gate(&mut app, module, 2, false);
    app.commit_failed(&KudelmaError::QueueFull, app.command_drains());
    assert_eq!(
        app.alerts
            .kept()
            .iter()
            .filter(|kept| kept.cause == Cause::EngineBusy)
            .count(),
        1,
        "one line for both"
    );
    // The commit goes through while the pattern still waits.
    app.session.retry_commit = None;
    app.refresh_engine_busy();
    assert!(busy(&app), "the pattern still waits");
    // The pattern goes through while a commit waits.
    app.commit_failed(&KudelmaError::QueueFull, app.command_drains());
    tape.step(64);
    app.session.retry_commit.as_mut().unwrap().before = app.command_drains();
    app.retry_waiting_sends();
    assert!(!app.session.grid.waiting());
    assert!(busy(&app), "the commit still waits");
    app.session.retry_commit = None;
    app.refresh_engine_busy();
    assert!(!busy(&app));
}

/// New drops what waits, and its line.
#[test]
fn new_clears_the_busy_line() {
    // New keeps a playing device, and the stepped one cannot be reopened,
    // so this engine is idle; an idle engine drains at the end of each
    // turn, so the wait is set up by hand.
    let mut app = crate::tests::app_with_engine(EngineConfig::default());
    let module = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap();
    assert!(app.commit());
    app.session.grid.unsent = Some(Unsent {
        refused: Some((app.command_drains(), app.clock.now())),
        ..Unsent::edit(module, PATTERN, Arc::new(Pattern::empty()))
    });
    app.refresh_engine_busy();
    assert!(busy(&app));
    assert!(app.replace(crate::Source::Empty));
    assert!(!busy(&app));
    assert!(!app.session.grid.waiting());
}

/// The window point of cell `step` of lane `lane` of `module`'s first grid,
/// which must be in view.
fn cell_point(ui: &mut crate::ui_test::Ui, module: u32, lane: usize, step: usize) -> kudelma_ui_core::Point {
    let first = ui.app().session.data_widgets.views().first(module, GRID);
    let tile = ui.app().session.scene.module(module).expect("the tile is drawn");
    let rect = tile.widget_bounds(GRID).expect("the grid is placed");
    let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[GRID].kind else {
        panic!("the first widget is a grid");
    };
    let centre = view
        .cell_rect(
            kudelma_canvas::GridPlace::new(kudelma_ui_core::Point::new(rect.x, rect.y), first),
            lane,
            step,
        )
        .center();
    ui.canvas().to_window(centre)
}

/// Through the window's own events, the keys stop at a lane's last step:
/// Right on step 12 of 12 stays there, so Space flips step 12 and not the
/// hidden step 13. A lane that shrinks under the focus moves it back to its
/// new last step (panel-widgets.md, Step grid, Cells; APG Grid).
#[test]
fn the_keys_stop_at_a_lane_s_length() {
    use kudelma_ui_core::Key;
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.sequence@1")])"#;
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let scale = test_modules::SEQUENCE
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some("scale"))
        .expect("the Scale grid");
    let slot = data_index!(test_modules::SEQUENCE, "scale");
    let on = |ui: &crate::ui_test::Ui, step| match ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(1))
        .unwrap()
        .data(slot)
    {
        Some(SlotData::Pattern(pattern)) => pattern.step(0, step).on,
        _ => false,
    };
    let shown = |ui: &crate::ui_test::Ui| {
        ui.app()
            .session
            .data_widgets
            .views()
            .grid(1, scale)
            .cloned()
            .expect("the grid")
    };
    assert_eq!(shown(&ui).drawn(0), 12, "a length of 12 draws 12");
    let cell = |step: u64| {
        crate::a11y::tree::tile_id(1)
            .with("grid")
            .with("scale")
            .with("lane")
            .with(0u64)
            .with(step)
    };
    let (was_12, was_13) = (on(&ui, 11), on(&ui, 12));
    ui.a11y_action(&cell(11), accesskit::Action::Focus);
    let _ = ui.redraw();
    ui.tap(Key::Right, kudelma_ui_core::Modifiers::NONE);
    ui.tap(Key::Space, kudelma_ui_core::Modifiers::NONE);
    assert_ne!(on(&ui, 11), was_12, "Space flips step 12");
    assert_eq!(on(&ui, 12), was_13, "the hidden step 13 is unchanged");
    // The lane shrinks to 8 under the focus: Space flips its step 8.
    let length = param_index!(test_modules::SEQUENCE, "length");
    ui.app_mut()
        .session
        .controller
        .set_param(ModuleId(1), length, 8.0)
        .unwrap();
    let session = &mut ui.app_mut().session;
    session
        .data_widgets
        .refresh(&session.controller, &session.hierarchy, None, &session.lights);
    let _ = ui.redraw();
    let was_8 = on(&ui, 7);
    ui.tap(Key::Space, kudelma_ui_core::Modifiers::NONE);
    assert_ne!(on(&ui, 7), was_8, "the focus moved back to step 8");
}

/// Through the window's own events, a double-click on a gate cell is one
/// step, and a click on another cell inside the window starts a second:
/// what the canvas reports before the second press (the press itself, the
/// end of an edit group, the tile's selection) does not end the first
/// press's step.
#[test]
fn the_window_s_double_click_is_one_step() {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.sequence@1")])"#;
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let on = |ui: &crate::ui_test::Ui, step| pattern(ui.app(), ModuleId(1)).step(GATE, step).on;
    let click = |ui: &mut crate::ui_test::Ui, step| {
        let at = cell_point(ui, 1, GATE, step);
        ui.move_to(at);
        ui.press();
        ui.release();
    };
    // A first click turns step 2 on, as a step of its own.
    click(&mut ui, 2);
    assert!(on(&ui, 2));
    ui.wake_after(WINDOW);
    let _ = ui.redraw();
    assert_eq!(ui.app().session.edits.history.len(), 1);
    // A double-click turns it off and resets it: one step.
    click(&mut ui, 2);
    ui.wait(Duration::from_millis(100));
    click(&mut ui, 2);
    assert!(!on(&ui, 2));
    assert_eq!(ui.app().session.edits.history.len(), 2);
    assert_eq!(ui.app().session.edits.click_group(), ClickGroup::Closed);
    // A click on step 4, then on step 5 inside the window: two steps.
    ui.wait(WINDOW);
    click(&mut ui, 4);
    ui.wait(Duration::from_millis(100));
    click(&mut ui, 5);
    ui.wake_after(WINDOW);
    let _ = ui.redraw();
    assert!(on(&ui, 4) && on(&ui, 5));
    assert_eq!(ui.app().session.edits.history.len(), 4);
}

/// Over a cell the status line says what a press there does, and the
/// pointer stays the canvas's own; off the cells the line goes back.
#[test]
fn the_status_line_says_what_a_press_does() {
    // With a transport, the status line has no note of one added.
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 1, kind: "test.sequence@1"),
        PatchModule(id: 2, kind: "core.clock.transport@1", position: Some((0.0, 900.0))),
    ])"#;
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let at = cell_point(&mut ui, 1, GATE, 3);
    ui.move_to(at);
    assert_eq!(ui.app().alerts.status(), kudelma_canvas::GATE_HINT);
    assert_eq!(ui.app().hint_cursor(), None, "no grab hand");
    let at = cell_point(&mut ui, 1, BOTH, 3);
    ui.move_to(at);
    assert_eq!(ui.app().alerts.status(), kudelma_canvas::BOTH_HINT);
    let away = ui.canvas().to_window(kudelma_ui_core::Point::new(-500.0, -500.0));
    ui.move_to(away);
    assert_ne!(ui.app().alerts.status(), kudelma_canvas::BOTH_HINT);
}

/// Right-clicks the window at `at`.
fn right_click(ui: &mut crate::ui_test::Ui, at: kudelma_ui_core::Point) {
    use kudelma_ui_core::{PointerButton, PointerEvent};
    ui.move_to(at);
    ui.step(&[crate::ui_test::Input::pointer(PointerEvent::Pressed(
        PointerButton::Right,
    ))]);
    ui.step(&[crate::ui_test::Input::pointer(PointerEvent::Released(
        PointerButton::Right,
    ))]);
    let _ = ui.redraw();
}

/// A right-click on a cell opens the tile's menu with Reset to default
/// first, then a line and the tile's items. The item resets the cell as
/// one step, in learn mode too. A chord cell's menu has the tile's items
/// only (panel-widgets.md, Step grid, Context menu).
#[test]
fn a_cell_s_menu_resets_it() {
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 1, kind: "test.sequence@1"),
        PatchModule(id: 2, kind: "core.clock.transport@1", position: Some((0.0, 900.0))),
    ])"#;
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let at = cell_point(&mut ui, 1, GATE, 2);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.wait(WINDOW);
    let _ = ui.redraw();
    assert!(pattern(ui.app(), ModuleId(1)).step(GATE, 2).on);
    assert_eq!(ui.app().session.edits.history.len(), 1);
    ui.send(Message::Learn(crate::learn::Message::Toggle));
    right_click(&mut ui, at);
    let menu = ui.app().menu_model().expect("the tile menu");
    assert_eq!(menu.items[0].label, crate::menus::RESET_CELL);
    assert_eq!(menu.items[1].label, crate::menus::OPEN_LARGER);
    assert!(menu.items[2].parted, "a line before the tile's items");
    ui.send(menu.items[0].message.clone().expect("it acts"));
    assert!(!pattern(ui.app(), ModuleId(1)).step(GATE, 2).on, "reset");
    assert_eq!(ui.app().session.edits.history.len(), 2, "one step");
    assert!(ui.app().overlays.tile_menu().is_none(), "the menu closed");
    let chord = cell_point(&mut ui, 1, CHORD, 2);
    right_click(&mut ui, chord);
    let menu = ui.app().menu_model().expect("the tile menu");
    assert!(menu.items.iter().all(|item| item.label != crate::menus::RESET_CELL));
    assert!(!menu.items[0].parted);
}

/// A value or both cell's menu has "Set value…" first, then "Reset to
/// default"; a gate cell's has the reset alone. "Set value…" opens the
/// typed field on the cell with its value selected, in learn mode too; the
/// number typed is rounded to 1% and kept from 0 to 1, and Enter sets it as
/// one step and leaves the keys inside on the cell, which the screen
/// reader then has in focus. The snapshot names the field's grid and cell
/// and checks its text as the cell does, and a screen reader's text goes
/// into it as typed keys do (panel-widgets.md, Step grid, Context menu).
#[test]
fn set_value_types_a_cell_s_value_as_one_step() {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.sequence@1")])"#;
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app_with_text(text));
    ui.app_mut().pointer = crate::pointer::Pointer::new(true);
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    ui.send(Message::Learn(crate::learn::Message::Toggle));
    let gate = cell_point(&mut ui, 1, GATE, 2);
    right_click(&mut ui, gate);
    let menu = ui.app().menu_model().expect("the tile menu");
    assert_eq!(
        menu.items[0].label,
        crate::menus::RESET_CELL,
        "a gate has no Set value…"
    );
    ui.send(Message::CloseTileMenu);

    let grid_id = crate::a11y::tree::tile_id(1).with("grid").with("pattern");
    let lane_id = grid_id.clone().with("lane").with(VALUE as u64);
    let cell_id = lane_id.clone().with(3_u64);
    let _ = ui.a11y_tree();
    let cell_node = ui.node_of(&cell_id);
    let value = cell_point(&mut ui, 1, VALUE, 3);
    right_click(&mut ui, value);
    let menu = ui.app().menu_model().expect("the tile menu");
    let labels: Vec<_> = menu.items.iter().take(3).map(|item| item.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            crate::menus::SET_CELL,
            crate::menus::RESET_CELL,
            crate::menus::OPEN_LARGER
        ]
    );
    assert!(menu.items[3].parted, "a line before the tile's items");
    ui.send(menu.items[0].message.clone().expect("it acts"));
    assert!(ui.app().overlays.tile_menu().is_none(), "the menu closed");
    let _ = ui.redraw();
    let field = ui.app().a11y.typed.clone().expect("the field is open");
    assert_eq!(field.cell, Some((VALUE, 3)));
    assert_eq!(
        (field.text.as_str(), field.anchor, field.caret),
        ("0.00", 0, 4),
        "its value, selected"
    );
    // The field takes only its cell's place: the grid, its lanes, and its
    // other cells stay (the APG grid pattern's edit mode).
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&cell_id.clone().with("field"));
    assert_eq!(node.name(), Some("Value, step 4 of 16 value"), "named for its cell");
    assert!(node.is_focused(), "the field has the focus");
    let lane: Vec<_> = tree
        .node_by_id(&lane_id)
        .children()
        .iter()
        .filter_map(|child| child.ui_id().cloned())
        .collect();
    assert_eq!(lane.len(), 16, "its lane keeps every step");
    assert_eq!(lane[3], cell_id.clone().with("field"), "in its cell's place");
    assert_eq!(lane[2], lane_id.clone().with(2_u64));
    assert_eq!(
        tree.node_by_id(&grid_id).children().len(),
        5,
        "every lane stays, and the expand mark"
    );

    // The snapshot checks the text as the cell does.
    let _ = ui.typewrite("x");
    let _ = ui.redraw();
    let shown = ui.app().ui_snapshot().typed_field.expect("the snapshot has the field");
    assert_eq!(
        (shown.cell, shown.reason.as_deref()),
        (Some([VALUE, 3]), Some("Type a number from 0 to 1."))
    );
    let (module, name) = shown.target.split_once(':').expect("a module and a name");
    let app = ui.app();
    assert_eq!(
        crate::targets::find(
            app.session.controller.graph(),
            &app.session.hierarchy,
            module.parse().unwrap(),
            name
        ),
        Ok(crate::targets::Part::Data(1, GRID)),
        "its target is a name that finds the grid again: {}",
        shown.target
    );
    let _ = ui.key_down(kudelma_ui_core::Key::Backspace, false);
    let _ = ui.key_up(kudelma_ui_core::Key::Backspace);
    let before = ui.app().session.edits.history.len();
    let _ = ui.typewrite("0,456");
    let _ = ui.redraw();
    let shown = ui.app().ui_snapshot().typed_field.expect("the snapshot has the field");
    assert_eq!((shown.text.as_str(), shown.reason), ("0,456", None), "a number is fine");
    let _ = ui.key_down(kudelma_ui_core::Key::Enter, false);
    let _ = ui.key_up(kudelma_ui_core::Key::Enter);
    let _ = ui.redraw();
    assert_eq!(
        pattern(ui.app(), ModuleId(1)).step(VALUE, 3).value,
        0.46,
        "rounded to 1%"
    );
    assert_eq!(ui.app().session.edits.history.len(), before + 1, "one step");
    assert!(ui.app().a11y.typed.is_none(), "the field closed");
    assert_eq!(
        ui.a11y_tree().focused().ui_id(),
        Some(&cell_id),
        "the keys are inside on the cell"
    );
    assert_eq!(ui.node_of(&cell_id), cell_node, "the same node as before the edit");

    // A both cell takes a number past 1 as 1.
    let both = cell_point(&mut ui, 1, BOTH, 5);
    right_click(&mut ui, both);
    let menu = ui.app().menu_model().expect("the tile menu");
    ui.send(menu.items[0].message.clone().expect("it acts"));
    let _ = ui.redraw();
    let _ = ui.typewrite("7");
    let _ = ui.key_down(kudelma_ui_core::Key::Enter, false);
    let _ = ui.key_up(kudelma_ui_core::Key::Enter);
    assert_eq!(pattern(ui.app(), ModuleId(1)).step(BOTH, 5).value, 1.0, "kept at 1");
    assert_eq!(ui.app().session.edits.history.len(), before + 2);

    // A screen reader's text goes into the cell's field, as typed keys do,
    // and is checked as the cell checks it.
    let value = cell_point(&mut ui, 1, VALUE, 7);
    right_click(&mut ui, value);
    let menu = ui.app().menu_model().expect("the tile menu");
    ui.send(menu.items[0].message.clone().expect("it acts"));
    let _ = ui.redraw();
    let field_id = grid_id
        .clone()
        .with("lane")
        .with(VALUE as u64)
        .with(7_u64)
        .with("field");
    ui.a11y_replace_selection(&field_id, "0.2");
    let _ = ui.redraw();
    let shown = ui.app().ui_snapshot().typed_field.expect("the field is open");
    assert_eq!(
        (shown.text.as_str(), shown.reason, shown.cell),
        ("0.2", None, Some([VALUE, 7]))
    );
    let _ = ui.key_down(kudelma_ui_core::Key::Enter, false);
    let _ = ui.key_up(kudelma_ui_core::Key::Enter);
    assert_eq!(pattern(ui.app(), ModuleId(1)).step(VALUE, 7).value, 0.2);
    assert_eq!(ui.app().session.edits.history.len(), before + 3);

    // A screen reader's Focus on a cell afterwards opens no field.
    let other = crate::a11y::tree::tile_id(1)
        .with("grid")
        .with("pattern")
        .with("lane")
        .with(VALUE as u64)
        .with(6_u64);
    ui.a11y_action(&other, accesskit::Action::Focus);
    let _ = ui.redraw();
    assert!(ui.app().a11y.typed.is_none(), "a Focus is not Set value…");
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&other));
}

/// Holds a click's step on a pattern that waits for room, as a refused
/// click leaves it: the step open, the value kept, and the busy line.
fn hold_waiting(app: &mut App, module: ModuleId, step: usize) {
    let pattern = pattern_with(
        GATE,
        &[(
            step,
            Step {
                on: true,
                ..Step::DEFAULT
            },
        )],
    );
    app.session.edits.start_gesture();
    app.begin_edit_unsettled();
    app.session.edits.set_click_group(ClickGroup::Held {
        cell: cell(module, GATE, step),
        due: None,
    });
    app.session.grid.unsent = Some(Unsent {
        refused: Some((app.command_drains(), app.clock.now())),
        ..Unsent::edit(module, PATTERN, Arc::new(pattern))
    });
    app.refresh_engine_busy();
    assert!(busy(app));
}

/// A device change puts a new engine in place. A pattern that waited is
/// sent to it at once, its step ends, and the busy line clears.
#[test]
fn a_new_engine_takes_a_waiting_pattern() {
    let dir = kudelma_test::TempDir::new("grid-swap");
    let fake = crate::devices::fake::Fake::new(
        &[
            crate::devices::fake::device("Fake A"),
            crate::devices::fake::device("Fake B"),
        ],
        &[],
    );
    let fake = std::rc::Rc::new(fake);
    let mut app = crate::settings::tests::start(crate::settings::tests::args(&dir), &fake);
    let module = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap();
    assert!(app.commit());
    hold_waiting(&mut app, module, 2);
    let generation = app.generation;
    app.preferences(crate::settings::Message::Open);
    app.preferences(crate::settings::Message::Audio(crate::settings::Change::Device(
        crate::preferences::DeviceChoice::Named("Fake B".into()),
    )));
    assert_ne!(app.generation, generation, "a new engine");
    assert!(pattern(&app, module).step(GATE, 2).on);
    assert!(!app.session.grid.waiting());
    assert_eq!(app.session.edits.click_group(), ClickGroup::Closed);
    assert_eq!(app.session.edits.history.len(), 1);
    assert!(!busy(&app));
}

/// What a new engine does to the busy line: a pattern that still finds no
/// room keeps it; a commit that waited alone goes with the old engine, and
/// the line clears.
#[test]
fn after_a_new_engine_the_line_says_what_still_waits() {
    let (mut app, module, _tape) = sequence_app(4);
    fill_queue(&mut app);
    hold_waiting(&mut app, module, 2);
    app.session.retry_commit = None;
    app.grid_after_swap();
    assert!(app.session.grid.waiting());
    assert!(busy(&app), "the pattern still waits");
    // Only a commit waits.
    app.settle_grid();
    app.commit_failed(&KudelmaError::QueueFull, app.command_drains());
    assert!(busy(&app));
    app.session.retry_commit = None;
    app.grid_after_swap();
    assert!(!busy(&app));
}

/// A grid's release and Escape reach the app while a question is open, so
/// a press cut off as the question opens still ends its step.
#[test]
fn a_grid_s_release_lands_behind_a_question() {
    let release = Message::Canvas(CanvasEvent::GridRelease {
        module: 1,
        widget: 0,
        moved: true,
        hold_for: WINDOW,
    });
    let cancel = Message::Pane(CanvasEvent::GridCancel { module: 1, widget: 0 });
    assert!(release.allowed_during_question() && cancel.allowed_during_question());
    assert!(Message::SendGrid.allowed_during_question());
    let press = Message::Canvas(CanvasEvent::GridPress {
        module: 1,
        widget: 0,
        lane: 0,
        step: 0,
        again: false,
    });
    assert!(!press.allowed_during_question());
}

/// On a playing device, the watcher wakes the app once the engine drains,
/// also when only a pattern waits: the retry sends it, the step ends, and
/// the line clears.
#[test]
fn a_playing_engine_wakes_a_waiting_pattern() {
    let (mut app, module, tape) = sequence_app(4);
    fill_queue(&mut app);
    click_gate(&mut app, module, 2, false);
    assert!(app.session.grid.waiting() && app.session.retry_commit.is_none());
    let (sender, messages) = std::sync::mpsc::channel();
    let waker = kudelma_ui::Waker::new(sender, Arc::new(|| {}));
    app.watching = true;
    app.sync_watchers(&waker);
    tape.step(64);
    crate::tests::take_watcher_message(&mut app, &messages, |message| {
        matches!(message, Message::RetryCommit(_))
    });
    assert!(pattern(&app, module).step(GATE, 2).on);
    assert!(!app.session.grid.waiting());
    assert!(!busy(&app));
    window_ends(&mut app);
    assert_eq!(app.session.edits.history.len(), 1);
}

/// An idle engine drains at the end of each turn, and the turn retries a
/// pattern that waited, so it never stays waiting: the press's flip is in
/// before the pointer lets go.
#[test]
fn an_idle_engine_takes_a_waiting_pattern_in_the_same_turn() {
    let mut app = crate::tests::app_with_engine(EngineConfig {
        command_capacity: 4,
        ..EngineConfig::default()
    });
    let module = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap();
    assert!(app.commit());
    press(&mut app, cell(module, GATE, 2), false);
    // Each turn ends with a drain, so the queue is filled after the press.
    fill_queue(&mut app);
    let flip = GridEdit::Set {
        lane: GATE,
        steps: 2..=2,
        on: true,
    };
    let _ = grid_edit(&mut app, module, flip, false);
    assert!(pattern(&app, module).step(GATE, 2).on);
    assert!(!app.session.grid.waiting());
    release(&mut app, module, false);
    assert!(!busy(&app));
}

/// Escape on a press that changed nothing sends nothing, so a full queue
/// leaves nothing waiting and says nothing.
#[test]
fn escape_after_no_change_sends_nothing() {
    let (mut app, module, _tape) = sequence_app(4);
    fill_queue(&mut app);
    press(&mut app, cell(module, VALUE, 1), false);
    let _ = canvas(
        &mut app,
        CanvasEvent::GridCancel {
            module: module.0,
            widget: GRID,
        },
    );
    assert!(!app.session.grid.waiting());
    assert!(!busy(&app));
    assert_eq!(app.session.edits.history.len(), 0);
}

/// Save first tries a waiting pattern once more: with room it is sent and
/// saved, and with none it is given up and the line says so, so the file
/// never holds a pattern the engine does not play (panel-widgets.md, Step
/// grid, A busy engine).
#[test]
fn save_tries_a_waiting_pattern_once_more() {
    for room in [true, false] {
        let (mut app, module, tape) = sequence_app(4);
        fill_queue(&mut app);
        click_gate(&mut app, module, 2, false);
        assert!(app.session.grid.waiting(), "room {room}");
        if room {
            tape.step(64);
        }
        let _ = app.save();
        assert!(!app.session.grid.waiting(), "room {room}");
        assert_eq!(app.session.edits.click_group(), ClickGroup::Closed, "room {room}");
        assert_eq!(pattern(&app, module).step(GATE, 2).on, room);
        assert_eq!(drawn_on(&app, module, GATE, 2), room, "the grid shows what plays");
        assert_eq!(app.alerts.status() == NOT_MADE, !room);
        assert!(!busy(&app), "room {room}");
    }
}

/// Escape on a paint whose frame was not sent yet puts the cells back as
/// drawn, not only in the patch: the grid never shows a pattern that the
/// engine does not play.
#[test]
fn escape_before_the_first_frame_draws_the_cells_back() {
    let (mut app, module, _tape) = sequence_app(64);
    press(&mut app, cell(module, GATE, 1), false);
    let paint = GridEdit::Set {
        lane: GATE,
        steps: 1..=3,
        on: true,
    };
    let _ = grid_edit(&mut app, module, paint, true);
    assert!(drawn_on(&app, module, GATE, 2), "drawn at once");
    assert!(!pattern(&app, module).step(GATE, 2).on, "not sent yet");
    let _ = canvas(
        &mut app,
        CanvasEvent::GridCancel {
            module: module.0,
            widget: GRID,
        },
    );
    assert!(!drawn_on(&app, module, GATE, 2), "drawn back");
    assert!(!pattern(&app, module).step(GATE, 2).on);
    assert_eq!(app.session.edits.history.len(), 0);
}

/// A cell's menu reset is an action of its own: it ends a step an
/// inspector slider left open, so Undo takes back the reset alone.
#[test]
fn a_menu_reset_ends_an_open_slider_step() {
    let (mut app, module, _tape) = sequence_app(64);
    let length = param!(test_modules::SEQUENCE, "length").index();
    click_gate(&mut app, module, 3, false);
    window_ends(&mut app);
    app.start_slider_edit();
    app.set_param(module.0, length, 8.0);
    let _ = app.send(Message::GridReset {
        tile: module.0,
        widget: GRID,
        lane: GATE,
        step: Some(3),
    });
    assert!(!pattern(&app, module).step(GATE, 3).on, "reset");
    assert_eq!(app.session.edits.history.len(), 3, "the click, the slider, the reset");
    app.undo();
    assert!(pattern(&app, module).step(GATE, 3).on, "the reset alone");
}

/// A held step whose waiting pattern fails for a reason other than a full
/// queue ends: the pattern is dropped, the error said, and nothing is left
/// to wait for, so Undo no longer names the grid.
#[test]
fn a_held_step_ends_when_its_pattern_fails_another_way() {
    let (mut app, module, tape) = sequence_app(4);
    fill_queue(&mut app);
    hold_waiting(&mut app, module, 2);
    assert!(matches!(app.session.edits.click_group(), ClickGroup::Held { .. }));
    // A slot the module does not have: the send fails as no data slot.
    app.session.grid.unsent.as_mut().expect("waiting").slot = 99;
    tape.step(64);
    app.retry_waiting_sends();
    assert!(!app.session.grid.waiting());
    assert_eq!(app.session.edits.click_group(), ClickGroup::Closed);
    assert!(!busy(&app));
}

/// A device lost while a pattern waits leaves the app an idle engine in
/// place of the old one, with no action before it: the pattern is sent to
/// the idle engine at once, as to one that plays.
#[test]
fn an_idle_engine_after_a_lost_device_takes_a_waiting_pattern() {
    let dir = kudelma_test::TempDir::new("grid-idle-swap");
    let fake = crate::devices::fake::Fake::new(
        &[
            crate::devices::fake::device("Fake A"),
            crate::devices::fake::device("Fake B"),
        ],
        &[],
    );
    let fake = std::rc::Rc::new(fake);
    let mut app = crate::settings::tests::start(crate::settings::tests::args(&dir), &fake);
    let module = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap();
    assert!(app.commit());
    fill_queue(&mut app);
    hold_waiting(&mut app, module, 2);
    // No device is left to open, so the idle engine stays.
    fake.remove_device("Fake A");
    fake.remove_device("Fake B");
    let generation = app.generation;
    app.handle_audio_loss("the device went away");
    assert_ne!(app.generation, generation, "a new engine");
    assert!(!app.session.engine.stream.is_playing(), "nothing plays");
    assert!(pattern(&app, module).step(GATE, 2).on);
    assert!(!app.session.grid.waiting());
    assert_eq!(app.session.edits.click_group(), ClickGroup::Closed);
    assert!(!busy(&app));
}

/// A commit that fails for a reason other than a full queue waits no
/// more, so the busy line it showed clears.
#[test]
fn a_commit_failing_another_way_clears_the_busy_line() {
    let (mut app, _module, _tape) = sequence_app(4);
    app.commit_failed(&KudelmaError::QueueFull, app.command_drains());
    assert!(busy(&app));
    let other = KudelmaError::NoSuchData {
        module: kudelma_core::ModuleId(99),
        index: 0,
    };
    app.commit_failed(&other, app.command_drains());
    assert!(!busy(&app));
}

/// Escape on the second press of a double-click, while the first click's
/// pattern still waits for room, brings back the first click, which the
/// cells showed, not the slot as the engine has it; the click is sent once
/// there is room, and is one step.
#[test]
fn escape_on_a_second_press_keeps_a_waiting_click() {
    let (mut app, module, tape) = sequence_app(4);
    fill_queue(&mut app);
    click_gate(&mut app, module, 2, false);
    assert!(drawn_on(&app, module, GATE, 2));
    press(&mut app, cell(module, GATE, 2), true);
    let _ = grid_edit(&mut app, module, GridEdit::Reset { lane: GATE, step: 2 }, false);
    assert!(!drawn_on(&app, module, GATE, 2), "the reset shows");
    let cancel = CanvasEvent::GridCancel {
        module: module.0,
        widget: GRID,
    };
    let _ = canvas(&mut app, cancel);
    assert!(drawn_on(&app, module, GATE, 2), "the click shows again");
    assert!(app.session.grid.waiting(), "and waits");
    tape.step(64);
    let _ = app.send(Message::RetryCommit(app.generation));
    assert!(pattern(&app, module).step(GATE, 2).on);
    assert_eq!(app.session.edits.history.len(), 1);
    assert_eq!(app.session.edits.click_group(), ClickGroup::Closed);
}

/// Escape after a drag reached the engine puts the old pattern back, and
/// with no room for it, it waits as any pattern does. Another action tries
/// it once more and then gives it up: the drag's pattern stays, as the
/// engine has it, the status line says the change was not made, and the
/// drag is a step of its own, so Undo can take it back (panel-widgets.md,
/// Step grid, Pointer).
#[test]
fn an_escape_given_up_leaves_the_drag_as_a_step() {
    let (mut app, module, _tape) = sequence_app(4);
    press(&mut app, cell(module, GATE, 1), false);
    let paint = GridEdit::Set {
        lane: GATE,
        steps: 1..=4,
        on: true,
    };
    let _ = grid_edit(&mut app, module, paint, true);
    let _ = app.send(Message::SendGrid);
    assert!(pattern(&app, module).step(GATE, 3).on, "the drag reached the engine");
    fill_queue(&mut app);
    let cancel = CanvasEvent::GridCancel {
        module: module.0,
        widget: GRID,
    };
    let _ = canvas(&mut app, cancel);
    assert!(app.session.grid.waiting(), "the old pattern waits");
    assert!(!drawn_on(&app, module, GATE, 3), "and shows");
    app.edit(|app| {
        app.session.controller.set_label(module, Some("Seq".into()));
    });
    assert_eq!(app.alerts.status(), NOT_MADE);
    assert!(pattern(&app, module).step(GATE, 3).on, "the drag stays");
    assert!(drawn_on(&app, module, GATE, 3), "and shows");
    assert_eq!(app.session.edits.history.len(), 2, "the drag, then the label");
}

/// Through the window's keys: Enter focuses the grid and Enter goes
/// inside. A flip with Space is a step of its own, so flips on two cells
/// are two steps; a held Space flips once. A grabbed value's arrow presses,
/// repeats too, make one step that ends when Enter lets go, and Delete
/// resets the cell as one more (panel-widgets.md, Step grid, Keyboard).
#[test]
fn the_keys_edit_cells_one_step_each() {
    use kudelma_ui_core::Key;
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.sequence@1")])"#;
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![1])));
    let _ = ui.redraw();
    let tap = |ui: &mut crate::ui_test::Ui, key: Key| {
        let _ = ui.key_down(key, false);
        let _ = ui.key_up(key);
    };
    let steps = |ui: &crate::ui_test::Ui| ui.app().session.edits.history.len();
    let step = |ui: &crate::ui_test::Ui, lane, step| pattern(ui.app(), ModuleId(1)).step(lane, step);
    // Into the tile, on to the grid past its attribute picker, and inside.
    tap(&mut ui, Key::Enter);
    tap(&mut ui, Key::Tab);
    tap(&mut ui, Key::Enter);
    tap(&mut ui, Key::Down);
    let before = (step(&ui, GATE, 0).on, step(&ui, GATE, 1).on);
    let _ = ui.key_down(Key::Space, false);
    let _ = ui.key_down(Key::Space, true);
    let _ = ui.key_up(Key::Space);
    assert_eq!(step(&ui, GATE, 0).on, !before.0, "a held Space flips once");
    assert_eq!(steps(&ui), 1);
    tap(&mut ui, Key::Right);
    tap(&mut ui, Key::Space);
    assert_eq!(step(&ui, GATE, 1).on, !before.1);
    assert_eq!(steps(&ui), 2, "two cells, two steps");
    tap(&mut ui, Key::Down);
    let value = step(&ui, VALUE, 1).value;
    tap(&mut ui, Key::Space);
    let _ = ui.key_down(Key::Up, false);
    let _ = ui.key_down(Key::Up, true);
    let _ = ui.key_down(Key::Up, true);
    let _ = ui.key_up(Key::Up);
    assert!((step(&ui, VALUE, 1).value - (value + 0.03)).abs() < 1e-4);
    tap(&mut ui, Key::Enter);
    assert_eq!(steps(&ui), 3, "the grab's presses are one step");
    tap(&mut ui, Key::Delete);
    assert_eq!(steps(&ui), 4);
    assert_eq!(step(&ui, VALUE, 1).value, value, "Delete resets");
    assert!(
        ui.app().session.controller.graph().node(ModuleId(1)).is_some(),
        "the module stays"
    );
}
