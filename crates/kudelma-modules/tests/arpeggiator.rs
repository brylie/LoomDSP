//! Arpeggiator acceptance checks (#997). Spec: `docs/design/note-effects.md`,
//! Arpeggiator. Every harness test runs at block sizes 1, 77, and 512.

use crate::common::{NoteOutputs, note_outputs, played};
use kudelma_core::{TransportSettings, input, output, param};
use kudelma_modules::note::ARPEGGIATOR;
use kudelma_test::{Harness, Render, Signal};

/// The note outputs of the module under test.
const NOTES: NoteOutputs = note_outputs!(ARPEGGIATOR);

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

/// Retrigger, the `mode` that gives each step its own rise.
const RETRIGGER: f32 = 3.0;

/// The Arpeggiator in Clock mode with C, E, and G down from frame 0, given
/// out of order (G, C, E), in `pattern`, on a running transport. It plays in
/// Retrigger, so the first note, which lasts to the second clock, does not
/// tie into the next.
fn three_keys(pattern: f32) -> Harness {
    Harness::new(&ARPEGGIATOR)
        .frames(2_100)
        .param(param!(ARPEGGIATOR, "read"), 1.0)
        .transport(TransportSettings::default())
        .param(param!(ARPEGGIATOR, "mode"), RETRIGGER)
        .param(param!(ARPEGGIATOR, "pattern"), pattern)
        .bundle_input(input!(ARPEGGIATOR, "pitch"), vec![pitch(7), pitch(0), pitch(4)])
        .bundle_input(input!(ARPEGGIATOR, "gate"), (0..3).map(|_| gate(0, 5_000)).collect())
        .input(input!(ARPEGGIATOR, "clock"), clock())
}

/// The semitones of the notes played, in order.
fn melody(render: &Render) -> Vec<i32> {
    played(render, 1, NOTES)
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
        .param(param!(ARPEGGIATOR, "read"), 1.0)
        .transport(TransportSettings::default())
        .param(param!(ARPEGGIATOR, "pattern"), 3.0)
        .param(param!(ARPEGGIATOR, "mode"), RETRIGGER)
        .bundle_input(input!(ARPEGGIATOR, "pitch"), vec![pitch(0), pitch(4), pitch(7)])
        // G, then C, then E.
        .bundle_input(
            input!(ARPEGGIATOR, "gate"),
            vec![gate(20, 5_000), gate(30, 5_000), gate(10, 5_000)],
        )
        .input(input!(ARPEGGIATOR, "clock"), clock())
        .check_block_sizes();
    assert_eq!(melody(&render), vec![7, 0, 4, 7, 0, 4]);
}

/// Two octaves play the set, then the set an octave up.
#[test]
fn octaves_repeat_the_set_a_period_higher() {
    let render = three_keys(0.0)
        .param(param!(ARPEGGIATOR, "octaves"), 2.0)
        .check_block_sizes();
    assert_eq!(melody(&render), vec![0, 4, 7, 12, 16, 19, 0, 4, 7, 12]);
}

/// Random plays notes of the set, the same for the same seed at every
/// block size, and stops when the keys are released.
#[test]
fn random_picks_from_the_set_by_the_seed() {
    let render = three_keys(4.0)
        .frames(6_100)
        .param(param!(ARPEGGIATOR, "seed"), 5.0)
        .check_block_sizes();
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
    let render = three_keys(0.0)
        .param(param!(ARPEGGIATOR, "gate_length"), 0.25)
        .check_block_sizes();
    let notes = played(&render, 1, NOTES);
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
        .bundle_input(input!(ARPEGGIATOR, "pitch"), vec![pitch(0), pitch(4)])
        .bundle_input(input!(ARPEGGIATOR, "gate"), (0..2).map(|_| gate(0, 20_000)).collect())
        .check_block_sizes();
    let notes: Vec<(usize, usize)> = played(&render, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(0, 3_000), (6_000, 9_000), (12_000, 13_000)]);
    assert_eq!(melody(&render), vec![0, 4, 0]);
}

/// A chord struck on a step's frame plays on that step, and a step with no
/// key down plays nothing.
#[test]
fn a_chord_on_a_step_frame_plays_on_that_step() {
    let render = Harness::new(&ARPEGGIATOR)
        .frames(1_000)
        .param(param!(ARPEGGIATOR, "read"), 1.0)
        .transport(TransportSettings::default())
        .bundle_input(input!(ARPEGGIATOR, "pitch"), vec![pitch(2), pitch(5)])
        // Down on the third clock's frame, at 500; the first two find none.
        .bundle_input(input!(ARPEGGIATOR, "gate"), (0..2).map(|_| gate(500, 5_000)).collect())
        .input(input!(ARPEGGIATOR, "clock"), clock())
        .check_block_sizes();
    let notes = played(&render, 1, NOTES);
    assert_eq!(notes[0].start, 500);
    assert_eq!(melody(&render), vec![2, 5, 2]);
}

/// `reset` goes back to the first note of the pattern.
#[test]
fn reset_goes_back_to_the_first_note() {
    let render = three_keys(0.0)
        // Between the fourth and fifth clocks.
        .input(input!(ARPEGGIATOR, "reset"), gate(750, 760))
        .check_block_sizes();
    assert_eq!(melody(&render), vec![0, 4, 7, 0, 0, 4, 7, 0, 4, 7]);
}

/// The velocity of each note is its key's at its rise.
#[test]
fn each_note_keeps_its_keys_velocity() {
    let render = three_keys(0.0)
        .bundle_input(
            input!(ARPEGGIATOR, "velocity"),
            vec![Signal::constant(0.3), Signal::constant(0.6), Signal::constant(0.9)],
        )
        .check_block_sizes();
    let velocities: Vec<f32> = played(&render, 1, NOTES).iter().take(3).map(|n| n.velocity).collect();
    assert_eq!(velocities, vec![0.6, 0.9, 0.3]);
}

/// Releasing the last key ends the note that plays on that frame, in Clock
/// mode before a second clock has come.
#[test]
fn the_last_release_ends_the_note_after_one_clock() {
    let render = Harness::new(&ARPEGGIATOR)
        .frames(1_000)
        .param(param!(ARPEGGIATOR, "read"), 1.0)
        .transport(TransportSettings::default())
        .input(input!(ARPEGGIATOR, "pitch"), pitch(4))
        .input(input!(ARPEGGIATOR, "gate"), gate(0, 180))
        .input(input!(ARPEGGIATOR, "clock"), clock())
        .check_block_sizes();
    let notes: Vec<(usize, usize)> = played(&render, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(100, 180)]);
}

/// With nothing on `phase`, stopping the transport ends the note that plays
/// on the stop frame, though the key stays down.
#[test]
fn a_transport_stop_ends_the_note_under_the_bar_phase() {
    let stop_frame = 1_200;
    let render = Harness::new(&ARPEGGIATOR)
        .frames(4_000)
        .transport(TransportSettings::default())
        .transport_at(
            stop_frame as f64 / 48_000.0,
            TransportSettings {
                running: false,
                ..TransportSettings::default()
            },
        )
        .input(input!(ARPEGGIATOR, "pitch"), pitch(0))
        .input(input!(ARPEGGIATOR, "gate"), gate(0, 20_000))
        .check_block_sizes();
    let notes: Vec<(usize, usize)> = played(&render, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(0, stop_frame)]);
}

/// In Legato on one voice, Gate length 1 ties the steps: the gate stays high
/// and the pitch moves on each step. Retrigger gives each step a one-sample
/// low instead.
#[test]
fn legato_at_full_gate_length_ties_the_steps() {
    let tied = |mode: f32| {
        Harness::new(&ARPEGGIATOR)
            .frames(800)
            .param(param!(ARPEGGIATOR, "read"), 1.0)
            .transport(TransportSettings::default())
            .param(param!(ARPEGGIATOR, "gate_length"), 1.0)
            .param(param!(ARPEGGIATOR, "mode"), mode)
            .bundle_input(input!(ARPEGGIATOR, "pitch"), vec![pitch(0), pitch(4)])
            .bundle_input(input!(ARPEGGIATOR, "gate"), (0..2).map(|_| gate(0, 5_000)).collect())
            .input(input!(ARPEGGIATOR, "clock"), clock())
            .check_block_sizes()
    };
    let legato = tied(2.0);
    let notes: Vec<(usize, usize)> = played(&legato, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(100, 800)]);
    let pitches = legato.voice_output(output!(ARPEGGIATOR, "pitch"), 0, 0);
    assert_eq!((pitches[150] * 120.0).round(), 0.0);
    assert_eq!((pitches[350] * 120.0).round(), 4.0);
    let retrigger = tied(RETRIGGER);
    let notes: Vec<(usize, usize)> = played(&retrigger, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(100, 300), (301, 500), (501, 700), (701, 800)]);
}

/// The first frame enters a step: a note entered past its gate length lasts
/// to the next step, and the next note ends at its gate length.
#[test]
fn a_note_entered_past_its_gate_length_lasts_to_the_next_step() {
    // One cycle per 1,000 frames from 0.7, so the first step boundary is at
    // frame 300.
    let render = Harness::new(&ARPEGGIATOR)
        .frames(1_200)
        .param(param!(ARPEGGIATOR, "division"), 1.0)
        .param(param!(ARPEGGIATOR, "mode"), RETRIGGER)
        .input(
            input!(ARPEGGIATOR, "phase"),
            Signal::from_fn(|f| ((0.7 + f as f64 / 1_000.0) % 1.0) as f32),
        )
        .input(input!(ARPEGGIATOR, "pitch"), pitch(0))
        .input(input!(ARPEGGIATOR, "gate"), gate(0, 5_000))
        .check_block_sizes();
    let notes: Vec<(usize, usize)> = played(&render, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(0, 300), (301, 800)]);
}

/// A note entered exactly at its gate length has reached it, so it ends on
/// the first frame the phase moves; only one entered past it lasts to the
/// next step.
#[test]
fn a_note_entered_at_its_gate_length_ends_when_the_phase_moves() {
    // One cycle per 1,000 frames from 0.5, at the default gate length of 0.5.
    let render = Harness::new(&ARPEGGIATOR)
        .frames(1_200)
        .param(param!(ARPEGGIATOR, "division"), 1.0)
        .param(param!(ARPEGGIATOR, "mode"), RETRIGGER)
        .input(
            input!(ARPEGGIATOR, "phase"),
            Signal::from_fn(|f| ((0.5 + f as f64 / 1_000.0) % 1.0) as f32),
        )
        .input(input!(ARPEGGIATOR, "pitch"), pitch(0))
        .input(input!(ARPEGGIATOR, "gate"), gate(0, 5_000))
        .check_block_sizes();
    let notes: Vec<(usize, usize)> = played(&render, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(0, 1), (500, 1_000)]);
}

/// A note timed by the bar phase ends when `read` turns to Clock, as its
/// phase no longer counts, even before a clock comes.
#[test]
fn a_phase_note_ends_when_read_turns_to_clock() {
    // A sixteenth at the default tempo is 6,000 frames, so the note would
    // end at 3,000 at the default gate length.
    let render = Harness::new(&ARPEGGIATOR)
        .frames(8_000)
        .transport(TransportSettings::default())
        .param_at(
            1_000.0 / f64::from(kudelma_test::DEFAULT_SAMPLE_RATE),
            param!(ARPEGGIATOR, "read"),
            1.0,
        )
        .input(input!(ARPEGGIATOR, "pitch"), pitch(0))
        .input(input!(ARPEGGIATOR, "gate"), gate(0, 20_000))
        .check_block_sizes();
    let notes: Vec<(usize, usize)> = played(&render, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(0, 1_000)]);
}

/// A key pressed between steps waits for the next step.
#[test]
fn a_key_pressed_between_steps_waits_for_the_next_step() {
    let render = Harness::new(&ARPEGGIATOR)
        .frames(800)
        .param(param!(ARPEGGIATOR, "read"), 1.0)
        .transport(TransportSettings::default())
        .input(input!(ARPEGGIATOR, "pitch"), pitch(2))
        .input(input!(ARPEGGIATOR, "gate"), gate(150, 5_000))
        .input(input!(ARPEGGIATOR, "clock"), clock())
        .check_block_sizes();
    assert_eq!(played(&render, 1, NOTES)[0].start, 300);
}

/// Adding a key moves on from where the pattern is, not from its start.
#[test]
fn an_added_key_keeps_the_place_in_the_pattern() {
    let render = Harness::new(&ARPEGGIATOR)
        .frames(1_300)
        .param(param!(ARPEGGIATOR, "read"), 1.0)
        .transport(TransportSettings::default())
        .param(param!(ARPEGGIATOR, "mode"), RETRIGGER)
        .bundle_input(input!(ARPEGGIATOR, "pitch"), vec![pitch(0), pitch(4), pitch(7)])
        // C and E from the start; G joins after the second note.
        .bundle_input(
            input!(ARPEGGIATOR, "gate"),
            vec![gate(0, 5_000), gate(0, 5_000), gate(350, 5_000)],
        )
        .input(input!(ARPEGGIATOR, "clock"), clock())
        .check_block_sizes();
    // Count 0 and 1 play C and E; count 2 of C E G is G, then C, E, G.
    assert_eq!(melody(&render), vec![0, 4, 7, 0, 4, 7]);
}

/// In Clock mode a reset forgets the time between clocks, so the next note
/// lasts its whole step again.
#[test]
fn a_clock_reset_forgets_the_interval() {
    let render = three_keys(0.0)
        .param(param!(ARPEGGIATOR, "gate_length"), 0.25)
        // Between the fourth and fifth clocks.
        .input(input!(ARPEGGIATOR, "reset"), gate(750, 760))
        .check_block_sizes();
    let notes = played(&render, 1, NOTES);
    assert_eq!(notes[3].end - notes[3].start, 50, "{notes:?}");
    // The note at the fifth clock, after the reset, lasts to the sixth.
    assert_eq!((notes[4].start, notes[4].end), (900, 1_100), "{notes:?}");
}

/// `Module::reset` returns the Arpeggiator to its start.
#[test]
fn module_reset_returns_to_the_start() {
    three_keys(4.0).param(param!(ARPEGGIATOR, "seed"), 3.0).check_reset();
}

/// A `reset` while the first note plays gives the next step a new note,
/// though the place goes back to the start: the note at the second clock is
/// C again, and it sounds.
#[test]
fn a_reset_while_a_note_plays_gives_the_next_step_a_new_note() {
    let render = three_keys(0.0)
        .input(input!(ARPEGGIATOR, "reset"), gate(150, 160))
        .check_block_sizes();
    let notes = played(&render, 1, NOTES);
    let second = notes.iter().find(|n| n.start >= 300).expect("a note after the reset");
    assert_eq!(second.start, 301, "{notes:?}");
    assert_eq!((second.pitch * 120.0).round(), 0.0);
    assert!(second.end - second.start > 1, "{notes:?}");
}

/// In Phase mode at gate length 1, a `reset` inside the first note enters a
/// step with a new note, which sounds.
#[test]
fn a_reset_inside_a_full_length_note_plays_a_new_one() {
    let render = Harness::new(&ARPEGGIATOR)
        .frames(5_000)
        .transport(TransportSettings::default())
        .param(param!(ARPEGGIATOR, "gate_length"), 1.0)
        .param(param!(ARPEGGIATOR, "mode"), RETRIGGER)
        .input(input!(ARPEGGIATOR, "pitch"), pitch(0))
        .input(input!(ARPEGGIATOR, "gate"), gate(0, 20_000))
        .input(input!(ARPEGGIATOR, "reset"), gate(3_000, 3_010))
        .check_block_sizes();
    let notes: Vec<(usize, usize)> = played(&render, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(0, 3_000), (3_001, 5_000)]);
}

/// In Clock mode the first note lasts to the second clock, so under Legato
/// it ties into the second note; after a `reset` the same happens again.
#[test]
fn the_first_clock_note_ties_under_legato() {
    let render = Harness::new(&ARPEGGIATOR)
        .frames(1_300)
        .param(param!(ARPEGGIATOR, "read"), 1.0)
        .transport(TransportSettings::default())
        .param(param!(ARPEGGIATOR, "gate_length"), 0.25)
        .bundle_input(input!(ARPEGGIATOR, "pitch"), vec![pitch(0), pitch(4)])
        .bundle_input(input!(ARPEGGIATOR, "gate"), (0..2).map(|_| gate(0, 5_000)).collect())
        .input(input!(ARPEGGIATOR, "clock"), clock())
        // Between the third and fourth clocks.
        .input(input!(ARPEGGIATOR, "reset"), gate(550, 560))
        .check_block_sizes();
    let notes: Vec<(usize, usize)> = played(&render, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    // Clock 1 ties into clock 2's note, which ends at its gate length; clock
    // 3 starts after a gap; after the reset, clock 4 ties into clock 5.
    assert_eq!(
        notes,
        vec![(100, 350), (500, 550), (700, 950), (1_100, 1_150)],
        "{notes:?}"
    );
}

/// In Clock mode with nothing on `phase`, stopping the transport ends the
/// note that plays on the stop frame, and no step plays until it runs again.
#[test]
fn a_transport_stop_holds_back_clock_steps() {
    let stopped = TransportSettings {
        running: false,
        ..TransportSettings::default()
    };
    let render = three_keys(0.0)
        .transport_at(200.0 / 48_000.0, stopped)
        .transport_at(800.0 / 48_000.0, TransportSettings::default())
        .check_block_sizes();
    let notes = played(&render, 1, NOTES);
    assert_eq!((notes[0].start, notes[0].end), (100, 200), "{notes:?}");
    // The clocks at 300, 500, and 700 play nothing but still measure the
    // interval, so the note at 900 ends at gate length 0.5 of 200 frames.
    assert_eq!((notes[1].start, notes[1].end), (900, 1_000), "{notes:?}");
}

/// A note entered inside a step on a phase that runs back counts the part of
/// the step already passed the way the phase moves: from 0.3 down, 0.7 has
/// passed, past the gate length, so the note lasts to the next step.
/// The phase reaches 0 on frame 300 and wraps on 301, the next step.
#[test]
fn a_backward_entry_counts_the_part_passed_the_way_the_phase_moves() {
    let render = Harness::new(&ARPEGGIATOR)
        .frames(1_200)
        .param(param!(ARPEGGIATOR, "division"), 1.0)
        .param(param!(ARPEGGIATOR, "mode"), RETRIGGER)
        .input(
            input!(ARPEGGIATOR, "phase"),
            Signal::from_fn(|f| ((0.3 - f as f64 / 1_000.0).rem_euclid(1.0)) as f32),
        )
        .input(input!(ARPEGGIATOR, "pitch"), pitch(0))
        .input(input!(ARPEGGIATOR, "gate"), gate(0, 5_000))
        .check_block_sizes();
    let notes: Vec<(usize, usize)> = played(&render, 1, NOTES).iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, vec![(0, 301), (302, 801)]);
}

/// With nothing on `phase` and the transport stopped, Phase mode plays no
/// step: not on the first frame, not on a `reset`. Once it runs, the next
/// sixteenth (6,000 frames at 120 beats per minute) plays.
#[test]
fn a_stopped_transport_holds_back_phase_steps() {
    let stopped = TransportSettings {
        running: false,
        ..TransportSettings::default()
    };
    let render = Harness::new(&ARPEGGIATOR)
        .frames(12_000)
        .transport(stopped)
        .input(input!(ARPEGGIATOR, "pitch"), pitch(0))
        .input(input!(ARPEGGIATOR, "gate"), gate(0, 20_000))
        .input(input!(ARPEGGIATOR, "reset"), gate(1_000, 1_010))
        .transport_at(4_000.0 / 48_000.0, TransportSettings::default())
        .check_block_sizes();
    let notes = played(&render, 1, NOTES);
    assert!(!notes.is_empty(), "steps play once the transport runs");
    assert!(notes.iter().all(|note| note.start >= 4_000), "{notes:?}");
}

/// Each octave is a pass of the held set a period higher, so keys more than
/// a period apart play pass by pass: C4 and D5 over two octaves play C4 D5
/// C5 D6 for Up, and that reversed for Down.
#[test]
fn octaves_play_the_held_set_pass_by_pass() {
    for (pattern, expected) in [(0.0, vec![0, 14, 12, 26]), (1.0, vec![26, 12, 14, 0])] {
        let render = Harness::new(&ARPEGGIATOR)
            .frames(900)
            .param(param!(ARPEGGIATOR, "read"), 1.0)
            .transport(TransportSettings::default())
            .param(param!(ARPEGGIATOR, "mode"), RETRIGGER)
            .param(param!(ARPEGGIATOR, "pattern"), pattern)
            .param(param!(ARPEGGIATOR, "octaves"), 2.0)
            .bundle_input(input!(ARPEGGIATOR, "pitch"), vec![pitch(0), pitch(14)])
            .bundle_input(input!(ARPEGGIATOR, "gate"), (0..2).map(|_| gate(0, 5_000)).collect())
            .input(input!(ARPEGGIATOR, "clock"), clock())
            .check_block_sizes();
        assert_eq!(melody(&render), expected, "pattern {pattern}");
    }
}
