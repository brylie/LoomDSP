//! Tests for the Simple Delay's time as a note at the tempo (delay.md, rules
//! 13 to 15).

use super::*;
use kudelma_core::testing::run_with_transport;
use kudelma_core::{TransportInfo, TransportSettings};

/// The sample rate of these tests.
const RATE: f32 = 48_000.0;

/// The parameter value of the note length named `name`.
fn note(name: &str) -> f32 {
    NOTE_LENGTHS.iter().position(|n| *n == name).expect("a note length") as f32
}

/// A Simple Delay in Notes at `name`, settled.
fn in_notes(name: &str) -> Box<dyn Module> {
    let mut m = make_delay(RATE, 0.2);
    m.set_param(Delay::TIME_MODE, 1.0);
    m.set_param(Delay::NOTE, note(name));
    m.reset();
    m
}

/// Plays `input` with `time_in` on the Time input, at `bpm`, in blocks of
/// `block`, and gives the output. The transport is stopped unless `runs`.
fn play(module: &mut dyn Module, input: &[f32], time_in: f32, bpm: f64, block: usize, runs: bool) -> Vec<f32> {
    let mut out = vec![0.0; input.len()];
    for (input, out) in input.chunks(block).zip(out.chunks_mut(block)) {
        let transport = TransportInfo::new(
            RATE,
            TransportSettings {
                tempo: bpm,
                running: runs,
                ..TransportSettings::default()
            },
            0.0,
        );
        let time = vec![time_in; input.len()];
        run_with_transport(module, RATE, transport, &[input, &time], &[true, true], &mut [out], &[]);
    }
    out
}

/// The time `module` shows.
fn shown(module: &dyn Module) -> f32 {
    let mut values = [0.0; 1];
    module.displays(&mut values);
    values[0]
}

/// At 120 BPM a 1/8 dotted is 375 ms and a 1/4 triplet is 333 ms, from the
/// first frame after a reset, whether or not the transport runs: an impulse
/// at frame 0 comes back that much later, and nothing before it.
#[test]
fn a_note_is_its_length_at_the_tempo() {
    for (name, frames) in [("1/8 dotted", 18_000), ("1/4 triplet", 16_000)] {
        for runs in [true, false] {
            let mut m = in_notes(name);
            let mut impulse = vec![0.0; 20_000];
            impulse[0] = 1.0;
            let out = play(m.as_mut(), &impulse, 0.0, 120.0, 512, runs);
            assert!((out[frames] - 1.0).abs() < 1e-2, "{name}: {}", out[frames]);
            assert!(out[..frames - 3].iter().all(|&x| x == 0.0), "{name}: early");
            let seconds = frames as f32 / RATE;
            assert!(
                (shown(m.as_ref()) - seconds).abs() < 1e-6,
                "{name}: {}",
                shown(m.as_ref())
            );
        }
    }
}

/// A bar at 40 BPM is 6 s, more than the line keeps, so it is held at 2 s,
/// and `time_now` says 2. The Time input still adds seconds, to the held
/// time (rules 13 and 15).
#[test]
fn a_long_note_is_held_at_two_seconds() {
    let silence = [0.0; 64];
    let mut m = in_notes("1 bar");
    let _ = play(m.as_mut(), &silence, 0.0, 40.0, 64, true);
    assert_eq!(shown(m.as_ref()), 2.0);
    let _ = play(m.as_mut(), &silence, -0.5, 40.0, 64, true);
    assert_eq!(shown(m.as_ref()), 1.5);
    let mut m = in_notes("1/8 dotted");
    let _ = play(m.as_mut(), &silence, 0.125, 120.0, 64, true);
    assert_eq!(shown(m.as_ref()), 0.5, "375 ms and 125 ms");
}

/// A change of tempo, note, or mode moves the time exactly as the same turn
/// of the Time knob does, so it makes no larger step than that turn: each
/// output is the turn's, bit for bit (rule 14).
#[test]
fn a_change_in_notes_is_a_turn_of_the_knob() {
    let noise = white_noise(48_000);
    let (before, after) = noise.split_at(24_000);
    // The knob turned from 375 ms to 250 ms.
    let mut knob = make_delay(RATE, 0.375);
    let mut turned = play(knob.as_mut(), before, 0.0, 120.0, 512, true);
    knob.set_param(Delay::TIME, 0.25);
    turned.extend(play(knob.as_mut(), after, 0.0, 120.0, 512, true));

    // The tempo from 120 to 180: a dotted eighth goes to 250 ms.
    let mut m = in_notes("1/8 dotted");
    let mut out = play(m.as_mut(), before, 0.0, 120.0, 512, true);
    out.extend(play(m.as_mut(), after, 0.0, 180.0, 512, true));
    assert_eq!(out, turned, "a tempo change");

    // The note from a dotted eighth to an eighth.
    let mut m = in_notes("1/8 dotted");
    let mut out = play(m.as_mut(), before, 0.0, 120.0, 512, true);
    m.set_param(Delay::NOTE, note("1/8"));
    out.extend(play(m.as_mut(), after, 0.0, 120.0, 512, true));
    assert_eq!(out, turned, "a new note");

    // The mode from Notes to a knob at 250 ms, and from a knob at 375 ms to
    // an eighth.
    let mut m = in_notes("1/8 dotted");
    m.set_param(Delay::TIME, 0.25);
    let mut out = play(m.as_mut(), before, 0.0, 120.0, 512, true);
    m.set_param(Delay::TIME_MODE, 0.0);
    out.extend(play(m.as_mut(), after, 0.0, 120.0, 512, true));
    assert_eq!(out, turned, "to Seconds");
    let mut m = make_delay(RATE, 0.375);
    m.set_param(Delay::NOTE, note("1/8"));
    let mut out = play(m.as_mut(), before, 0.0, 120.0, 512, true);
    m.set_param(Delay::TIME_MODE, 1.0);
    out.extend(play(m.as_mut(), after, 0.0, 120.0, 512, true));
    assert_eq!(out, turned, "to Notes");
}

/// The output in Notes, through a tempo change, is the same in blocks of 1,
/// 77, and 512 frames.
#[test]
fn notes_play_the_same_at_every_block_size() {
    let noise = white_noise(40_000);
    let (before, after) = noise.split_at(20_000);
    let played = |block| {
        let mut m = in_notes("1/16 triplet");
        let mut out = play(m.as_mut(), before, 0.001, 97.0, block, true);
        out.extend(play(m.as_mut(), after, 0.001, 131.0, block, true));
        out
    };
    let whole = played(512);
    assert!(whole.iter().any(|&x| x != 0.0));
    for block in [1, 77] {
        assert_eq!(played(block), whole, "blocks of {block}");
    }
}

/// A copy taken while a new note's time still glides plays on as the
/// original (ADR-0022), and the Time knob reports no glide of its own in
/// Notes.
#[test]
fn a_copy_in_notes_plays_as_the_original() {
    let noise = white_noise(30_000);
    let (before, after) = noise.split_at(20_000);
    let mut m = in_notes("1/8");
    let _ = play(m.as_mut(), before, 0.0, 120.0, 512, true);
    m.set_param(Delay::NOTE, note("1/16"));
    let _ = play(m.as_mut(), &before[..100], 0.0, 120.0, 100, true);
    assert_eq!(m.param_glide(Delay::TIME), None);
    let mut copy = make_delay(RATE, 0.2);
    assert!(copy.copy_state_from(m.as_ref()));
    let out = play(m.as_mut(), after, 0.0, 120.0, 512, true);
    assert_eq!(play(copy.as_mut(), after, 0.0, 120.0, 512, true), out);
}

/// A knob turned while Notes plays, then a change to Seconds and a reset
/// before any frame, starts at the knob's time with no glide, as a new
/// instance with that knob does.
#[test]
fn a_reset_after_a_mode_change_starts_at_the_knob() {
    let noise = white_noise(20_000);
    let mut fresh = make_delay(RATE, 0.05);
    let expected = play(fresh.as_mut(), &noise, 0.0, 120.0, 512, true);
    let mut m = in_notes("1/8 dotted");
    m.set_param(Delay::TIME, 0.05);
    m.set_param(Delay::TIME_MODE, 0.0);
    m.reset();
    assert_eq!(shown(m.as_ref()), shown(make_delay(RATE, 0.05).as_ref()));
    assert_eq!(play(m.as_mut(), &noise, 0.0, 120.0, 512, true), expected);
}
