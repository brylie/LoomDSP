//! Reference renders of the time set's modules.

use super::*;
use kudelma_core::{input, param};

/// Reference render for `core.fx.delay-line`.
#[test]
fn delay() {
    // A 220 Hz sine with a slow ±2 ms modulation around a 15 ms delay.
    Harness::new(&time::DELAY)
        .seconds(0.1)
        .input(
            input!(time::DELAY, "in"),
            Signal::from_fn(|frame| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin()),
        )
        .input(
            input!(time::DELAY, "time"),
            Signal::from_fn(|frame| 0.002 * (frame as f32 * 5.0 / 48_000.0 * std::f32::consts::TAU).sin()),
        )
        .param(param!(time::DELAY, "time"), 0.015)
        .check(reference!("delay"));
}

/// Reference render for `core.fx.delay-line` at High Quality, to pin the
/// 6-point read across platforms: the same moving time as [`delay`], on a
/// sine with treble, where the two reads differ.
#[test]
fn delay_high() {
    Harness::new(&time::DELAY)
        .seconds(0.1)
        .input(
            input!(time::DELAY, "in"),
            Signal::from_fn(|frame| {
                let t = frame as f32 / 48_000.0 * std::f32::consts::TAU;
                0.4 * (220.0 * t).sin() + 0.3 * (7_000.0 * t).sin()
            }),
        )
        .input(
            input!(time::DELAY, "time"),
            Signal::from_fn(|frame| 0.002 * (frame as f32 * 5.0 / 48_000.0 * std::f32::consts::TAU).sin()),
        )
        .param(param!(time::DELAY, "time"), 0.015)
        .param(param!(time::DELAY, "quality"), 1.0)
        .check(reference!("delay_high"));
}

/// Reference render for `core.filter.all-pass`.
#[test]
fn allpass() {
    // A short 330 Hz tone burst diffused through a 7 ms Schroeder all-pass
    // with ±1 ms modulation.
    Harness::new(&time::ALLPASS)
        .seconds(0.1)
        .input(
            input!(time::ALLPASS, "in"),
            Signal::from_fn(|frame| {
                if frame < 480 {
                    0.5 * (frame as f32 * 330.0 / 48_000.0 * std::f32::consts::TAU).sin()
                } else {
                    0.0
                }
            }),
        )
        .input(
            input!(time::ALLPASS, "time"),
            Signal::from_fn(|frame| 0.001 * (frame as f32 * 7.0 / 48_000.0 * std::f32::consts::TAU).sin()),
        )
        .param(param!(time::ALLPASS, "time"), 0.007)
        .param(param!(time::ALLPASS, "feedback"), 0.6)
        .check(reference!("allpass"));
}
