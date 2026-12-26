//! Reference renders of the rand set's modules.

use super::*;
use kudelma_core::{input, param};

/// Reference render for `core.gate.chance` with Latch off: a gate clock, each
/// gate sent whole to A or B. The choices land on the same frames at every
/// block size, and the same seed gives the same choices.
#[test]
fn chance() {
    Harness::new(&rand::CHANCE)
        .seconds(0.1)
        .input(
            input!(rand::CHANCE, "trigger"),
            Signal::from_fn(|frame| if frame % 120 < 40 { 1.0 } else { 0.0 }),
        )
        .param(param!(rand::CHANCE, "chance"), 0.25)
        .check(reference!("chance"));
}

/// Reference render for `core.gate.chance` with Latch on: each choice holds its
/// output at 1 until the next trigger.
#[test]
fn chance_latch() {
    Harness::new(&rand::CHANCE)
        .seconds(0.1)
        .input(
            input!(rand::CHANCE, "trigger"),
            Signal::from_fn(|frame| if frame % 120 == 0 { 1.0 } else { 0.0 }),
        )
        .param(param!(rand::CHANCE, "latch"), 1.0)
        .check(reference!("chance_latch"));
}

/// Reference render for `core.mod.random`: both outputs step on a clock.
#[test]
fn random_step() {
    Harness::new(&rand::RANDOM)
        .seconds(0.1)
        .input(
            input!(rand::RANDOM, "trigger"),
            Signal::from_fn(|frame| if frame % 200 == 0 { 1.0 } else { 0.0 }),
        )
        .param(param!(rand::RANDOM, "low"), -0.5)
        .param(param!(rand::RANDOM, "high"), 0.5)
        .check(reference!("random_step"));
}

/// Reference render for `core.mod.random`: a centred walk that glides, and
/// restarts on a reset.
#[test]
fn random_walk() {
    Harness::new(&rand::RANDOM)
        .seconds(0.1)
        .input(
            input!(rand::RANDOM, "trigger"),
            Signal::from_fn(|frame| if frame % 100 == 0 { 1.0 } else { 0.0 }),
        )
        .input(
            input!(rand::RANDOM, "reset"),
            Signal::from_fn(|frame| if frame == 2400 { 1.0 } else { 0.0 }),
        )
        .param(param!(rand::RANDOM, "mode"), 1.0)
        .param(param!(rand::RANDOM, "distribution"), 1.0)
        .param(param!(rand::RANDOM, "walk_size"), 0.3)
        .param(param!(rand::RANDOM, "glide"), 0.001)
        .check(reference!("random_walk"));
}

/// Reference render for `core.mod.sample-hold`: a ramp held on a trigger.
#[test]
fn sample_hold() {
    Harness::new(&rand::SAMPLE_HOLD)
        .seconds(0.02)
        .input(input!(rand::SAMPLE_HOLD, "in"), ramp())
        .input(
            input!(rand::SAMPLE_HOLD, "trigger"),
            Signal::from_fn(|frame| if frame % 200 == 0 { 1.0 } else { 0.0 }),
        )
        .check(reference!("sample_hold"));
}

/// Reference render for `core.mod.fractal-noise`: five layers at 20 Hz,
/// reset halfway, so the second half repeats the first. Exact arithmetic
/// only, so every platform gives the same bits.
#[test]
fn fractal_noise() {
    Harness::new(&rand::FRACTAL_NOISE)
        .seconds(0.1)
        .input(
            input!(rand::FRACTAL_NOISE, "reset"),
            Signal::from_fn(|frame| trigger(frame == 2_400)),
        )
        .param(param!(rand::FRACTAL_NOISE, "rate"), 20.0)
        .param(param!(rand::FRACTAL_NOISE, "layers"), 5.0)
        .tolerance(0.0)
        .check(reference!("fractal_noise"));
}
