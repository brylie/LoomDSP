//! Note repeat acceptance checks (#997). Spec: `docs/design/note-effects.md`,
//! Note repeat. Every harness test runs at block sizes 1, 77, and 512.

use crate::common::{NoteOutputs, note_outputs, played};
use kudelma_core::scale::{Scale, ScaleSet, Tuning};
use kudelma_core::{ScaleTables, TransportSettings, input, output, param};
use kudelma_modules::note::REPEAT;
use kudelma_test::{Harness, Render, Signal};

/// The note outputs of the module under test.
const NOTES: NoteOutputs = note_outputs!(REPEAT);

/// A gate high from `on` up to, not including, `off`.
fn gate(on: usize, off: usize) -> Signal {
    Signal::from_fn(move |f| if (on..off).contains(&f) { 1.0 } else { 0.0 })
}

/// One key, E above middle C at velocity 0.8, held from frame 100 to `off`,
/// with a gap of 0.01 s (480 frames).
fn one_key(pattern: f32, off: usize) -> Harness {
    Harness::new(&REPEAT)
        .frames(6_000)
        .param(param!(REPEAT, "pattern"), pattern)
        .param(param!(REPEAT, "time"), 0.01)
        .input(input!(REPEAT, "pitch"), Signal::constant(4.0 / 120.0))
        .input(input!(REPEAT, "velocity"), Signal::constant(0.8))
        .input(input!(REPEAT, "gate"), gate(100, off))
}

/// The notes played, as (start, end, semitones, velocity).
fn notes(render: &Render) -> Vec<(usize, usize, i32, f32)> {
    played(render, 8, NOTES)
        .iter()
        .map(|n| (n.start, n.end, (n.pitch * 120.0).round() as i32, n.velocity))
        .collect()
}

/// Echo plays the note, then Repeats copies a gap apart, each lasting Gate
/// length of a gap, each softer by Velocity.
#[test]
fn echo_repeats_a_note_with_fading_copies() {
    let render = one_key(0.0, 300)
        .param(param!(REPEAT, "repeats"), 3.0)
        .check_block_sizes();
    let played = notes(&render);
    assert_eq!(played.len(), 4, "{played:?}");
    assert_eq!(played[0], (100, 300, 4, 0.8));
    for (copy, &(start, end, semitones, velocity)) in played.iter().enumerate().skip(1) {
        assert_eq!((start, end, semitones), (100 + 480 * copy, 340 + 480 * copy, 4));
        assert!((velocity - 0.8 * 0.7f32.powi(copy as i32)).abs() < 1e-6, "{velocity}");
    }
}

/// Bounce's gaps shrink by Ratio: 480, 240, 120 frames at a ratio of 0.5.
#[test]
fn bounce_shrinks_each_gap_by_the_ratio() {
    let render = one_key(2.0, 150)
        .param(param!(REPEAT, "repeats"), 3.0)
        .param(param!(REPEAT, "ratio"), 0.5)
        .param(param!(REPEAT, "gate_length"), 0.05)
        .check_block_sizes();
    let starts: Vec<usize> = notes(&render).iter().map(|n| n.0).collect();
    assert_eq!(starts, vec![100, 580, 820, 940]);
}

/// Roll repeats at full velocity while the key is down, the input note
/// itself lasting only a copy's length; releasing the key ends the roll,
/// and a copy that has started still lasts its length.
#[test]
fn roll_repeats_while_the_key_is_down() {
    let render = one_key(1.0, 2_100).check_block_sizes();
    let played = notes(&render);
    // Starts at 100, 580, 1,060, 1,540, 2,020; none after the release.
    let starts: Vec<usize> = played.iter().map(|n| n.0).collect();
    assert_eq!(starts, vec![100, 580, 1_060, 1_540, 2_020]);
    // A copy that has started keeps its length past the release.
    assert!(played.iter().all(|n| n.1 - n.0 == 240), "{played:?}");
    assert!(played.iter().all(|n| n.3 == 0.8), "{played:?}");
}

/// A key released before its Roll input note's end takes that end out of
/// the waiting list. Sixteen strikes of a 16-key chord on a two-second Roll
/// at full gate length would otherwise fill the list with ends, and the copies
/// of a later Echo note would be dropped.
#[test]
fn a_released_roll_note_frees_its_place_in_the_list() {
    let strikes = |voice: usize| {
        Signal::from_fn(move |f| {
            // Sixteen strikes 10 frames apart, then voice 0 alone at 400.
            let struck = (f / 10 < 16 && f % 10 < 5) || (voice == 0 && (400..410).contains(&f));
            if struck { 1.0 } else { 0.0 }
        })
    };
    let seconds = |frame: f64| frame / f64::from(kudelma_test::DEFAULT_SAMPLE_RATE);
    let render = Harness::new(&REPEAT)
        .frames(1_200)
        .param(param!(REPEAT, "pattern"), 1.0)
        .param(param!(REPEAT, "time"), 2.0)
        .param(param!(REPEAT, "gate_length"), 1.0)
        .param_at(seconds(300.0), param!(REPEAT, "pattern"), 0.0)
        .param_at(seconds(300.0), param!(REPEAT, "time"), 0.01)
        .bundle_input(
            input!(REPEAT, "pitch"),
            (0..16).map(|v| Signal::constant(v as f32 / 120.0)).collect(),
        )
        .bundle_input(input!(REPEAT, "gate"), (0..16).map(strikes).collect())
        .check_block_sizes();
    let starts: Vec<usize> = notes(&render).iter().map(|n| n.0).collect();
    assert!(starts.contains(&880), "the first Echo copy plays: {starts:?}");
}

/// Scale steps move each copy along the scale: in C major, 1 step per copy
/// from E gives F, G, A.
#[test]
fn scale_steps_climb_the_scale_copy_by_copy() {
    let tables = ScaleTables {
        tuning: Tuning::EQUAL_12,
        scales: ScaleSet::new(&[Scale::from_classes(0, &[0, 2, 4, 5, 7, 9, 11])]).unwrap(),
    };
    let render = one_key(0.0, 300)
        .param(param!(REPEAT, "repeats"), 3.0)
        .param(param!(REPEAT, "scale_steps"), 1.0)
        .scale_tables(tables)
        .check_block_sizes();
    let pitches: Vec<i32> = notes(&render).iter().map(|n| n.2).collect();
    assert_eq!(pitches, vec![4, 5, 7, 9]);
}

/// Notes sets the gap at the tempo: 1/32 at 120 beats per minute is
/// 0.0625 s, 3,000 frames.
#[test]
fn notes_sets_the_gap_at_the_tempo() {
    let render = one_key(0.0, 300)
        .frames(8_000)
        .transport(TransportSettings::default())
        .param(param!(REPEAT, "time_mode"), 1.0)
        .param(param!(REPEAT, "note"), 21.0)
        .param(param!(REPEAT, "repeats"), 2.0)
        .check_block_sizes();
    let starts: Vec<usize> = notes(&render).iter().map(|n| n.0).collect();
    assert_eq!(starts, vec![100, 3_100, 6_100]);
}

/// The copies are decided on the rise: a change to Repeats after it reaches
/// only the next note.
#[test]
fn a_note_keeps_its_settings() {
    let render = Harness::new(&REPEAT)
        .frames(6_000)
        .param(param!(REPEAT, "time"), 0.01)
        .param(param!(REPEAT, "repeats"), 2.0)
        .param_at(0.01, param!(REPEAT, "repeats"), 1.0)
        .input(
            input!(REPEAT, "gate"),
            Signal::from_fn(|f| {
                if (100..200).contains(&f) || (3_000..3_100).contains(&f) {
                    1.0
                } else {
                    0.0
                }
            }),
        )
        .check_block_sizes();
    assert_eq!(notes(&render).len(), 3 + 2);
}

/// Every Bounce copy lasts Gate length of the first gap, however short its
/// own gap.
#[test]
fn bounce_copies_last_gate_length_of_the_first_gap() {
    let render = one_key(2.0, 150)
        .param(param!(REPEAT, "repeats"), 3.0)
        .param(param!(REPEAT, "ratio"), 0.5)
        .check_block_sizes();
    let lengths: Vec<usize> = notes(&render).iter().skip(1).map(|n| n.1 - n.0).collect();
    // Gate length 0.5 of 480 frames; the third copy's own gap is 120.
    assert_eq!(lengths, vec![240, 240, 240]);
}

/// A copy keeps the pressure and timbre its input note had at its rise,
/// though the input moves on (rule 6).
#[test]
fn a_copy_keeps_the_pressure_and_timbre_of_the_rise() {
    let ramp = || Signal::from_fn(|f| f as f32 / 6_000.0);
    let render = one_key(0.0, 300)
        .param(param!(REPEAT, "repeats"), 1.0)
        .input(input!(REPEAT, "pressure"), ramp())
        .input(input!(REPEAT, "timbre"), ramp())
        .check_block_sizes();
    let copy = played(&render, 8, NOTES)[1];
    for output in [output!(REPEAT, "pressure"), output!(REPEAT, "timbre")] {
        let values = render.voice_output(output, copy.voice, 0);
        assert!(
            values[copy.start..copy.end].iter().all(|&v| v == 100.0 / 6_000.0),
            "{output}"
        );
    }
}

/// `Module::reset` returns Note repeat to its start, with copies waiting.
#[test]
fn module_reset_returns_to_the_start() {
    one_key(0.0, 300).check_reset();
}

/// A copy steals a voice by the polyphony rules: on one voice in Retrigger
/// the first copy takes the input note's voice while its key is still down. The low
/// sample is on the copy's start frame, and it rises on the next (polyphony,
/// rule 21). When the copy ends, the voice goes back to the held input note
/// with no new rise, as one voice does on a release.
#[test]
fn a_copy_steals_with_a_one_sample_low() {
    let render = one_key(0.0, 2_000)
        .param(param!(REPEAT, "voices"), 1.0)
        .param(param!(REPEAT, "mode"), 3.0)
        .param(param!(REPEAT, "repeats"), 1.0)
        .check_block_sizes();
    let played = played(&render, 1, NOTES);
    let spans: Vec<(usize, usize)> = played.iter().map(|n| (n.start, n.end)).collect();
    assert_eq!(spans, vec![(100, 580), (581, 2_000)], "{played:?}");
    let velocity = render.voice_output(output!(REPEAT, "velocity"), 0, 0);
    assert_eq!((velocity[600], velocity[900]), (0.56, 0.8));
}
