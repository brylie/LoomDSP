//! One rule for every module that a clock moves one step at a time: after
//! the start or a reset, the first clock plays the first step, and the
//! second clock moves to the second (module audit A-08 and A-15,
//! `docs/research/2026-12-06-module-audit.md`).
//!
//! Clock Divide follows the same rule: it fires on the first clock.
//!
//! Each module gets the same clock: rising edges at frames 500 and 600, a
//! reset at frame 1050, then edges at 1100 and 1200. The checks read each
//! module halfway between edges.

use crate::common;
use kudelma_core::{InputKey, input, output, param};
use kudelma_modules::{gate, logic, pitch, route};
use kudelma_test::{Harness, Render, Signal};

/// Frames rendered.
const FRAMES: usize = 1_300;

/// Frames halfway after the first and the second clock, from the start and
/// again after the reset.
const FIRST: [usize; 2] = [550, 1150];
const SECOND: [usize; 2] = [650, 1250];

/// The shared clock: one-frame pulses at 500, 600, 1100, and 1200.
fn clock() -> Signal {
    Signal::from_fn(|frame| f32::from(u8::from(matches!(frame, 500 | 600 | 1100 | 1200))))
}

/// The shared reset: one pulse at frame 1050.
fn reset() -> Signal {
    Signal::from_fn(|frame| f32::from(u8::from(frame == 1050)))
}

/// `harness` with the shared clock on `clock_input` and the shared reset
/// on `reset_input`.
fn clocked(harness: Harness, clock_input: InputKey, reset_input: InputKey) -> Render {
    harness
        .frames(FRAMES)
        .input(clock_input, clock())
        .input(reset_input, reset())
        .render()
}

/// Counter: the first trigger stays on step 1 (phase 0), the second moves
/// to step 2 (phase 1 / Steps).
#[test]
fn counter_plays_its_first_step_on_the_first_clock() {
    let render = clocked(
        Harness::new(&logic::COUNTER).param(param!(logic::COUNTER, "steps"), 4.0),
        input!(logic::COUNTER, "trigger"),
        input!(logic::COUNTER, "reset"),
    );
    let phase = render.output(output!(logic::COUNTER, "phase"));
    for (first, second) in FIRST.into_iter().zip(SECOND) {
        assert_eq!(phase[first], 0.0, "first clock, frame {first}");
        assert_eq!(phase[second], 0.25, "second clock, frame {second}");
    }
}

/// Selector in Step mode: the first step plays input 1.
#[test]
fn selector_plays_its_first_input_on_the_first_clock() {
    let harness = Harness::new(&route::SELECTOR)
        .param(param!(route::SELECTOR, "mode"), 0.0)
        .param(param!(route::SELECTOR, "count"), 8.0)
        .param(param!(route::SELECTOR, "fade"), 0.0);
    let harness = common::selector_members()
        .into_iter()
        .zip(1..=8)
        .fold(harness, |h, (member, n)| {
            h.input(member, Signal::constant(n as f32 / 8.0))
        });
    let render = clocked(
        harness,
        input!(route::SELECTOR, "trigger"),
        input!(route::SELECTOR, "reset"),
    );
    let out = render.output(output!(route::SELECTOR, "out"));
    for (first, second) in FIRST.into_iter().zip(SECOND) {
        assert_eq!(out[first], 1.0 / 8.0, "first clock, frame {first}");
        assert_eq!(out[second], 2.0 / 8.0, "second clock, frame {second}");
    }
}

/// Euclidean Rhythm in Clock mode, one hit in four steps: the hit is the
/// first step, so the gate is high after the first clock and low after the
/// second.
#[test]
fn euclidean_rhythm_plays_its_first_step_on_the_first_clock() {
    let render = clocked(
        Harness::new(&gate::EUCLID)
            .param(param!(gate::EUCLID, "source"), 1.0)
            .param(param!(gate::EUCLID, "steps"), 4.0)
            .param(param!(gate::EUCLID, "hits"), 1.0),
        input!(gate::EUCLID, "clock"),
        input!(gate::EUCLID, "reset"),
    );
    let gate = render.output(output!(gate::EUCLID, "gate"));
    for (first, second) in FIRST.into_iter().zip(SECOND) {
        assert_eq!(gate[first], 1.0, "first clock, frame {first}");
        assert_eq!(gate[second], 0.0, "second clock, frame {second}");
    }
}

/// Scale and Tuning in Step mode, four scales with roots 0 to 3 semitones:
/// the first Next stays on scale 1, the second moves to scale 2. The root
/// output tells the scales apart. The module makes its tables from its own
/// parameters.
#[test]
fn scale_and_tuning_plays_its_first_scale_on_the_first_clock() {
    use kudelma_modules::pitch::SCALE;
    let roots = [
        param!(SCALE, "root1"),
        param!(SCALE, "root2"),
        param!(SCALE, "root3"),
        param!(SCALE, "root4"),
    ];
    let harness = roots.into_iter().zip(0..4).fold(
        Harness::new(&SCALE).param(param!(SCALE, "scales"), 4.0),
        |h, (root, n)| h.param(root, n as f32),
    );
    let render = clocked(harness, input!(pitch::SCALE, "trigger"), input!(pitch::SCALE, "reset"));
    let root = render.output(output!(SCALE, "root"));
    let semitone = 0.1 / 12.0;
    for (first, second) in FIRST.into_iter().zip(SECOND) {
        assert!(root[first].abs() < 1e-6, "first clock, frame {first}: {}", root[first]);
        assert!(
            (root[second] - semitone).abs() < 1e-6,
            "second clock, frame {second}: {}",
            root[second]
        );
    }
}

/// Clock Divide at N 2: the first clock after the start or the reset fires,
/// the second does not.
#[test]
fn clock_divide_fires_on_the_first_clock() {
    let render = clocked(
        Harness::new(&logic::DIVIDE).param(param!(logic::DIVIDE, "division"), 2.0),
        input!(logic::DIVIDE, "clock"),
        input!(logic::DIVIDE, "reset"),
    );
    let out = render.output(output!(logic::DIVIDE, "trigger"));
    for (first, second) in [(500, 600), (1100, 1200)] {
        assert_eq!(out[first], 1.0, "first clock, frame {first}");
        assert_eq!(out[second], 0.0, "second clock, frame {second}");
    }
}
