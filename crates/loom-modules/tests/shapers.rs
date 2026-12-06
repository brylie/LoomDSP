//! Engine acceptance tests of the Shaper (`loom.distort.shaper`), for what
//! only a patch can do: a parameter moved by an assignment
//! (`docs/design/shapers.md`, Acceptance criteria). The module's own unit
//! tests cover the rest.

use loom_core::{EngineConfig, EngineParts, ModuleId, OutputSafety, ProbeKind, create_engine};
use loom_dsp::shaper::Order;
use loom_modules::register_all;
use std::sync::Arc;

/// An engine at 48 kHz with every built-in module and the safety stage off,
/// so the probe reads the Shaper's own output.
fn engine() -> EngineParts {
    let mut registry = loom_core::Registry::new();
    register_all(&mut registry).expect("built-ins");
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    create_engine(Arc::new(registry), config)
}

/// `frames` of `module`'s `out`, through a scope probe, in blocks of 64.
fn capture(parts: &mut EngineParts, module: ModuleId, frames: usize) -> Vec<f32> {
    let output = parts.controller.output_ref(module, "out").unwrap();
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

/// A patch of a sine of about 1 kHz and a Shaper at `curve`, `harmonic`,
/// and `drive`: the sine feeds the Shaper's input if `patched`, and its bias
/// through an assignment of depth 1 if `assigned`. Gives 4,800 frames of the
/// Shaper's `out`.
fn bias_patch(curve: f32, harmonic: f32, drive: f32, patched: bool, assigned: bool) -> Vec<f32> {
    let mut parts = engine();
    let controller = &mut parts.controller;
    // Middle C up an octave and 7.35 semitones: about 1 kHz.
    let sine = controller.add_module("loom.osc.sine").unwrap();
    controller.set_param_named(sine, "octave", 1.0).unwrap();
    controller.set_param_named(sine, "tune", 7.35).unwrap();
    let shaper = controller.add_module("loom.distort.shaper").unwrap();
    controller.set_param_named(shaper, "curve", curve).unwrap();
    controller.set_param_named(shaper, "harmonic", harmonic).unwrap();
    controller.set_param_named(shaper, "drive", drive).unwrap();
    if patched {
        controller.connect_named(sine, "out", shaper, "in").unwrap();
    }
    if assigned {
        controller
            .add_assignment_named(sine, "out", shaper, "bias", 1.0)
            .unwrap();
    }
    capture(&mut parts, shaper, 4_800)
}

/// With nothing on its input, a Shaper whose bias is assigned to a sine of
/// about 1 kHz gives exact zeros, for every curve and at every drive: the
/// curve at the bias is taken away, sample by sample (rule 10).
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
/// the Shaper sounds different with it than without it. Without this, the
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
