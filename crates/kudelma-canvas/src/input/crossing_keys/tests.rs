//! Tests for a crossing grid under the keys (panel-widgets.md, Crossing
//! grid, Keyboard).

use super::*;
use crate::input::crossing_input::tests::{GRID_WIDGET, TILE, edits, scene, state, values};
use kudelma_ui_core::Code;
use std::collections::BTreeSet;

/// Presses `key` with `modifiers` and returns what the canvas reported.
fn tap(canvas: &CanvasModel<'_>, state: &mut CanvasInput, key: Key, modifiers: Modifiers) -> Vec<CanvasEvent> {
    press(canvas, state, key, modifiers).events
}

/// Presses `key` with `modifiers` and returns the whole reaction, which
/// says whether the canvas took the key.
fn press(canvas: &CanvasModel<'_>, state: &mut CanvasInput, key: Key, modifiers: Modifiers) -> Reaction {
    stroke(canvas, state, key, modifiers, false)
}

/// Presses `key`, as its key's repeat when `repeat` is true.
fn stroke(canvas: &CanvasModel<'_>, state: &mut CanvasInput, key: Key, modifiers: Modifiers, repeat: bool) -> Reaction {
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    let event = Event::Key(KeyEvent::Pressed {
        key,
        code: Code::Other,
        modifiers,
        repeat,
        text: None,
    });
    canvas.handle(state, Some(&event), None, bounds, Instant::now(), &mut out);
    out
}

/// The cell the keyboard is on, as (row, column, grab).
fn on(state: &CanvasInput) -> Option<(usize, usize, bool)> {
    state.focus.grid_cell().map(|cell| (cell.lane, cell.step, cell.grab))
}

/// No modifier keys.
const NONE: Modifiers = Modifiers::NONE;

/// Enter goes inside on the first cell; the arrows move and stop at the
/// ends; Escape leaves the inside.
#[test]
fn enter_goes_inside_and_the_arrows_stop_at_the_ends() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    state.focus.set(TILE, GRID_WIDGET, true);
    tap(&canvas, &mut state, Key::Right, NONE);
    assert_eq!(on(&state), None, "an arrow outside moves nothing");
    tap(&canvas, &mut state, Key::Enter, NONE);
    assert_eq!(on(&state), Some((0, 0, false)));
    tap(&canvas, &mut state, Key::Left, NONE);
    assert_eq!(on(&state), Some((0, 0, false)), "stops at the start");
    tap(&canvas, &mut state, Key::Right, NONE);
    tap(&canvas, &mut state, Key::Right, NONE);
    assert_eq!(on(&state), Some((0, 1, false)), "stops at the end");
    tap(&canvas, &mut state, Key::Home, NONE);
    assert_eq!(on(&state), Some((0, 0, false)));
    tap(&canvas, &mut state, Key::Right, Modifiers::platform_shortcut());
    assert_eq!(on(&state), Some((0, 1, false)), "the compact End");
    tap(&canvas, &mut state, Key::Escape, NONE);
    assert_eq!(on(&state), None);
}

/// Space flips the focused cell's mute; Delete resets the cell and never
/// deletes the module.
#[test]
fn space_mutes_and_delete_resets() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    state.focus.set(TILE, GRID_WIDGET, true);
    tap(&canvas, &mut state, Key::Enter, NONE);
    let events = edits(tap(&canvas, &mut state, Key::Space, NONE));
    assert!(
        matches!(
            events.as_slice(),
            [CanvasEvent::SetControl {
                position: 1.0,
                part: ControlPart::Mute(0),
                ..
            }]
        ),
        "{events:?}"
    );
    let events = tap(&canvas, &mut state, Key::Delete, NONE);
    assert!(
        !events.iter().any(|event| matches!(event, CanvasEvent::Delete(_))),
        "{events:?}"
    );
    let reset = CanvasEvent::ResetControl {
        module: TILE,
        widget: GRID_WIDGET,
        part: ControlPart::Level(0),
    };
    assert_eq!(edits(events), [reset]);
}

/// Enter grabs the level: the arrows step it as a knob's do, 1% a press,
/// and Enter lets go, after which the arrows move the cursor again.
#[test]
fn enter_grabs_the_level_and_the_arrows_step_it() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    state.focus.set(TILE, GRID_WIDGET, true);
    tap(&canvas, &mut state, Key::Enter, NONE);
    tap(&canvas, &mut state, Key::Enter, NONE);
    assert_eq!(on(&state), Some((0, 0, true)));
    let events = edits(tap(&canvas, &mut state, Key::Up, NONE));
    let [
        CanvasEvent::SetControl {
            position,
            part: ControlPart::Level(0),
            ..
        },
    ] = events.as_slice()
    else {
        panic!("{events:?}");
    };
    assert!((position - 0.51).abs() < 1e-5, "{position}");
    assert_eq!(on(&state), Some((0, 0, true)), "a grab holds the cursor");
    tap(&canvas, &mut state, Key::Enter, NONE);
    assert_eq!(on(&state), Some((0, 0, false)));
    tap(&canvas, &mut state, Key::Right, NONE);
    assert_eq!(on(&state), Some((0, 1, false)));
}

/// During a grab a shortcut passes on, so Cmd/Ctrl+Z still undoes, while a
/// plain key is taken: Delete never deletes the module.
#[test]
fn a_grab_lets_shortcuts_through_and_takes_plain_keys() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    state.focus.set(TILE, GRID_WIDGET, true);
    tap(&canvas, &mut state, Key::Enter, NONE);
    tap(&canvas, &mut state, Key::Enter, NONE);
    assert_eq!(on(&state), Some((0, 0, true)));
    let undo = press(&canvas, &mut state, Key::Character('z'), Modifiers::platform_shortcut());
    assert!(!undo.taken, "Cmd/Ctrl+Z goes on to the app");
    let delete = press(&canvas, &mut state, Key::Delete, NONE);
    assert!(delete.taken);
    assert!(
        !delete
            .events
            .iter()
            .any(|event| matches!(event, CanvasEvent::Delete(_))),
        "{:?}",
        delete.events
    );
    assert_eq!(on(&state), Some((0, 0, true)), "still grabbed");
}

/// Inside, the grid takes `+`, `=`, and G, as a step grid does, so they
/// never reach the canvas. With a command key they go on.
#[test]
fn inside_the_grid_takes_plus_equals_and_g() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    state.focus.set(TILE, GRID_WIDGET, true);
    tap(&canvas, &mut state, Key::Enter, NONE);
    for c in ['+', '=', 'g', 'G'] {
        let out = press(&canvas, &mut state, Key::Character(c), NONE);
        assert!(out.taken, "{c}");
        assert!(edits(out.events).is_empty(), "{c}");
    }
    let out = press(&canvas, &mut state, Key::Character('='), Modifiers::platform_shortcut());
    assert!(
        out.events.iter().any(|event| matches!(event, CanvasEvent::Camera(_))),
        "Cmd+= zooms"
    );
}

/// A held Enter grabs once and does not let go on its repeats; a held
/// Escape lets go once and does not leave the grid on its repeats.
#[test]
fn a_held_enter_or_escape_acts_once_in_a_grab() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    state.focus.set(TILE, GRID_WIDGET, true);
    tap(&canvas, &mut state, Key::Enter, NONE);
    tap(&canvas, &mut state, Key::Enter, NONE);
    assert_eq!(on(&state), Some((0, 0, true)));
    let held = stroke(&canvas, &mut state, Key::Enter, NONE, true);
    assert!(held.taken);
    assert_eq!(on(&state), Some((0, 0, true)), "still grabbed");
    tap(&canvas, &mut state, Key::Escape, NONE);
    assert_eq!(on(&state), Some((0, 0, false)), "let go");
    let held = stroke(&canvas, &mut state, Key::Escape, NONE, true);
    assert!(held.taken);
    assert_eq!(on(&state), Some((0, 0, false)), "still inside");
}

/// In learn mode the focused cell's status line says to arm each crossing
/// in the inspector, as the pointer's does, since Space and Enter arm
/// nothing there.
#[test]
fn learn_mode_s_keys_hint_points_to_the_inspector() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    state.focus.set(TILE, GRID_WIDGET, true);
    tap(&canvas, &mut state, Key::Enter, NONE);
    assert_eq!(canvas.focused_grid_hint(&state), Some(KEYS_HINT));
    let learn = crate::LearnView::default();
    let learning = CanvasModel::new(&scene, &selected).values(&values).learn(Some(&learn));
    assert_eq!(learning.focused_grid_hint(&state), Some(LEARN_HINT));
}
