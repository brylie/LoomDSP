//! Engine acceptance tests of the Wave Shaper (`core.distort.wave-shaper`), for what
//! only a patch can do: a parameter moved by an assignment
//! (`docs/design/shapers.md`, Acceptance criteria). The module's own unit
//! tests cover the rest.

use kudelma_core::{EngineConfig, EngineParts, ModuleId, OutputSafety, ProbeKind, create_engine, input, output, param};
use kudelma_dsp::shaper::Order;
use kudelma_modules::{distort, osc, register_all};
use std::sync::Arc;

/// An engine at 48 kHz with every built-in module and the safety stage off,
/// so the probe reads the Wave Shaper's own output.
fn engine() -> EngineParts {
    let mut registry = kudelma_core::Registry::new();
    register_all(&mut registry).expect("built-ins");
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    create_engine(Arc::new(registry), config)
}

/// `frames` of the Wave Shaper `module`'s `out`, through a scope probe, in
/// blocks of 64.
fn capture(parts: &mut EngineParts, module: ModuleId, frames: usize) -> Vec<f32> {
    let output = parts
        .controller
        .output(module, output!(distort::shaper::SHAPER, "out"))
        .unwrap();
    parts.controller.add_probe(output, ProbeKind::Scope).unwrap();
    parts.controller.commit().unwrap();
    let mut left = [0.0; 64];
    let mut right = [0.0; 64];
    let mut done = 0;
    while done < frames {
        let n = 64.min(frames - done);
        parts.engine.process(&mut left[..n], &mut right[..n]);
        done += n;
    }
    let mut got = Vec::with_capacity(frames);
    for chunk in parts.telemetry.scope() {
        got.extend_from_slice(chunk.samples());
    }
    got
}

/// A patch of a sine of about 1 kHz and a Wave Shaper at `curve`, `harmonic`,
/// and `drive`: the sine feeds the Wave Shaper's input if `patched`, and its bias
/// through an assignment of depth 1 if `assigned`. Gives 4,800 frames of the
/// Wave Shaper's `out`.
fn bias_patch(curve: f32, harmonic: f32, drive: f32, patched: bool, assigned: bool) -> Vec<f32> {
    let mut parts = engine();
    let controller = &mut parts.controller;
    // Middle C up an octave and 7.35 semitones: about 1 kHz.
    let sine = controller.add_module(&osc::OSCILLATOR).unwrap();
    controller.set(sine, param!(osc::OSCILLATOR, "octave"), 1.0).unwrap();
    controller.set(sine, param!(osc::OSCILLATOR, "tune"), 7.35).unwrap();
    let shaper = controller.add_module(&distort::shaper::SHAPER).unwrap();
    controller
        .set(shaper, param!(distort::shaper::SHAPER, "curve"), curve)
        .unwrap();
    controller
        .set(shaper, param!(distort::shaper::SHAPER, "harmonic"), harmonic)
        .unwrap();
    controller
        .set(shaper, param!(distort::shaper::SHAPER, "drive"), drive)
        .unwrap();
    if patched {
        controller
            .connect_ports(
                sine,
                output!(osc::OSCILLATOR, "out"),
                shaper,
                input!(distort::shaper::SHAPER, "in"),
            )
            .unwrap();
    }
    if assigned {
        controller
            .assign(
                sine,
                output!(osc::OSCILLATOR, "out"),
                shaper,
                param!(distort::shaper::SHAPER, "bias"),
                1.0,
            )
            .unwrap();
    }
    capture(&mut parts, shaper, 4_800)
}

/// With nothing on its input, a Wave Shaper whose bias is assigned to a sine of
/// about 1 kHz gives exact zeros, for every curve and at every drive: the
/// curve at the bias is taken away, sample by sample (rule 8).
#[test]
fn a_bias_assigned_to_a_sine_keeps_silence_silent() {
    let mut curves: Vec<(f32, f32)> = (0..6).map(|curve| (curve as f32, 3.0)).collect();
    curves.extend((Order::LOWEST..=Order::HIGHEST).map(|n| (6.0, n as f32)));
    for (curve, harmonic) in curves {
        for drive in [0.0, 0.5, 1.0] {
            let out = bias_patch(curve, harmonic, drive, false, true);
            assert_eq!(out.len(), 4_800);
            let loud = out.iter().find(|&&y| y != 0.0);
            assert!(
                loud.is_none(),
                "curve {curve}, harmonic {harmonic}, drive {drive}: {loud:?}"
            );
        }
    }
}

/// The assignment above reaches the bias: with the sine on the input too,
/// the Wave Shaper sounds different with it than without it. Without this, the
/// silence test would also pass if the bias never moved.
#[test]
fn the_assignment_moves_the_bias() {
    let with = bias_patch(0.0, 3.0, 0.5, true, true);
    let without = bias_patch(0.0, 3.0, 0.5, true, false);
    let apart = with
        .iter()
        .zip(&without)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(apart > 0.01, "{apart}");
}
