//! Fixed-width outputs (`docs/design/polyphony.md`, rules 3 to 5, 8, 11,
//! and 12): a module with a `FixedVoices(n)` output runs as one, reads a
//! bundle into a `Downmix` input from its first voice, and gives `n` voices
//! whatever reaches it, so the modules after it run `n` copies. None of this
//! allocates on the audio thread.
//!
//! A binary of its own, because it installs a global allocator.

#[cfg(debug_assertions)]
use assert_no_alloc::AllocDisabler;
use assert_no_alloc::assert_no_alloc;
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, EngineConfig, EngineParts, Module, ModuleDescriptor, ModuleId,
    ModuleRole, OutputRef, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, Registry,
    SignalType, Width, create_engine, input, output,
};
use std::sync::Arc;

// `AllocDisabler` exists only in debug builds; in release the check is a no-op.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// A port for the test descriptors.
const fn port(name: &'static str, channels: Channels) -> PortSpec {
    PortSpec {
        name,
        label: name,
        signal: SignalType::Modulation,
        description: "A test port.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels,
    }
}

/// A level display value.
const fn display(name: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label: name,
        description: "A test value.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }
}

/// `test.numbered`: a bundle of `voices` voices, where voice `v` (one-based)
/// carries the number `v`, so a reader can tell which voice it got.
static NUMBERED: ModuleDescriptor = ModuleDescriptor {
    id: "test.numbered",
    version: 1,
    name: "Numbered",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Voice v carries v.",
    inputs: &[],
    outputs: &[port("out", Channels::Voices)],
    params: &[ParamSpec {
        name: "voices",
        label: "Voices",
        description: "How many voices.",
        min: 1.0,
        max: 16.0,
        default: 8.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .shapes_graph()],
    role: ModuleRole::Dsp(|_| Box::new(Numbered)),
    panel: Panel::new(3, 2, &[]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Writes each voice's number into it.
struct Numbered;

impl Module for Numbered {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        for voice in 0..io.output_width(0).voices {
            io.voice_output(0, voice, 0).fill((voice + 1) as f32);
        }
    }
}

/// `test.four`: four voices from one value, as Chord makes four pitches
/// from one root. Voice `v` (zero-based) is the root plus 100 × `v`. It
/// shows the root it read and how many copies of it run.
static FOUR: ModuleDescriptor = ModuleDescriptor {
    id: "test.four",
    name: "Four",
    description: "Four voices from one root.",
    inputs: &[port("root", Channels::Downmix)],
    outputs: &[port("out", Channels::FixedVoices(4))],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Four { root: 0.0, copies: 0.0 })),
    displays: &[display("root"), display("copies")],
    ..NUMBERED
};

/// The four-voice module's state.
struct Four {
    /// The root read on the last frame.
    root: f32,
    /// The voice count it was run with.
    copies: f32,
}

impl Module for Four {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        self.copies = ctx.voice_count() as f32;
        let frames = io.input(0).len();
        let mut root = [0.0_f32; 512];
        root[..frames].copy_from_slice(io.input(0));
        self.root = root[..frames].last().copied().unwrap_or(0.0);
        for voice in 0..io.output_width(0).voices {
            for (out, &root) in io.voice_output(0, voice, 0).iter_mut().zip(&root[..frames]) {
                *out = root + 100.0 * voice as f32;
            }
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.root;
        values[1] = self.copies;
    }
}

/// `test.pass`: an ordinary module, copied once per voice of its input.
static PASS: ModuleDescriptor = ModuleDescriptor {
    id: "test.pass",
    name: "Pass",
    description: "Passes its input on.",
    inputs: &[port("in", Channels::PerChannel)],
    outputs: &[port("out", Channels::PerChannel)],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Pass)),
    displays: &[],
    ..NUMBERED
};

/// Copies its input to its output.
struct Pass;

impl Module for Pass {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([input], [out]) = io.split::<1, 1>();
        out.copy_from_slice(input);
    }
}

/// `test.sum`: reads every voice of its input and shows how many there are
/// and their sum on the last frame.
static SUM: ModuleDescriptor = ModuleDescriptor {
    id: "test.sum",
    name: "Sum",
    description: "Sums its voices.",
    inputs: &[port("in", Channels::Voices)],
    outputs: &[],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Sum { width: 0.0, sum: 0.0 })),
    displays: &[display("width"), display("sum")],
    ..NUMBERED
};

/// The sum's state.
struct Sum {
    /// The voices of its input.
    width: f32,
    /// Their sum on the last frame.
    sum: f32,
}

impl Module for Sum {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let voices = io.input_width(0).voices;
        self.width = voices as f32;
        self.sum = (0..voices)
            .map(|voice| io.voice_input(0, voice, 0).last().copied().unwrap_or(0.0))
            .sum();
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.width;
        values[1] = self.sum;
    }
}

/// An engine with the four test modules.
fn engine() -> EngineParts {
    let mut registry = Registry::new();
    for descriptor in [&NUMBERED, &FOUR, &PASS, &SUM] {
        registry.register(descriptor).unwrap();
    }
    create_engine(Arc::new(registry), EngineConfig::with_sample_rate(48_000.0))
}

/// The patch: 8 numbered voices into Four's root, then Pass, then Sum.
struct Patch {
    /// The numbered bundle.
    numbered: ModuleId,
    /// The fixed-width module.
    four: ModuleId,
    /// The ordinary module after it.
    pass: ModuleId,
    /// The reader of every voice.
    sum: ModuleId,
}

/// Builds the patch and commits it.
fn patch(parts: &mut EngineParts) -> Patch {
    let c = &mut parts.controller;
    let numbered = c.add_module(&NUMBERED).unwrap();
    let four = c.add_module(&FOUR).unwrap();
    let pass = c.add_module(&PASS).unwrap();
    let sum = c.add_module(&SUM).unwrap();
    c.connect_ports(numbered, output!(NUMBERED, "out"), four, input!(FOUR, "root"))
        .unwrap();
    c.connect_ports(four, output!(FOUR, "out"), pass, input!(PASS, "in"))
        .unwrap();
    c.connect_ports(pass, output!(PASS, "out"), sum, input!(SUM, "in"))
        .unwrap();
    c.commit().unwrap();
    Patch {
        numbered,
        four,
        pass,
        sum,
    }
}

/// Display value `index` of `module`.
fn shown(parts: &EngineParts, module: ModuleId, index: usize) -> f32 {
    let source = parts.controller.display_source(module, index).unwrap();
    parts.controller.display_reader().read(source)
}

/// Runs a few buffers, with no allocation.
fn play(parts: &mut EngineParts) {
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    for frames in [1, 77, 128, 512] {
        // Audio thread: no allocation allowed.
        assert_no_alloc(|| {
            parts.engine.process(&mut left[..frames], &mut right[..frames]);
        });
    }
}

/// An 8-voice bundle into Four's `Downmix` root: Four runs as one, reads
/// voice 1 only, and its output is 4 voices wide, so Pass runs 4 copies
/// and Sum reads 1 + 101 + 201 + 301 (rules 3 to 5). Had the engine read
/// voice 2, the root would be 2 and the sum 608.
#[test]
fn a_fixed_width_runs_as_one_and_reads_the_first_voice() {
    let mut parts = engine();
    let p = patch(&mut parts);
    let widths = &parts.controller.last_report().widths;
    let width = |module| widths[&OutputRef { module, port: 0 }];
    assert_eq!(width(p.numbered), Width { voices: 8, sides: 1 });
    assert_eq!(width(p.four), Width { voices: 4, sides: 1 });
    assert_eq!(width(p.pass), Width { voices: 4, sides: 1 });
    play(&mut parts);
    assert_eq!(shown(&parts, p.four, 1), 1.0, "Four runs as one copy");
    assert_eq!(shown(&parts, p.four, 0), 1.0, "Four reads voice 1");
    assert_eq!(shown(&parts, p.sum, 0), 4.0);
    assert_eq!(shown(&parts, p.sum, 1), 604.0);
}

/// The width is fixed: a narrower bundle, or none, into the root leaves
/// four voices (rule 5).
#[test]
fn the_width_does_not_follow_the_input() {
    let mut parts = engine();
    let p = patch(&mut parts);
    parts.controller.set_param(p.numbered, 0, 2.0).unwrap();
    parts.controller.commit().unwrap();
    let four = OutputRef {
        module: p.four,
        port: 0,
    };
    assert_eq!(parts.controller.last_report().widths[&four].voices, 4);
    parts.controller.remove_module(p.numbered).unwrap();
    parts.controller.commit().unwrap();
    assert_eq!(parts.controller.last_report().widths[&four].voices, 4);
    play(&mut parts);
    assert_eq!(shown(&parts, p.sum, 0), 4.0);
    assert_eq!(shown(&parts, p.sum, 1), 600.0, "an unplugged root reads 0");
}

/// A patch with no source and no fixed width wider than one voice keeps
/// every output mono and copies nothing (rule 11).
#[test]
fn a_patch_without_one_stays_mono() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let pass = c.add_module(&PASS).unwrap();
    let sum = c.add_module(&SUM).unwrap();
    c.connect_ports(pass, output!(PASS, "out"), sum, input!(SUM, "in"))
        .unwrap();
    let report = c.commit().unwrap();
    assert!(report.widths.values().all(|width| *width == Width::MONO));
    assert!(report.per_channel.is_empty());
    play(&mut parts);
    assert_eq!(shown(&parts, sum, 0), 1.0);
}
