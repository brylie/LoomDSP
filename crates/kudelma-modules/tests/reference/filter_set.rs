//! Reference renders of the filter set's modules.

use super::*;
use kudelma_core::{input, param};

#[test]
fn svf() {
    Harness::new(&filter::SVF)
        .seconds(0.1)
        // A 120 Hz square wave.
        .input(
            input!(filter::SVF, "in"),
            Signal::from_fn(|frame| if (frame / 200) % 2 == 0 { 0.5 } else { -0.5 }),
        )
        // Sweeps the cutoff up two octaves.
        .input(
            input!(filter::SVF, "cutoff"),
            Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.2),
        )
        .param(param!(filter::SVF, "cutoff"), 400.0)
        .param(param!(filter::SVF, "resonance"), 0.6)
        .check(reference!("svf"));
}

/// Reference render for `core.filter.one-pole`: a square wave through a
/// cutoff that sweeps up an octave.
#[test]
fn onepole() {
    Harness::new(&filter::ONEPOLE)
        .seconds(0.1)
        .input(
            input!(filter::ONEPOLE, "in"),
            Signal::from_fn(|frame| if (frame / 200) % 2 == 0 { 0.5 } else { -0.5 }),
        )
        .input(
            input!(filter::ONEPOLE, "cutoff"),
            Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.1),
        )
        .param(param!(filter::ONEPOLE, "cutoff"), 300.0)
        .check(reference!("onepole"));
}

/// Reference render for `core.filter.ladder` at 24 dB: a square wave with
/// the cutoff sweeping up two octaves, high resonance, and some drive.
#[test]
fn ladder() {
    Harness::new(&filter::LADDER)
        .seconds(0.1)
        .input(
            input!(filter::LADDER, "in"),
            Signal::from_fn(|frame| if (frame / 200) % 2 == 0 { 0.5 } else { -0.5 }),
        )
        .input(
            input!(filter::LADDER, "cutoff"),
            Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.2),
        )
        .param(param!(filter::LADDER, "cutoff"), 400.0)
        .param(param!(filter::LADDER, "resonance"), 0.8)
        .param(param!(filter::LADDER, "drive"), 0.4)
        .check(reference!("ladder"));
}

/// Reference render for `core.filter.ladder` at 18 dB and resonance 1: a
/// short burst, then the filter sings on its own at about 1.7 times the
/// cutoff.
#[test]
fn ladder_18() {
    Harness::new(&filter::LADDER)
        .seconds(0.3)
        .input(
            input!(filter::LADDER, "in"),
            Signal::from_fn(|frame| if frame < 100 { 0.3 } else { 0.0 }),
        )
        .param(param!(filter::LADDER, "cutoff"), 300.0)
        .param(param!(filter::LADDER, "resonance"), 1.0)
        .param(param!(filter::LADDER, "slope"), 1.0)
        .check(reference!("ladder_18"));
}

/// The three bands of a Crossover.
#[test]
fn crossover() {
    Harness::new(&filter::CROSSOVER)
        .seconds(0.05)
        .input(
            input!(filter::CROSSOVER, "in"),
            Signal::from_fn(|frame| {
                (frame as f32 * 0.02).sin() + (frame as f32 * 0.3).sin() + (frame as f32 * 1.5).sin()
            }),
        )
        .check(reference!("crossover"));
}
