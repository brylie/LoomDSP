//! Reference renders of the level set's modules.

use super::*;
use kudelma_core::{input, param};

/// Reference render for `core.level.amplifier`: exponential response, a falling level.
#[test]
fn amp() {
    Harness::new(&level::AMP)
        .seconds(0.02)
        .input(input!(level::AMP, "in"), Signal::phase(100.0))
        .input(
            input!(level::AMP, "level"),
            Signal::from_fn(|frame| 1.0 - frame as f32 / 960.0),
        )
        .param(param!(level::AMP, "gain"), 1.5)
        .param(param!(level::AMP, "response"), 1.0)
        .check(reference!("amp"));
}

/// Reference render for `core.level.clamp`: a sine limited to +-0.5.
#[test]
fn clamp() {
    Harness::new(&level::CLAMP)
        .seconds(0.02)
        .input(
            input!(level::CLAMP, "in"),
            Signal::from_fn(|frame| (frame as f32 / 480.0 * std::f32::consts::TAU).sin()),
        )
        .param(param!(level::CLAMP, "low"), -0.5)
        .param(param!(level::CLAMP, "high"), 0.5)
        .check(reference!("clamp"));
}

/// Reference render for `core.level.depth-offset`: bipolar to unipolar.
#[test]
fn scale() {
    Harness::new(&level::SCALE)
        .seconds(0.02)
        .input(
            input!(level::SCALE, "in"),
            Signal::from_fn(|frame| (frame as f32 / 480.0 * std::f32::consts::TAU).sin()),
        )
        .param(param!(level::SCALE, "depth"), 0.5)
        .param(param!(level::SCALE, "offset"), 0.5)
        .check(reference!("scale"));
}

/// Reference render for `core.level.remap`: a sine from minus 1 to 1 onto 2
/// down to minus 2, a crossed output range that inverts it. In high starts
/// at 0.5 and moves to 1 halfway through, so the render also checks its
/// smoothing at every block size.
#[test]
fn remap() {
    Harness::new(&level::REMAP)
        .seconds(0.02)
        .input(
            input!(level::REMAP, "in"),
            Signal::from_fn(|frame| (frame as f32 / 480.0 * std::f32::consts::TAU).sin()),
        )
        .param(param!(level::REMAP, "out_low"), 2.0)
        .param(param!(level::REMAP, "out_high"), -2.0)
        .param(param!(level::REMAP, "in_high"), 0.5)
        .param_at(0.01, param!(level::REMAP, "in_high"), 1.0)
        .check(reference!("remap"));
}

/// Reference render for `core.math.constant` on Decibels: -6 dB, the same
/// samples as the module that made only levels.
#[test]
fn level_constant() {
    Harness::new(&math::CONSTANT)
        .seconds(0.01)
        .param(param!(math::CONSTANT, "unit"), 1.0)
        .param(param!(math::CONSTANT, "level"), -6.0)
        .check(reference!("level_constant"));
}

/// Reference render for `core.level.slew`: a square wave slowed down.
#[test]
fn slew() {
    Harness::new(&level::SLEW)
        .seconds(0.04)
        .input(
            input!(level::SLEW, "in"),
            Signal::from_fn(|frame| if (frame / 480) % 2 == 0 { 1.0 } else { -1.0 }),
        )
        .param(param!(level::SLEW, "rise"), 0.005)
        .param(param!(level::SLEW, "fall"), 0.01)
        .check(reference!("slew"));
}
