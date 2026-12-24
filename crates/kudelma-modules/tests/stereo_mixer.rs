//! The Stereo Mixer (`docs/design/p1-modules.md`, Stereo Mixer): a mono
//! input is panned with the -3 dB constant-power law, a stereo input is
//! balanced, and a change of cable width glides over the cable fade.

use kudelma_core::{
    EngineConfig, EngineParts, ModuleId, OutputKey, OutputSafety, ProbeKind, create_engine, input, output, param,
    param_index,
};
use kudelma_dsp::blend::{balance, pan};
use kudelma_modules::{math, mix};
use kudelma_test::{Harness, Signal};
use std::f32::consts::FRAC_1_SQRT_2;

/// The sample rate of these tests.
const RATE: f32 = 48_000.0;

/// The last left and right samples of a render of `harness`, which must
/// have a stereo input so the output has both sides.
fn last_sides(harness: &Harness) -> (f32, f32) {
    let render = harness.render();
    let left = *render
        .voice_output(output!(mix::STEREO_MIXER, "out"), 0, 0)
        .last()
        .unwrap();
    let right = *render
        .voice_output(output!(mix::STEREO_MIXER, "out"), 0, 1)
        .last()
        .unwrap();
    (left, right)
}

/// A Stereo Mixer with a stereo pair on `in1` and a constant on `in2`, at
/// `pan2`; the pair is silent, so only `in2` is heard.
fn mono_at(pan: f32) -> (f32, f32) {
    last_sides(
        &Harness::new(&mix::STEREO_MIXER)
            .frames(64)
            .stereo_input(
                input!(mix::STEREO_MIXER, "in1"),
                [Signal::constant(0.0), Signal::constant(0.0)],
            )
            .input(input!(mix::STEREO_MIXER, "in2"), Signal::constant(0.5))
            .param(param!(mix::STEREO_MIXER, "pan2"), pan),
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
            .stereo_input(
                input!(mix::STEREO_MIXER, "in1"),
                [Signal::constant(0.5), Signal::constant(-0.25)],
            )
            .param(param!(mix::STEREO_MIXER, "pan1"), pan),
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
            .stereo_input(
                input!(mix::STEREO_MIXER, "in1"),
                [Signal::constant(0.5), Signal::constant(0.25)],
            )
            .input(input!(mix::STEREO_MIXER, "in2"), Signal::constant(1.0))
            .input(input!(mix::STEREO_MIXER, "in3"), Signal::constant(1.0))
            .param(param!(mix::STEREO_MIXER, "level1"), 2.0)
            .param(param!(mix::STEREO_MIXER, "pan2"), -1.0)
            .param(param!(mix::STEREO_MIXER, "mute3"), 1.0),
    );
    assert!((left - 2.0).abs() < 1e-6, "{left}");
    assert!((right - 0.5).abs() < 1e-6, "{right}");
}

/// The same output at block sizes 1, 77, and 512, with every control moving.
#[test]
fn block_sizes_give_the_same_output() {
    Harness::new(&mix::STEREO_MIXER)
        .seconds(0.05)
        .stereo_input(
            input!(mix::STEREO_MIXER, "in1"),
            [Signal::phase(100.0), Signal::phase(150.0)],
        )
        .input(input!(mix::STEREO_MIXER, "in2"), Signal::phase(220.0))
        .param_at(0.01, param!(mix::STEREO_MIXER, "pan1"), 0.7)
        .param_at(0.02, param!(mix::STEREO_MIXER, "pan2"), -0.4)
        .param_at(0.03, param!(mix::STEREO_MIXER, "mute2"), 1.0)
        .param_at(0.03, param!(mix::STEREO_MIXER, "level1"), 0.5)
        .check_block_sizes();
}

/// An engine with output safety off, so exact values pass.
fn engine() -> EngineParts {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(RATE)
    };
    create_engine(kudelma_modules::registry(), config)
}

/// The Stereo Mixer's two sides while `in1` changes from a stereo cable,
/// left 0.5 and right -0.25, to a mono cable of 0.5 and back, with `pan1`
/// at `pan`. Each segment is 512, 960, and 960 frames.
fn width_changes(pan: f32) -> [Vec<f32>; 2] {
    let mut parts = engine();
    let c = &mut parts.controller;
    let left_source = c.add_module(&math::CONSTANT).unwrap();
    let right_source = c.add_module(&math::CONSTANT).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    let mixer = c.add_module(&mix::STEREO_MIXER).unwrap();
    let split = c.add_module(&mix::SPLIT).unwrap();
    c.set(left_source, param!(math::CONSTANT, "value"), 0.5).unwrap();
    c.set(right_source, param!(math::CONSTANT, "value"), -0.25).unwrap();
    c.set(mixer, param!(mix::STEREO_MIXER, "pan1"), pan).unwrap();
    c.connect_ports(
        left_source,
        output!(math::CONSTANT, "out"),
        join,
        input!(mix::JOIN, "left"),
    )
    .unwrap();
    c.connect_ports(
        right_source,
        output!(math::CONSTANT, "out"),
        join,
        input!(mix::JOIN, "right"),
    )
    .unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), mixer, input!(mix::STEREO_MIXER, "in1"))
        .unwrap();
    c.connect_ports(
        mixer,
        output!(mix::STEREO_MIXER, "out"),
        split,
        input!(mix::SPLIT, "in"),
    )
    .unwrap();
    let probes = [output!(mix::SPLIT, "left"), output!(mix::SPLIT, "right")].map(|side| {
        let output = c.output(split, side).unwrap();
        c.add_probe(output, ProbeKind::Scope).unwrap()
    });
    c.commit().unwrap();
    let mut out = [Vec::new(), Vec::new()];
    run(&mut parts, probes, 512, &mut out);
    connect(&mut parts, left_source, output!(math::CONSTANT, "out"), mixer);
    run(&mut parts, probes, 960, &mut out);
    connect(&mut parts, join, output!(mix::JOIN, "out"), mixer);
    run(&mut parts, probes, 960, &mut out);
    out
}

/// Cables output `out` of `from` into the mixer's `in1` and commits.
fn connect(parts: &mut EngineParts, from: ModuleId, out: OutputKey, mixer: ModuleId) {
    parts
        .controller
        .connect_ports(from, out, mixer, input!(mix::STEREO_MIXER, "in1"))
        .unwrap();
    parts.controller.commit().unwrap();
}

/// Renders `frames` frames, a multiple of 64, in blocks of 64 and keeps
/// each probe's samples.
fn run(parts: &mut EngineParts, probes: [kudelma_core::ProbeId; 2], frames: usize, out: &mut [Vec<f32>; 2]) {
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    for _ in 0..frames / 64 {
        parts.engine.process(&mut left, &mut right);
        for chunk in parts.telemetry.scope() {
            for (side, probe) in probes.iter().enumerate() {
                if chunk.probe == *probe {
                    out[side].extend_from_slice(chunk.samples());
                }
            }
        }
    }
}

/// A patch that opens with a stereo cable starts as a balance, with no
/// glide from a pan. A change of width then glides with the 5 ms cable fade,
/// as the level smoothing does: 99.3% of the way at its end, with no step,
/// and exactly at the other law soon after. Both sides are checked, with
/// different values on each side of the stereo cable, at pans in the
/// centre, a little to each side, and hard left.
#[test]
fn a_change_of_width_glides_over_the_cable_fade() {
    let fade = (RATE * kudelma_core::cable_fade::CABLE_FADE_SECONDS).round() as usize;
    for position in [0.0, 0.277, -0.277, -1.0] {
        let out = width_changes(position);
        let (balance_left, balance_right) = balance(position);
        let (pan_left, pan_right) = pan(position);
        let stereo = [0.5 * balance_left, -0.25 * balance_right];
        let mono = [0.5 * pan_left, 0.5 * pan_right];
        for (side, out) in out.iter().enumerate() {
            let at = |frame: usize| out[frame];
            let change = (stereo[side] - mono[side]).abs();
            let near = |frame: usize, want: f32| (at(frame) - want).abs() <= 0.01 * change + 1e-7;
            let what = format!("pan {position}, side {side}");
            assert!(
                out[..512].iter().all(|&x| x == stereo[side]),
                "{what}: a balance from the first frame"
            );
            // Stereo to mono at frame 512: the gains glide to the pan law.
            assert!(near(512 + fade, mono[side]), "{what}: {}", at(512 + fade));
            assert!((at(1471) - mono[side]).abs() < 1e-6, "{what}: {}", at(1471));
            // Mono to stereo at frame 1472: back to the balance.
            assert!(near(1472 + fade, stereo[side]), "{what}: {}", at(1472 + fade));
            assert!((at(out.len() - 1) - stereo[side]).abs() < 1e-6, "{what}");
            let largest_step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            // A one-pole glide's first step is its largest: 5/240 of the
            // change. The right side's input also fades over the cable fade,
            // which spreads its change further.
            assert!(
                largest_step <= 0.021 * change + 1e-7,
                "{what}: a step of {largest_step}"
            );
        }
    }
}

/// A pan reads "L 40%", "Centre", and "R 40%", and a player may type the
/// side as its letter or its whole word: "L 40" and "Left 40" are the same.
#[test]
fn a_pan_types_in_as_a_letter_or_a_word() {
    let spec = &mix::STEREO_MIXER.params[param_index!(mix::STEREO_MIXER, "pan1")];
    for (text, want) in [
        ("L 40", -0.4),
        ("Left 40", -0.4),
        ("left 40%", -0.4),
        ("R 40", 0.4),
        ("Right 40%", 0.4),
        ("Centre", 0.0),
        ("-0.4", -0.4),
    ] {
        let value = spec.parse_value_text(text).unwrap();
        assert!((value - want).abs() < 1e-6, "{text}: {value}");
    }
    assert!(spec.parse_value_text("Lots 40").is_err());
    assert_eq!(spec.value_text(-0.4), "L 40%");
    assert_eq!(spec.value_text(0.0), "Centre");
}
