//! Engine benchmarks (NFR-PERF-08, ADR-0002 validation).
//!
//! Compares the same chain of modules run two ways:
//! - `chain`: acyclic, so it runs a whole block per module call.
//! - `loop`: the last module feeds back into the first, so the engine runs
//!   the chain one sample at a time.
//!
//! The difference is the cost of per-sample feedback regions.
//!
//! The `modulation` groups measure parameter modulation (#139): an SVF
//! whose cutoff is moved by a sine LFO, and one parameter with 0 to 16
//! assignments, to show how the engine's fill scales. The
//! `modulation/changes` group sends assignment changes every block, as a
//! depth drag does: one change, and 16 in one batch, so the cost of the
//! setting blends and of the pass after a batch shows (live patching spec,
//! rule 9, #762).
//!
//! `modulation/mixer_level` and `modulation/delay_time` move one parameter of
//! each other mapping that costs more than a straight line: a decibel level, and
//! a delay time, which Delay also maps itself while nothing is assigned (#387).
//! `still` assigns nothing, `assigned` assigns the LFO, and `gliding` assigns it
//! and turns the knob on every block, so the base never settles.
//!
//! The `finite` group measures the modules that hold a sum or a product at the
//! largest finite value (ADR-0037, #634): 50 Adds, 50 Multiplies, and 50 Mixers in
//! a chain, each with every input cabled.
//!
//! The `fx-delay` group runs the Delay on stereo noise, one case for each of its
//! modes (delay-effect.md). Work that runs in every mode shows in `fx-delay/clean`.
//! `fx-delay/none` is the same graph with no Delay, so subtracting it gives
//! the Delay's own cost. The `fx-reverb` group does the same for the Reverb,
//! with `moving` (Size turned on every block), `assigned` (an LFO on Size),
//! `changing` (a new mode every 107 ms, 40 blocks at 48 kHz, Spring among
//! them), and `spring-96k` (Spring at 96 kHz), and `fx-reverb-worst` prints
//! `changing`'s mean time a sample and its worst block at 48 and 192 kHz,
//! with the 48 kHz cap; 192 kHz is reported, with no cap.
//!
//! The `delay-line/quality` and `allpass/quality` groups time the two
//! lines' reads alone at each Quality level, on noise with a sweeping delay
//! ([`quality`]). `modulation/delay_time` gives the whole Delay line module
//! to compare them with.
//!
//! The `modes` group measures sub-patch modes (sub-patches.md, Open
//! points): one voice alone, then eight as a select, a layer, and a stack.
//! Every member of a select runs, so a select of 8 should cost about what
//! a layer of 8 does.
//!
//! The `voice-values` group measures voice values (telemetry.md, Voice
//! values, #950): 300 modules, 40 of them Envelopes of 16 voices each,
//! with none, one, or all of the Envelopes watched ([`voice_values`]).
//!
//! The `patch` group runs example patches with a note held:
//! `subtractive.ron`, `fm-feedback.ron`, and `modulation.ron` with one note,
//! and `polysynth.ron` and `polysynth-large.ron` with [`POLYSYNTH_NOTES`].
//!
//! After criterion's groups, `polysynth` prints the polysynth's share of real
//! time, in two lines: the shipped example, and its Quietest variant with the
//! `level` cable ([`polysynth_share`], polyphony.md, The shipped example).
//! `polysynth-large` prints the large reference patch's share in a third
//! line ([`polysynth_large_share`], polyphony.md, The large reference patch).
//! `gate-shaper-burst` prints the time of a Gate Shaper's worst burst.
//! The lines report and never fail, since the number depends on the machine.
//!
//! Run with: `cargo bench -p kudelma-modules`, or only the polysynth with
//! `cargo bench -p kudelma-modules --bench engine -- polysynth`, which prints all
//! three lines, or `-- polysynth-large` for the large patch's line alone.
//!
//! To compare two versions of the code, play one case for a set number of blocks,
//! so both do the same work: `KUDELMA_BENCH_BLOCKS=100000` and the case's whole name,
//! such as `modulation/svf_cutoff/assigned`, to a built bench binary. It prints the
//! mean time per sample and nothing else, and `KUDELMA_BENCH_BLOCKS` without a name
//! lists the cases ([`fixed_blocks`]).

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group};
use kudelma_core::{EngineConfig, EngineParts, MidiEvent, ModuleId, OutputSafety, create_engine, input, output, param};
use kudelma_modules::{dynamics, env, filter, fx, gate, io, lfo, math, midi, mix, osc, phase, time, voice};
use kudelma_patch::Patch;
use std::hint::black_box;
use std::time::Instant;

const BLOCK: usize = 128;

/// `n` add modules in a chain, fed by a constant, ending at the audio output.
/// With `feedback`, the last adder also feeds the first adder's `b` input.
fn chain(n: usize, feedback: bool) -> EngineParts {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let source = c.add_module(&math::CONSTANT).unwrap();
    c.set(source, param!(math::CONSTANT, "value"), 0.001).unwrap();
    let mut previous = (source, output!(math::CONSTANT, "out"));
    let mut first = None;
    for _ in 0..n {
        let module = c.add_module(&math::ADD).unwrap();
        c.connect_ports(previous.0, previous.1, module, input!(math::ADD, "a"))
            .unwrap();
        first.get_or_insert(module);
        previous = (module, output!(math::ADD, "out"));
    }
    if feedback {
        c.connect_ports(previous.0, previous.1, first.unwrap(), input!(math::ADD, "b"))
            .unwrap();
    }
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(previous.0, previous.1, out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    let report = c.commit().unwrap();
    assert_eq!(report.loops.len(), usize::from(feedback));
    parts
}

fn feedback_regions(c: &mut Criterion) {
    let mut left = vec![0.0f32; BLOCK];
    let mut right = vec![0.0f32; BLOCK];
    for kind in [&math::ADD, &filter::SVF] {
        let short = kind.id.rsplit('.').next().unwrap();
        let mut group = c.benchmark_group(format!("feedback/{short}"));
        for n in [1usize, 10, 50] {
            group.throughput(Throughput::Elements((n * BLOCK) as u64));
            for feedback in [false, true] {
                // The SVF's input is named "in", not "a"; use the add chain
                // shape with a mul in front for it.
                let mut parts = if kind.id == filter::SVF.id {
                    svf_chain(n, feedback)
                } else {
                    chain(n, feedback)
                };
                let label = if feedback { "loop" } else { "chain" };
                group.bench_with_input(BenchmarkId::new(label, n), &n, |b, _| {
                    b.iter(|| {
                        parts.engine.process(&mut left, &mut right);
                        black_box(&left);
                    })
                });
            }
        }
        group.finish();
    }
}

/// Like `chain`, but with SVF filters (a heavier module).
fn svf_chain(n: usize, feedback: bool) -> EngineParts {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let source = c.add_module(&osc::NOISE).unwrap();
    let mix = c.add_module(&math::ADD).unwrap();
    c.connect_ports(source, output!(osc::NOISE, "out"), mix, input!(math::ADD, "a"))
        .unwrap();
    let mut previous = mix;
    let mut last_port = output!(math::ADD, "out");
    for _ in 0..n {
        let module = c.add_module(&filter::SVF).unwrap();
        c.connect_ports(previous, last_port, module, input!(filter::SVF, "in"))
            .unwrap();
        previous = module;
        last_port = output!(filter::SVF, "low_pass");
    }
    if feedback {
        c.connect_ports(previous, last_port, mix, input!(math::ADD, "b"))
            .unwrap();
    }
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(previous, last_port, out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    parts
}

/// The notes the polysynth holds in its benchmarks: two four-note chords,
/// C, E, G, and B from an octave below middle C and from middle C, so every
/// one of its 8 voices plays.
const POLYSYNTH_NOTES: [u8; 8] = [48, 52, 55, 59, 60, 64, 67, 71];

/// An example patch from `patch-library/patches`, loaded into a new engine.
fn example(name: &str) -> EngineParts {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../patch-library/patches")
        .join(name);
    let patch = Patch::from_ron(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    patch.load_into(&mut parts.controller).unwrap();
    parts
}

/// Sends a note-on on frame 0 for each of `notes`.
fn hold(parts: &mut EngineParts, notes: &[u8]) {
    for &note in notes {
        assert!(parts.midi.send(MidiEvent::note_on(0, 0, note, 100)));
    }
}

fn patches(c: &mut Criterion) {
    let mut left = vec![0.0f32; BLOCK];
    let mut right = vec![0.0f32; BLOCK];
    let mut group = c.benchmark_group("patch");
    group.throughput(Throughput::Elements(BLOCK as u64));
    for name in [
        "subtractive.ron",
        "fm-feedback.ron",
        "modulation.ron",
        "polysynth.ron",
        "polysynth-large.ron",
    ] {
        let mut parts = example(name);
        let notes: &[u8] = if name.starts_with("polysynth") {
            &POLYSYNTH_NOTES
        } else {
            &[60]
        };
        hold(&mut parts, notes);
        group.bench_function(name, |b| {
            b.iter(|| {
                parts.engine.process(&mut left, &mut right);
                black_box(&left);
            })
        });
    }
    group.finish();

    let mut group = c.benchmark_group("modulation/changes");
    group.throughput(Throughput::Elements(BLOCK as u64));
    for (label, changed) in [("one", 1usize), ("batch_of_16", 16)] {
        let mut parts = assigned_svf(16);
        let ids: Vec<_> = parts.controller.graph().assignments().map(|(id, _)| id).collect();
        let mut step = 0u32;
        group.bench_function(label, |b| {
            b.iter(|| {
                // A new depth every block keeps a blend running.
                step = step.wrapping_add(1);
                let depth = 0.01 + (step % 8) as f32 * 0.001;
                for &id in &ids[..changed] {
                    parts.controller.set_assignment_depth(id, depth).unwrap();
                }
                parts.engine.process(&mut left, &mut right);
                black_box(&left);
            })
        });
    }
    group.finish();
}

/// How an SVF's cutoff is moved in [`modulated_svf`].
#[derive(Clone, Copy)]
enum Cutoff {
    /// Not moved: the knob stays one value per block.
    Still,
    /// The LFO is cabled to the filter's cutoff input (pitch units).
    Cable,
    /// The LFO is assigned to the cutoff parameter (a per-sample buffer).
    Assigned,
}

/// Noise into an SVF low-pass, with a sine LFO at about 2 Hz. The LFO runs
/// in every case and goes to the right output, so only the cutoff path
/// differs between cases.
fn modulated_svf(cutoff: Cutoff) -> EngineParts {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let noise = c.add_module(&osc::NOISE).unwrap();
    let svf = c.add_module(&filter::SVF).unwrap();
    c.set(svf, param!(filter::SVF, "cutoff"), 800.0).unwrap();
    c.connect_ports(noise, output!(osc::NOISE, "out"), svf, input!(filter::SVF, "in"))
        .unwrap();
    let phase = c.add_module(&phase::PHASE).unwrap();
    c.set(phase, param!(phase::PHASE, "octave"), -7.0).unwrap();
    let lfo = c.add_module(&osc::SINE).unwrap();
    c.connect_ports(phase, output!(phase::PHASE, "phase"), lfo, input!(osc::SINE, "phase"))
        .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.connect_ports(svf, output!(filter::SVF, "low_pass"), join, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(lfo, output!(osc::SINE, "out"), join, input!(mix::JOIN, "right"))
        .unwrap();
    match cutoff {
        Cutoff::Still => {}
        Cutoff::Cable => {
            c.connect_ports(lfo, output!(osc::SINE, "out"), svf, input!(filter::SVF, "cutoff"))
                .unwrap();
        }
        Cutoff::Assigned => {
            c.assign(lfo, output!(osc::SINE, "out"), svf, param!(filter::SVF, "cutoff"), 0.1)
                .unwrap();
        }
    }
    c.commit().unwrap();
    parts
}

/// Noise into an SVF low-pass, with 16 constants. The first `n` constants
/// are assigned to the cutoff, so the fill adds `n` sources per sample.
/// All 16 run in every case, so the module work stays the same.
fn assigned_svf(n: usize) -> EngineParts {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let noise = c.add_module(&osc::NOISE).unwrap();
    let svf = c.add_module(&filter::SVF).unwrap();
    c.set(svf, param!(filter::SVF, "cutoff"), 800.0).unwrap();
    c.connect_ports(noise, output!(osc::NOISE, "out"), svf, input!(filter::SVF, "in"))
        .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(svf, output!(filter::SVF, "low_pass"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    for i in 0..16 {
        let source = c.add_module(&math::CONSTANT).unwrap();
        c.set(source, param!(math::CONSTANT, "value"), 0.5).unwrap();
        if i < n {
            c.assign(
                source,
                output!(math::CONSTANT, "out"),
                svf,
                param!(filter::SVF, "cutoff"),
                0.01,
            )
            .unwrap();
        }
    }
    c.commit().unwrap();
    parts
}

/// How a parameter is moved in [`modulated`].
#[derive(Clone, Copy, PartialEq)]
enum Move {
    /// Not moved, and nothing assigned.
    Still,
    /// The LFO is assigned to it.
    Assigned,
    /// The LFO is assigned to it, and its knob turns on every block.
    Gliding,
}

/// Noise into input `input` of a module of type `kind`, with a sine LFO at about
/// 2 Hz that moves parameter `param`. The LFO runs in every case, as in
/// [`modulated_svf`]. Returns the module and the parameter's index, for
/// [`turn_knob`].
fn modulated(
    input: kudelma_core::InputKey,
    output: kudelma_core::OutputKey,
    param: kudelma_core::ParamKey,
    how: Move,
) -> (EngineParts, ModuleId, usize) {
    let kind = input.descriptor();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let noise = c.add_module(&osc::NOISE).unwrap();
    let module = c.add_module(kind).unwrap();
    c.connect_ports(noise, output!(osc::NOISE, "out"), module, input)
        .unwrap();
    let phase = c.add_module(&phase::PHASE).unwrap();
    c.set(phase, param!(phase::PHASE, "octave"), -7.0).unwrap();
    let lfo = c.add_module(&osc::SINE).unwrap();
    c.connect_ports(phase, output!(phase::PHASE, "phase"), lfo, input!(osc::SINE, "phase"))
        .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.connect_ports(module, output, join, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(lfo, output!(osc::SINE, "out"), join, input!(mix::JOIN, "right"))
        .unwrap();
    if how != Move::Still {
        c.assign(lfo, output!(osc::SINE, "out"), module, param, 0.1).unwrap();
    }
    c.commit().unwrap();
    (parts, module, param.index())
}

/// Turns a knob between a quarter and half of its travel, a little on each block.
fn turn_knob(parts: &mut EngineParts, module: ModuleId, param: usize, block: u32) {
    let spec = parts.controller.graph().node(module).unwrap().spec(param).unwrap();
    let value = spec.denormalize(0.25 + (block % 8) as f32 / 32.0);
    parts.controller.set_param(module, param, value).unwrap();
}

/// 50 modules of type `kind` in a chain from noise, with every input in `inputs`
/// cabled: the first to the module before, the rest to a constant of 1, so a
/// product neither grows nor dies out.
fn finite_chain(inputs: &[kudelma_core::InputKey], chain_out: kudelma_core::OutputKey) -> EngineParts {
    let kind = chain_out.descriptor();
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let noise = c.add_module(&osc::NOISE).unwrap();
    let one = c.add_module(&math::CONSTANT).unwrap();
    c.set(one, param!(math::CONSTANT, "value"), 1.0).unwrap();
    let mut previous = noise;
    for _ in 0..50 {
        let module = c.add_module(kind).unwrap();
        let previous_out = if previous == noise {
            output!(osc::NOISE, "out")
        } else {
            chain_out
        };
        c.connect_ports(previous, previous_out, module, inputs[0]).unwrap();
        for &input in &inputs[1..] {
            c.connect_ports(one, output!(math::CONSTANT, "out"), module, input)
                .unwrap();
        }
        if std::ptr::eq(kind, &mix::MIXER) {
            // A quarter of each, so the chain neither grows nor dies out.
            use kudelma_modules::mix::MIXER;
            for level in [
                param!(MIXER, "level1"),
                param!(MIXER, "level2"),
                param!(MIXER, "level3"),
                param!(MIXER, "level4"),
            ] {
                c.set(module, level, 0.25).unwrap();
            }
        }
        previous = module;
    }
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(previous, chain_out, out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    parts
}

/// The Envelopes in [`voice_values`], each of [`VOICE_COUNT`] voices: 640
/// copies, and 900 with the rest, under the engine's cap of 1,024.
const VOICE_ENVELOPES: usize = 40;

/// The modules in [`voice_values`], the Envelopes and their gate among them.
const VOICE_MODULES: usize = 300;

/// The most voices a cable carries, which every Envelope in
/// [`voice_values`] plays.
const VOICE_COUNT: f32 = 16.0;

/// 300 modules: 40 Envelopes, each on a gate of 16 voices held high, and a
/// chain of one-voice Adds for the rest, as a large patch has. The first
/// `watched` Envelopes have their voice values watched, as a contour face
/// on screen has (telemetry.md, Voice values). `voice-values/none` against
/// `/one` and `/all` is the cost of publishing each voice: one `displays`
/// call per copy, per block.
fn voice_values(watched: usize) -> EngineParts {
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(std::sync::Arc::new(registry), EngineConfig::default());
    let c = &mut parts.controller;
    let voices = &kudelma_modules::test_modules::VOICES;
    let gate = c.add_module(voices).unwrap();
    c.set(
        gate,
        param!(kudelma_modules::test_modules::VOICES, "voices"),
        VOICE_COUNT,
    )
    .unwrap();
    c.set(gate, param!(kudelma_modules::test_modules::VOICES, "value"), 1.0)
        .unwrap();
    for n in 0..VOICE_ENVELOPES {
        let envelope = c.add_module(&env::ENVELOPE).unwrap();
        c.connect_ports(
            gate,
            output!(kudelma_modules::test_modules::VOICES, "out"),
            envelope,
            input!(env::ENVELOPE, "gate"),
        )
        .unwrap();
        if n < watched {
            c.watch_voices(envelope, true).unwrap();
        }
    }
    let mut previous = None;
    for _ in VOICE_ENVELOPES + 1..VOICE_MODULES {
        let add = c.add_module(&math::ADD).unwrap();
        if let Some(previous) = previous {
            c.connect_ports(previous, output!(math::ADD, "out"), add, input!(math::ADD, "a"))
                .unwrap();
        }
        previous = Some(add);
    }
    assert_eq!(c.graph().nodes().count(), VOICE_MODULES);
    c.commit().unwrap();
    parts
}

/// A case that plays one engine block after block. The `modulation/mixer_level`,
/// `modulation/delay_time`, and `finite` groups time these with criterion, and
/// [`fixed_blocks`] plays any of them for a set number of blocks.
struct Case {
    /// Its name, as criterion shows it.
    name: String,
    /// Makes the engine, and what the control thread does before each block.
    make: Box<dyn Fn() -> Player>,
}

/// A built [`Case`].
struct Player {
    parts: EngineParts,
    /// The module and parameter whose knob turns on every block.
    turns: Option<(ModuleId, usize)>,
    /// The module and parameter that steps through [`FLIP_MODES`], and the
    /// blocks between steps.
    flips: Option<(ModuleId, usize, u32)>,
    block: u32,
    left: [f32; BLOCK],
    right: [f32; BLOCK],
}

impl Player {
    fn new(parts: EngineParts, turns: Option<(ModuleId, usize)>) -> Self {
        Self {
            parts,
            turns,
            flips: None,
            block: 0,
            left: [0.0; BLOCK],
            right: [0.0; BLOCK],
        }
    }

    /// This player, with `param` of `module` stepping through
    /// [`FLIP_MODES`] every `every` blocks.
    fn flipping(mut self, module: ModuleId, param: usize, every: u32) -> Self {
        self.flips = Some((module, param, every));
        self
    }

    /// Plays one block.
    fn play(&mut self) {
        self.block = self.block.wrapping_add(1);
        if let Some((module, param)) = self.turns {
            turn_knob(&mut self.parts, module, param, self.block);
        }
        if let Some((module, param, every)) = self.flips
            && self.block.is_multiple_of(every)
        {
            let mode = FLIP_MODES[(self.block / every) as usize % FLIP_MODES.len()];
            self.parts.controller.set_param(module, param, mode).unwrap();
        }
        self.parts.engine.process(&mut self.left, &mut self.right);
        black_box(&self.left);
    }
}

impl Case {
    fn new(name: &str, make: impl Fn() -> EngineParts + 'static) -> Self {
        Self {
            name: name.to_string(),
            make: Box::new(move || Player::new(make(), None)),
        }
    }

    fn moving(
        group: &str,
        input: kudelma_core::InputKey,
        output: kudelma_core::OutputKey,
        param: kudelma_core::ParamKey,
    ) -> [Self; 3] {
        [
            ("still", Move::Still),
            ("assigned", Move::Assigned),
            ("gliding", Move::Gliding),
        ]
        .map(|(label, how)| Self {
            name: format!("{group}/{label}"),
            make: Box::new(move || {
                let (parts, module, index) = modulated(input, output, param, how);
                Player::new(parts, (how == Move::Gliding).then_some((module, index)))
            }),
        })
    }
}

/// A Delay (`core.fx.delay`) in mode number `mode`, at its other defaults, on
/// stereo noise: two Noises with their own seeds, joined, so the sides differ.
/// With no mode, the join goes straight to the audio out: the same graph with
/// no Delay.
fn delay_on_noise(mode: Option<f32>) -> EngineParts {
    effect_on_noise(DELAY, mode, EngineConfig::default()).0
}

/// The ports and the mode of an effect [`effect_on_noise`] plays.
#[derive(Clone, Copy)]
struct Effect {
    /// The effect's mode parameter.
    mode: kudelma_core::ParamKey,
    /// Its audio input.
    input: kudelma_core::InputKey,
    /// Its audio output.
    output: kudelma_core::OutputKey,
}

/// The Delay as [`effect_on_noise`] plays it.
const DELAY: Effect = Effect {
    mode: param!(fx::delay::DELAY, "mode"),
    input: input!(fx::delay::DELAY, "in"),
    output: output!(fx::delay::DELAY, "out"),
};

/// The Reverb as [`effect_on_noise`] plays it.
const REVERB: Effect = Effect {
    mode: param!(fx::reverb::REVERB, "mode"),
    input: input!(fx::reverb::REVERB, "in"),
    output: output!(fx::reverb::REVERB, "out"),
};

/// An `effect` in mode number `mode`, at its other defaults, on stereo
/// noise, with the engine's `config`, and the effect's ID. With no mode,
/// the noise goes straight to the audio out: the same graph with no effect,
/// and the ID is the join's.
fn effect_on_noise(effect: Effect, mode: Option<f32>, config: EngineConfig) -> (EngineParts, ModuleId) {
    let mut parts = create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    let join = c.add_module(&mix::JOIN).unwrap();
    for (seed, side) in [(1.0, input!(mix::JOIN, "left")), (2.0, input!(mix::JOIN, "right"))] {
        let noise = c.add_module(&osc::NOISE).unwrap();
        c.set(noise, param!(osc::NOISE, "seed"), seed).unwrap();
        c.connect_ports(noise, output!(osc::NOISE, "out"), join, side).unwrap();
    }
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    let mut id = join;
    if let Some(mode) = mode {
        let module = c.add_module(effect.mode.descriptor()).unwrap();
        c.set(module, effect.mode, mode).unwrap();
        c.connect_ports(join, output!(mix::JOIN, "out"), module, effect.input)
            .unwrap();
        c.connect_ports(module, effect.output, out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        id = module;
    } else {
        c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    }
    c.commit().unwrap();
    (parts, id)
}

/// How many blocks a flipping case plays between mode changes at 48 kHz:
/// about 107 ms, long enough for each 50 ms crossfade to end, so a fade's end
/// is timed too. [`flip_blocks`] scales it to other rates.
const FLIP_BLOCKS: u32 = 40;

/// [`FLIP_BLOCKS`] at `rate`, so the time between mode changes stays the
/// same and each 50 ms crossfade ends before the next change.
fn flip_blocks(rate: f32) -> u32 {
    (FLIP_BLOCKS as f32 * rate / 48_000.0).ceil() as u32
}

/// The modes a flipping Reverb steps through: Hall, Spring, Hall, Cloud,
/// Plate, Hall, Room, Spring, Cloud, Shimmer, Spring, Shimmer, so the network
/// and Spring take over from each other both ways, with a reset each time,
/// Cloud's all-passes in the lines and Shimmer's path fade in and out, and
/// every change is from or to long lines.
const FLIP_MODES: [f32; 12] = [1.0, 4.0, 1.0, 3.0, 2.0, 1.0, 0.0, 4.0, 3.0, 5.0, 4.0, 5.0];

/// The Reverb (`core.fx.reverb`) cases: `fx-reverb/none`, the graph with no
/// Reverb; one for each mode, named from its descriptor; `moving`, Hall with
/// its Size knob turned on every block, so its lengths glide all the time
/// (the timed block includes the control thread's `set_param`); `assigned`,
/// Hall with a 2 Hz LFO assigned to Size, so the lengths follow a modulated
/// size with no knob turned; and `changing`, Hall changing mode every
/// [`FLIP_BLOCKS`] blocks, so the early taps crossfade, the lengths glide, and
/// the network and Spring take over from each other; and `spring-96k`,
/// Spring at 96 kHz. The Reverb's caps are 4% of real time, its share of the
/// budget of NFR-PERF-01: 0.83 µs a sample at 48 kHz for every case, and
/// 0.42 µs for `spring-96k`. They come from its build plan; no spec rule
/// states them.
fn reverb_cases() -> Vec<Case> {
    let spec = &fx::reverb::REVERB.params[param!(fx::reverb::REVERB, "mode").index()];
    let modes = (0..=spec.max as u32).map(|mode| {
        let name = spec.choice_name(mode as f32).expect("a named mode").to_lowercase();
        Case::new(&format!("fx-reverb/{name}"), move || {
            effect_on_noise(REVERB, Some(mode as f32), EngineConfig::default()).0
        })
    });
    let none = Case::new("fx-reverb/none", || {
        effect_on_noise(REVERB, None, EngineConfig::default()).0
    });
    let moving = Case {
        name: "fx-reverb/moving".to_string(),
        make: Box::new(|| {
            let (parts, reverb) = effect_on_noise(REVERB, Some(1.0), EngineConfig::default());
            Player::new(parts, Some((reverb, param!(fx::reverb::REVERB, "size").index())))
        }),
    };
    let assigned = Case {
        name: "fx-reverb/assigned".to_string(),
        make: Box::new(|| {
            let (mut parts, reverb) = effect_on_noise(REVERB, Some(1.0), EngineConfig::default());
            let c = &mut parts.controller;
            let phase = c.add_module(&phase::PHASE).unwrap();
            c.set(phase, param!(phase::PHASE, "octave"), -7.0).unwrap();
            let lfo = c.add_module(&osc::SINE).unwrap();
            c.connect_ports(phase, output!(phase::PHASE, "phase"), lfo, input!(osc::SINE, "phase"))
                .unwrap();
            c.assign(
                lfo,
                output!(osc::SINE, "out"),
                reverb,
                param!(fx::reverb::REVERB, "size"),
                0.1,
            )
            .unwrap();
            c.commit().unwrap();
            Player::new(parts, None)
        }),
    };
    let changing = Case {
        name: "fx-reverb/changing".to_string(),
        make: Box::new(|| {
            let (parts, reverb) = effect_on_noise(REVERB, Some(1.0), EngineConfig::default());
            Player::new(parts, None).flipping(reverb, param!(fx::reverb::REVERB, "mode").index(), FLIP_BLOCKS)
        }),
    };
    let spring_96k = Case::new("fx-reverb/spring-96k", || {
        effect_on_noise(REVERB, Some(4.0), EngineConfig::with_sample_rate(96_000.0)).0
    });
    core::iter::once(none)
        .chain(modes)
        .chain([moving, assigned, changing, spring_96k])
        .collect()
}

/// The Reverb's `changing` case at 48 and 192 kHz, each block timed: prints
/// the mean time a sample and the worst block, against the block's real
/// time. At 48 kHz the mean has the cap of [`reverb_cases`], 0.83 µs; at
/// 192 kHz there is no cap, and the line only reports. A mode change does its
/// work in the frames after it, so the worst block is where it shows. The
/// timed block includes the control thread's `set_param`.
fn reverb_changing_worst() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !runs("fx-reverb-worst", &args) {
        return;
    }
    for rate in [48_000.0f32, 192_000.0] {
        let (parts, reverb) = effect_on_noise(REVERB, Some(1.0), EngineConfig::with_sample_rate(rate));
        let every = flip_blocks(rate);
        let mut player = Player::new(parts, None).flipping(reverb, param!(fx::reverb::REVERB, "mode").index(), every);
        for _ in 0..WARM_UP_BLOCKS {
            player.play();
        }
        let blocks = 20 * every as usize;
        let mut times = Vec::with_capacity(blocks);
        for _ in 0..blocks {
            let started = Instant::now();
            player.play();
            times.push(started.elapsed().as_secs_f64() * 1e6);
        }
        let mean = times.iter().sum::<f64>() / blocks as f64;
        let worst = times.iter().copied().fold(0.0, f64::max);
        let budget = BLOCK as f64 * 1e6 / f64::from(rate);
        let cap = if rate == 48_000.0 {
            format!(" (cap {:.2})", 0.04 * 1e6 / f64::from(rate))
        } else {
            String::new()
        };
        println!(
            "fx-reverb-worst: changing at {rate} Hz, {BLOCK} frames: mean {:.3} µs a sample{cap}, worst block {worst:.1} µs of {budget:.1} µs",
            mean / BLOCK as f64,
        );
    }
}

/// One `fx-delay/<mode>` case for each of the Delay's modes, named from its
/// descriptor, so a new mode is timed too, after `fx-delay/none`, the graph
/// with no Delay. They show what each mode costs, and what work that runs in
/// every mode adds to Clean.
fn delay_cases() -> Vec<Case> {
    let spec = DELAY.mode.spec();
    let modes = (0..=spec.max as u32).map(|mode| {
        let name = spec.choice_name(mode as f32).expect("a named mode").to_lowercase();
        Case::new(&format!("fx-delay/{name}"), move || delay_on_noise(Some(mode as f32)))
    });
    core::iter::once(Case::new("fx-delay/none", || delay_on_noise(None)))
        .chain(modes)
        .collect()
}

/// The cases of the groups that this file times through [`Case`].
fn new_groups() -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    for (label, watched) in [("none", 0), ("one", 1), ("all", VOICE_ENVELOPES)] {
        cases.push(Case::new(&format!("voice-values/{label}"), move || {
            voice_values(watched)
        }));
    }
    cases.extend(delay_cases());
    cases.extend(reverb_cases());
    use kudelma_core::{input, output, param};
    use kudelma_modules::{
        math::{ADD, MUL},
        mix::MIXER,
        time::DELAY,
    };
    cases.extend(Case::moving(
        "modulation/mixer_level",
        input!(MIXER, "in1"),
        output!(MIXER, "out"),
        param!(MIXER, "level1"),
    ));
    cases.extend(Case::moving(
        "modulation/delay_time",
        input!(DELAY, "in"),
        output!(DELAY, "out"),
        param!(DELAY, "time"),
    ));
    cases.push(Case::new("finite/add", || {
        finite_chain(&[input!(ADD, "a"), input!(ADD, "b")], output!(ADD, "out"))
    }));
    cases.push(Case::new("finite/multiply", || {
        finite_chain(&[input!(MUL, "a"), input!(MUL, "b")], output!(MUL, "out"))
    }));
    cases.push(Case::new("finite/mixer", || {
        finite_chain(
            &[
                input!(MIXER, "in1"),
                input!(MIXER, "in2"),
                input!(MIXER, "in3"),
                input!(MIXER, "in4"),
            ],
            output!(MIXER, "out"),
        )
    }));
    cases
}

/// Benchmarks [`new_groups`].
fn cases(c: &mut Criterion) {
    for case in new_groups() {
        let (group, label) = case.name.rsplit_once('/').unwrap();
        let mut group = c.benchmark_group(group);
        group.throughput(Throughput::Elements(BLOCK as u64));
        let mut player = (case.make)();
        group.bench_function(label, |b| b.iter(|| player.play()));
        group.finish();
    }
}

/// The variable that asks for a set number of blocks ([`fixed_blocks`]).
const BLOCKS_VAR: &str = "KUDELMA_BENCH_BLOCKS";

/// Plays the named case for [`BLOCKS_VAR`] blocks after a warm-up, prints its mean
/// time per sample, and returns true. Without the variable, returns false.
///
/// A fixed count, so `/usr/bin/time` on two versions of the code compares the same
/// work: the instructions of one run less those of a shorter one are what the extra
/// blocks took, whatever the start-up cost.
fn fixed_blocks() -> bool {
    let Ok(blocks) = std::env::var(BLOCKS_VAR) else {
        return false;
    };
    let blocks: u32 = blocks.parse().expect("a number of blocks");
    let mut cases = new_groups();
    for n in [1usize, 10, 50] {
        cases.push(Case::new(&format!("feedback/add/chain/{n}"), move || chain(n, false)));
    }
    for (label, cutoff) in [
        ("still", Cutoff::Still),
        ("cable", Cutoff::Cable),
        ("assigned", Cutoff::Assigned),
    ] {
        cases.push(Case::new(&format!("modulation/svf_cutoff/{label}"), move || {
            modulated_svf(cutoff)
        }));
    }
    for n in [0usize, 1, 4, 16] {
        cases.push(Case::new(&format!("modulation/assignments/{n}"), move || {
            assigned_svf(n)
        }));
    }
    cases.push(Case::new("patch/modulation.ron", || {
        let mut parts = example("modulation.ron");
        hold(&mut parts, &[60]);
        parts
    }));
    cases.push(Case::new("patch/polysynth-large.ron", || {
        let mut parts = example("polysynth-large.ron");
        hold(&mut parts, &POLYSYNTH_NOTES);
        parts
    }));
    let asked = std::env::args().skip(1).find(|arg| !arg.starts_with('-'));
    let Some(case) = cases.iter().find(|case| Some(&case.name) == asked.as_ref()) else {
        for case in &cases {
            println!("{}", case.name);
        }
        assert!(asked.is_none(), "no case has that name");
        return true;
    };
    let mut player = (case.make)();
    for _ in 0..WARM_UP_BLOCKS {
        player.play();
    }
    let start = Instant::now();
    for _ in 0..blocks {
        player.play();
    }
    let per_sample = start.elapsed().as_secs_f64() * 1e9 / (f64::from(blocks) * BLOCK as f64);
    println!("{}: {blocks} blocks, {per_sample:.3} ns per sample", case.name);
    true
}

/// Benchmarks a modulated SVF cutoff against an unmodulated one, and the
/// fill with 0, 1, 4, and 16 assignments on one parameter (#139).
fn modulation(c: &mut Criterion) {
    let mut left = vec![0.0f32; BLOCK];
    let mut right = vec![0.0f32; BLOCK];

    let mut group = c.benchmark_group("modulation/svf_cutoff");
    group.throughput(Throughput::Elements(BLOCK as u64));
    for (label, cutoff) in [
        ("still", Cutoff::Still),
        ("cable", Cutoff::Cable),
        ("assigned", Cutoff::Assigned),
    ] {
        let mut parts = modulated_svf(cutoff);
        group.bench_function(label, |b| {
            b.iter(|| {
                parts.engine.process(&mut left, &mut right);
                black_box(&left);
            })
        });
    }
    group.finish();

    let mut group = c.benchmark_group("modulation/assignments");
    group.throughput(Throughput::Elements(BLOCK as u64));
    for n in [0usize, 1, 4, 16] {
        let mut parts = assigned_svf(n);
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, _| {
            b.iter(|| {
                parts.engine.process(&mut left, &mut right);
                black_box(&left);
            })
        });
    }
    group.finish();
}

/// A sine into Dynamics at its default settings, to the audio output.
fn dynamics_on_a_sine() -> EngineParts {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let phase = c.add_module(&phase::PHASE).unwrap();
    let sine = c.add_module(&osc::SINE).unwrap();
    c.connect_ports(phase, output!(phase::PHASE, "phase"), sine, input!(osc::SINE, "phase"))
        .unwrap();
    let dynamics = c.add_module(&dynamics::DYNAMICS).unwrap();
    c.connect_ports(
        sine,
        output!(osc::SINE, "out"),
        dynamics,
        input!(dynamics::DYNAMICS, "in"),
    )
    .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        dynamics,
        output!(dynamics::DYNAMICS, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.commit().unwrap();
    parts
}

/// Benchmarks Dynamics with its settings still, so a change to how it takes its
/// outputs shows (#616). #559 adds the modulated cases and the other modules.
fn dynamics(c: &mut Criterion) {
    let mut left = vec![0.0f32; BLOCK];
    let mut right = vec![0.0f32; BLOCK];
    let mut group = c.benchmark_group("dynamics");
    group.throughput(Throughput::Elements(BLOCK as u64));
    let mut parts = dynamics_on_a_sine();
    group.bench_function("still", |b| {
        b.iter(|| {
            parts.engine.process(&mut left, &mut right);
            black_box(&left);
        })
    });
    group.finish();
}

/// One Additive with `partials` partials, the rest at their defaults, to
/// the audio output; `synced`, a Phase module at its default rate on
/// `sync`, so hard sync plays.
fn additive_alone(partials: f32, synced: bool) -> EngineParts {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let additive = c.add_module(&osc::ADDITIVE).unwrap();
    c.set(additive, param!(osc::ADDITIVE, "partials"), partials).unwrap();
    if synced {
        let master = c.add_module(&phase::PHASE).unwrap();
        c.set(master, param!(phase::PHASE, "octave"), -1.0).unwrap();
        c.connect_ports(
            master,
            output!(phase::PHASE, "phase"),
            additive,
            input!(osc::ADDITIVE, "sync"),
        )
        .unwrap();
    }
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        additive,
        output!(osc::ADDITIVE, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.commit().unwrap();
    parts
}

/// Benchmarks one Additive at its default 16 partials and at its most, 64,
/// free and synced, so its cost stays near what sound-sources.md states.
fn additive(c: &mut Criterion) {
    let mut left = vec![0.0f32; BLOCK];
    let mut right = vec![0.0f32; BLOCK];
    let mut group = c.benchmark_group("additive");
    group.throughput(Throughput::Elements(BLOCK as u64));
    for (partials, synced) in [(16.0, false), (64.0, false), (16.0, true), (64.0, true)] {
        let mut parts = additive_alone(partials, synced);
        let label = if synced { "synced" } else { "free" };
        group.bench_function(format!("{partials} partials, {label}"), |b| {
            b.iter(|| {
                parts.engine.process(&mut left, &mut right);
                black_box(&left);
            })
        });
    }
    group.finish();
}

/// One voice definition, `key`: a phase into a saw into an SVF.
fn voice(key: &str) -> String {
    format!(
        r#""{key}": SubPatch(
            metadata: Metadata(name: "{key}"),
            modules: [
                PatchModule(id: 1, kind: "core.phase.generator@1"),
                PatchModule(id: 2, kind: "core.osc.saw@1"),
                PatchModule(id: 3, kind: "core.filter.multimode@2", params: {{"cutoff": 800.0}}),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "phase"), to: (2, "phase")),
                PatchCable(from: (2, "out"), to: (3, "in")),
                PatchCable(from: (3, "low_pass"), to: (4, "in")),
            ],
        ),"#
    )
}

/// A patch whose instance plays `mode` over `n` voices: a single voice for
/// `None`, else a layer or select of `n` member voices, or a stack of `n`
/// copies of one.
fn mode_patch(mode: Option<&str>, n: usize) -> EngineParts {
    let outer = match mode {
        None => voice("outer"),
        Some("Stack") => voice("outer").replace(
            r#"metadata: Metadata(name: "outer"),"#,
            &format!(r#"metadata: Metadata(name: "outer"), mode: Stack, copies: {n},"#),
        ),
        Some(mode) => {
            let members: Vec<String> = (1..=n).map(|i| i.to_string()).collect();
            let modules: String = (1..=n)
                .map(|i| format!(r#"PatchModule(id: {i}, kind: "core.struct.subpatch@1", subpatch: Some("v{i}")),"#))
                .collect();
            let voices: String = (1..=n).map(|i| voice(&format!("v{i}"))).collect();
            format!(
                r#""outer": SubPatch(metadata: Metadata(name: "outer"), mode: {mode}, members: [{}], modules: [{modules}]),{voices}"#,
                members.join(", ")
            )
        }
    };
    let text = format!(
        r#"Patch(version: 1, subpatches: {{ {outer} }}, modules: [
            PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("outer")),
            PatchModule(id: 2, kind: "core.io.audio-out@1"),
            PatchModule(id: 3, kind: "core.clock.transport@1"),
        ], cables: [PatchCable(from: (1, "out"), to: (2, "in"))])"#
    );
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    Patch::from_ron(&text)
        .expect("the bench patch parses")
        .load_into(&mut parts.controller)
        .expect("the bench patch loads");
    parts
}

/// Benchmarks a voice alone and eight voices as a select, a layer, and a
/// stack (sub-patches.md, Open points: CPU in select mode).
fn modes(c: &mut Criterion) {
    let mut left = vec![0.0f32; BLOCK];
    let mut right = vec![0.0f32; BLOCK];
    let mut group = c.benchmark_group("modes");
    group.throughput(Throughput::Elements(BLOCK as u64));
    for (name, mode, n) in [
        ("single", None, 1),
        ("select_8", Some("Select"), 8),
        ("layer_8", Some("Layer"), 8),
        ("stack_8", Some("Stack"), 8),
    ] {
        let mut parts = mode_patch(mode, n);
        group.bench_function(name, |b| {
            b.iter(|| {
                parts.engine.process(&mut left, &mut right);
                black_box(&left);
            })
        });
    }
    group.finish();
}

/// The delay a [`quality`] case sweeps around, in samples: 10 ms at 48 kHz.
const QUALITY_DELAY: f64 = 480.0;

/// Times the delay line's and the all-pass's reads at each [`Interpolation`],
/// on seeded noise, with the delay sweeping 20% around [`QUALITY_DELAY`] so
/// every read is fractional: `delay-line/quality/{standard,high}` and
/// `allpass/quality/...` (TR-06). Standard is Catmull-Rom, and High the
/// 6-point Lagrange.
///
/// [`Interpolation`]: kudelma_dsp::delay::Interpolation
fn quality(c: &mut Criterion) {
    use kudelma_dsp::delay::{Allpass, DelayLine, Interpolation};
    let levels = [
        ("standard", Interpolation::CatmullRom),
        ("high", Interpolation::Lagrange6),
    ];
    // Noise from a fixed seed, and a sweep that never lands on a sample.
    let mut seed = 0x2545_f491_u32;
    let noise: Vec<f32> = (0..BLOCK)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        })
        .collect();
    let sweep: Vec<f64> = (0..BLOCK)
        .map(|i| QUALITY_DELAY * (1.0 + 0.2 * (i as f64 / BLOCK as f64 * std::f64::consts::TAU).sin()) + 0.37)
        .collect();
    let mut out = [0.0f32; BLOCK];

    let mut group = c.benchmark_group("delay-line/quality");
    group.throughput(Throughput::Elements(BLOCK as u64));
    for (label, how) in levels {
        let mut line = DelayLine::new(0.1, 48_000.0);
        group.bench_function(label, |b| {
            b.iter(|| {
                for ((x, d), y) in noise.iter().zip(&sweep).zip(&mut out) {
                    *y = line.tick_with(*x, *d, black_box(how));
                }
                black_box(&out);
            });
        });
    }
    group.finish();

    let mut group = c.benchmark_group("allpass/quality");
    group.throughput(Throughput::Elements(BLOCK as u64));
    for (label, how) in levels {
        let mut allpass = Allpass::new(0.1, 48_000.0);
        group.bench_function(label, |b| {
            b.iter(|| {
                for ((x, d), y) in noise.iter().zip(&sweep).zip(&mut out) {
                    *y = allpass.tick_with(*x, *d, 0.5, black_box(how));
                }
                black_box(&out);
            });
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    feedback_regions,
    patches,
    modulation,
    cases,
    dynamics,
    additive,
    modes,
    quality
);

/// MIDI Note's module ID in `polysynth.ron`.
const POLYSYNTH_NOTE: ModuleId = ModuleId(1);

/// The Envelope's module ID in `polysynth.ron`.
const POLYSYNTH_ENVELOPE: ModuleId = ModuleId(8);

/// Blocks played before timing: 1 s at 48 kHz and 128 frames, so the
/// envelopes reach their sustain.
const WARM_UP_BLOCKS: usize = 375;

/// Blocks timed: 10 s at 48 kHz and 128 frames.
const TIMED_BLOCKS: usize = 3_750;

/// The share of real time the NFR-PERF-01 budget allows, in percent.
const BUDGET_PERCENT: f64 = 25.0;

/// Criterion's options that take a value, so the word after one is not
/// read as the name filter.
const VALUE_OPTIONS: [&str; 20] = [
    "-c",
    "--color",
    "--colour",
    "-s",
    "--save-baseline",
    "-b",
    "--baseline",
    "--baseline-lenient",
    "--format",
    "--profile-time",
    "--load-baseline",
    "--sample-size",
    "--warm-up-time",
    "--measurement-time",
    "--nresamples",
    "--noise-threshold",
    "--confidence-level",
    "--significance-level",
    "--plotting-backend",
    "--output-format",
];

/// True when the arguments ask for a timed run that includes `name`: they
/// hold `--bench`, hold neither `--list`, `--test`, nor `--ignored`, and
/// hold either no name filter or one that matches `name`. Criterion's help
/// says it skips benchmarks whose names do not contain the filter, so a
/// filter matches when `name` contains it, or equals it with `--exact`. So
/// `cargo test --benches`, a listing, and `cargo bench -- modes` skip it.
/// The filter is read as a plain word, not a regular expression. Criterion
/// reads it as one, so `cargo bench -- 'poly.*'` skips these lines, which
/// do not contain the text `poly.*`, while Criterion still runs
/// `patch/polysynth.ron`.
fn runs(name: &str, args: &[String]) -> bool {
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    if !has("--bench") || has("--list") || has("--test") || has("--ignored") {
        return false;
    }
    let mut filter = None;
    let mut words = args.iter();
    while let Some(arg) = words.next() {
        if arg.starts_with('-') {
            if VALUE_OPTIONS.contains(&arg.as_str()) {
                words.next();
            }
        } else if filter.is_none() {
            filter = Some(arg.as_str());
        }
    }
    match filter {
        None => true,
        Some(filter) if has("--exact") => name == filter,
        Some(filter) => name.contains(filter),
    }
}

/// Plays `parts` with [`POLYSYNTH_NOTES`] held: a warm-up, a check that it
/// is not silent, so a broken patch cannot report a false low number, then
/// [`TIMED_BLOCKS`] blocks timed with one clock. Prints one line, headed
/// `label`, with the mean time per block and its share of the block's real
/// time.
fn time_polysynth(label: &str, mut parts: EngineParts) {
    let config = EngineConfig::default();
    hold(&mut parts, &POLYSYNTH_NOTES);
    let mut left = vec![0.0f32; config.max_block];
    let mut right = vec![0.0f32; config.max_block];
    let mut loudest = 0.0f32;
    for _ in 0..WARM_UP_BLOCKS {
        parts.engine.process(&mut left, &mut right);
        loudest = left.iter().chain(&right).fold(loudest, |most, s| most.max(s.abs()));
    }
    assert!(loudest > 0.01, "{label}: the warm-up is silent (peak {loudest})");
    let start = Instant::now();
    for _ in 0..TIMED_BLOCKS {
        parts.engine.process(&mut left, &mut right);
        black_box(&left);
        black_box(&right);
    }
    let per_block = start.elapsed().as_secs_f64() / TIMED_BLOCKS as f64;
    let real_time = config.max_block as f64 / f64::from(config.sample_rate);
    println!(
        "{label}: 8 voices, 8 notes held, {} kHz, {} frames: {:.1} µs per block, {:.2}% of real time (budget {BUDGET_PERCENT}%)",
        config.sample_rate / 1000.0,
        config.max_block,
        per_block * 1e6,
        100.0 * per_block / real_time,
    );
}

/// The polysynth's cost as a share of real time (polyphony.md, rule 29, and
/// The shipped example): the shipped example, then the variant with the
/// Envelope cabled to MIDI Note's `level` and Mode at Quietest, which closes
/// one feedback loop. Runs only for a timed run that includes `polysynth`
/// ([`runs`]).
fn polysynth_share() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !runs("polysynth", &args) {
        return;
    }
    let parts = example("polysynth.ron");
    let report = parts.controller.last_report();
    assert!(report.loops.is_empty(), "the shipped polysynth has no feedback loop");
    let pitch = parts
        .controller
        .output(POLYSYNTH_NOTE, output!(midi::NOTE_IN, "pitch"))
        .unwrap();
    assert_eq!(report.width(pitch).voices, 8, "MIDI Note's pitch is 8 voices");
    time_polysynth("polysynth", parts);

    let mut parts = example("polysynth.ron");
    let c = &mut parts.controller;
    c.connect_ports(
        POLYSYNTH_ENVELOPE,
        output!(env::ENVELOPE, "out"),
        POLYSYNTH_NOTE,
        input!(midi::NOTE_IN, "level"),
    )
    .unwrap();
    // Quietest, the second of MIDI Note's modes.
    c.set(POLYSYNTH_NOTE, param!(midi::NOTE_IN, "mode"), 1.0).unwrap();
    let report = c.commit().unwrap();
    assert_eq!(report.loops.len(), 1, "the level cable closes one loop");
    time_polysynth("polysynth (Quietest, level loop)", parts);
}

/// The Voice Assigner's module ID in `polysynth-large.ron`.
const LARGE_ASSIGN: ModuleId = ModuleId(2);

/// The large reference patch's cost as a share of real time (polyphony.md,
/// rule 29, and The large reference patch), with [`POLYSYNTH_NOTES`] held.
/// Runs only for a timed run that includes `polysynth-large` ([`runs`]).
fn polysynth_large_share() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !runs("polysynth-large", &args) {
        return;
    }
    let parts = example("polysynth-large.ron");
    let report = parts.controller.last_report();
    assert!(
        report.loops.is_empty(),
        "the large reference patch has no feedback loop"
    );
    let pitch = parts
        .controller
        .output(LARGE_ASSIGN, output!(voice::ASSIGN, "pitch"))
        .unwrap();
    assert_eq!(report.width(pitch).voices, 8, "the Voice Assigner's pitch is 8 voices");
    time_polysynth("polysynth-large", parts);
}

/// Widen a running two-second Delay Line 200 times. Measure only the first
/// audio callback after each widening. The channels carry the same known
/// signal so a silent or discontinuous transition fails the rehearsal.
fn delay_widening() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !runs("delay-widening", &args) {
        return;
    }
    const RATE: f32 = 48_000.0;
    const TRIALS: usize = 200;
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    let source = c.add_module(&math::CONSTANT).unwrap();
    let delay = c.add_module(&time::DELAY).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(source, param!(math::CONSTANT, "value"), 0.25).unwrap();
    c.set(delay, param!(time::DELAY, "time"), 2.0).unwrap();
    c.connect_ports(source, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(source, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "right"))
        .unwrap();
    c.connect_ports(source, output!(math::CONSTANT, "out"), delay, input!(time::DELAY, "in"))
        .unwrap();
    c.connect_ports(delay, output!(time::DELAY, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let mut left = [0.0; BLOCK];
    let mut right = [0.0; BLOCK];
    for _ in 0..(3 * RATE as usize / BLOCK) {
        parts.engine.process(&mut left, &mut right);
    }
    let mut times = Vec::with_capacity(TRIALS);
    for _ in 0..TRIALS {
        c.connect_ports(join, output!(mix::JOIN, "out"), delay, input!(time::DELAY, "in"))
            .unwrap();
        assert!(c.commit().unwrap().runs_per_channel(delay));
        let started = Instant::now();
        parts.engine.process(&mut left, &mut right);
        times.push(started.elapsed().as_secs_f64() * 1e6);
        assert!(left.iter().chain(&right).all(|sample| (sample - 0.25).abs() < 1e-5));
        c.connect_ports(source, output!(math::CONSTANT, "out"), delay, input!(time::DELAY, "in"))
            .unwrap();
        assert!(!c.commit().unwrap().runs_per_channel(delay));
        parts.engine.process(&mut left, &mut right);
    }
    times.sort_by(f64::total_cmp);
    let budget = BLOCK as f64 * 1e6 / f64::from(RATE);
    let misses = times.iter().filter(|&&time| time > budget).count();
    println!(
        "delay-widening: {TRIALS} callbacks at {RATE} Hz, {BLOCK} frames: median {:.1} µs, p99 {:.1} µs, max {:.1} µs, {misses} over {:.1} µs",
        times[TRIALS / 2 - 1],
        times[TRIALS * 99 / 100 - 1],
        times[TRIALS - 1],
        budget,
    );
}

/// The notes [`gate_shaper_burst`] holds, one for each voice.
const BURST_NOTES: [u8; 16] = [60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75];

/// How many gates a second each voice of [`gate_shaper_burst`] gets: the
/// fewest rising edges of any of the voices that a Voice Split shows.
fn gate_shaper_edges(rate: f32) -> f64 {
    let frames = rate as usize / BLOCK * BLOCK;
    let mut fewest = f64::INFINITY;
    for voice in voice::SPLIT.output_keys().take(8) {
        let mut parts = create_engine(
            kudelma_modules::registry(),
            EngineConfig {
                output_safety: OutputSafety::Off,
                ..EngineConfig::with_sample_rate(rate)
            },
        );
        let c = &mut parts.controller;
        let note = c.add_module(&midi::NOTE_IN).unwrap();
        c.set(note, param!(midi::NOTE_IN, "voices"), 16.0).unwrap();
        let edges = c.add_module(&phase::PHASE).unwrap();
        c.set(edges, param!(phase::PHASE, "octave"), 10.0).unwrap();
        c.connect_ports(
            note,
            output!(midi::NOTE_IN, "pitch"),
            edges,
            input!(phase::PHASE, "pitch"),
        )
        .unwrap();
        let split = c.add_module(&voice::SPLIT).unwrap();
        c.connect_ports(edges, output!(phase::PHASE, "phase"), split, input!(voice::SPLIT, "in"))
            .unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.connect_ports(split, voice, out, input!(io::AUDIO_OUT, "in")).unwrap();
        c.commit().unwrap();
        hold(&mut parts, &BURST_NOTES);
        let (mut left, mut right) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
        // The output fades in first.
        for _ in 0..20 {
            parts.engine.process(&mut left, &mut right);
        }
        let (mut rises, mut was_high) = (0, false);
        for _ in 0..frames / BLOCK {
            parts.engine.process(&mut left, &mut right);
            for &sample in &left {
                let high = sample > 0.5;
                rises += usize::from(high && !was_high);
                was_high = high;
            }
        }
        fewest = fewest.min(rises as f64 * f64::from(rate) / frames as f64);
    }
    fewest
}

/// The worst load for a Gate Shaper: 16 voices, each with about 23,500 gates a
/// second (the fastest phase there is, read as a gate), in From input mode. With
/// one delay for every gate, each goes after the rest. With a random delay, each
/// goes among the 500 or so that wait. With a falling delay, each goes before a
/// full queue. Every callback of one second.
///
/// All 16 voices play a held note, because an idle voice has a low pitch, and
/// the octave takes every note past the fastest phase.
fn gate_shaper_burst() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !runs("gate-shaper-burst", &args) {
        return;
    }
    const RATE: f32 = 48_000.0;
    let rate = gate_shaper_edges(RATE);
    assert!((23_400.0..23_600.0).contains(&rate), "{rate} gates per second");
    // The module that moves the delay, with a parameter of it and the depth.
    // The delay is on the time mapping, so a depth is a share of its
    // logarithmic travel: noise at 0.1 moves 20 ms between about 9 and 43 ms,
    // and the ramp at 0.5 from the top moves 2 s down to about 45 ms.
    let cases = [
        ("one delay", 0.02, None),
        ("random delay", 0.02, Some((output!(osc::NOISE, "out"), None, 0.1))),
        (
            "falling delay",
            2.0,
            Some((output!(lfo::LFO, "out"), Some((param!(lfo::LFO, "shape"), 3.0)), 0.5)),
        ),
    ];
    for (name, delay, source) in cases {
        let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(RATE));
        let c = &mut parts.controller;
        let note = c.add_module(&midi::NOTE_IN).unwrap();
        c.set(note, param!(midi::NOTE_IN, "voices"), 16.0).unwrap();
        let edges = c.add_module(&phase::PHASE).unwrap();
        c.set(edges, param!(phase::PHASE, "octave"), 10.0).unwrap();
        c.connect_ports(
            note,
            output!(midi::NOTE_IN, "pitch"),
            edges,
            input!(phase::PHASE, "pitch"),
        )
        .unwrap();
        let shaper = c.add_module(&gate::SHAPER).unwrap();
        c.connect_ports(
            edges,
            output!(phase::PHASE, "phase"),
            shaper,
            input!(gate::SHAPER, "gate"),
        )
        .unwrap();
        c.set(shaper, param!(gate::SHAPER, "length_mode"), 2.0).unwrap();
        c.set(shaper, param!(gate::SHAPER, "delay"), delay).unwrap();
        if let Some((source_out, param, depth)) = source {
            let source = c.add_module(source_out.descriptor()).unwrap();
            if let Some((param, value)) = param {
                c.set(source, param, value).unwrap();
            }
            c.assign(source, source_out, shaper, param!(gate::SHAPER, "delay"), depth)
                .unwrap();
        }
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.connect_ports(shaper, output!(gate::SHAPER, "gate"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        let shaped = c.output(shaper, output!(gate::SHAPER, "gate")).unwrap();
        let report = c.commit().unwrap();
        assert_eq!(report.width(shaped).voices, 16, "every voice has a shaper");
        hold(&mut parts, &BURST_NOTES);
        let (mut left, mut right) = ([0.0; BLOCK], [0.0; BLOCK]);
        let mut times = Vec::new();
        for _ in 0..RATE as usize / BLOCK {
            let started = Instant::now();
            parts.engine.process(&mut left, &mut right);
            times.push(started.elapsed().as_secs_f64() * 1e6);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "gate-shaper-burst, {name}: 16 voices, {} callbacks at {RATE} Hz, {BLOCK} frames: median {:.1} µs, max {:.1} µs of {:.1} µs",
            times.len(),
            times[times.len() / 2],
            times[times.len() - 1],
            BLOCK as f64 * 1e6 / f64::from(RATE),
        );
    }
}

/// Run the criterion groups and the measurements that report callback budgets.
fn main() {
    if fixed_blocks() {
        return;
    }
    benches();
    polysynth_share();
    polysynth_large_share();
    delay_widening();
    reverb_changing_worst();
    gate_shaper_burst();
    Criterion::default().configure_from_args().final_summary();
}
