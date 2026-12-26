//! Reference renders of the gate set's modules.

use super::*;
use kudelma_core::{input, param};

/// Reference render for `core.gate.shaper`: a gate of 5 ms, 3 ms after each
/// rising edge of a square wave, with a reset part way.
#[test]
fn gate_shaper() {
    Harness::new(&gate::SHAPER)
        .seconds(0.1)
        .param(param!(gate::SHAPER, "length"), 0.005)
        .param(param!(gate::SHAPER, "delay"), 0.003)
        .input(
            input!(gate::SHAPER, "gate"),
            Signal::from_fn(|frame| trigger(frame % 600 < 300)),
        )
        .input(
            input!(gate::SHAPER, "reset"),
            Signal::from_fn(|frame| trigger(frame == 2_700)),
        )
        .check(reference!("gate_shaper"));
}

/// Reference render for `core.gate.euclidean`, driven by a phase: each hit lands on
/// the same sample at every block size (the harness compares them).
#[test]
fn euclid_phase() {
    Harness::new(&gate::EUCLID)
        .seconds(0.1)
        .param(param!(gate::EUCLID, "steps"), 8.0)
        .param(param!(gate::EUCLID, "hits"), 3.0)
        .input(input!(gate::EUCLID, "phase"), Signal::phase(20.0))
        .check(reference!("euclid_phase"));
}

/// Reference render for `core.gate.repeater` in While high mode: a gate
/// held for 30 ms every 60 ms, repeated every 7.3 ms, which is not a whole
/// number of frames, with a reset in the third gate.
#[test]
fn repeater_while_high() {
    let harness = Harness::new(&gate::REPEATER)
        .seconds(0.2)
        .param(param!(gate::REPEATER, "time"), 0.0073)
        .param(param!(gate::REPEATER, "width"), 0.3)
        .input(
            input!(gate::REPEATER, "gate"),
            Signal::from_fn(|frame| trigger(frame % 2_880 < 1_440)),
        )
        .input(
            input!(gate::REPEATER, "reset"),
            Signal::from_fn(|frame| trigger(frame == 6_500)),
        );
    harness.check_reset();
    assert!(harness.check_copy_state(1_000));
    harness.check(reference!("repeater_while_high"));
}

/// Reference render for `core.gate.repeater` in Burst mode, in notes: a
/// burst of 5 sixteenths at 300 BPM from a trigger every 0.25 s, so a new
/// trigger cuts each burst short.
#[test]
fn repeater_burst() {
    let harness = Harness::new(&gate::REPEATER)
        .seconds(0.6)
        .sample_rate(16_000.0)
        .transport(TransportSettings {
            tempo: 300.0,
            ..TransportSettings::default()
        })
        .param(param!(gate::REPEATER, "mode"), 1.0)
        .param(param!(gate::REPEATER, "time_mode"), 1.0)
        .param(param!(gate::REPEATER, "count"), 5.0)
        .input(
            input!(gate::REPEATER, "gate"),
            Signal::from_fn(|frame| trigger(frame % 4_000 < 10)),
        );
    harness.check_reset();
    assert!(harness.check_copy_state(3_000));
    harness.check(reference!("repeater_burst"));
}

/// Reference render for `core.gate.repeater` in Fit: 5 even repeats in each
/// gap of a gate that goes from every 3,000 frames to every 2,000.
#[test]
fn repeater_fit() {
    let harness = Harness::new(&gate::REPEATER)
        .seconds(0.6)
        .sample_rate(16_000.0)
        .param(param!(gate::REPEATER, "mode"), 1.0)
        .param(param!(gate::REPEATER, "time_mode"), 2.0)
        .param(param!(gate::REPEATER, "count"), 5.0)
        .input(
            input!(gate::REPEATER, "gate"),
            Signal::from_fn(|frame| trigger(frame % if frame < 6_000 { 3_000 } else { 2_000 } < 10)),
        );
    harness.check_reset();
    assert!(harness.check_copy_state(4_000));
    harness.check(reference!("repeater_fit"));
}

/// Reference render for `core.seq.growing-pattern`, driven by a phase: rule 30 on
/// 8 steps, half-length gates, over six rows, so each new row lands on the
/// same sample at every block size.
#[test]
fn automaton_phase() {
    let harness = Harness::new(&gate::AUTOMATON)
        .seconds(0.3)
        .param(param!(gate::AUTOMATON, "steps"), 8.0)
        .param(param!(gate::AUTOMATON, "rule"), 30.0)
        .param(param!(gate::AUTOMATON, "length"), 0.5)
        .input(input!(gate::AUTOMATON, "phase"), Signal::phase(20.0));
    harness.check_reset();
    assert!(harness.check_copy_state(5_000));
    harness.check(reference!("automaton_phase"));
}

/// Reference render for `core.seq.growing-pattern` in Clock mode from a random
/// start row: rule 110 on 12 steps, a clock every 240 frames, and a reset in
/// the fourth row.
#[test]
fn automaton_clock_random() {
    let harness = Harness::new(&gate::AUTOMATON)
        .seconds(0.3)
        .param(param!(gate::AUTOMATON, "source"), 1.0)
        .param(param!(gate::AUTOMATON, "steps"), 12.0)
        .param(param!(gate::AUTOMATON, "rule"), 110.0)
        .param(param!(gate::AUTOMATON, "start"), 1.0)
        .param(param!(gate::AUTOMATON, "seed"), 7.0)
        .input(
            input!(gate::AUTOMATON, "clock"),
            Signal::from_fn(|frame| trigger(frame % 240 < 120)),
        )
        .input(
            input!(gate::AUTOMATON, "reset"),
            Signal::from_fn(|frame| trigger(frame == 9_000)),
        );
    harness.check_reset();
    assert!(harness.check_copy_state(3_000));
    harness.check(reference!("automaton_clock_random"));
}

/// The line the Melody Chain reference learns, in semitones: one note every 500
/// frames.
const MARKOV_LINE: [i32; 8] = [0, 2, 4, 7, 4, 2, 0, 5];

/// Reference render for `core.seq.melody-chain`, learning while it plays: a line
/// of eight notes on `pitch` and `played`, and 8 steps on a 20 Hz phase,
/// so each pick lands on the same sample at every block size.
#[test]
fn markov_learning() {
    let harness = Harness::new(&gate::MARKOV)
        .seconds(0.4)
        .param(param!(gate::MARKOV, "learn"), 1.0)
        .param(param!(gate::MARKOV, "seed"), 7.0)
        .input(input!(gate::MARKOV, "phase"), Signal::phase(20.0))
        .input(
            input!(gate::MARKOV, "pitch"),
            Signal::from_fn(|frame| MARKOV_LINE[frame / 500 % MARKOV_LINE.len()] as f32 * 0.1 / 12.0),
        )
        .input(
            input!(gate::MARKOV, "played"),
            Signal::from_fn(|frame| trigger(frame % 500 < 250)),
        );
    harness.check_reset();
    assert!(harness.check_copy_state(9_000));
    harness.check(reference!("markov_learning"));
}
