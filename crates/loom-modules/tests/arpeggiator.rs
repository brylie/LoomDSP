//! Arpeggiator acceptance checks (#997). Spec: `docs/design/note-effects.md`,
//! Arpeggiator. Every harness test runs at block sizes 1, 77, and 512.

use crate::common::played;
use loom_core::TransportSettings;
use loom_modules::note::ARPEGGIATOR;
use loom_test::{Harness, Render, Signal};

/// A gate high from `on` up to, not including, `off`.
fn gate(on: usize, off: usize) -> Signal {
    Signal::from_fn(move |f| if (on..off).contains(&f) { 1.0 } else { 0.0 })
}

/// The constant pitch of `semitones` above middle C.
fn pitch(semitones: i32) -> Signal {
    Signal::constant(semitones as f32 / 120.0)
}

/// Clock pulses 10 frames long, every 200 frames from frame 100.
fn clock() -> Signal {
    Signal::from_fn(|f| if f >= 100 && (f - 100) % 200 < 10 { 1.0 } else { 0.0 })
}

/// The Arpeggiator in Clock mode with C, E, and G down from frame 0, given
/// out of order (G, C, E), in `pattern`.
fn three_keys(pattern: f32) -> Harness {
    Harness::new(&ARPEGGIATOR)
        .frames(2_100)
        .param("read", 1.0)
        .param("pattern", pattern)
        .bundle_input("pitch", vec![pitch(7), pitch(0), pitch(4)])
        .bundle_input("gate", (0..3).map(|_| gate(0, 5_000)).collect())
        .input("clock", clock())
}

/// The semitones of the notes played, in order.
fn melody(render: &Render) -> Vec<i32> {
    played(render, 1)
        .iter()
        .map(|note| (note.pitch * 120.0).round() as i32)
        .collect()
}

/// Up plays the held notes low to high, one per clock, and starts again.
#[test]
fn up_climbs_the_held_notes() {
    let render = three_keys(0.0).check_block_sizes();
    assert_eq!(melody(&render), vec![0, 4, 7, 0, 4, 7, 0, 4, 7, 0]);
}

/// Down plays them high to low.
#[test]
fn down_falls_through_the_held_notes() {
    let render = three_keys(1.0).check_block_sizes();
    assert_eq!(melody(&render), vec![7, 4, 0, 7, 4, 0, 7, 4, 0, 7]);
}

/// Up and down does not repeat its ends.
#[test]
fn up_and_down_turns_without_repeating_the_ends() {
    let render = three_keys(2.0).check_block_sizes();
    assert_eq!(melody(&render), vec![0, 4, 7, 4, 0, 4, 7, 4, 0, 4]);
}

/// As played keeps the order the keys went down in.
#[test]
fn as_played_keeps_the_key_order() {
    let render = Harness::new(&ARPEGGIATOR)
        .frames(1_300)
        .param("read", 1.0)
        .param("pattern", 3.0)
        .bundle_input("pitch", vec![pitch(0), pitch(4), pitch(7)])
        // G, then C, then E.
        .bundle_input("gate", vec![gate(20, 5_000), gate(30, 5_000), gate(10, 5_000)])
        .input("clock", clock())
        .check_block_sizes();
    assert_eq!(melody(&render), vec![7, 0, 4, 7, 0, 4]);
}

/// Two octaves play the set, then the set an octave up.
#[test]
fn octaves_repeat_the_set_a_period_higher() {
    let render = three_keys(0.0).param("octaves", 2.0).check_block_sizes();
    assert_eq!(melody(&render), vec![0, 4, 7, 12, 16, 19, 0, 4, 7, 12]);
}

/// Random plays notes of the set, the same for the same seed at every
/// block size, and stops when the keys are released.
#[test]
fn random_picks_from_the_set_by_the_seed() {
    let render = three_keys(4.0).frames(6_100).param("seed", 5.0).check_block_sizes();
    let notes = melody(&render);
    // One note per clock while the keys are down, to frame 5,000.
    assert_eq!(notes.len(), 25);
    assert!(notes.iter().all(|n| [0, 4, 7].contains(n)), "{notes:?}");
    assert!(
        notes
            .windows(3)
            .any(|w| w != [0, 4, 7] && w != [4, 7, 0] && w != [7, 0, 4]),
        "{notes:?}"
    );
}

/// With Clock, a note lasts Gate length of the time between the last two
/// clocks; the first, before two clocks have come, lasts the whole step.
#[test]
fn clock_gate_length_follows_the_clock() {
    let render = three_keys(0.0).param("gate_length", 0.25).check_block_sizes();
    let notes = played(&render, 1);
    assert_eq!((notes[0].start, notes[0].end), (100, 300));
    // The second note follows a sounding one, so it rises after the
    // one-sample low (polyphony, rule 21), and ends 50 frames after its step.
    assert_eq!((notes[1].start, notes[1].end), (301, 350));
    assert!(notes[2..].iter().all(|n| n.end - n.start == 50), "{notes:?}");
}

/// With Phase, 16 steps per bar at 120 beats per minute is a step every
/// 6,000 frames, and Gate length 0.5 ends each note halfway.
#[test]
fn phase_steps_follow_the_bar() {
    let render = Harness::new(&ARPEGGIATOR)
        .frames(13_000)
        .transport(TransportSettings::default())
        .bundle_input("pitch", vec![pitch(0), pitch(4)])
        .bundle_input("gate", (0..2).map(|_| gate(0, 20_000)).collect())
        .check_block_sizes();
    let notes: Vec<(usize, usize)> = played(&render, 1).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(0, 3_000), (6_000, 9_000), (12_000, 13_000)]);
    assert_eq!(melody(&render), vec![0, 4, 0]);
}

/// A chord struck on a step's frame plays on that step, and a step with no
/// key down plays nothing.
#[test]
fn a_chord_on_a_step_frame_plays_on_that_step() {
    let render = Harness::new(&ARPEGGIATOR)
        .frames(1_000)
        .param("read", 1.0)
        .bundle_input("pitch", vec![pitch(2), pitch(5)])
        // Down on the third clock's frame, at 500; the first two find none.
        .bundle_input("gate", (0..2).map(|_| gate(500, 5_000)).collect())
        .input("clock", clock())
        .check_block_sizes();
    let notes = played(&render, 1);
    assert_eq!(notes[0].start, 500);
    assert_eq!(melody(&render), vec![2, 5, 2]);
}

/// `reset` goes back to the first note of the pattern.
#[test]
fn reset_goes_back_to_the_first_note() {
    let render = three_keys(0.0)
        // Between the fourth and fifth clocks.
        .input("reset", gate(750, 760))
        .check_block_sizes();
    assert_eq!(melody(&render), vec![0, 4, 7, 0, 0, 4, 7, 0, 4, 7]);
}

/// The velocity of each note is its key's at its rise.
#[test]
fn each_note_keeps_its_keys_velocity() {
    let render = three_keys(0.0)
        .bundle_input(
            "velocity",
            vec![Signal::constant(0.3), Signal::constant(0.6), Signal::constant(0.9)],
        )
        .check_block_sizes();
    let velocities: Vec<f32> = played(&render, 1).iter().take(3).map(|n| n.velocity).collect();
    assert_eq!(velocities, vec![0.6, 0.9, 0.3]);
}
