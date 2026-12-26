use super::*;
use kudelma_core::SLICE_COLUMNS;

const RATE: f32 = 48_000.0;

/// Hears `frames` of a steady level while listening for a slice of
/// `seconds`.
fn listen(caught: &mut Caught, level: f32, frames: usize, seconds: f32) {
    for _ in 0..frames {
        caught.listen(seconds);
        caught.hear([level; 2], 1.0);
    }
}

/// The recent sound stands left of the slice's start, the newest nearest
/// it, at the axis the next slice will have.
#[test]
fn the_recent_sound_runs_up_to_the_start() {
    let mut caught = Caught::new(RATE);
    // The axis for 0.5 s holds 1/6 s before the start: 8,000 frames.
    listen(&mut caught, 0.25, 8_000, 0.5);
    listen(&mut caught, 0.75, 4_000, 0.5);
    let state = caught.state();
    assert_eq!((state.mode, state.scale), (SliceMode::Listening, 0.5));
    assert_eq!(state.columns[2], [0.25; 2], "half of it is the older sound");
    assert_eq!(state.columns[SLICE_BEFORE - 1], [0.75; 2]);
    assert!(state.columns[SLICE_BEFORE..].iter().all(|c| *c == [0.0; 2]), "no slice");
}

/// The gate fixes the axis and the sound before the slice, and each caught
/// frame lands in its own column.
#[test]
fn a_caught_slice_fills_its_columns() {
    let mut caught = Caught::new(RATE);
    listen(&mut caught, 0.5, 8_000, 0.1);
    let length = 2_400;
    caught.begin(length);
    for frame in 0..length {
        caught.catch(frame, [-0.2, 0.3]);
        caught.hear([-0.2, 0.3], 1.0);
    }
    let state = caught.state();
    assert_eq!((state.mode, state.scale), (SliceMode::Catching, 0.1));
    assert!(
        state.columns[..SLICE_BEFORE].iter().all(|c| *c == [0.5; 2]),
        "held still"
    );
    // 50 ms of a 100 ms axis: half of the 90 columns.
    let filled = state.columns[SLICE_BEFORE..]
        .iter()
        .filter(|c| **c == [-0.2, 0.3])
        .count();
    assert_eq!(filled, SLICE_AFTER / 2);
    assert!((state.head - 0.05).abs() < 1e-3, "{}", state.head);
    assert_eq!(state.columns.len(), SLICE_COLUMNS);
}

/// The head follows the pass, from the end on a backward one, and a stop
/// slows it from where it is.
#[test]
fn the_head_goes_round_and_slows() {
    let mut caught = Caught::new(RATE);
    caught.begin(4_800);
    caught.repeat(1_200, 4_800, false);
    caught.hear([0.1; 2], 1.0);
    assert!((caught.state().head - 0.025).abs() < 1e-6);
    caught.repeat(1_200, 4_800, true);
    assert!((caught.state().head - 3_599.0 / RATE).abs() < 1e-6, "backwards");
    caught.hear([0.1; 2], 0.5);
    for frame in 1_201..1_301 {
        caught.repeat(frame, 4_800, true);
        caught.hear([0.1; 2], 0.5);
    }
    let head = caught.state().head * RATE;
    assert!((head - 3_549.0).abs() < 0.1, "half as fast: {head}");
}

/// In silence the picture is not published, and sound or a slice starts it
/// again.
#[test]
fn silence_publishes_nothing() {
    let mut caught = Caught::new(RATE);
    listen(&mut caught, 0.0, 48_000, 0.125);
    let still = caught.version();
    listen(&mut caught, 0.0, 48_000, 0.125);
    assert_eq!(caught.version(), still);
    listen(&mut caught, 0.5, 4_800, 0.125);
    assert!(caught.version() > still, "sound moves it");
    let heard = caught.version();
    listen(&mut caught, 0.0, 480_000, 0.125);
    let silent = caught.version();
    assert!(silent > heard);
    listen(&mut caught, 0.0, 48_000, 0.125);
    assert_eq!(caught.version(), silent, "the last sound has left the picture");
}
