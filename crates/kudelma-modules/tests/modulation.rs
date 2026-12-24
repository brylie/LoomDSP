//! Engine acceptance tests for parameter modulation.

use kudelma_core::{
    AssignmentId, Controller, EngineConfig, EngineParts, InputKey, MidiEvent, ModuleDescriptor, ModuleId, OutputKey,
    OutputSafety, ParamKey, Polarity, ProbeKind, create_engine, input, output, param,
};
use kudelma_modules::test_modules;
use kudelma_modules::{
    dynamics, env, eq, filter, io, level, lfo, logic, math, midi, mix, osc, phase, register_all, ui,
};
use std::sync::Arc;

fn engine() -> EngineParts {
    let mut registry = kudelma_core::Registry::new();
    register_all(&mut registry).expect("built-ins");
    test_modules::register(&mut registry).expect("test modules");
    // These tests read exact parameter values through Audio Out, so the
    // safety stage is off (ADR-0019).
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = create_engine(Arc::new(registry), config);
    // Play past the fade-in, which runs even with the stage off.
    let mut silence = [0.0; 1024];
    parts.engine.process(&mut silence.clone(), &mut silence);
    parts
}

fn render(parts: &mut EngineParts, frames: usize, block: usize) -> Vec<f32> {
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    let mut position = 0;
    while position < frames {
        let n = block.min(frames - position);
        parts
            .engine
            .process(&mut left[position..position + n], &mut right[position..position + n]);
        position += n;
    }
    left
}

/// Reads a module output through a scope probe, so values outside -1 to 1
/// are not clipped the way the final audio output is.
fn capture(parts: &mut EngineParts, module: ModuleId, out: OutputKey, frames: usize, block: usize) -> Vec<f32> {
    let output = parts.controller.output(module, out).unwrap();
    parts.controller.add_probe(output, ProbeKind::Scope).unwrap();
    parts.controller.commit().unwrap();
    let mut left = vec![0.0; block];
    let mut right = vec![0.0; block];
    let mut done = 0;
    while done < frames {
        let n = block.min(frames - done);
        parts.engine.process(&mut left[..n], &mut right[..n]);
        done += n;
    }
    let mut got = Vec::with_capacity(frames);
    for chunk in parts.telemetry.scope() {
        got.extend_from_slice(chunk.samples());
    }
    got
}

fn listen(controller: &mut Controller, module: ModuleId, port: OutputKey) {
    let audio = controller.add_module(&io::AUDIO_OUT).unwrap();
    controller
        .connect_ports(module, port, audio, input!(io::AUDIO_OUT, "in"))
        .unwrap();
}

fn module(
    controller: &mut Controller,
    kind: &'static kudelma_core::ModuleDescriptor,
    param: kudelma_core::ParamKey,
    value: f32,
) -> ModuleId {
    let id = controller.add_module(kind).unwrap();
    controller.set(id, param, value).unwrap();
    id
}

#[test]
fn constant_source_lands_on_the_midpoint() {
    let mut parts = engine();
    let source = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    parts
        .controller
        .assign(
            source,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            0.5,
        )
        .unwrap();
    listen(&mut parts.controller, sink, output!(test_modules::LINEAR, "out"));
    parts.controller.commit().unwrap();

    let left = render(&mut parts, 32, 32);
    assert!(left.iter().all(|&sample| sample == 0.5), "{left:?}");
}

/// One Macro assigned to three parameters moves all three, each by its own
/// depth (M2 modules, Macro). Each parameter is read from its own engine,
/// because a capture reads every probe added so far.
#[test]
fn a_macro_moves_every_parameter_it_is_assigned_to() {
    const DEPTHS: [f32; 3] = [0.1, 0.2, 0.4];
    for (target, depth) in DEPTHS.into_iter().enumerate() {
        let mut parts = engine();
        let knob = module(&mut parts.controller, &ui::MACRO, param!(ui::MACRO, "value"), 1.0);
        let sinks = DEPTHS.map(|depth| {
            let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
            parts
                .controller
                .assign(
                    knob,
                    output!(ui::MACRO, "out"),
                    sink,
                    param!(test_modules::LINEAR, "level"),
                    depth,
                )
                .unwrap();
            sink
        });
        let left = capture(&mut parts, sinks[target], output!(test_modules::LINEAR, "out"), 8, 8);
        assert!(left.iter().all(|&sample| sample == depth), "{left:?} vs {depth}");
    }
}

#[test]
fn cutoff_depth_moves_a_tenth_of_the_knob() {
    let spec = test_modules::LOG.params[0];
    let expected = spec.denormalize(spec.normalize(1_000.0) + 0.1);

    let mut parts = engine();
    let source = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let sink = parts.controller.add_module(&test_modules::LOG).unwrap();
    parts
        .controller
        .assign(
            source,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LOG, "cutoff"),
            0.1,
        )
        .unwrap();
    let left = capture(&mut parts, sink, output!(test_modules::LOG, "out"), 8, 8);
    assert!(left.iter().all(|&sample| sample == expected), "{left:?} vs {expected}");
}

#[test]
fn assignments_sum_then_clamp_and_integers_stay_whole() {
    let mut parts = engine();
    let a = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let b = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    parts
        .controller
        .assign(
            a,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            0.25,
        )
        .unwrap();
    parts
        .controller
        .assign(
            b,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            0.25,
        )
        .unwrap();
    listen(&mut parts.controller, sink, output!(test_modules::LINEAR, "out"));
    parts.controller.commit().unwrap();
    assert!(render(&mut parts, 4, 4).iter().all(|&sample| sample == 0.5));

    let mut parts = engine();
    let a = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let b = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    parts
        .controller
        .assign(
            a,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            0.75,
        )
        .unwrap();
    parts
        .controller
        .assign(
            b,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            0.75,
        )
        .unwrap();
    listen(&mut parts.controller, sink, output!(test_modules::LINEAR, "out"));
    parts.controller.commit().unwrap();
    assert!(render(&mut parts, 4, 4).iter().all(|&sample| sample == 1.0));

    let spec = test_modules::STEPS.params[0];
    let expected = spec.denormalize(0.125);
    assert_eq!(expected, 1.0);

    let mut parts = engine();
    let source = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let sink = parts.controller.add_module(&test_modules::STEPS).unwrap();
    parts
        .controller
        .assign(
            source,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::STEPS, "steps"),
            0.125,
        )
        .unwrap();
    listen(&mut parts.controller, sink, output!(test_modules::STEPS, "out"));
    parts.controller.commit().unwrap();
    assert!(render(&mut parts, 4, 4).iter().all(|&sample| sample == expected));
}

#[test]
fn depth_zero_matches_no_assignment() {
    fn run(assign: bool) -> Vec<f32> {
        let mut parts = engine();
        let source = parts.controller.add_module(&phase::PHASE).unwrap();
        let sink = parts.controller.add_module(&test_modules::LOG).unwrap();
        if assign {
            parts
                .controller
                .assign(
                    source,
                    output!(phase::PHASE, "phase"),
                    sink,
                    param!(test_modules::LOG, "cutoff"),
                    0.0,
                )
                .unwrap();
        }
        capture(&mut parts, sink, output!(test_modules::LOG, "out"), 256, 64)
    }

    let with = run(true);
    let without = run(false);
    assert_eq!(with, without);
    assert!(with.iter().all(|&sample| sample == 1_000.0));
}

#[test]
fn modulated_output_is_independent_of_block_size() {
    fn run(block: usize) -> Vec<f32> {
        let mut parts = engine();
        let source = parts.controller.add_module(&phase::PHASE).unwrap();
        let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
        parts
            .controller
            .assign(
                source,
                output!(phase::PHASE, "phase"),
                sink,
                param!(test_modules::LINEAR, "level"),
                0.2,
            )
            .unwrap();
        listen(&mut parts.controller, sink, output!(test_modules::LINEAR, "out"));
        parts.controller.commit().unwrap();
        render(&mut parts, 512, block)
    }

    let small = run(1);
    let large = run(128);
    assert_eq!(small, large);
    assert_ne!(small[0], small[200]);
}

#[test]
fn assignment_loop_delays_the_assignment_and_plays() {
    let mut parts = engine();
    let source = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        0.5,
    );
    let filter = parts.controller.add_module(&math::ADD).unwrap();
    parts
        .controller
        .connect_ports(
            source,
            output!(test_modules::LINEAR, "out"),
            filter,
            input!(math::ADD, "a"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            filter,
            output!(math::ADD, "out"),
            source,
            param!(test_modules::LINEAR, "level"),
            0.5,
        )
        .unwrap();
    listen(&mut parts.controller, filter, output!(math::ADD, "out"));
    let report = parts.controller.commit().unwrap();
    assert_eq!(report.inserted_assignment_delays().count(), 1);
    assert_eq!(report.inserted_delays().count(), 0);

    let left = render(&mut parts, 8, 8);
    assert_eq!(left[0], 0.5);
    assert_eq!(left[1], 0.75);
    assert_eq!(left[2], 0.875);
    assert!(left.iter().all(|sample| sample.is_finite()));
}

#[test]
fn self_assignment_is_a_one_sample_loop() {
    let mut parts = engine();
    let sink = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        0.5,
    );
    parts
        .controller
        .assign(
            sink,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, sink, output!(test_modules::LINEAR, "out"));
    let report = parts.controller.commit().unwrap();
    assert_eq!(report.inserted_assignment_delays().count(), 1);
    assert_eq!(report.inserted_delays().count(), 0);

    let left = render(&mut parts, 4, 4);
    assert_eq!(&left[..3], &[0.5, 1.0, 1.0]);
}

#[test]
fn polarity_override_remaps_a_bipolar_source() {
    fn run(polarity: Option<Polarity>) -> f32 {
        let mut parts = engine();
        let source = parts.controller.add_module(&test_modules::LINEAR).unwrap();
        let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
        let id = parts
            .controller
            .assign(
                source,
                output!(test_modules::LINEAR, "out"),
                sink,
                param!(test_modules::LINEAR, "level"),
                1.0,
            )
            .unwrap();
        if let Some(polarity) = polarity {
            parts.controller.set_assignment_polarity(id, Some(polarity)).unwrap();
        }
        listen(&mut parts.controller, sink, output!(test_modules::LINEAR, "out"));
        parts.controller.commit().unwrap();
        render(&mut parts, 1, 1)[0]
    }

    // Source rests at 0, which is the middle of a bipolar output.
    assert_eq!(run(None), 0.0);
    assert_eq!(run(Some(Polarity::Unipolar)), 0.5);
}

/// A missing source remains inert even when its assignment forces unipolar.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: an unknown module has no descriptor, so its ports and parameters go by name (ADR-0080)"
)]
fn unknown_source_never_moves_a_modulated_parameter() {
    let mut parts = engine();
    let source = ModuleId(100);
    parts
        .controller
        .add_unknown_with_id(
            source,
            kudelma_core::UnknownModule {
                kind: "missing.source@1".into(),
                params: Default::default(),
                ranges: Default::default(),
                data: Default::default(),
                inputs: vec![],
                outputs: vec!["out".into()],
                parameters: vec![],
            },
        )
        .unwrap();
    let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    let id = parts
        .controller
        .add_assignment_named(source, "out", sink, "level", 1.0)
        .unwrap();
    parts
        .controller
        .set_assignment_polarity(id, Some(Polarity::Unipolar))
        .unwrap();
    listen(&mut parts.controller, sink, output!(test_modules::LINEAR, "out"));
    parts.controller.commit().unwrap();
    assert!(render(&mut parts, 512, 77).iter().all(|&sample| sample == 0.0));
    parts.controller.set_assignment_depth(id, 0.5).unwrap();
    assert!(render(&mut parts, 512, 1).iter().all(|&sample| sample == 0.0));
}

/// Links into a placeholder still participate in feedback detection.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: an unknown module has no descriptor, so its ports and parameters go by name (ADR-0080)"
)]
fn unknown_target_keeps_the_feedback_edge() {
    let mut parts = engine();
    let missing = ModuleId(100);
    parts
        .controller
        .add_unknown_with_id(
            missing,
            kudelma_core::UnknownModule {
                kind: "missing.source@1".into(),
                params: Default::default(),
                ranges: Default::default(),
                data: Default::default(),
                inputs: vec![],
                outputs: vec!["out".into()],
                parameters: vec!["depth".into()],
            },
        )
        .unwrap();
    let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    parts
        .controller
        .add_assignment_named(missing, "out", sink, "level", 1.0)
        .unwrap();
    parts
        .controller
        .add_assignment_named(sink, "out", missing, "depth", 1.0)
        .unwrap();
    listen(&mut parts.controller, sink, output!(test_modules::LINEAR, "out"));
    parts.controller.commit().unwrap();
    assert_eq!(parts.controller.last_report().loops.len(), 1);
    assert_eq!(parts.controller.last_report().inserted_assignment_delays().count(), 1);
    assert!(render(&mut parts, 512, 77).iter().all(|&sample| sample == 0.0));
}

/// Depth and the enabled flag apply at the next buffer, with no recompile,
/// and blend from the old setting over 5 ms (live patching spec, rule 9):
/// the first frame still plays the old setting, and from frame 240 on the
/// new one plays exactly.
#[test]
fn depth_and_enabled_apply_at_the_next_buffer() {
    let mut parts = engine();
    let source = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    let id = parts
        .controller
        .assign(
            source,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            0.5,
        )
        .unwrap();
    listen(&mut parts.controller, sink, output!(test_modules::LINEAR, "out"));
    parts.controller.commit().unwrap();
    assert!(render(&mut parts, 4, 4).iter().all(|&sample| sample == 0.5));

    parts.controller.set_assignment_depth(id, 0.25).unwrap();
    let blend = render(&mut parts, 300, 4);
    assert_eq!(blend[0], 0.5, "the blend starts from the old setting");
    assert!(blend[1] < 0.5 && blend[1] > 0.25, "and moves at once: {}", blend[1]);
    assert!(blend[240..].iter().all(|&sample| sample == 0.25));

    parts.controller.set_assignment_enabled(id, false).unwrap();
    let blend = render(&mut parts, 300, 4);
    assert_eq!(blend[0], 0.25);
    assert!(blend[240..].iter().all(|&sample| sample == 0.0));
}

#[test]
fn deleting_a_module_removes_its_assignments() {
    let mut parts = engine();
    let source = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    parts
        .controller
        .assign(
            source,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            0.5,
        )
        .unwrap();
    parts.controller.remove_module(source).unwrap();
    assert!(parts.controller.graph().assignments().next().is_none());

    let source = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    parts
        .controller
        .assign(
            source,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            0.5,
        )
        .unwrap();
    parts.controller.remove_module(sink).unwrap();
    assert!(parts.controller.graph().assignments().next().is_none());
}

/// How a test takes the modulation away again.
#[derive(Clone, Copy, Debug)]
enum Removal {
    Assignment,
    SourceModule,
}

const REMOVALS: [Removal; 2] = [Removal::Assignment, Removal::SourceModule];

/// A sink module with base values, plus a constant source at 1.0 for its
/// assignments. Sending no assignment builds the unmodulated reference.
struct Rig {
    parts: EngineParts,
    sink: ModuleId,
    source: ModuleId,
    assignments: Vec<AssignmentId>,
}

impl Rig {
    fn new(kind: &'static ModuleDescriptor, base: &[(ParamKey, f32)]) -> Self {
        let mut parts = engine();
        let sink = parts.controller.add_module(kind).unwrap();
        for &(param, value) in base {
            parts.controller.set(sink, param, value).unwrap();
        }
        let source = module(
            &mut parts.controller,
            &test_modules::LINEAR,
            param!(test_modules::LINEAR, "level"),
            1.0,
        );
        Self {
            parts,
            sink,
            source,
            assignments: Vec::new(),
        }
    }

    fn assign(&mut self, param: ParamKey, depth: f32) {
        let source = output!(test_modules::LINEAR, "out");
        let id = self
            .parts
            .controller
            .assign(self.source, source, self.sink, param, depth)
            .unwrap();
        self.assignments.push(id);
    }

    /// Plays `left` and `right` of the sink to the audio output.
    fn listen(&mut self, left: OutputKey, right: OutputKey) {
        let audio = self.parts.controller.add_module(&io::AUDIO_OUT).unwrap();
        let controller = &mut self.parts.controller;
        let join = controller.add_module(&mix::JOIN).unwrap();
        controller
            .connect_ports(self.sink, left, join, input!(mix::JOIN, "left"))
            .unwrap();
        controller
            .connect_ports(self.sink, right, join, input!(mix::JOIN, "right"))
            .unwrap();
        controller
            .connect_ports(join, output!(mix::JOIN, "out"), audio, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        controller.commit().unwrap();
    }

    fn remove(&mut self, how: Removal) {
        match how {
            Removal::Assignment => {
                for id in self.assignments.drain(..) {
                    self.parts.controller.remove_assignment(id).unwrap();
                }
            }
            Removal::SourceModule => {
                self.parts.controller.remove_module(self.source).unwrap();
                self.assignments.clear();
            }
        }
        self.parts.controller.commit().unwrap();
    }

    fn render(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let mut left = vec![0.0; frames];
        let mut right = vec![0.0; frames];
        for (l, r) in left.chunks_mut(64).zip(right.chunks_mut(64)) {
            self.parts.engine.process(l, r);
        }
        (left, right)
    }
}

/// Regression for a module that wrote modulated samples into the fields
/// `set_param` owns: after the assignment went away it kept the last
/// modulated value, because nothing calls `set_param` again.
#[test]
fn envelope_returns_to_base_sustain() {
    for how in REMOVALS {
        let mut rig = Rig::new(
            &env::ENVELOPE,
            &[
                (param!(env::ENVELOPE, "attack"), 0.0005),
                (param!(env::ENVELOPE, "decay"), 0.0005),
                (param!(env::ENVELOPE, "sustain"), 0.5),
            ],
        );
        let gate = module(
            &mut rig.parts.controller,
            &test_modules::LINEAR,
            param!(test_modules::LINEAR, "level"),
            1.0,
        );
        rig.parts
            .controller
            .connect_ports(
                gate,
                output!(test_modules::LINEAR, "out"),
                rig.sink,
                input!(env::ENVELOPE, "gate"),
            )
            .unwrap();
        rig.assign(param!(env::ENVELOPE, "sustain"), 0.5);
        rig.listen(output!(env::ENVELOPE, "out"), output!(env::ENVELOPE, "out"));

        let (modulated, _) = rig.render(4_800);
        let last = modulated[modulated.len() - 1];
        assert!((last - 1.0).abs() < 1e-3, "{how:?}: modulated sustain, got {last}");

        rig.remove(how);
        let (base, _) = rig.render(4_800);
        let last = base[base.len() - 1];
        assert!((last - 0.5).abs() < 1e-3, "{how:?}: base sustain, got {last}");
    }
}

#[test]
fn divide_returns_to_base_n_and_offset() {
    fn run(how: Option<Removal>) -> (Vec<f32>, Vec<f32>) {
        let mut rig = Rig::new(
            &logic::DIVIDE,
            &[
                (param!(logic::DIVIDE, "division"), 2.0),
                (param!(logic::DIVIDE, "offset"), 0.0),
            ],
        );
        let controller = &mut rig.parts.controller;
        let phase = controller.add_module(&phase::PHASE).unwrap();
        let triggers = controller.add_module(&phase::PHASE_TRIGGER).unwrap();
        controller
            .connect_ports(
                phase,
                output!(phase::PHASE, "phase"),
                triggers,
                input!(phase::PHASE_TRIGGER, "phase"),
            )
            .unwrap();
        controller
            .connect_ports(
                triggers,
                output!(phase::PHASE_TRIGGER, "trigger"),
                rig.sink,
                input!(logic::DIVIDE, "clock"),
            )
            .unwrap();
        if how.is_some() {
            // Division goes to 4 and offset to 1.
            rig.assign(param!(logic::DIVIDE, "division"), 2.0 / 63.0);
            rig.assign(param!(logic::DIVIDE, "offset"), 1.0 / 63.0);
        }
        rig.listen(output!(logic::DIVIDE, "trigger"), output!(logic::DIVIDE, "trigger"));
        let before = rig.render(9_600).0;
        if let Some(how) = how {
            rig.remove(how);
        }
        (before, rig.render(9_600).0)
    }

    let (reference_before, reference) = run(None);
    assert!(reference.contains(&1.0), "the reference fires");
    for how in REMOVALS {
        let (before, after) = run(Some(how));
        assert_ne!(before, reference_before, "{how:?}: modulation changes the output");
        assert_eq!(after, reference, "{how:?}");
    }
}

#[test]
fn note_in_returns_to_base_channel_and_bend_range() {
    fn run(how: Option<Removal>) -> (Vec<f32>, Vec<f32>) {
        let mut rig = Rig::new(
            &midi::NOTE_IN,
            &[
                (param!(midi::NOTE_IN, "channel"), 0.0),
                (param!(midi::NOTE_IN, "bend_range"), 2.0),
            ],
        );
        if how.is_some() {
            // The channel goes to 2, which ignores channel 1 below, and the
            // bend range goes to 12 semitones.
            rig.assign(param!(midi::NOTE_IN, "channel"), 2.0 / 16.0);
            rig.assign(param!(midi::NOTE_IN, "bend_range"), 10.0 / 48.0);
        }
        rig.listen(output!(midi::NOTE_IN, "pitch"), output!(midi::NOTE_IN, "gate"));
        rig.render(256);
        if let Some(how) = how {
            rig.remove(how);
        }
        // Channel 1 (0 on the wire): a note, then a bend halfway up.
        assert!(rig.parts.midi.send(MidiEvent::note_on(10, 0, 67, 100)));
        assert!(rig.parts.midi.send(MidiEvent::from_bytes(20, &[0xE0, 0x00, 0x60])));
        rig.render(256)
    }

    let reference = run(None);
    assert!(reference.1.contains(&1.0), "the reference plays the note");
    for how in REMOVALS {
        assert_eq!(run(Some(how)), reference, "{how:?}");
    }
}

#[test]
fn noise_returns_to_base_seed() {
    fn run(how: Option<Removal>) -> (Vec<f32>, Vec<f32>) {
        let mut rig = Rig::new(&osc::NOISE, &[(param!(osc::NOISE, "seed"), 1.0)]);
        if how.is_some() {
            // The seed goes to 101.
            rig.assign(param!(osc::NOISE, "seed"), 100.0 / 65_534.0);
        }
        rig.listen(output!(osc::NOISE, "out"), output!(osc::NOISE, "out"));
        let before = rig.render(256).0;
        if let Some(how) = how {
            rig.remove(how);
        }
        (before, rig.render(256).0)
    }

    // Back on the base seed, the pattern starts again from that seed.
    let (reference, _) = run(None);
    for how in REMOVALS {
        let (before, after) = run(Some(how));
        assert_ne!(before, reference, "{how:?}: modulation changes the seed");
        assert_eq!(after, reference, "{how:?}");
    }
}

/// A cycle of cables needs a cable delay whatever the compiler does. Once
/// that delay is in, the assignment below is no longer in a loop, so it must
/// not be delayed too (review on #133).
#[test]
fn cable_cycle_is_broken_before_an_assignment_that_needs_no_delay() {
    let mut parts = engine();
    let controller = &mut parts.controller;
    let first = controller.add_module(&math::ADD).unwrap();
    let second = controller.add_module(&level::SCALE).unwrap();
    controller
        .connect_ports(first, output!(math::ADD, "out"), second, input!(level::SCALE, "in"))
        .unwrap();
    controller
        .connect_ports(second, output!(level::SCALE, "out"), first, input!(math::ADD, "a"))
        .unwrap();
    controller
        .assign(
            first,
            output!(math::ADD, "out"),
            second,
            param!(level::SCALE, "offset"),
            0.5,
        )
        .unwrap();
    listen(controller, second, output!(level::SCALE, "out"));
    let report = controller.commit().unwrap();
    let delays: Vec<_> = report.inserted_delays().collect();
    assert_eq!(delays.len(), 1, "{delays:?}");
    assert_eq!(delays[0].1.module, first, "the cable into the first add is delayed");
    assert_eq!(report.inserted_assignment_delays().count(), 0);
}

/// A knob turn and when its first assignment arrives.
struct Turn {
    param: ParamKey,
    from: f32,
    to: f32,
    /// Frames after the turn at which the assignment is added.
    at: usize,
}

impl Turn {
    /// A turn with the assignment added at frame 64, inside every glide.
    fn new(param: ParamKey, from: f32, to: f32) -> Self {
        Self {
            param,
            from,
            to,
            at: 64,
        }
    }
}

/// Turns a knob, then adds its first assignment during the glide. The depth
/// is 0, so the output must follow the same glide as with no assignment,
/// instead of stepping to the new value (review on #133).
fn glide_with_depth_zero(turn: &Turn, output: OutputKey, setup: impl Fn(&mut Rig), assign: bool) -> Vec<f32> {
    let mut rig = Rig::new(turn.param.descriptor(), &[(turn.param, turn.from)]);
    setup(&mut rig);
    rig.listen(output, output);
    rig.render(256);
    rig.parts.controller.set(rig.sink, turn.param, turn.to).unwrap();
    let mut out = rig.render(turn.at).0;
    if assign {
        rig.assign(turn.param, 0.0);
    }
    rig.parts.controller.commit().unwrap();
    out.extend(rig.render(1_024).0);
    out
}

/// Noise on the sink's input `input`.
fn noise_in(rig: &mut Rig, input: InputKey) {
    let noise = rig.parts.controller.add_module(&osc::NOISE).unwrap();
    rig.parts
        .controller
        .connect_ports(noise, output!(osc::NOISE, "out"), rig.sink, input)
        .unwrap();
}

/// Noise on the sink's `in`, with the EQ's mid band raised, so its frequency
/// and Q change the sound. At 0 dB the bell is flat and they change nothing.
fn noise_through_raised_mid(rig: &mut Rig) {
    noise_in(rig, input!(eq::EQ, "in"));
    rig.parts
        .controller
        .set(rig.sink, param!(eq::EQ, "mid_gain"), 12.0)
        .unwrap();
}

fn assert_close(got: &[f32], expected: &[f32], tolerance: f32) {
    assert_eq!(got.len(), expected.len());
    for (frame, (g, e)) in got.iter().zip(expected).enumerate() {
        assert!((g - e).abs() <= tolerance, "frame {frame}: {g} vs {e}");
    }
}

#[test]
fn depth_zero_added_during_a_glide_continues_the_glide() {
    let turn = Turn::new(param!(math::CONSTANT, "value"), 0.0, 1.0);
    let run = |assign| glide_with_depth_zero(&turn, output!(math::CONSTANT, "out"), |_| {}, assign);
    let without = run(false);
    let with = run(true);
    // Still gliding when the assignment arrives, so a step would show.
    assert!(without[64] < 0.9, "{}", without[64]);
    assert_close(&with, &without, 1e-5);

    let turn = Turn::new(param!(filter::SVF, "cutoff"), 200.0, 8_000.0);
    let run = |assign| {
        glide_with_depth_zero(
            &turn,
            output!(filter::SVF, "low_pass"),
            |rig: &mut Rig| noise_in(rig, input!(filter::SVF, "in")),
            assign,
        )
    };
    assert_close(&run(true), &run(false), 1e-4);

    let phase = |rig: &mut Rig| {
        let phase = rig.parts.controller.add_module(&phase::PHASE).unwrap();
        rig.parts
            .controller
            .connect_ports(
                phase,
                output!(phase::PHASE, "phase"),
                rig.sink,
                input!(osc::PULSE, "phase"),
            )
            .unwrap();
    };
    let turn = Turn::new(param!(osc::PULSE, "width"), 0.2, 0.8);
    let run = |assign| glide_with_depth_zero(&turn, output!(osc::PULSE, "out"), phase, assign);
    assert_close(&run(true), &run(false), 1e-4);
}

/// The EQ, Crossover, and Dynamics report their glides, so the same holds
/// through them (#614). Dynamics `output` goes straight to the gain, so a step
/// shows at once. `threshold` reaches the output through the detector.
#[test]
fn depth_zero_continues_the_glide_in_eq_crossover_and_dynamics() {
    let turn = Turn::new(param!(eq::EQ, "mid_freq"), 200.0, 8_000.0);
    let run = |assign| glide_with_depth_zero(&turn, output!(eq::EQ, "out"), noise_through_raised_mid, assign);
    assert_close(&run(true), &run(false), 1e-4);

    let turn = Turn::new(param!(filter::CROSSOVER, "low_split"), 200.0, 8_000.0);
    let run = |assign| {
        glide_with_depth_zero(
            &turn,
            output!(filter::CROSSOVER, "low"),
            |rig: &mut Rig| noise_in(rig, input!(filter::CROSSOVER, "in")),
            assign,
        )
    };
    assert_close(&run(true), &run(false), 1e-4);

    let turn = Turn::new(param!(dynamics::DYNAMICS, "output"), 1.0, 0.251189);
    let run = |assign| {
        glide_with_depth_zero(
            &turn,
            output!(dynamics::DYNAMICS, "out"),
            |rig: &mut Rig| noise_in(rig, input!(dynamics::DYNAMICS, "in")),
            assign,
        )
    };
    assert_close(&run(true), &run(false), 1e-4);

    let turn = Turn::new(param!(dynamics::DYNAMICS, "threshold"), -18.0, -40.0);
    let run = |assign| {
        glide_with_depth_zero(
            &turn,
            output!(dynamics::DYNAMICS, "out"),
            |rig: &mut Rig| noise_in(rig, input!(dynamics::DYNAMICS, "in")),
            assign,
        )
    };
    assert_close(&run(true), &run(false), 1e-4);
}

/// LFO rate and EQ mid Q glide on the engine's curve, so an assignment added
/// during a glide does not bend it (#615).
#[test]
fn depth_zero_continues_a_logarithmic_glide() {
    let turn = Turn::new(param!(lfo::LFO, "rate"), 1.0, 40.0);
    let run = |assign| glide_with_depth_zero(&turn, output!(lfo::LFO, "out"), |_| {}, assign);
    assert_close(&run(true), &run(false), 1e-4);

    let turn = Turn::new(param!(eq::EQ, "mid_q"), 0.5, 8.0);
    let run = |assign| glide_with_depth_zero(&turn, output!(eq::EQ, "out"), noise_through_raised_mid, assign);
    assert_close(&run(true), &run(false), 1e-4);
}

/// Renders a settled sink for one second, with or without a depth 0 assignment.
fn settled_with_depth_zero(
    base: &[(ParamKey, f32)],
    param: ParamKey,
    out: OutputKey,
    setup: impl Fn(&mut Rig),
) -> [Vec<f32>; 2] {
    [false, true].map(|assign| {
        let mut rig = Rig::new(param.descriptor(), base);
        setup(&mut rig);
        rig.listen(out, out);
        if assign {
            rig.assign(param, 0.0);
        }
        rig.parts.controller.commit().unwrap();
        rig.render(48_000).0
    })
}

/// A settled knob plays its exact value, as the engine's fill does. A trip
/// through log space and back moves some values in the last bits: 2.0 Hz and a
/// Q of 0.15 are two of them. Depth 0 must then still add nothing (rule 9).
///
/// The Q is chosen with care. A moved Q changes the sound only if the bell's
/// damping then rounds differently. At +12 dB, 5.0 moves but its damping does
/// not, so a test at 5.0 passes with or without the exact value.
#[test]
fn depth_zero_on_a_settled_logarithmic_knob_is_bit_identical() {
    // The fade that brings a new assignment in must not make the trip either.
    for rate in [0.15, 0.7, 2.0, 3.3, 7.0, 13.0] {
        let [without, with] = settled_with_depth_zero(
            &[(param!(lfo::LFO, "rate"), rate)],
            param!(lfo::LFO, "rate"),
            output!(lfo::LFO, "out"),
            |_| {},
        );
        assert_eq!(with, without, "{rate} Hz");
        assert!(without.iter().any(|&sample| sample != 0.0));
    }

    let [without, with] = settled_with_depth_zero(
        &[(param!(eq::EQ, "mid_q"), 0.15)],
        param!(eq::EQ, "mid_q"),
        output!(eq::EQ, "out"),
        noise_through_raised_mid,
    );
    assert_eq!(with, without);
    assert!(without.iter().any(|&sample| sample != 0.0));
}

/// The same for the delay times: 0.2 s is one of the values that a trip through
/// the knob's position moves. Every host buffer size gives the same output, also
/// through the frame where a turned knob comes to rest.
#[test]
fn depth_zero_on_a_settled_delay_time_is_bit_identical() {
    use kudelma_modules::time::{ALLPASS, DELAY};
    for (time_key, input, out, times) in [
        (
            param!(DELAY, "time"),
            input!(DELAY, "in"),
            output!(DELAY, "out"),
            [0.2, 0.05, 0.3, 0.7],
        ),
        (
            param!(ALLPASS, "time"),
            input!(ALLPASS, "in"),
            output!(ALLPASS, "out"),
            [0.1, 0.05, 0.03, 0.007],
        ),
    ] {
        let kind = time_key.descriptor();
        for time in times {
            let [without, with] =
                settled_with_depth_zero(&[(time_key, time)], time_key, out, |rig: &mut Rig| noise_in(rig, input));
            assert_eq!(with, without, "{kind} at {time} s");
            assert!(without.iter().any(|&sample| sample != 0.0));
        }
        let turned = |block: usize| {
            let mut rig = Rig::new(kind, &[(time_key, 0.1)]);
            noise_in(&mut rig, input);
            rig.listen(out, out);
            // The line is full of noise before the turn, so the whole glide and the
            // frame where it ends are heard.
            let mut out = render(&mut rig.parts, 12_000, block);
            assert!(out[11_000..].iter().any(|&sample| sample != 0.0));
            rig.parts.controller.set(rig.sink, time_key, 0.05).unwrap();
            out.extend(render(&mut rig.parts, 12_000, block));
            out
        };
        let reference = turned(1);
        for block in [77, 128, 512] {
            assert_eq!(turned(block), reference, "{kind} in blocks of {block}");
        }
    }
}

/// A value of `spec` as a player types one: `position` along the knob, in one
/// significant digit. Such values are the ones a trip through the position moves.
fn typed(spec: &kudelma_core::ParamSpec, position: f32) -> f32 {
    let value = format!("{:.0e}", spec.denormalize(position)).parse().expect("a number");
    spec.clamp(value)
}

/// Rule 9 for every built-in module at once: a settled knob of any kind plays its
/// exact value, so a depth 0 assignment on every continuous parameter changes no
/// bit of any output. A new module that smooths in other units cannot miss it.
#[test]
fn depth_zero_on_settled_knobs_is_bit_identical_in_every_module() {
    let mut checked = 0;
    let mut failed = Vec::new();
    for descriptor in kudelma_modules::ALL.iter().filter(|d| d.role.factory().is_some()) {
        let params: Vec<_> = descriptor
            .param_keys()
            .filter(|key| !key.spec().options.integer)
            .collect();
        if params.is_empty() || descriptor.outputs.is_empty() {
            continue;
        }
        for position in [0.13, 0.37, 0.62, 0.88] {
            let base: Vec<_> = params.iter().map(|key| (*key, typed(key.spec(), position))).collect();
            for output in descriptor.output_keys() {
                let [without, with] = [false, true].map(|assign| {
                    let mut rig = Rig::new(descriptor, &base);
                    for input in descriptor.input_keys() {
                        if input.spec().signal == kudelma_core::SignalType::Audio {
                            noise_in(&mut rig, input);
                        }
                    }
                    rig.listen(output, output);
                    if assign {
                        for key in &params {
                            rig.assign(*key, 0.0);
                        }
                    }
                    rig.parts.controller.commit().unwrap();
                    rig.render(9_600)
                });
                checked += 1;
                if with != without {
                    let values: Vec<_> = base.iter().map(|(key, value)| (key.name(), value)).collect();
                    failed.push(format!("{}:{output} at {values:?}", descriptor.id));
                }
            }
        }
    }
    assert!(checked > 100, "{checked} runs");
    assert!(failed.is_empty(), "{failed:#?}");
}

/// Taking a depth 0 assignment away adds nothing either: what leaves is 0, so
/// its ramp keeps the knob's exact value (rule 9).
#[test]
fn removing_depth_zero_from_a_settled_logarithmic_knob_is_bit_identical() {
    for rate in [0.15, 0.7, 2.0, 3.3, 7.0, 13.0] {
        let run = |remove: bool| {
            let mut rig = Rig::new(&lfo::LFO, &[(param!(lfo::LFO, "rate"), rate)]);
            rig.listen(output!(lfo::LFO, "out"), output!(lfo::LFO, "out"));
            // A second silent one keeps the fill while the first leaves.
            rig.assign(param!(lfo::LFO, "rate"), 0.0);
            rig.assign(param!(lfo::LFO, "rate"), 0.0);
            let zero = rig.assignments[0];
            rig.parts.controller.commit().unwrap();
            let mut out = rig.render(4_800).0;
            if remove {
                rig.parts.controller.remove_assignment(zero).unwrap();
                rig.parts.controller.commit().unwrap();
            }
            out.extend(rig.render(4_800).0);
            out
        };
        assert_eq!(run(true), run(false), "{rate} Hz");
    }
}

/// Removing the only assignment takes the fill away, so the module plays its own
/// value again. At depth 0 that is the same value, bit for bit (rule 9).
#[test]
fn removing_the_only_depth_zero_from_a_settled_logarithmic_knob_is_bit_identical() {
    use kudelma_modules::{
        lfo::LFO,
        time::{ALLPASS, DELAY},
    };
    for (param, input, out, values) in [
        (param!(LFO, "rate"), None, output!(LFO, "out"), [0.15, 0.7, 2.0, 13.0]),
        (
            param!(DELAY, "time"),
            Some(input!(DELAY, "in")),
            output!(DELAY, "out"),
            [0.2, 0.05, 0.3, 0.7],
        ),
        (
            param!(ALLPASS, "time"),
            Some(input!(ALLPASS, "in")),
            output!(ALLPASS, "out"),
            [0.1, 0.05, 0.03, 0.007],
        ),
    ] {
        let kind = param.descriptor();
        for value in values {
            let run = |assigned: bool| {
                let mut rig = Rig::new(kind, &[(param, value)]);
                if let Some(input) = input {
                    noise_in(&mut rig, input);
                }
                rig.listen(out, out);
                if assigned {
                    rig.assign(param, 0.0);
                }
                rig.parts.controller.commit().unwrap();
                let mut out = rig.render(24_000).0;
                if assigned {
                    rig.remove(Removal::Assignment);
                }
                out.extend(rig.render(24_000).0);
                out
            };
            let without = run(false);
            assert_eq!(run(true), without, "{kind} at {value}");
            assert!(without.iter().any(|&sample| sample != 0.0));
        }
    }
}

/// A mute keeps fading when its first assignment arrives early in the fade.
/// It reports no glide on purpose. A fill started part-way would round to the
/// old state and reverse the fade for the first frames (rule 9), so this adds
/// the assignment at frame 16, while the fill would still round the old way.
#[test]
fn depth_zero_does_not_reverse_a_mute_fade() {
    let turn = Turn {
        param: param!(mix::MIXER, "mute1"),
        from: 0.0,
        to: 1.0,
        at: 16,
    };
    let held_input = |rig: &mut Rig| {
        let input = module(
            &mut rig.parts.controller,
            &test_modules::LINEAR,
            param!(test_modules::LINEAR, "level"),
            0.5,
        );
        rig.parts
            .controller
            .connect_ports(
                input,
                output!(test_modules::LINEAR, "out"),
                rig.sink,
                input!(mix::MIXER, "in1"),
            )
            .unwrap();
    };
    let run = |assign| glide_with_depth_zero(&turn, output!(mix::MIXER, "out"), held_input, assign);
    assert_close(&run(true), &run(false), 1e-6);
}

/// A whole-number parameter from 0 to 1, off, with one assignment at the
/// depth the app gives a toggle (one step, 1.0): a unipolar source at 1
/// turns it on, and at 0 leaves it off (modulation.md, slice 1). The
/// button's `on` is such a parameter, and its gate is a unipolar source.
#[test]
fn a_unipolar_source_at_one_turns_an_off_toggle_on() {
    fn run(source_on: f32) -> f32 {
        let mut parts = engine();
        let source = module(&mut parts.controller, &ui::BUTTON, param!(ui::BUTTON, "on"), source_on);
        let target = module(&mut parts.controller, &ui::BUTTON, param!(ui::BUTTON, "on"), 0.0);
        parts
            .controller
            .assign(
                source,
                output!(ui::BUTTON, "gate"),
                target,
                param!(ui::BUTTON, "on"),
                1.0,
            )
            .unwrap();
        listen(&mut parts.controller, target, output!(ui::BUTTON, "gate"));
        parts.controller.commit().unwrap();
        render(&mut parts, 4, 4)[3]
    }
    assert_eq!(run(1.0), 1.0);
    assert_eq!(run(0.0), 0.0);
}

fn engine_with_live_cells(cells: usize) -> EngineParts {
    let mut registry = kudelma_core::Registry::new();
    register_all(&mut registry).expect("built-ins");
    test_modules::register(&mut registry).expect("test modules");
    // Exact values through Audio Out, as in `engine`: safety off, and
    // past the fade-in (ADR-0019).
    let config = EngineConfig {
        max_live_values: cells,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = create_engine(Arc::new(registry), config);
    let mut silence = [0.0; 1024];
    parts.engine.process(&mut silence.clone(), &mut silence);
    parts
}

/// The live value is the parameter's modulated value at the last frame of
/// the block, as a position from 0 to 1 (modulation.md, Live value). The
/// sink writes its modulated parameter to its output, so the two match.
#[test]
fn the_live_value_is_the_last_frame_of_the_block() {
    let mut parts = engine_with_live_cells(256);
    let ramp = parts.controller.add_module(&phase::PHASE).unwrap();
    let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    let id = parts
        .controller
        .assign(
            ramp,
            output!(phase::PHASE, "phase"),
            sink,
            param!(test_modules::LINEAR, "level"),
            1.0,
        )
        .unwrap();
    parts
        .controller
        .set_assignment_polarity(id, Some(Polarity::Unipolar))
        .unwrap();
    listen(&mut parts.controller, sink, output!(test_modules::LINEAR, "out"));
    parts.controller.commit().unwrap();
    // Not swapped in yet: nothing to read.
    assert_eq!(parts.controller.modulated(sink, 0), None);
    for block in [1, 77, 128] {
        let out = render(&mut parts, block, block);
        let live = parts.controller.modulated(sink, 0).expect("a live value");
        assert_eq!(live, out[block - 1], "block of {block}");
    }
    // A parameter with no assignment has no live value.
    assert_eq!(parts.controller.modulated(ramp, 0), None);
}

/// With more modulated parameters than cells, the extra ones still sound
/// the same but have no live value, and the compile report says so once.
#[test]
fn a_full_live_table_drops_the_dot_but_not_the_sound() {
    fn run(cells: usize) -> (Vec<f32>, Option<f32>, Option<f32>, usize) {
        let mut parts = engine_with_live_cells(cells);
        let source = module(
            &mut parts.controller,
            &test_modules::LINEAR,
            param!(test_modules::LINEAR, "level"),
            1.0,
        );
        let a = parts.controller.add_module(&test_modules::LINEAR).unwrap();
        let b = parts.controller.add_module(&test_modules::LINEAR).unwrap();
        for (target, depth) in [(a, 0.25), (b, 0.5)] {
            parts
                .controller
                .assign(
                    source,
                    output!(test_modules::LINEAR, "out"),
                    target,
                    param!(test_modules::LINEAR, "level"),
                    depth,
                )
                .unwrap();
        }
        let mix = parts.controller.add_module(&math::ADD).unwrap();
        parts
            .controller
            .connect_ports(a, output!(test_modules::LINEAR, "out"), mix, input!(math::ADD, "a"))
            .unwrap();
        parts
            .controller
            .connect_ports(b, output!(test_modules::LINEAR, "out"), mix, input!(math::ADD, "b"))
            .unwrap();
        listen(&mut parts.controller, mix, output!(math::ADD, "out"));
        let missing = parts.controller.commit().unwrap().without_live_value;
        let out = render(&mut parts, 64, 64);
        (
            out,
            parts.controller.modulated(a, 0),
            parts.controller.modulated(b, 0),
            missing,
        )
    }
    let (full, a, b, missing) = run(256);
    assert_eq!((a, b, missing), (Some(0.25), Some(0.5), 0));
    let (one, a, b, missing) = run(1);
    assert_eq!(missing, 1);
    assert_eq!(a.is_some() as u8 + b.is_some() as u8, 1);
    assert_eq!(one, full, "the sound does not change");
}

/// After a recompile gives a cell to another parameter, the old knob never
/// reads the new parameter's value, and the new one reads nothing until
/// the engine has the schedule that gives it the cell. The new assignment
/// ramps in over 5 ms (live patching spec, rule 9), so its full value shows
/// once the ramp ends; the removed one ramps out with no cell.
#[test]
fn a_moved_cell_never_shows_another_parameters_value() {
    let mut parts = engine_with_live_cells(1);
    let source = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let a = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    let b = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    let first = parts
        .controller
        .assign(
            source,
            output!(test_modules::LINEAR, "out"),
            a,
            param!(test_modules::LINEAR, "level"),
            0.25,
        )
        .unwrap();
    listen(&mut parts.controller, a, output!(test_modules::LINEAR, "out"));
    parts.controller.commit().unwrap();
    render(&mut parts, 8, 8);
    assert_eq!(parts.controller.modulated(a, 0), Some(0.25));

    parts.controller.remove_assignment(first).unwrap();
    parts
        .controller
        .assign(
            source,
            output!(test_modules::LINEAR, "out"),
            b,
            param!(test_modules::LINEAR, "level"),
            0.5,
        )
        .unwrap();
    parts.controller.commit().unwrap();
    // The controller has moved the cell to b, the engine not yet.
    assert_eq!(parts.controller.modulated(a, 0), None);
    assert_eq!(parts.controller.modulated(b, 0), None);
    render(&mut parts, 8, 8);
    assert_eq!(parts.controller.modulated(a, 0), None);
    assert!(
        parts.controller.modulated(b, 0).is_some_and(|value| value < 0.5),
        "still ramping in"
    );
    render(&mut parts, 512, 8);
    assert_eq!(parts.controller.modulated(a, 0), None);
    assert_eq!(parts.controller.modulated(b, 0), Some(0.5));
}

/// With the command queue full, changing depth, polarity, or on/off fails
/// and leaves the graph as it was, so the graph never holds a setting the
/// engine does not have.
#[test]
fn a_full_queue_leaves_the_assignment_unchanged() {
    let mut registry = kudelma_core::Registry::new();
    registry.register(&test_modules::LINEAR).expect("linear");
    let config = EngineConfig {
        // Two inserts and one swap fill it.
        command_capacity: 3,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = create_engine(Arc::new(registry), config);
    let source = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    let id = parts
        .controller
        .assign(
            source,
            output!(test_modules::LINEAR, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            0.25,
        )
        .unwrap();
    parts.controller.commit().unwrap();
    let before = *parts.controller.graph().assignment(id).unwrap();
    assert!(parts.controller.set_assignment_depth(id, 0.5).is_err());
    assert!(
        parts
            .controller
            .set_assignment_polarity(id, Some(Polarity::Unipolar))
            .is_err()
    );
    assert!(parts.controller.set_assignment_enabled(id, false).is_err());
    assert_eq!(*parts.controller.graph().assignment(id).unwrap(), before);
}

/// Phase Scale reads a modulated `multiply` per frame: a depth of 1 on a
/// source of 1 takes `multiply` from its base of 1 to its top of 16.
#[test]
fn phase_scale_follows_a_modulated_multiply() {
    let mut parts = engine();
    let phase = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        0.3,
    );
    let amount = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let scale = parts.controller.add_module(&phase::SCALE).unwrap();
    parts
        .controller
        .connect_ports(
            phase,
            output!(test_modules::LINEAR, "out"),
            scale,
            input!(phase::SCALE, "phase"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            scale,
            param!(phase::SCALE, "multiply"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, scale, output!(phase::SCALE, "phase"));
    parts.controller.commit().unwrap();
    let left = render(&mut parts, 64, 64);
    // 0.3 times 16 is 4.8, so the phase is 0.8. Unmodulated it would be 0.3.
    assert!((left[40] - 0.8).abs() < 1e-3, "{}", left[40]);
}

/// The LFO reads a modulated `cycles` per frame.
#[test]
fn lfo_follows_a_modulated_cycles() {
    let mut parts = engine();
    let phase = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        0.1,
    );
    let amount = module(
        &mut parts.controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        1.0,
    );
    let lfo = module(&mut parts.controller, &lfo::LFO, param!(lfo::LFO, "sync"), 1.0);
    parts
        .controller
        .connect_ports(
            phase,
            output!(test_modules::LINEAR, "out"),
            lfo,
            input!(lfo::LFO, "phase"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            lfo,
            param!(lfo::LFO, "cycles"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, lfo, output!(lfo::LFO, "out"));
    parts.controller.commit().unwrap();
    let left = render(&mut parts, 64, 64);
    // 16 cycles of a phase of 0.1 is 1.6: a sine at 0.6 of a wave.
    let expected = (std::f64::consts::TAU * (f64::from(0.1_f32) * 16.0).fract()).sin() as f32;
    assert!((left[40] - expected).abs() < 1e-3, "{} vs {expected}", left[40]);
}

/// Noise reads a modulated `colour` per frame: a white noise modulated up to
/// brown sounds exactly like brown noise at the same seed.
#[test]
fn noise_follows_a_modulated_colour() {
    let brown = {
        let mut parts = engine();
        let noise = module(&mut parts.controller, &osc::NOISE, param!(osc::NOISE, "colour"), 2.0);
        listen(&mut parts.controller, noise, output!(osc::NOISE, "out"));
        parts.controller.commit().unwrap();
        render(&mut parts, 128, 128)
    };
    let modulated = {
        let mut parts = engine();
        let amount = module(
            &mut parts.controller,
            &test_modules::LINEAR,
            param!(test_modules::LINEAR, "level"),
            1.0,
        );
        let noise = parts.controller.add_module(&osc::NOISE).unwrap();
        parts
            .controller
            .assign(
                amount,
                output!(test_modules::LINEAR, "out"),
                noise,
                param!(osc::NOISE, "colour"),
                1.0,
            )
            .unwrap();
        listen(&mut parts.controller, noise, output!(osc::NOISE, "out"));
        parts.controller.commit().unwrap();
        render(&mut parts, 128, 128)
    };
    assert_eq!(modulated, brown);
}

/// An on and off parameter is not a gate (ADR-0068): Mixer's mute,
/// modulated by 0.49, stays open, and modulated by 0.5 it mutes, though a
/// gate input would read both as high.
#[test]
fn a_modulated_switch_flips_at_its_midpoint() {
    let level = |depth: f32| {
        let mut parts = engine();
        let c = &mut parts.controller;
        let source = module(c, &test_modules::LINEAR, param!(test_modules::LINEAR, "level"), 1.0);
        let signal = module(c, &test_modules::LINEAR, param!(test_modules::LINEAR, "level"), 0.25);
        let mixer = c.add_module(&mix::MIXER).unwrap();
        c.connect_ports(
            signal,
            output!(test_modules::LINEAR, "out"),
            mixer,
            input!(mix::MIXER, "in1"),
        )
        .unwrap();
        c.assign(
            source,
            output!(test_modules::LINEAR, "out"),
            mixer,
            param!(mix::MIXER, "mute1"),
            depth,
        )
        .unwrap();
        *capture(&mut parts, mixer, output!(mix::MIXER, "out"), 4_800, 64)
            .last()
            .unwrap()
    };
    assert!(level(0.49) > 0.0, "0.49 leaves the input open");
    assert_eq!(level(0.5), 0.0, "0.5 mutes it");
}

/// A Macro whose Range is `range` (0 "0 to 1", 1 "-1 to 1") and whose Value is
/// `value`, assigned to a Linear's level at `depth` with a unipolar
/// assignment, so a bipolar source is remapped by `(s + 1) / 2` (modulation
/// rule 4). Returns the Macro and the Linear.
fn macro_into_linear(parts: &mut EngineParts, range: f32, value: f32, depth: f32) -> (ModuleId, ModuleId) {
    let knob = parts.controller.add_module(&ui::MACRO).unwrap();
    parts.controller.set(knob, param!(ui::MACRO, "range"), range).unwrap();
    parts.controller.set(knob, param!(ui::MACRO, "value"), value).unwrap();
    let sink = parts.controller.add_module(&test_modules::LINEAR).unwrap();
    let id = parts
        .controller
        .assign(
            knob,
            output!(ui::MACRO, "out"),
            sink,
            param!(test_modules::LINEAR, "level"),
            depth,
        )
        .unwrap();
    parts
        .controller
        .set_assignment_polarity(id, Some(Polarity::Unipolar))
        .unwrap();
    (knob, sink)
}

/// A change of Macro's Range recompiles, and every assignment from its
/// output takes the new polarity: at Value 0 a unipolar assignment reads 0
/// from "0 to 1", and the middle, 0.5, from a bipolar "-1 to 1" (ADR-0095).
#[test]
fn a_macro_range_change_remaps_its_assignments() {
    let mut parts = engine();
    let (knob, sink) = macro_into_linear(&mut parts, 0.0, 0.0, 0.4);
    let before = capture(&mut parts, sink, output!(test_modules::LINEAR, "out"), 8, 8);
    assert!(before.iter().all(|&sample| sample == 0.0), "{before:?}");
    parts.controller.set(knob, param!(ui::MACRO, "range"), 1.0).unwrap();
    parts.controller.commit().unwrap();
    let after = render(&mut parts, 4_800, 64);
    let mut got = Vec::new();
    for chunk in parts.telemetry.scope() {
        got.extend_from_slice(chunk.samples());
    }
    let last = *got
        .last()
        .expect("BUG: the probe scope reports samples after 4800 rendered frames");
    assert!((last - 0.2).abs() < 1e-6, "{last} after {} frames", after.len());
}

/// A change of Range recompiles, and a move of Value does not (ADR-0095).
#[test]
fn only_a_macro_range_change_recompiles() {
    let mut parts = engine();
    let knob = parts.controller.add_module(&ui::MACRO).unwrap();
    parts.controller.commit().unwrap();
    let start = parts.controller.revision();
    parts.controller.set(knob, param!(ui::MACRO, "value"), 0.7).unwrap();
    assert_eq!(parts.controller.revision(), start, "a value move must not recompile");
    parts.controller.set(knob, param!(ui::MACRO, "range"), 1.0).unwrap();
    assert_ne!(parts.controller.revision(), start, "a range change recompiles");
}

/// On "-1 to 1" the Value reaches -1. Back on "0 to 1", it is clamped to 0
/// and the output glides there over the 5 ms smoothing, with no step,
/// and the same at block sizes 7 and 512 (M2 modules, Macro). Block size
/// 1 would overflow the scope probe's queue, which drops and counts.
#[test]
fn a_macro_range_change_clamps_and_glides() {
    let run = |block: usize| {
        let mut parts = engine();
        let knob = parts.controller.add_module(&ui::MACRO).unwrap();
        parts.controller.set(knob, param!(ui::MACRO, "range"), 1.0).unwrap();
        let set = parts.controller.set(knob, param!(ui::MACRO, "value"), -1.0).unwrap();
        assert_eq!(set, -1.0, "the Value reaches -1 on -1 to 1");
        let mut out = capture(&mut parts, knob, output!(ui::MACRO, "out"), 2_400, block);
        parts.controller.set(knob, param!(ui::MACRO, "range"), 0.0).unwrap();
        let value = parts.controller.graph().node(knob).unwrap().params[0];
        assert_eq!(value, 0.0, "a negative value is clamped into 0 to 1");
        render(&mut parts, 2_400, block);
        for chunk in parts.telemetry.scope() {
            out.extend_from_slice(chunk.samples());
        }
        out
    };
    let one = run(7);
    assert_eq!(one, run(512), "the output must not depend on the block size");
    assert!(one[..2_400].iter().all(|&s| s == -1.0), "it starts at -1");
    assert_eq!(*one.last().unwrap(), 0.0, "it arrives at 0");
    // The smoothing is a one-pole of about 5 ms: its first step is about
    // 2% of the move, and every later one is smaller, so no sample steps.
    let largest = one.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(largest < 0.05, "a step of {largest}");
    assert!(one.windows(2).all(|w| w[1] >= w[0]), "it only rises");
}

/// A group that sets Range and Value together, as a sub-patch mode switch or
/// a slot sync stages it, clamps the Value at the Range it sets, so -0.5
/// stays (ADR-0095).
#[test]
fn a_staged_group_keeps_a_value_at_its_new_range() {
    let mut parts = engine();
    let knob = parts.controller.add_module(&ui::MACRO).unwrap();
    parts.controller.commit().unwrap();
    let range = param!(ui::MACRO, "range").index();
    let value = param!(ui::MACRO, "value").index();
    parts
        .controller
        .stage_settings(&[(knob, range, 1.0, None), (knob, value, -0.5, None)])
        .unwrap();
    parts.controller.commit().unwrap();
    let params = &parts.controller.graph().node(knob).unwrap().params;
    assert_eq!((params[range], params[value]), (1.0, -0.5));
}

/// A Range switch keeps a Value inside the new bounds as it is, both ways
/// (M2 modules, Macro).
#[test]
fn a_range_switch_keeps_a_value_inside_it() {
    let mut parts = engine();
    let knob = parts.controller.add_module(&ui::MACRO).unwrap();
    parts.controller.set(knob, param!(ui::MACRO, "value"), 0.3).unwrap();
    parts.controller.commit().unwrap();
    let range = param!(ui::MACRO, "range").index();
    let value = param!(ui::MACRO, "value").index();
    for choice in [1.0, 0.0] {
        parts.controller.set_params_across(&[(knob, range, choice)]).unwrap();
        let params = &parts.controller.graph().node(knob).unwrap().params;
        assert_eq!((params[range], params[value]), (choice, 0.3));
    }
}

/// The controller refuses to modulate the unit delay or the audio output:
/// the engine runs both itself and they have no parameters (the registry
/// refuses any), so the first index past their list is no parameter, and
/// the assignment fails rather than being kept and never read.
#[test]
fn modulating_an_engine_run_module_fails() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let constant = c.add_module(&math::CONSTANT).unwrap();
    let from = c.output(constant, output!(math::CONSTANT, "out")).unwrap();
    for descriptor in [&io::UNIT_DELAY, &io::AUDIO_OUT] {
        let target = c.add_module(descriptor).unwrap();
        let past_the_end = descriptor.params.len();
        let refused = c.add_assignment(from, target, past_the_end, 0.5);
        assert!(
            matches!(refused, Err(kudelma_core::KudelmaError::NoSuchParam { .. })),
            "{}: {refused:?}",
            descriptor.id
        );
    }
}
