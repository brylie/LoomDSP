//! Gate inputs switch with hysteresis: high above 0.2, low below 0.1
//! (ADR-0068). A slow, rippling source switches once per cycle, a 5 V gate
//! (0.5) is high. `modulation.rs` checks that an on and off parameter keeps
//! its 0.5 midpoint.

use kudelma_core::signal::EdgeDetector;
use kudelma_core::{input, output, param};
use kudelma_modules::env::ENVELOPE;
use kudelma_modules::logic::LOGIC;
use kudelma_modules::voice::MERGE;
use kudelma_test::{Harness, Signal};

/// Frames in each render: one second, two cycles of [`rippling_lfo`].
const FRAMES: usize = 48_000;

/// A slow unipolar LFO from about 0 to 0.3 at 2 Hz, with a 500 Hz ripple
/// of 0.03 on it, so it crosses 0.2 and 0.1 many times on each slope. With
/// one threshold it would chatter; with two it switches once each way.
fn rippling_lfo() -> Signal {
    Signal::from_fn(|frame| {
        let t = frame as f64 / 48_000.0;
        let slow = 0.15 - 0.15 * (std::f64::consts::TAU * 2.0 * t).cos();
        let ripple = 0.03 * (std::f64::consts::TAU * 500.0 * t).sin();
        (slow + ripple) as f32
    })
}

/// The frames where a module's own 0 or 1 output rises.
fn rises(output: &[f32]) -> Vec<usize> {
    let mut edge = EdgeDetector::new();
    (0..output.len()).filter(|&i| edge.rising(output[i])).collect()
}

/// The number of times an envelope's output starts to rise again after it
/// did not: one for each attack.
fn attacks(output: &[f32]) -> usize {
    let mut count = 0;
    let mut rising = false;
    for pair in output.windows(2) {
        let up = pair[1] > pair[0];
        if up && !rising {
            count += 1;
        }
        rising = up;
    }
    count
}

/// The rippling LFO into Logic's And, at block sizes 1, 77, and 512, rises
/// once per cycle.
#[test]
fn a_rippling_lfo_opens_logic_once_per_cycle() {
    let render = Harness::new(&LOGIC)
        .frames(FRAMES)
        .input(input!(LOGIC, "in1"), rippling_lfo())
        .check_block_sizes();
    assert_eq!(rises(render.output(output!(LOGIC, "out"))).len(), 2);
}

/// The rippling LFO into the Envelope's gate starts one attack per cycle.
#[test]
fn a_rippling_lfo_starts_the_envelope_once_per_cycle() {
    let render = Harness::new(&ENVELOPE)
        .frames(FRAMES)
        .param(param!(ENVELOPE, "attack"), 0.01)
        .input(input!(ENVELOPE, "gate"), rippling_lfo())
        .check_block_sizes();
    assert_eq!(attacks(render.output(output!(ENVELOPE, "out"))), 2);
}

/// Voice merge in Last mode: voice 0 is held, and voice 1 takes the
/// rippling LFO. Each rise of voice 1 selects it, and each fall hands back
/// to voice 0, so the output moves to voice 1 once per cycle.
#[test]
fn a_rippling_lfo_selects_a_merge_voice_once_per_cycle() {
    let render = Harness::new(&MERGE)
        .frames(FRAMES)
        .param(param!(MERGE, "mode"), 2.0)
        .bundle_input(input!(MERGE, "in"), vec![Signal::constant(0.0), Signal::constant(1.0)])
        .bundle_input(input!(MERGE, "gate"), vec![Signal::constant(1.0), rippling_lfo()])
        .check_block_sizes();
    assert_eq!(rises(render.output(output!(MERGE, "out"))).len(), 2);
}

/// A 5 V gate, 0.5, opens the Envelope: its output leaves zero.
#[test]
fn a_half_scale_gate_opens_the_envelope() {
    let render = Harness::new(&ENVELOPE)
        .frames(4_800)
        .input(input!(ENVELOPE, "gate"), Signal::constant(0.5))
        .check_block_sizes();
    assert!(render.output(output!(ENVELOPE, "out"))[4_799] > 0.0);
}
