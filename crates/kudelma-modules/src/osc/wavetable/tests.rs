//! The Wavetable oscillator (`docs/design/wavetables.md`, the oscillator and
//! the Sound criteria).

use super::*;
use crate::osc::OSCILLATOR;
use kudelma_core::{SlotData, data, input, param};
use kudelma_test::{Harness, Signal};

/// A phase modulation at audio rate: a quarter cycle at 1,234 Hz.
fn audio_rate_pm() -> Signal {
    Signal::from_fn(|k| 0.25 * (std::f32::consts::TAU * 1_234.0 * k as f32 / 48_000.0).sin())
}

/// With no cable and nothing loaded, it moves on its own phase and plays
/// Basic's first frame, a sine, as the Sine oscillator does at the same pitch.
#[test]
fn an_empty_slot_plays_basics_sine_on_its_own_phase() {
    let table = Harness::new(&WAVETABLE).seconds(0.05).render();
    let sine = Harness::new(&OSCILLATOR).seconds(0.05).render();
    let (table, sine) = (table.outputs()[0].clone(), sine.outputs()[0].clone());
    assert!(table.iter().any(|&v| v > 0.9), "it moves with no cable");
    let most = table.iter().zip(&sine).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(most < 1e-3, "Basic's first frame is a sine: {most}");
}

/// The same output at every block size, with its own phase, a phase cable,
/// `phase_mod` at audio rate, and a built-in table read between frames.
#[test]
fn block_sizes_give_the_same_output() {
    let harmonics = |h: Harness| {
        h.data(
            data!(WAVETABLE, "table"),
            SlotData::Builtin(kudelma_core::Builtin::Harmonics),
        )
        .param(param!(WAVETABLE, "position"), 0.37)
    };
    harmonics(Harness::new(&WAVETABLE)).check_block_sizes();
    harmonics(Harness::new(&WAVETABLE))
        .input(input!(WAVETABLE, "phase"), Signal::phase(220.0))
        .check_block_sizes();
    harmonics(Harness::new(&WAVETABLE))
        .input(input!(WAVETABLE, "phase_mod"), audio_rate_pm())
        .check_block_sizes();
    harmonics(Harness::new(&WAVETABLE))
        .param_at(0.03, param!(WAVETABLE, "position"), 0.9)
        .check_block_sizes();
}

/// `reset` and `copy_state_from` give the output of a fresh module and of
/// one that kept running.
#[test]
fn reset_and_copy_state_hold() {
    let harness = Harness::new(&WAVETABLE)
        .data(
            data!(WAVETABLE, "table"),
            SlotData::Builtin(kudelma_core::Builtin::PulseWidth),
        )
        .param(param!(WAVETABLE, "position"), 0.5)
        .input(input!(WAVETABLE, "phase_mod"), audio_rate_pm());
    harness.check_reset();
    assert!(harness.check_copy_state(1_000));
}

/// A step of `position` glides over 5 ms, and the module says so, so a first
/// assignment on it does not step (ADR-0022).
#[test]
fn position_glides_and_says_so() {
    let ModuleRole::Dsp(create) = WAVETABLE.role else {
        unreachable!("a DSP module")
    };
    let mut module = create(&kudelma_core::ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 64,
    });
    module.reset();
    assert_eq!(module.param_glide(Wavetable::POSITION), None);
    module.set_param(Wavetable::POSITION, 1.0);
    assert!(module.param_glide(Wavetable::POSITION).is_some());
    assert_eq!(module.param_glide(0), None, "tune does not glide");
}

/// The `position` display value is the position read: after `reset`, the
/// base position.
#[test]
fn the_display_is_the_position_read() {
    let ModuleRole::Dsp(create) = WAVETABLE.role else {
        unreachable!("a DSP module")
    };
    let mut module = create(&kudelma_core::ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 64,
    });
    module.set_param(Wavetable::POSITION, 0.62);
    module.reset();
    let mut values = [0.0; 1];
    module.displays(&mut values);
    assert_eq!(values[0], 0.62);
}
