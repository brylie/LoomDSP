use super::*;
use crate::faces::tests::one;
use kudelma_modules::fx::buffer_repeat::BUFFER_REPEAT;
use std::time::Duration;

const TEMPO: Tempo = Tempo {
    bpm: 120.0,
    quarters_per_bar: 4.0,
};

/// A Stutter's node with its defaults, and then `params` set.
fn node(params: &[(&str, f32)]) -> Node {
    let (controller, id) = one(&BUFFER_REPEAT);
    let mut node = controller.graph().node(id).unwrap().clone();
    for &(name, value) in params {
        let index = BUFFER_REPEAT.param_index(name).unwrap();
        node.params[index] = value;
    }
    node
}

/// Stutter's face and what it draws.
fn face() -> (&'static FaceSpec, SliceDraw) {
    let (_, face) = BUFFER_REPEAT.face().unwrap();
    (face, draw_of(face).unwrap())
}

/// The still face of `node` on its own axis, while it listens.
fn at_rest(node: &Node) -> FaceValue {
    let (face, draw) = face();
    let axis = axis(&draw, &SliceState::default(), &node.params, TEMPO);
    value(&BUFFER_REPEAT, face, node, TEMPO, axis)
}

/// The line says the length the mode shows, a note with its time, and which
/// way the slice goes.
#[test]
fn the_line_says_the_length_and_the_way() {
    let seconds = at_rest(&node(&[("length", 0.125)]));
    assert_eq!(seconds.line, "Stutter slice. Length 125 ms. Repeats forwards.");
    let notes = at_rest(&node(&[("time_mode", 1.0), ("reverse", 1.0)]));
    assert_eq!(notes.line, "Stutter slice. Length 1/16, 125 ms. Repeats backwards.");
}

/// One handle shows, at the slice's end on the axis: 125 ms of 200 ms.
#[test]
fn the_handle_ends_the_slice() {
    let value = at_rest(&node(&[("length", 0.125)]));
    let shown: Vec<bool> = value.handles.iter().map(|h| h.shown).collect();
    assert_eq!(shown, [true, false]);
    assert!((value.handles[0].x - slice_place(0.625)).abs() < 1e-6);
    let notes = at_rest(&node(&[("time_mode", 1.0)]));
    let shown: Vec<bool> = notes.handles.iter().map(|h| h.shown).collect();
    assert_eq!(shown, [false, true]);
}

/// The note handle stands on its own note's place, so a drag snaps to what
/// it shows, and a longer note's place is further right.
#[test]
fn the_note_handle_stands_on_its_choice() {
    let node = node(&[("time_mode", 1.0)]);
    let value = at_rest(&node);
    let note = node.params[BUFFER_REPEAT.param_index("note").unwrap()] as usize;
    let places = &value.choices[1];
    assert_eq!(places[note], value.handles[1].x);
    assert!(places[0] > places[note], "4 bars");
    assert!(value.choices[0].is_empty(), "a time is no choice");
}

/// While a slice is caught the axis is the module's, whatever Length says,
/// and a held axis keeps a longer slice's handle past its end.
#[test]
fn the_axis_holds_while_a_slice_is_caught() {
    let (face, draw) = face();
    let node = node(&[("length", 1.5)]);
    let caught = SliceState {
        mode: SliceMode::Repeating,
        scale: 0.2,
        length: 0.125,
        head: 0.05,
        ..SliceState::default()
    };
    assert_eq!(axis(&draw, &SliceState::default(), &node.params, TEMPO), 2.0);
    let held = axis(&draw, &caught, &node.params, TEMPO);
    assert_eq!(held, 0.2);
    assert!(value(&BUFFER_REPEAT, face, &node, TEMPO, held).handles[0].x > 1.0);
    let live = live(&caught, 1.5, held, false);
    assert!((live.end - 0.625).abs() < 1e-6, "the slice that plays: {}", live.end);
    assert!((live.head.unwrap() - 0.25).abs() < 1e-6);
}

/// A listening face shows the sound before the start alone, its bracket as
/// long as the next slice; with reduced motion a slice has no playhead.
#[test]
fn listening_and_reduced_motion_show_less() {
    let listening = live(&SliceState::default(), 0.05, 0.1, false);
    assert_eq!(listening.columns.len(), SLICE_BEFORE);
    assert_eq!((listening.end, listening.head), (0.5, None));
    let caught = SliceState {
        mode: SliceMode::Repeating,
        ..SliceState::default()
    };
    assert_eq!(live(&caught, 0.05, 0.1, true).head, None);
}

/// A state whose first column is `level`.
fn sound(mode: SliceMode, scale: f32, level: f32) -> SliceState {
    let mut state = SliceState {
        mode,
        scale,
        ..SliceState::default()
    };
    state.columns[0] = [-level, level];
    state
}

/// The recent sound steps every 250 ms on a short axis, scrolls on one of
/// 1 s, and steps on every axis with reduced motion.
#[test]
fn short_strips_step_and_long_ones_scroll() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let first = |state: SliceState| state.columns[0][1];
    let run = |scale: f32, reduced: bool| {
        let mut step = SliceStep::default();
        let state = |level| sound(SliceMode::Listening, scale, level);
        step.take(state(0.1), (reduced, true), at(0));
        let soon = first(step.take(state(0.2), (reduced, true), at(100)));
        let later = first(step.take(state(0.3), (reduced, true), at(260)));
        (soon, later)
    };
    assert_eq!(run(0.2, false), (0.1, 0.3));
    assert_eq!(run(1.0, false), (0.2, 0.3));
    assert_eq!(run(1.0, true), (0.1, 0.3));
}

/// A caught slice shows at once, and so does the last picture of a face
/// that stops moving.
#[test]
fn a_new_mode_and_the_last_picture_show_at_once() {
    let start = Instant::now();
    let mut step = SliceStep::default();
    step.take(sound(SliceMode::Listening, 0.2, 0.1), (true, true), start);
    let soon = start + Duration::from_millis(10);
    let caught = step.take(sound(SliceMode::Catching, 0.2, 0.2), (true, true), soon);
    assert_eq!(caught.columns[0][1], 0.2);
    let last = step.take(sound(SliceMode::Catching, 0.2, 0.0), (true, false), soon);
    assert_eq!(last.columns[0][1], 0.0);
}
