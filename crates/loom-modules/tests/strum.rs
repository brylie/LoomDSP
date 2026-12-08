//! Strum acceptance checks (#997). Spec: `docs/design/note-effects.md`,
//! Strum. Every harness test runs at block sizes 1, 77, and 512.

use crate::common::{Played, played};
use loom_modules::note::STRUM;
use loom_test::{Harness, Render, Signal};

/// The harness's sample rate.
const RATE: f64 = 48_000.0;

/// A gate high from `on` up to, not including, `off`.
fn gate(on: usize, off: usize) -> Signal {
    Signal::from_fn(move |f| if (on..off).contains(&f) { 1.0 } else { 0.0 })
}

/// G, C, and E (pitches 0.07, 0, 0.04 in 12 equal: given out of order, so
/// the sort shows), struck on frame 100 and held to frame 3,000.
fn chord(direction: f32, time: f32) -> Harness {
    Harness::new(&STRUM)
        .frames(4_000)
        .param("direction", direction)
        .param("time", time)
        .bundle_input("pitch", vec![pitch(7), pitch(0), pitch(4)])
        .bundle_input("gate", (0..3).map(|_| gate(100, 3_000)).collect())
}

/// The constant pitch of `semitones` above middle C.
fn pitch(semitones: i32) -> Signal {
    Signal::constant(semitones as f32 / 120.0)
}

/// The notes played, as (start frame, semitones), in start order.
fn starts(render: &Render) -> Vec<(usize, i32)> {
    played(render, 8)
        .iter()
        .map(|note: &Played| (note.start, (note.pitch * 120.0).round() as i32))
        .collect()
}

/// The frame note `k` of a strum starts at, `time` apart, from a rise at
/// frame 100.
fn at(k: usize, time: f64) -> usize {
    100 + (k as f64 * time * RATE).round() as usize
}

/// Up plays the chord low to high, `time` apart, the first on the rise frame.
#[test]
fn up_spreads_the_chord_from_the_lowest_note() {
    let render = chord(0.0, 0.01).check_block_sizes();
    assert_eq!(
        starts(&render),
        vec![(at(0, 0.01), 0), (at(1, 0.01), 4), (at(2, 0.01), 7)]
    );
}

/// Down plays it high to low.
#[test]
fn down_spreads_the_chord_from_the_highest_note() {
    let render = chord(1.0, 0.01).check_block_sizes();
    assert_eq!(
        starts(&render),
        vec![(at(0, 0.01), 7), (at(1, 0.01), 4), (at(2, 0.01), 0)]
    );
}

/// Every note ends with its key, whenever it started.
#[test]
fn each_note_ends_with_its_key() {
    let render = chord(0.0, 0.01).check_block_sizes();
    assert!(played(&render, 8).iter().all(|note| note.end == 3_000));
}

/// A time of 0 starts every note on the rise frame, as a plain chord.
#[test]
fn a_time_of_zero_plays_the_chord_at_once() {
    let render = chord(0.0, 0.0).check_block_sizes();
    assert_eq!(starts(&render), vec![(100, 0), (100, 4), (100, 7)]);
}

/// A single note is not delayed.
#[test]
fn a_single_note_starts_on_its_rise() {
    let render = Harness::new(&STRUM)
        .frames(1_000)
        .param("time", 0.1)
        .input("pitch", pitch(5))
        .input("gate", gate(200, 600))
        .check_block_sizes();
    assert_eq!(starts(&render), vec![(200, 5)]);
}

/// A key released before its note's start never plays, and the others do.
#[test]
fn a_key_released_before_its_start_never_plays() {
    let render = Harness::new(&STRUM)
        .frames(4_000)
        .param("time", 0.01)
        .bundle_input("pitch", vec![pitch(0), pitch(4), pitch(7)])
        // G, last in the strum at frame 1,060, is released at 900.
        .bundle_input("gate", vec![gate(100, 3_000), gate(100, 3_000), gate(100, 900)])
        .check_block_sizes();
    assert_eq!(starts(&render), vec![(at(0, 0.01), 0), (at(1, 0.01), 4)]);
}

/// Alternate goes up on the first chord and down on the next.
#[test]
fn alternate_turns_on_each_chord() {
    let twice = || {
        Signal::from_fn(|f| {
            if (100..1_500).contains(&f) || (2_000..3_500).contains(&f) {
                1.0
            } else {
                0.0
            }
        })
    };
    let render = Harness::new(&STRUM)
        .frames(4_000)
        .param("direction", 2.0)
        .param("time", 0.005)
        .bundle_input("pitch", vec![pitch(0), pitch(4), pitch(7)])
        .bundle_input("gate", (0..3).map(|_| twice()).collect())
        .check_block_sizes();
    let order: Vec<i32> = starts(&render).into_iter().map(|(_, semitones)| semitones).collect();
    assert_eq!(order, vec![0, 4, 7, 7, 4, 0]);
}

/// Random plays each chord in some order of its notes, the same for the
/// same seed at every block size, and `reset` starts the orders again.
#[test]
fn random_orders_repeat_from_the_seed_and_after_a_reset() {
    let strikes = |f: usize| (0..8).any(|n| (100 + n * 400..300 + n * 400).contains(&f));
    let gates = || Signal::from_fn(move |f| if strikes(f) { 1.0 } else { 0.0 });
    let render = Harness::new(&STRUM)
        .frames(3_400)
        .param("direction", 3.0)
        .param("time", 0.001)
        .param("seed", 9.0)
        .bundle_input("pitch", (0..5).map(|n| pitch(n * 2)).collect())
        .bundle_input("gate", (0..5).map(|_| gates()).collect())
        // Rises before the fifth chord, at frame 1,700.
        .input("reset", gate(1_650, 1_660))
        .check_block_sizes();
    let order: Vec<i32> = starts(&render).into_iter().map(|(_, semitones)| semitones).collect();
    assert_eq!(order.len(), 40);
    for chord in order.chunks(5) {
        let mut sorted = chord.to_vec();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![0, 2, 4, 6, 8]);
    }
    // At least one chord is not plain Up.
    assert!(order.chunks(5).any(|chord| chord != [0, 2, 4, 6, 8]), "{order:?}");
    assert_eq!(order[..20], order[20..], "{order:?}");
}

/// A `reset` on the same frame as a chord's rise acts first, so Alternate
/// plays that chord up again instead of down.
#[test]
fn a_reset_on_a_rise_frame_acts_before_the_chord() {
    let twice = || {
        Signal::from_fn(|f| {
            if (100..1_500).contains(&f) || (2_000..3_500).contains(&f) {
                1.0
            } else {
                0.0
            }
        })
    };
    let render = Harness::new(&STRUM)
        .frames(4_000)
        .param("direction", 2.0)
        .param("time", 0.005)
        .bundle_input("pitch", vec![pitch(0), pitch(4), pitch(7)])
        .bundle_input("gate", (0..3).map(|_| twice()).collect())
        .input("reset", gate(2_000, 2_010))
        .check_block_sizes();
    let order: Vec<i32> = starts(&render).into_iter().map(|(_, semitones)| semitones).collect();
    assert_eq!(order, vec![0, 4, 7, 0, 4, 7]);
}
