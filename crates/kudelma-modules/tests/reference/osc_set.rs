//! Reference renders of the osc set's modules.

use super::*;
use kudelma_core::{Lane, Pattern, SlotData, Step, data, input, param};

/// An Oscillator playing the shape numbered `shape`.
fn shaped(shape: f32) -> Harness {
    Harness::new(&osc::OSCILLATOR).param(param!(osc::OSCILLATOR, "shape"), shape)
}

/// Reference render of the Oscillator's Sine on a phase cable.
#[test]
fn sine() {
    shaped(0.0)
        .seconds(0.05)
        .input(input!(osc::OSCILLATOR, "phase"), Signal::phase(440.0))
        .check(reference!("sine"));
}

/// Reference render of the Oscillator's Saw on a phase cable.
#[test]
fn saw() {
    shaped(2.0)
        .seconds(0.05)
        .input(input!(osc::OSCILLATOR, "phase"), Signal::phase(220.0))
        .check(reference!("saw"));
}

/// Reference render of the Oscillator's Pulse, a quarter wide, on a phase
/// cable.
#[test]
fn pulse() {
    shaped(3.0)
        .seconds(0.05)
        .input(input!(osc::OSCILLATOR, "phase"), Signal::phase(220.0))
        .param(param!(osc::OSCILLATOR, "width"), 0.25)
        .check(reference!("pulse"));
}

/// Reference render of the Oscillator's Triangle on a phase cable.
#[test]
fn triangle() {
    shaped(1.0)
        .seconds(0.05)
        .input(input!(osc::OSCILLATOR, "phase"), Signal::phase(220.0))
        .check(reference!("triangle"));
}

/// Reference render for `core.osc.wavetable`: Harmonics, with Position
/// swept from its first frame to its last, on a phase cable
/// (`docs/design/wavetables.md`).
#[test]
fn wavetable() {
    Harness::new(&osc::WAVETABLE)
        .seconds(0.05)
        .input(input!(osc::WAVETABLE, "phase"), Signal::phase(220.0))
        .data(
            kudelma_core::data!(osc::WAVETABLE, "table"),
            kudelma_core::SlotData::Builtin(kudelma_core::Builtin::Harmonics),
        )
        .param_at(0.025, param!(osc::WAVETABLE, "position"), 1.0)
        .check(reference!("wavetable"));
}

/// Reference renders for the Oscillator's four shapes with no phase cable: each
/// runs its own phase from a gliding pitch and its tune and octave knobs
/// (`docs/design/oscillators.md`, rule 1).
#[test]
fn oscillators_at_pitch() {
    for (shape, name) in [
        (0.0, reference!("sine_at_pitch")),
        (2.0, reference!("saw_at_pitch")),
        (3.0, reference!("pulse_at_pitch")),
        (1.0, reference!("triangle_at_pitch")),
    ] {
        shaped(shape)
            .seconds(0.05)
            // A fifth below middle C, gliding up two octaves.
            .input(
                input!(osc::OSCILLATOR, "pitch"),
                Signal::from_fn(|frame| -7.0 / 120.0 + frame as f32 / 2_400.0 * 0.2),
            )
            .param(param!(osc::OSCILLATOR, "tune"), 5.0)
            .param(param!(osc::OSCILLATOR, "octave"), -1.0)
            .check(name);
    }
}

/// Reference renders for the Oscillator's four shapes with phase modulation: an
/// octave below middle C on the own phase, with `phase_mod` a sine of 0.5 cycle
/// at the same pitch. Its peak speed is more than the pitch, so the read
/// runs backward for part of each cycle (`docs/design/oscillators.md`,
/// Phase modulation).
#[test]
fn oscillators_with_pm() {
    let hz = 261.625_57 / 2.0;
    for (shape, name) in [
        (0.0, reference!("sine_with_pm")),
        (2.0, reference!("saw_with_pm")),
        (3.0, reference!("pulse_with_pm")),
        (1.0, reference!("triangle_with_pm")),
    ] {
        shaped(shape)
            .seconds(0.05)
            .input(input!(osc::OSCILLATOR, "pitch"), Signal::constant(-0.1))
            .input(
                input!(osc::OSCILLATOR, "phase_mod"),
                Signal::from_fn(move |frame| 0.5 * (std::f32::consts::TAU * hz * frame as f32 / 48_000.0).sin()),
            )
            .check(name);
    }
}

#[test]
fn noise() {
    Harness::new(&osc::NOISE)
        .seconds(0.05)
        .param(param!(osc::NOISE, "seed"), 7.0)
        .check(reference!("noise"));
}

/// Reference render for `core.osc.noise` in pink.
#[test]
fn noise_pink() {
    Harness::new(&osc::NOISE)
        .seconds(0.05)
        .param(param!(osc::NOISE, "seed"), 7.0)
        .param(param!(osc::NOISE, "colour"), 1.0)
        .check(reference!("noise_pink"));
}

/// Reference render for `core.osc.noise` in brown.
#[test]
fn noise_brown() {
    Harness::new(&osc::NOISE)
        .seconds(0.05)
        .param(param!(osc::NOISE, "seed"), 7.0)
        .param(param!(osc::NOISE, "colour"), 2.0)
        .check(reference!("noise_brown"));
}

/// Reference renders for the Oscillator's four shapes synced to a 220 Hz master
/// while their own pitch glides up an octave from a sixth above it: the
/// sound of a sync sweep (`docs/design/oscillators.md`, hard sync).
#[test]
fn oscillators_synced() {
    for (shape, name) in [
        (0.0, reference!("sine_synced")),
        (2.0, reference!("saw_synced")),
        (3.0, reference!("pulse_synced")),
        (1.0, reference!("triangle_synced")),
    ] {
        shaped(shape)
            .seconds(0.05)
            // 220 Hz is pitch -0.1, an octave below middle C; a sixth above
            // it, gliding up one octave over the render.
            .input(
                input!(osc::OSCILLATOR, "pitch"),
                Signal::from_fn(|frame| -0.1 + 9.0 / 120.0 + 0.1 * frame as f32 / 2_400.0),
            )
            .input(input!(osc::OSCILLATOR, "sync"), Signal::phase(220.0))
            .check(name);
    }
}

/// Reference render for `core.osc.sweep`: two short exponential sweeps
/// from 50 Hz to 5 kHz, looping, so the render covers the jump back to Start.
#[test]
fn sweep() {
    Harness::new(&osc::SWEEP)
        .seconds(0.1)
        .param(param!(osc::SWEEP, "start"), 50.0)
        .param(param!(osc::SWEEP, "end"), 5_000.0)
        .param(param!(osc::SWEEP, "time"), 0.05)
        .check(reference!("sweep"));
}

/// Reference render for `core.acoustic.resonant-body`: a membrane struck at 10 ms, with
/// the default 16 modes, so the render covers the strike and its ring.
#[test]
fn modal() {
    Harness::new(&osc::MODAL)
        .seconds(0.1)
        .input(input!(osc::MODAL, "strike"), Signal::gate(0.01, 0.02))
        .param(param!(osc::MODAL, "body"), 3.0)
        .check(reference!("modal"));
}

/// The Additive with a little stretch and drift, rising an
/// octave in a second (a tenth of one over the render), so the band fade and the offsets both move.
#[test]
fn additive() {
    Harness::new(&osc::ADDITIVE)
        .seconds(0.1)
        .input(input!(osc::ADDITIVE, "pitch"), Signal::from_fn(|i| i as f32 / 48_000.0))
        .param(param!(osc::ADDITIVE, "stretch"), 0.3)
        .param(param!(osc::ADDITIVE, "drift"), 0.5)
        .check(reference!("additive"));
}

/// The Additive with a drawing of its own, three strong partials over a
/// quiet flat bed, while Slope and Partials step, so the levels are on their
/// way for much of the render.
#[test]
fn additive_levels() {
    let steps = (1..=64)
        .map(|k| Step {
            value: if matches!(k, 1 | 4 | 7) { 1.0 } else { 0.1 },
            ..Step::DEFAULT
        })
        .collect();
    let drawing = SlotData::Pattern(std::sync::Arc::new(
        Pattern::new(vec![Lane::Steps(steps)], Vec::new()).0,
    ));
    Harness::new(&osc::ADDITIVE)
        .seconds(0.1)
        .data(data!(osc::ADDITIVE, "levels"), drawing)
        .param_at(0.02, param!(osc::ADDITIVE, "slope"), -1.0)
        .param_at(0.05, param!(osc::ADDITIVE, "partials"), 12.0)
        .param_at(0.07, param!(osc::ADDITIVE, "slope"), 0.5)
        .check(reference!("additive_levels"));
}
