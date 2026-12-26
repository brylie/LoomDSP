//! Chord Parts' outputs, checked at block sizes 1, 77, and 512 with the
//! harness's bundle inputs (`docs/design/polyphony.md`, Chord Parts). Every
//! expected value is worked out by hand from the rules.

use kudelma_core::{OutputKey, input, output};
use kudelma_modules::voice::PARTS;
use kudelma_test::{Harness, Signal};

/// Frames in each render.
const FRAMES: usize = 1_024;

/// The parts' pitch outputs, Bass first.
const PITCHES: [OutputKey; 4] = [
    output!(PARTS, "bass"),
    output!(PARTS, "part2"),
    output!(PARTS, "part3"),
    output!(PARTS, "part4"),
];

/// The parts' gate outputs, Bass first.
const GATES: [OutputKey; 4] = [
    output!(PARTS, "bass_gate"),
    output!(PARTS, "part2_gate"),
    output!(PARTS, "part3_gate"),
    output!(PARTS, "part4_gate"),
];

/// The pitch of `semitones` above middle C, C4.
fn at(semitones: i32) -> f32 {
    semitones as f32 / 120.0
}

/// A bundle of steady pitches, one a voice.
fn steady(pitches: &[f32]) -> Vec<Signal> {
    pitches.iter().map(|&pitch| Signal::constant(pitch)).collect()
}

/// Checks that every frame of `out` from `from` to `to` is `value`.
fn holds(out: &[f32], (from, to): (usize, usize), value: f32, what: &str) {
    for (frame, &got) in out.iter().enumerate().take(to).skip(from) {
        assert_eq!(got.to_bits(), value.to_bits(), "{what} at frame {frame}");
    }
}

/// C4, E4, G4 and Bb4 on voices 4, 2, 1 and 3 come out from the bass up:
/// C4 on Bass and Bb4 on Part 4, each with its gate high.
#[test]
fn the_notes_come_out_from_the_bass_up() {
    let render = Harness::new(&PARTS)
        .frames(FRAMES)
        .bundle_input(input!(PARTS, "pitch"), steady(&[at(7), at(4), at(10), at(0)]))
        .check_block_sizes();
    for (part, semitones) in [0, 4, 7, 10].into_iter().enumerate() {
        holds(
            render.output(PITCHES[part]),
            (0, FRAMES),
            at(semitones),
            PITCHES[part].name(),
        );
        holds(render.output(GATES[part]), (0, FRAMES), 1.0, GATES[part].name());
    }
}

/// A voice whose gate is 0 is left out, and the parts above it move down:
/// with E4's gate low, G4 is Part 2, Bb4 is Part 3, and Part 4 has no note.
#[test]
fn a_voice_with_its_gate_low_is_left_out() {
    let render = Harness::new(&PARTS)
        .frames(FRAMES)
        .bundle_input(input!(PARTS, "pitch"), steady(&[at(0), at(4), at(7), at(10)]))
        .bundle_input(input!(PARTS, "gate"), steady(&[1.0, 0.0, 1.0, 1.0]))
        .check_block_sizes();
    for (part, semitones) in [0, 7, 10].into_iter().enumerate() {
        holds(
            render.output(PITCHES[part]),
            (0, FRAMES),
            at(semitones),
            PITCHES[part].name(),
        );
        holds(render.output(GATES[part]), (0, FRAMES), 1.0, GATES[part].name());
    }
    holds(render.output(GATES[3]), (0, FRAMES), 0.0, "part4_gate");
}

/// A part that loses its note keeps its last pitch, with its gate at 0.
/// Bb4's gate falls at frame 500, so Part 4 holds Bb4 with a gate of 0.
#[test]
fn a_part_with_no_note_keeps_its_last_pitch() {
    let falls = Signal::from_fn(|frame| if frame < 500 { 1.0 } else { 0.0 });
    let gates = vec![
        Signal::constant(1.0),
        Signal::constant(1.0),
        Signal::constant(1.0),
        falls,
    ];
    let render = Harness::new(&PARTS)
        .frames(FRAMES)
        .bundle_input(input!(PARTS, "pitch"), steady(&[at(0), at(4), at(7), at(10)]))
        .bundle_input(input!(PARTS, "gate"), gates)
        .check_block_sizes();
    let part4 = render.output(PITCHES[3]);
    holds(part4, (0, FRAMES), at(10), "part4");
    holds(render.output(GATES[3]), (0, 500), 1.0, "part4_gate");
    holds(render.output(GATES[3]), (500, FRAMES), 0.0, "part4_gate");
}

/// Equal pitches keep their voice order. Voices 1 and 2 both hold C4, with
/// gates of 0.5 and 0.8: the bass takes voice 1's gate, Part 2 voice 2's.
#[test]
fn equal_pitches_keep_their_voice_order() {
    let render = Harness::new(&PARTS)
        .frames(FRAMES)
        .bundle_input(input!(PARTS, "pitch"), steady(&[at(0), at(0), at(7)]))
        .bundle_input(input!(PARTS, "gate"), steady(&[0.5, 0.8, 1.0]))
        .check_block_sizes();
    holds(render.output(GATES[0]), (0, FRAMES), 0.5, "bass_gate");
    holds(render.output(GATES[1]), (0, FRAMES), 0.8, "part2_gate");
    holds(render.output(PITCHES[2]), (0, FRAMES), at(7), "part3");
}

/// A note that crosses another moves its part on that frame. Voice 1 rises
/// from C4 to A4 at frame 300, past voice 2's E4: the bass becomes E4 on
/// frame 300, and Part 2 A4.
#[test]
fn a_note_that_changes_rank_moves_on_its_frame() {
    let rises = Signal::from_fn(|frame| if frame < 300 { at(0) } else { at(9) });
    let render = Harness::new(&PARTS)
        .frames(FRAMES)
        .bundle_input(input!(PARTS, "pitch"), vec![rises, Signal::constant(at(4))])
        .check_block_sizes();
    let bass = render.output(PITCHES[0]);
    let part2 = render.output(PITCHES[1]);
    holds(bass, (0, 300), at(0), "bass");
    holds(bass, (300, FRAMES), at(4), "bass");
    holds(part2, (0, 300), at(4), "part2");
    holds(part2, (300, FRAMES), at(9), "part2");
}

/// More notes than parts: the lowest four are given out. Of six notes, the
/// top two (A4 and B4) reach no part.
#[test]
fn the_lowest_four_of_a_big_chord_are_given_out() {
    let render = Harness::new(&PARTS)
        .frames(FRAMES)
        .bundle_input(
            input!(PARTS, "pitch"),
            steady(&[at(11), at(2), at(9), at(0), at(7), at(4)]),
        )
        .check_block_sizes();
    for (part, semitones) in [0, 2, 4, 7].into_iter().enumerate() {
        holds(
            render.output(PITCHES[part]),
            (0, FRAMES),
            at(semitones),
            PITCHES[part].name(),
        );
    }
}

/// With nothing patched, `pitch` is one voice at its default, 0, and `gate`
/// is 1: the bass is middle C with its gate high, and the other parts hold
/// the start pitch, 0, with their gates at 0.
#[test]
fn an_unpatched_module_gives_one_note() {
    let render = Harness::new(&PARTS).frames(FRAMES).check_block_sizes();
    holds(render.output(PITCHES[0]), (0, FRAMES), 0.0, "bass");
    holds(render.output(GATES[0]), (0, FRAMES), 1.0, "bass_gate");
    for part in 1..4 {
        holds(render.output(PITCHES[part]), (0, FRAMES), 0.0, PITCHES[part].name());
        holds(render.output(GATES[part]), (0, FRAMES), 0.0, GATES[part].name());
    }
}

/// A NaN pitch is no note, so the notes above it move down a part.
#[test]
fn a_nan_pitch_is_no_note() {
    let render = Harness::new(&PARTS)
        .frames(FRAMES)
        .bundle_input(input!(PARTS, "pitch"), steady(&[f32::NAN, at(4), at(7)]))
        .check_block_sizes();
    holds(render.output(PITCHES[0]), (0, FRAMES), at(4), "bass");
    holds(render.output(PITCHES[1]), (0, FRAMES), at(7), "part2");
    holds(render.output(GATES[2]), (0, FRAMES), 0.0, "part3_gate");
}
