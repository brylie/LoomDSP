//! Reference renders of the osc set's modules.

use super::*;
use kudelma_core::{Lane, Pattern, SlotData, Step, data, input, param};

#[test]
fn sine() {
    Harness::new(&osc::SINE)
        .seconds(0.05)
        .input(input!(osc::SINE, "phase"), Signal::phase(440.0))
        .check(reference!("sine"));
}

#[test]
fn saw() {
    Harness::new(&osc::SAW)
        .seconds(0.05)
        .input(input!(osc::SAW, "phase"), Signal::phase(220.0))
        .check(reference!("saw"));
}

/// Reference render for `core.osc.pulse`.
#[test]
fn pulse() {
    Harness::new(&osc::PULSE)
        .seconds(0.05)
        .input(input!(osc::PULSE, "phase"), Signal::phase(220.0))
        .param(param!(osc::PULSE, "width"), 0.25)
        .check(reference!("pulse"));
}

/// Reference render for `core.osc.triangle`.
#[test]
fn triangle() {
    Harness::new(&osc::TRIANGLE)
        .seconds(0.05)
        .input(input!(osc::TRIANGLE, "phase"), Signal::phase(220.0))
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

/// Reference renders for the four oscillators with no phase cable: each
/// runs its own phase from a gliding pitch and its tune and octave knobs
/// (`docs/design/oscillators.md`, rule 1).
#[test]
fn oscillators_at_pitch() {
    use kudelma_core::{input, param};
    for (descriptor, pitch, tune, octave, name) in [
        (
            &osc::SINE,
            input!(osc::SINE, "pitch"),
            param!(osc::SINE, "tune"),
            param!(osc::SINE, "octave"),
            reference!("sine_at_pitch"),
        ),
        (
            &osc::SAW,
            input!(osc::SAW, "pitch"),
            param!(osc::SAW, "tune"),
            param!(osc::SAW, "octave"),
            reference!("saw_at_pitch"),
        ),
        (
            &osc::PULSE,
            input!(osc::PULSE, "pitch"),
            param!(osc::PULSE, "tune"),
            param!(osc::PULSE, "octave"),
            reference!("pulse_at_pitch"),
        ),
        (
            &osc::TRIANGLE,
            input!(osc::TRIANGLE, "pitch"),
            param!(osc::TRIANGLE, "tune"),
            param!(osc::TRIANGLE, "octave"),
            reference!("triangle_at_pitch"),
        ),
    ] {
        Harness::new(descriptor)
            .seconds(0.05)
            // A fifth below middle C, gliding up two octaves.
            .input(
                pitch,
                Signal::from_fn(|frame| -7.0 / 120.0 + frame as f32 / 2_400.0 * 0.2),
            )
            .param(tune, 5.0)
            .param(octave, -1.0)
            .check(name);
    }
}

/// Reference renders for the four oscillators with phase modulation: an
/// octave below middle C on the own phase, with `phase_mod` a sine of 0.5 cycle
/// at the same pitch. Its peak speed is more than the pitch, so the read
/// runs backward for part of each cycle (`docs/design/oscillators.md`,
/// Phase modulation).
#[test]
fn oscillators_with_pm() {
    let hz = 261.625_57 / 2.0;
    use kudelma_core::input;
    for (descriptor, pitch, phase_mod, name) in [
        (
            &osc::SINE,
            input!(osc::SINE, "pitch"),
            input!(osc::SINE, "phase_mod"),
            reference!("sine_with_pm"),
        ),
        (
            &osc::SAW,
            input!(osc::SAW, "pitch"),
            input!(osc::SAW, "phase_mod"),
            reference!("saw_with_pm"),
        ),
        (
            &osc::PULSE,
            input!(osc::PULSE, "pitch"),
            input!(osc::PULSE, "phase_mod"),
            reference!("pulse_with_pm"),
        ),
        (
            &osc::TRIANGLE,
            input!(osc::TRIANGLE, "pitch"),
            input!(osc::TRIANGLE, "phase_mod"),
            reference!("triangle_with_pm"),
        ),
    ] {
        Harness::new(descriptor)
            .seconds(0.05)
            .input(pitch, Signal::constant(-0.1))
            .input(
                phase_mod,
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

/// Reference renders for the four oscillators synced to a 220 Hz master
/// while their own pitch glides up an octave from a sixth above it: the
/// sound of a sync sweep (`docs/design/oscillators.md`, hard sync).
#[test]
fn oscillators_synced() {
    for (descriptor, pitch, sync, name) in [
        (
            &osc::SINE,
            input!(osc::SINE, "pitch"),
            input!(osc::SINE, "sync"),
            reference!("sine_synced"),
        ),
        (
            &osc::SAW,
            input!(osc::SAW, "pitch"),
            input!(osc::SAW, "sync"),
            reference!("saw_synced"),
        ),
        (
            &osc::PULSE,
            input!(osc::PULSE, "pitch"),
            input!(osc::PULSE, "sync"),
            reference!("pulse_synced"),
        ),
        (
            &osc::TRIANGLE,
            input!(osc::TRIANGLE, "pitch"),
            input!(osc::TRIANGLE, "sync"),
            reference!("triangle_synced"),
        ),
    ] {
        Harness::new(descriptor)
            .seconds(0.05)
            // 220 Hz is pitch -0.1, an octave below middle C; a sixth above
            // it, gliding up one octave over the render.
            .input(
                pitch,
                Signal::from_fn(|frame| -0.1 + 9.0 / 120.0 + 0.1 * frame as f32 / 2_400.0),
            )
            .input(sync, Signal::phase(220.0))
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
