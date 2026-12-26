//! End-to-end checks for the stereo channel tools (stereo spec, rule 21).

use kudelma_core::OutputKey;
use kudelma_core::{EngineConfig, ProbeKind, create_engine, input, output, param};
use kudelma_modules::{filter, io, math, mix, osc};

/// A Constant's output.
const CONSTANT_OUT: OutputKey = output!(math::CONSTANT, "out");
/// A Join's stereo output.
const JOIN_OUT: OutputKey = output!(mix::JOIN, "out");
/// Mid/Side Split's mid output.
const SPLIT_MID: OutputKey = output!(mix::MID_SIDE_SPLIT, "mid");
/// Mid/Side Split's side output.
const SPLIT_SIDE: OutputKey = output!(mix::MID_SIDE_SPLIT, "side");
/// Audio Out's input.
const AUDIO_IN: kudelma_core::InputKey = input!(io::AUDIO_OUT, "in");

/// Join and Split preserve each mono input at every supported block size.
#[test]
fn join_then_split_preserves_both_inputs() {
    for block in [1, 77, 512] {
        let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(48_000.0));
        let left = parts.controller.add_module(&math::CONSTANT).unwrap();
        let right = parts.controller.add_module(&math::CONSTANT).unwrap();
        let join = parts.controller.add_module(&mix::JOIN).unwrap();
        let split = parts.controller.add_module(&mix::SPLIT).unwrap();
        parts
            .controller
            .set(left, param!(math::CONSTANT, "value"), 0.25)
            .unwrap();
        parts
            .controller
            .set(right, param!(math::CONSTANT, "value"), -0.5)
            .unwrap();
        parts
            .controller
            .connect_ports(left, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "left"))
            .unwrap();
        parts
            .controller
            .connect_ports(right, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "right"))
            .unwrap();
        parts
            .controller
            .connect_ports(join, output!(mix::JOIN, "out"), split, input!(mix::SPLIT, "in"))
            .unwrap();
        let left_output = parts.controller.output(split, output!(mix::SPLIT, "left")).unwrap();
        let right_output = parts.controller.output(split, output!(mix::SPLIT, "right")).unwrap();
        let left_probe = parts.controller.add_probe(left_output, ProbeKind::Scope).unwrap();
        let right_probe = parts.controller.add_probe(right_output, ProbeKind::Scope).unwrap();
        parts.controller.commit().unwrap();
        let mut l = vec![0.0; block];
        let mut r = vec![0.0; block];
        parts.engine.process(&mut l, &mut r);
        let mut seen = [0, 0];
        for chunk in parts.telemetry.scope() {
            let (index, expected) = if chunk.probe == left_probe {
                (0, 0.25)
            } else {
                assert_eq!(chunk.probe, right_probe);
                (1, -0.5)
            };
            assert!(chunk.samples().iter().all(|&value| value == expected));
            seen[index] += chunk.len as usize;
        }
        assert_eq!(seen, [block, block]);
    }
}

/// A running filter's new right copy starts with its left copy's state.
#[test]
fn running_filter_keeps_its_state_when_stereo_arrives() {
    for block in [1, 77, 512] {
        let config = EngineConfig {
            max_block: 512,
            ..EngineConfig::with_sample_rate(48_000.0)
        };
        let mut parts = create_engine(kudelma_modules::registry(), config);
        let c = &mut parts.controller;
        let source = c.add_module(&math::CONSTANT).unwrap();
        let filter = c.add_module(&filter::SVF).unwrap();
        let join = c.add_module(&mix::JOIN).unwrap();
        let split = c.add_module(&mix::SPLIT).unwrap();
        c.set(source, param!(math::CONSTANT, "value"), 0.5).unwrap();
        c.set(filter, param!(filter::SVF, "cutoff"), 150.0).unwrap();
        c.connect_ports(
            source,
            output!(math::CONSTANT, "out"),
            filter,
            input!(filter::SVF, "in"),
        )
        .unwrap();
        c.connect_ports(
            filter,
            output!(filter::SVF, "low_pass"),
            split,
            input!(mix::SPLIT, "in"),
        )
        .unwrap();
        let l = c.output(split, output!(mix::SPLIT, "left")).unwrap();
        let r = c.output(split, output!(mix::SPLIT, "right")).unwrap();
        let left_probe = c.add_probe(l, ProbeKind::Scope).unwrap();
        let right_probe = c.add_probe(r, ProbeKind::Scope).unwrap();
        c.commit().unwrap();
        let mut left = vec![0.0; block];
        let mut right = vec![0.0; block];
        for _ in 0..4 {
            parts.engine.process(&mut left, &mut right);
            parts.telemetry.scope().for_each(drop);
        }
        let c = &mut parts.controller;
        c.connect_ports(source, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "left"))
            .unwrap();
        c.connect_ports(source, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "right"))
            .unwrap();
        c.connect_ports(join, output!(mix::JOIN, "out"), filter, input!(filter::SVF, "in"))
            .unwrap();
        assert!(c.commit().unwrap().runs_per_channel(filter));
        parts.engine.process(&mut left, &mut right);
        let mut l = Vec::new();
        let mut r = Vec::new();
        for chunk in parts.telemetry.scope() {
            if chunk.probe == left_probe {
                l.extend_from_slice(chunk.samples());
            }
            if chunk.probe == right_probe {
                r.extend_from_slice(chunk.samples());
            }
        }
        assert_eq!(l.len(), block);
        assert_eq!(r.len(), block);
        assert_eq!(l, r, "block {block}");
    }
}

/// Each side of a stereo Multimode Filter matches a separate mono Multimode Filter on that signal.
#[test]
fn stereo_svf_matches_two_mono_filters() {
    for block in [1, 77, 512] {
        let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(48_000.0));
        let c = &mut parts.controller;
        let left = c.add_module(&math::CONSTANT).unwrap();
        let right = c.add_module(&math::CONSTANT).unwrap();
        let join = c.add_module(&mix::JOIN).unwrap();
        let stereo = c.add_module(&filter::SVF).unwrap();
        let mono_left = c.add_module(&filter::SVF).unwrap();
        let mono_right = c.add_module(&filter::SVF).unwrap();
        let split = c.add_module(&mix::SPLIT).unwrap();
        c.set(left, param!(math::CONSTANT, "value"), 0.25).unwrap();
        c.set(right, param!(math::CONSTANT, "value"), -0.4).unwrap();
        for filter in [stereo, mono_left, mono_right] {
            c.set(filter, param!(filter::SVF, "cutoff"), 180.0).unwrap();
            c.set(filter, param!(filter::SVF, "resonance"), 0.6).unwrap();
        }
        c.connect_ports(left, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "left"))
            .unwrap();
        c.connect_ports(right, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "right"))
            .unwrap();
        c.connect_ports(join, output!(mix::JOIN, "out"), stereo, input!(filter::SVF, "in"))
            .unwrap();
        c.connect_ports(
            stereo,
            output!(filter::SVF, "low_pass"),
            split,
            input!(mix::SPLIT, "in"),
        )
        .unwrap();
        c.connect_ports(
            left,
            output!(math::CONSTANT, "out"),
            mono_left,
            input!(filter::SVF, "in"),
        )
        .unwrap();
        c.connect_ports(
            right,
            output!(math::CONSTANT, "out"),
            mono_right,
            input!(filter::SVF, "in"),
        )
        .unwrap();
        let outputs = [
            (split, output!(mix::SPLIT, "left")),
            (split, output!(mix::SPLIT, "right")),
            (mono_left, output!(filter::SVF, "low_pass")),
            (mono_right, output!(filter::SVF, "low_pass")),
        ];
        let probes: Vec<_> = outputs
            .iter()
            .map(|&(module, key)| {
                let output = c.output(module, key).unwrap();
                c.add_probe(output, ProbeKind::Scope).unwrap()
            })
            .collect();
        let report = c.commit().unwrap();
        assert!(report.runs_per_channel(stereo));
        assert!(!report.runs_per_channel(mono_left));
        assert!(!report.runs_per_channel(mono_right));
        let mut results = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        let mut remaining = 1024;
        while remaining > 0 {
            let count = block.min(remaining);
            parts.engine.process(&mut vec![0.0; count], &mut vec![0.0; count]);
            for chunk in parts.telemetry.scope() {
                let index = probes.iter().position(|&probe| probe == chunk.probe).unwrap();
                results[index].extend_from_slice(chunk.samples());
            }
            remaining -= count;
        }
        assert_eq!(results[0].len(), 1024);
        assert_eq!(results[0], results[2], "left, block {block}");
        assert_eq!(results[1], results[3], "right, block {block}");
        assert_ne!(results[0], results[1]);
    }
}

/// Wraps the built-in seeded Noise with an audio input that can turn stereo.
struct SeededNoise(Box<dyn kudelma_core::Module>);

impl kudelma_core::Module for SeededNoise {
    fn process(&mut self, ctx: &kudelma_core::ProcessContext<'_>, io: &mut kudelma_core::PortIo<'_>) {
        self.0.process(ctx, io);
    }

    fn reset(&mut self) {
        self.0.reset();
    }

    fn copy_state_from(&mut self, other: &dyn kudelma_core::Module) -> bool {
        other
            .as_any()
            .downcast_ref::<Self>()
            .is_some_and(|other| self.0.copy_state_from(other.0.as_ref()))
    }
}

/// The test input lets the engine create a right copy of built-in Noise.
static SEEDED_NOISE: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
    id: "test.seeded-noise",
    version: 1,
    name: "Seeded noise test",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Tests a seeded module turning stereo.",
    inputs: &[kudelma_core::PortSpec {
        name: "in",
        label: "In",
        signal: kudelma_core::SignalType::Audio,
        description: "The input that selects the channel width.",
        default: kudelma_core::PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: kudelma_core::Channels::PerChannel,
    }],
    outputs: &[kudelma_core::PortSpec {
        name: "out",
        label: "Out",
        signal: kudelma_core::SignalType::Audio,
        description: "The seeded noise stream.",
        default: kudelma_core::PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: kudelma_core::Channels::PerChannel,
    }],
    params: &[],
    role: kudelma_core::ModuleRole::Dsp(|config| {
        let kudelma_core::ModuleRole::Dsp(factory) = osc::NOISE.role else {
            panic!("Noise is a DSP module");
        };
        Box::new(SeededNoise(factory(config)))
    }),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// A running seeded module gets different, repeatable streams after stereo arrives.
#[test]
fn seeded_noise_turns_stereo_deterministically() {
    fn render(block: usize) -> [Vec<f32>; 2] {
        let mut registry = kudelma_core::Registry::new();
        kudelma_modules::register_all(&mut registry).unwrap();
        registry.register(&SEEDED_NOISE).unwrap();
        let mut parts = create_engine(std::sync::Arc::new(registry), EngineConfig::with_sample_rate(48_000.0));
        let c = &mut parts.controller;
        let source = c.add_module(&math::CONSTANT).unwrap();
        let join = c.add_module(&mix::JOIN).unwrap();
        let noise = c.add_module(&SEEDED_NOISE).unwrap();
        let split = c.add_module(&mix::SPLIT).unwrap();
        c.connect_ports(
            source,
            output!(math::CONSTANT, "out"),
            noise,
            input!(SEEDED_NOISE, "in"),
        )
        .unwrap();
        c.connect_ports(noise, output!(SEEDED_NOISE, "out"), split, input!(mix::SPLIT, "in"))
            .unwrap();
        let probes = [output!(mix::SPLIT, "left"), output!(mix::SPLIT, "right")].map(|side| {
            let out = c.output(split, side).unwrap();
            c.add_probe(out, ProbeKind::Scope).unwrap()
        });
        assert!(!c.commit().unwrap().runs_per_channel(noise));
        let mut remaining = 200;
        while remaining > 0 {
            let count = block.min(remaining);
            parts.engine.process(&mut vec![0.0; count], &mut vec![0.0; count]);
            parts.telemetry.scope().for_each(drop);
            remaining -= count;
        }
        let c = &mut parts.controller;
        c.connect_ports(source, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "left"))
            .unwrap();
        c.connect_ports(source, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "right"))
            .unwrap();
        c.connect_ports(join, output!(mix::JOIN, "out"), noise, input!(SEEDED_NOISE, "in"))
            .unwrap();
        assert!(c.commit().unwrap().runs_per_channel(noise));
        let mut result = [Vec::new(), Vec::new()];
        let mut remaining = 512;
        while remaining > 0 {
            let count = block.min(remaining);
            parts.engine.process(&mut vec![0.0; count], &mut vec![0.0; count]);
            for chunk in parts.telemetry.scope() {
                let channel = probes.iter().position(|&probe| probe == chunk.probe).unwrap();
                result[channel].extend_from_slice(chunk.samples());
            }
            remaining -= count;
        }
        result
    }
    let first = render(1);
    assert_eq!(first[0].len(), 512);
    assert_eq!(first[1].len(), 512);
    assert_ne!(first[0], first[1]);
    assert_eq!(first, render(77));
    assert_eq!(first, render(512));
}

/// An engine with the safety stage off and past its fade-in, so its output
/// reads as exact values.
fn quiet_engine() -> kudelma_core::EngineParts {
    let config = EngineConfig {
        output_safety: kudelma_core::OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    let mut silence = [0.0; 1024];
    parts.engine.process(&mut silence.clone(), &mut silence);
    parts
}

/// A constant source at `value`.
fn constant(controller: &mut kudelma_core::Controller, value: f32) -> kudelma_core::ModuleId {
    let id = controller.add_module(&math::CONSTANT).unwrap();
    controller.set(id, param!(math::CONSTANT, "value"), value).unwrap();
    id
}

/// A stereo cable of two constants.
fn pair(controller: &mut kudelma_core::Controller, left: f32, right: f32) -> kudelma_core::ModuleId {
    let (l, r) = (constant(controller, left), constant(controller, right));
    let join = controller.add_module(&mix::JOIN).unwrap();
    controller
        .connect_ports(l, CONSTANT_OUT, join, input!(mix::JOIN, "left"))
        .unwrap();
    controller
        .connect_ports(r, CONSTANT_OUT, join, input!(mix::JOIN, "right"))
        .unwrap();
    join
}

/// Commits, then the last frame of the output after the cable fades and the
/// smoothing have settled, left and right.
fn settle(parts: &mut kudelma_core::EngineParts) -> (f32, f32) {
    parts.controller.commit().unwrap();
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    parts.engine.process(&mut l, &mut r);
    (l[4_799], r[4_799])
}

/// A Pan at `knob`, fed by output `from` of `source`, into Audio Out.
fn pan_into_out(
    parts: &mut kudelma_core::EngineParts,
    (source, from): (kudelma_core::ModuleId, OutputKey),
    knob: f32,
) -> kudelma_core::ModuleId {
    let c = &mut parts.controller;
    let pan = c.add_module(&mix::PAN).unwrap();
    c.set(pan, param!(mix::PAN, "pan"), knob).unwrap();
    c.connect_ports(source, from, pan, input!(mix::PAN, "in")).unwrap();
    let audio = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(pan, output!(mix::PAN, "out"), audio, AUDIO_IN).unwrap();
    pan
}

/// A mono cable is panned with the constant-power law (stereo.md, the stereo
/// tool, Pan).
#[test]
fn pan_places_a_mono_cable_with_constant_power() {
    for knob in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
        let mut parts = quiet_engine();
        let source = constant(&mut parts.controller, 1.0);
        pan_into_out(&mut parts, (source, CONSTANT_OUT), knob);
        let (l, r) = settle(&mut parts);
        let theta = (knob + 1.0) * std::f32::consts::FRAC_PI_4;
        assert!(
            (l - theta.cos()).abs() < 1e-5 && (r - theta.sin()).abs() < 1e-5,
            "{knob}: {l}, {r}"
        );
        assert!((l * l + r * r - 1.0).abs() < 1e-4, "power is kept at {knob}");
    }
}

/// A stereo cable is balanced: unity at the centre, and the far side lowered
/// by `cos(pan·π/2)` (stereo.md, the stereo tool, Pan).
#[test]
fn pan_balances_a_stereo_cable() {
    for (knob, want) in [
        (0.0f32, (0.3f32, -0.6f32)),
        (0.5, (0.3 * (0.25f32 * std::f32::consts::PI).cos(), -0.6)),
        (-0.5, (0.3, -0.6 * (0.25f32 * std::f32::consts::PI).cos())),
    ] {
        let mut parts = quiet_engine();
        let source = pair(&mut parts.controller, 0.3, -0.6);
        pan_into_out(&mut parts, (source, JOIN_OUT), knob);
        let (l, r) = settle(&mut parts);
        assert!(
            (l - want.0).abs() < 1e-5 && (r - want.1).abs() < 1e-5,
            "{knob}: {l}, {r}"
        );
    }
}

/// The `pan` jack adds to the knob after the assignments, and the sum is
/// clamped to -1 to 1 (stereo.md, the stereo tool, Pan).
#[test]
fn the_pan_jack_adds_and_is_clamped() {
    for (knob, jack, place) in [
        (0.0f32, 0.5f32, 0.5f32),
        (0.5, 0.75, 1.0),
        (-0.5, -0.75, -1.0),
        (0.25, -0.5, -0.25),
    ] {
        let mut parts = quiet_engine();
        let source = constant(&mut parts.controller, 1.0);
        let pan = pan_into_out(&mut parts, (source, CONSTANT_OUT), knob);
        let offset = constant(&mut parts.controller, jack);
        parts
            .controller
            .connect_ports(offset, CONSTANT_OUT, pan, input!(mix::PAN, "pan"))
            .unwrap();
        let (l, r) = settle(&mut parts);
        let theta = (place + 1.0) * std::f32::consts::FRAC_PI_4;
        assert!(
            (l - theta.cos()).abs() < 1e-5 && (r - theta.sin()).abs() < 1e-5,
            "{knob} + {jack}: {l}, {r}"
        );
    }
}

/// Mid/Side Split then Join gives a stereo cable back within one rounding
/// step (stereo.md, the stereo tool, Mid/Side).
#[test]
fn mid_side_split_then_join_round_trips() {
    for (left, right) in [(0.3f32, -0.7f32), (1.0, 1.0), (0.1234, 0.9876), (-0.5, 0.0)] {
        let mut parts = quiet_engine();
        let c = &mut parts.controller;
        let source = pair(c, left, right);
        let split = c.add_module(&mix::MID_SIDE_SPLIT).unwrap();
        let join = c.add_module(&mix::MID_SIDE_JOIN).unwrap();
        c.connect_ports(source, JOIN_OUT, split, input!(mix::MID_SIDE_SPLIT, "in"))
            .unwrap();
        c.connect_ports(split, SPLIT_MID, join, input!(mix::MID_SIDE_JOIN, "mid"))
            .unwrap();
        c.connect_ports(split, SPLIT_SIDE, join, input!(mix::MID_SIDE_JOIN, "side"))
            .unwrap();
        let audio = c.add_module(&io::AUDIO_OUT).unwrap();
        c.connect_ports(join, output!(mix::MID_SIDE_JOIN, "out"), audio, AUDIO_IN)
            .unwrap();
        let (l, r) = settle(&mut parts);
        assert!((l - left).abs() <= f32::EPSILON * left.abs().max(1.0), "{left}: {l}");
        assert!((r - right).abs() <= f32::EPSILON * right.abs().max(1.0), "{right}: {r}");
    }
}

/// The mid of a mono source is the source itself, and its side is 0: the
/// factor is 1/2, the mean a stereo cable downmixes to (stereo.md, the stereo
/// tool, Mid/Side).
#[test]
fn the_mid_of_a_mono_source_is_the_source() {
    let mut parts = quiet_engine();
    let c = &mut parts.controller;
    let source = constant(c, 0.37);
    let split = c.add_module(&mix::MID_SIDE_SPLIT).unwrap();
    c.connect_ports(source, CONSTANT_OUT, split, input!(mix::MID_SIDE_SPLIT, "in"))
        .unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    c.connect_ports(split, SPLIT_MID, join, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(split, SPLIT_SIDE, join, input!(mix::JOIN, "right"))
        .unwrap();
    let audio = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(join, JOIN_OUT, audio, AUDIO_IN).unwrap();
    assert_eq!(settle(&mut parts), (0.37, 0.0));
}

/// A Width at `width`, fed by output `from` of `source`, into Audio Out.
fn width_into_out(
    parts: &mut kudelma_core::EngineParts,
    (source, from): (kudelma_core::ModuleId, OutputKey),
    width: f32,
) {
    let c = &mut parts.controller;
    let module = c.add_module(&mix::WIDTH).unwrap();
    c.set(module, param!(mix::WIDTH, "width"), width).unwrap();
    c.connect_ports(source, from, module, input!(mix::WIDTH, "in")).unwrap();
    let audio = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(module, output!(mix::WIDTH, "out"), audio, AUDIO_IN)
        .unwrap();
}

/// A width of 1 gives the stereo input back exactly (stereo.md, the stereo
/// tool, Width).
#[test]
fn width_one_is_bit_identical() {
    for (left, right) in [(0.3f32, -0.7f32), (0.1234, 0.9876), (1e-7, -0.35)] {
        let mut parts = quiet_engine();
        let source = pair(&mut parts.controller, left, right);
        width_into_out(&mut parts, (source, JOIN_OUT), 1.0);
        assert_eq!(settle(&mut parts), (left, right));
    }
}

/// A width of 0 gives the mean on both sides, the downmix of rule 11
/// (stereo.md, the stereo tool, Width).
#[test]
fn width_zero_is_the_mono_mean() {
    let mut parts = quiet_engine();
    let source = pair(&mut parts.controller, 0.3, -0.7);
    width_into_out(&mut parts, (source, JOIN_OUT), 0.0);
    let (l, r) = settle(&mut parts);
    let mean = 0.3f32 * 0.5 + -0.7 * 0.5;
    assert!((l - mean).abs() < 1e-6 && (r - mean).abs() < 1e-6, "{l}, {r}");
}

/// A mono cable has no side part, so Width passes it unchanged at any width
/// (stereo.md, the stereo tool, Width).
#[test]
fn a_mono_cable_is_unchanged_at_any_width() {
    for width in [0.0f32, 0.37, 1.0, 2.0] {
        let mut parts = quiet_engine();
        let source = constant(&mut parts.controller, 0.1234);
        width_into_out(&mut parts, (source, CONSTANT_OUT), width);
        assert_eq!(settle(&mut parts), (0.1234, 0.1234), "{width}");
    }
}

/// The mid part never changes, and the side part scales by the width
/// (stereo.md, the stereo tool, Width).
#[test]
fn width_keeps_the_mid_and_scales_the_side() {
    // Small enough that Audio Out's limit of 1 never cuts the widest.
    let (left, right) = (0.15f32, -0.35f32);
    for width in [0.0f32, 0.5, 1.5, 2.0] {
        let mut parts = quiet_engine();
        let source = pair(&mut parts.controller, left, right);
        width_into_out(&mut parts, (source, JOIN_OUT), width);
        let (l, r) = settle(&mut parts);
        let (mid, side) = ((left + right) * 0.5, (left - right) * 0.5);
        assert!(((l + r) * 0.5 - mid).abs() < 1e-6, "mid at {width}");
        assert!(((l - r) * 0.5 - width * side).abs() < 1e-6, "side at {width}");
    }
}

/// The place a mono cable at 1 was panned to, read back from the gains of
/// the constant-power law.
fn place_of((l, r): (f32, f32)) -> f32 {
    r.atan2(l) / std::f32::consts::FRAC_PI_4 - 1.0
}

/// The jack adds after the assignments: the knob with its assignment, plus
/// the jack, then clamped (naming rule 13).
#[test]
fn the_pan_jack_adds_after_the_assignments() {
    let assigned = |jack: Option<f32>| {
        let mut parts = quiet_engine();
        let source = constant(&mut parts.controller, 1.0);
        let pan = pan_into_out(&mut parts, (source, CONSTANT_OUT), 0.0);
        let modulator = constant(&mut parts.controller, 1.0);
        parts
            .controller
            .assign(modulator, CONSTANT_OUT, pan, param!(mix::PAN, "pan"), 0.25)
            .unwrap();
        if let Some(jack) = jack {
            let offset = constant(&mut parts.controller, jack);
            parts
                .controller
                .connect_ports(offset, CONSTANT_OUT, pan, input!(mix::PAN, "pan"))
                .unwrap();
        }
        place_of(settle(&mut parts))
    };
    let alone = assigned(None);
    assert!(alone > 0.05 && alone < 0.95, "the assignment moves the pan: {alone}");
    let with_jack = assigned(Some(0.3));
    assert!((with_jack - (alone + 0.3)).abs() < 1e-4, "{alone} + 0.3 != {with_jack}");
    assert!((assigned(Some(1.0)) - 1.0).abs() < 1e-4, "clamped at the right");
}
