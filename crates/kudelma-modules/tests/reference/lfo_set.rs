//! Reference renders of the lfo set's modules.

use super::*;
use kudelma_core::{input, output, param};

/// Reference render for `core.mod.lfo`: a free triangle at 40 Hz.
#[test]
fn lfo_free() {
    Harness::new(&lfo::LFO)
        .seconds(0.05)
        .param(param!(lfo::LFO, "rate"), 40.0)
        .param(param!(lfo::LFO, "shape"), 1.0)
        .reference_outputs(&[
            output!(lfo::LFO, "out"),
            output!(lfo::LFO, "out90"),
            output!(lfo::LFO, "phase"),
        ])
        .check(reference!("lfo_free"));
}

/// Reference render for `core.mod.lfo`: a free sine at 40 Hz turned upside
/// down at half size and lifted, Amount −0.5 and Offset 0.5, so the wave
/// outputs run from 0 to 1 and the phase output is unchanged.
#[test]
fn lfo_amount_offset() {
    Harness::new(&lfo::LFO)
        .seconds(0.05)
        .param(param!(lfo::LFO, "rate"), 40.0)
        .param(param!(lfo::LFO, "amount"), -0.5)
        .param(param!(lfo::LFO, "offset"), 0.5)
        .reference_outputs(&[
            output!(lfo::LFO, "out"),
            output!(lfo::LFO, "out180"),
            output!(lfo::LFO, "phase"),
        ])
        .check(reference!("lfo_amount_offset"));
}

/// Reference render for `core.mod.lfo`: a free ramp up at 30 Hz with a
/// reset gate that rises twice, and the four outputs at their offsets.
#[test]
fn lfo_reset() {
    Harness::new(&lfo::LFO)
        .seconds(0.1)
        .param(param!(lfo::LFO, "rate"), 30.0)
        .param(param!(lfo::LFO, "shape"), 2.0)
        // High from 21 ms to 40 ms and from 60 ms to 80 ms: two rises.
        .input(
            input!(lfo::LFO, "reset"),
            Signal::from_fn(|i| {
                if (1_008..1_920).contains(&i) || (2_880..3_840).contains(&i) {
                    1.0
                } else {
                    0.0
                }
            }),
        )
        .check(reference!("lfo_reset"));
}

/// Reference render for `core.mod.lfo`: a synced square, two waves per cycle.
#[test]
fn lfo_synced() {
    Harness::new(&lfo::LFO)
        .seconds(0.05)
        .input(input!(lfo::LFO, "phase"), Signal::phase(50.0))
        .param(param!(lfo::LFO, "rate_mode"), 2.0)
        .param(param!(lfo::LFO, "cycles"), 2.0)
        .param(param!(lfo::LFO, "shape"), 4.0)
        .reference_outputs(&[
            output!(lfo::LFO, "out"),
            output!(lfo::LFO, "out90"),
            output!(lfo::LFO, "phase"),
        ])
        .check(reference!("lfo_synced"));
}

/// Reference render for `core.mod.lfo`: Skew. A free triangle at 40 Hz with
/// Skew 60%, so it rises slower and falls faster, and a synced square with
/// Skew −50%, a pulse high for a quarter of each wave.
#[test]
fn lfo_skew() {
    Harness::new(&lfo::LFO)
        .seconds(0.05)
        .param(param!(lfo::LFO, "rate"), 40.0)
        .param(param!(lfo::LFO, "shape"), 1.0)
        .param(param!(lfo::LFO, "skew"), 0.6)
        .reference_outputs(&[
            output!(lfo::LFO, "out"),
            output!(lfo::LFO, "out90"),
            output!(lfo::LFO, "phase"),
        ])
        .check(reference!("lfo_skew"));
    Harness::new(&lfo::LFO)
        .seconds(0.05)
        .input(input!(lfo::LFO, "phase"), Signal::phase(50.0))
        .param(param!(lfo::LFO, "rate_mode"), 2.0)
        .param(param!(lfo::LFO, "cycles"), 2.0)
        .param(param!(lfo::LFO, "shape"), 4.0)
        .param(param!(lfo::LFO, "skew"), -0.5)
        .reference_outputs(&[output!(lfo::LFO, "out"), output!(lfo::LFO, "out180")])
        .check(reference!("lfo_skew_synced"));
}
