//! The Stereo Mixer (`docs/design/p1-modules.md`, Stereo Mixer): a mono
//! input is panned with the -3 dB constant-power law, a stereo input is
//! balanced, and a change of cable width glides over the cable fade.

use loom_core::{EngineConfig, EngineParts, ModuleId, OutputSafety, ProbeKind, create_engine};
use loom_modules::mix;
use loom_test::{Harness, Signal};
use std::f32::consts::FRAC_1_SQRT_2;

/// The sample rate of these tests.
const RATE: f32 = 48_000.0;

/// The last left and right samples of a render of `harness`, which must
/// have a stereo input so the output has both sides.
fn last_sides(harness: &Harness) -> (f32, f32) {
    let render = harness.render();
    let left = *render.voice_output("out", 0, 0).last().unwrap();
    let right = *render.voice_output("out", 0, 1).last().unwrap();
    (left, right)
}

/// A Stereo Mixer with a stereo pair on `in1` and a constant on `in2`, at
/// `pan2`; the pair is muted, so only `in2` is heard.
fn mono_at(pan: f32) -> (f32, f32) {
    last_sides(
        &Harness::new(&mix::STEREO_MIXER)
            .frames(64)
            .stereo_input("in1", [Signal::constant(0.0), Signal::constant(0.0)])
            .input("in2", Signal::constant(0.5))
            .param("pan2", pan),
    )
}

/// A mono input follows the constant-power pan law: -3 dB on each side at
/// the centre, all on one side at each end.
#[test]
fn a_mono_input_is_panned_with_the_constant_power_law() {
    let (left, right) = mono_at(0.0);
    assert!((left - 0.5 * FRAC_1_SQRT_2).abs() < 1e-6, "{left}");
    assert_eq!(left, right);
    let (left, right) = mono_at(-1.0);
    assert!((left - 0.5).abs() < 1e-6 && right.abs() < 1e-6, "{left} {right}");
    let (left, right) = mono_at(1.0);
    assert!(left.abs() < 1e-6 && (right - 0.5).abs() < 1e-6, "{left} {right}");
    let (left, right) = mono_at(0.5);
    assert!((left * left + right * right - 0.25).abs() < 1e-6, "the power holds");
}

/// A stereo pair at `pan1`, its sides 0.5 and -0.25.
fn stereo_at(pan: f32) -> (f32, f32) {
    last_sides(
        &Harness::new(&mix::STEREO_MIXER)
            .frames(64)
            .stereo_input("in1", [Signal::constant(0.5), Signal::constant(-0.25)])
            .param("pan1", pan),
    )
}

/// A stereo input is balanced: both sides pass at unity in the centre, and
/// turning lowers only the far side, to silence at the end.
#[test]
fn a_stereo_input_is_balanced() {
    assert_eq!(stereo_at(0.0), (0.5, -0.25));
    let (left, right) = stereo_at(1.0);
    assert!(left.abs() < 1e-6 && right == -0.25, "{left} {right}");
    let (left, right) = stereo_at(-1.0);
    assert!(left == 0.5 && right.abs() < 1e-6, "{left} {right}");
    let (left, right) = stereo_at(0.5);
    assert!(
        (left - 0.5 * FRAC_1_SQRT_2).abs() < 1e-6 && right == -0.25,
        "{left} {right}"
    );
}

/// The level and the mute work as on the Mixer, on both sides, and the
/// inputs add.
#[test]
fn levels_mutes_and_the_sum_match_the_mixer() {
    let (left, right) = last_sides(
        &Harness::new(&mix::STEREO_MIXER)
            .frames(512)
            .stereo_input("in1", [Signal::constant(0.5), Signal::constant(0.25)])
            .input("in2", Signal::constant(1.0))
            .input("in3", Signal::constant(1.0))
            .param("level1", 2.0)
            .param("pan2", -1.0)
            .param("mute3", 1.0),
    );
    assert!((left - 2.0).abs() < 1e-6, "{left}");
    assert!((right - 0.5).abs() < 1e-6, "{right}");
}

/// The same output at block sizes 1, 77, and 512, with every control moving.
#[test]
fn block_sizes_give_the_same_output() {
    Harness::new(&mix::STEREO_MIXER)
        .seconds(0.05)
        .stereo_input("in1", [Signal::phase(100.0), Signal::phase(150.0)])
        .input("in2", Signal::phase(220.0))
        .param_at(0.01, "pan1", 0.7)
        .param_at(0.02, "pan2", -0.4)
        .param_at(0.03, "mute2", 1.0)
        .param_at(0.03, "level1", 0.5)
        .check_block_sizes();
}

/// An engine with output safety off, so exact values pass.
fn engine() -> EngineParts {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(RATE)
    };
    create_engine(loom_modules::registry(), config)
}

/// The Stereo Mixer's left output while `in1` changes from a stereo cable
/// to a mono one and back. The cable carries 0.5 on both sides either way,
/// so only the gain changes: unity as a balance, -3 dB as a pan.
fn width_changes() -> Vec<f32> {
    let mut parts = engine();
    let c = &mut parts.controller;
    let source = c.add_module("loom.math.constant").unwrap();
    let join = c.add_module("loom.mix.join").unwrap();
    let mixer = c.add_module("loom.mix.stereo").unwrap();
    let split = c.add_module("loom.mix.split").unwrap();
    c.set_param_named(source, "value", 0.5).unwrap();
    c.connect_named(source, "out", join, "left").unwrap();
    c.connect_named(source, "out", join, "right").unwrap();
    c.connect_named(join, "out", mixer, "in1").unwrap();
    c.connect_named(mixer, "out", split, "in").unwrap();
    let left = c.output_ref(split, "left").unwrap();
    let probe = c.add_probe(left, ProbeKind::Scope).unwrap();
    c.commit().unwrap();
    let mut out = Vec::new();
    run(&mut parts, probe, 512, &mut out);
    connect(&mut parts, source, mixer);
    run(&mut parts, probe, 960, &mut out);
    connect(&mut parts, join, mixer);
    run(&mut parts, probe, 960, &mut out);
    out
}

/// Cables `from`'s `out` into the mixer's `in1` and commits.
fn connect(parts: &mut EngineParts, from: ModuleId, mixer: ModuleId) {
    parts.controller.connect_named(from, "out", mixer, "in1").unwrap();
    parts.controller.commit().unwrap();
}

/// Renders `frames` frames, a multiple of 64, in blocks of 64 and keeps the probe's samples.
fn run(parts: &mut EngineParts, probe: loom_core::ProbeId, frames: usize, out: &mut Vec<f32>) {
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    for _ in 0..frames / 64 {
        parts.engine.process(&mut left, &mut right);
        for chunk in parts.telemetry.scope() {
            if chunk.probe == probe {
                out.extend_from_slice(chunk.samples());
            }
        }
    }
}

/// A patch that opens with a stereo cable starts as a balance, with no
/// glide from a pan. A change of width then glides with the 5 ms cable fade,
/// as the level smoothing does: 99.3% of the way at its end, with no step,
/// and exactly at the other law soon after.
#[test]
fn a_change_of_width_glides_over_the_cable_fade() {
    let out = width_changes();
    let fade = (RATE * loom_core::cable_fade::CABLE_FADE_SECONDS).round() as usize;
    let (pan, balance) = (0.5 * FRAC_1_SQRT_2, 0.5);
    let change = balance - pan;
    assert!(
        out[..512].iter().all(|&x| x == balance),
        "a balance from the first frame"
    );
    // Stereo to mono at frame 512: the gain glides from unity to -3 dB.
    assert!((out[512 + fade] - pan).abs() < 0.01 * change, "{}", out[512 + fade]);
    assert!((out[1471] - pan).abs() < 1e-6, "{}", out[1471]);
    // Mono to stereo at frame 1472: back to unity.
    assert!(
        (out[1472 + fade] - balance).abs() < 0.01 * change,
        "{}",
        out[1472 + fade]
    );
    assert!((out[out.len() - 1] - balance).abs() < 1e-6);
    let largest_step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    // A one-pole glide's first step is its largest: 5/240 of the change.
    assert!(largest_step <= 0.021 * change, "a step of {largest_step}");
}
