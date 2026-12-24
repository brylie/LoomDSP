//! Voice values (`docs/design/telemetry.md`, Voice values): one display
//! value from each voice of a watched module reaches the reader in voice
//! order, with the true count, only while a face watches, never changing
//! the sound, and never allocating on the audio thread.
//!
//! A binary of its own, because it installs a global allocator.

#[cfg(debug_assertions)]
use assert_no_alloc::AllocDisabler;
use assert_no_alloc::assert_no_alloc;
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, EngineConfig, EngineParts, MAX_VOICE_VALUES, Module,
    ModuleDescriptor, ModuleId, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProbeKind,
    ProcessContext, Registry, SignalType, create_engine,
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

/// A display value of `kind`.
const fn display(name: &'static str, kind: DisplayKind) -> DisplaySpec {
    DisplaySpec {
        name,
        label: name,
        description: "A test value.",
        kind,
        range: DisplayRange::UNIT,
        text: None,
    }
}

/// `test.voicer`: passes its input on plus its count of frames, and
/// publishes which voice it is (one-based) for each voice, and its count.
static VOICER: ModuleDescriptor = ModuleDescriptor {
    id: "test.voicer",
    version: 1,
    name: "Voicer",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Says which voice it is.",
    inputs: &[port("in", Channels::PerChannel)],
    outputs: &[port("out", Channels::PerChannel)],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Voicer { voice: 0.0, count: 0 })),
    panel: Panel::new(3, 2, &[]),
    displays: &[
        display("count", DisplayKind::Level),
        display("voice", DisplayKind::Voices),
    ],
    data: &[],
    roles: &[],
};

/// The voicer's state.
struct Voicer {
    /// Its voice, one-based, from its last block.
    voice: f32,
    /// Frames run.
    count: u32,
}

impl Module for Voicer {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([input], [out]) = io.split::<1, 1>();
        self.voice = ctx.voice() as f32;
        for (out, &input) in out.iter_mut().zip(input.iter()) {
            self.count += 1;
            *out = input + self.count as f32 * 0.001 + self.voice;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.count as f32;
        values[1] = self.voice;
    }
}

/// `test.voices`: a bundle of `voices` voices of 0, to make the voicer
/// polyphonic.
static VOICES: ModuleDescriptor = ModuleDescriptor {
    id: "test.voices",
    name: "Voices",
    description: "Voices of 0.",
    inputs: &[],
    outputs: &[port("out", Channels::Voices)],
    params: &[ParamSpec {
        name: "voices",
        label: "Voices",
        description: "How many voices.",
        min: 1.0,
        max: 16.0,
        default: 4.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .shapes_graph()],
    role: ModuleRole::Dsp(|_| Box::new(Silent)),
    displays: &[],
    ..VOICER
};

/// Writes nothing: every voice reads 0.
struct Silent;

impl Module for Silent {
    fn process(&mut self, _: &ProcessContext<'_>, _: &mut PortIo<'_>) {}
}

/// `test.sum`: sums every voice of its input into one output, so a scope
/// hears every voice of the voicer, not only voice 1.
static SUM: ModuleDescriptor = ModuleDescriptor {
    id: "test.sum",
    name: "Sum",
    description: "Sums its voices.",
    inputs: &[port("in", Channels::Voices)],
    outputs: &[port("out", Channels::PerChannel)],
    role: ModuleRole::Dsp(|_| Box::new(Sum)),
    displays: &[],
    ..VOICER
};

/// Sums the voices of its input.
struct Sum;

impl Module for Sum {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let voices = io.input_width(0).voices;
        let mut sums = [0.0_f32; 512];
        for voice in 0..voices {
            for (sum, &x) in sums.iter_mut().zip(io.voice_input(0, voice, 0)) {
                *sum += x;
            }
        }
        let ([], [out]) = io.split::<0, 1>();
        out.copy_from_slice(&sums[..out.len()]);
    }
}

/// An engine with the voicer, the bundle, and the sum.
fn engine() -> EngineParts {
    let mut registry = Registry::new();
    registry.register(&VOICER).unwrap();
    registry.register(&VOICES).unwrap();
    registry.register(&SUM).unwrap();
    create_engine(Arc::new(registry), EngineConfig::with_sample_rate(48_000.0))
}

/// A voicer fed `voices` voices: the bundle's and the voicer's IDs.
fn polyphonic(parts: &mut EngineParts, voices: f32) -> (ModuleId, ModuleId) {
    let c = &mut parts.controller;
    let bundle = c.add_module(&VOICES).unwrap();
    c.set_param(bundle, 0, voices).unwrap();
    let voicer = c.add_module(&VOICER).unwrap();
    c.connect_ports(
        bundle,
        kudelma_core::output!(VOICES, "out"),
        voicer,
        kudelma_core::input!(VOICER, "in"),
    )
    .unwrap();
    (bundle, voicer)
}

/// Runs a few buffers.
fn play(parts: &mut EngineParts) {
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    for _ in 0..4 {
        parts.engine.process(&mut left, &mut right);
    }
}

/// The voice values of `module` and its count.
fn read(parts: &EngineParts, module: ModuleId) -> ([f32; MAX_VOICE_VALUES], usize) {
    let source = parts.controller.voice_source(module).unwrap();
    let mut values = [0.0; MAX_VOICE_VALUES];
    let count = parts.controller.display_reader().voices(source, &mut values);
    (values, count)
}

/// Each voice's value reaches its cell, in voice order, for every width up
/// to 16 (telemetry.md, Voice values, rules 2 to 5).
#[test]
fn each_voice_reaches_its_cell_in_order() {
    for voices in [1usize, 4, 16] {
        let mut parts = engine();
        let (_, voicer) = polyphonic(&mut parts, voices as f32);
        parts.controller.watch_voices(voicer, true).unwrap();
        parts.controller.commit().unwrap();
        play(&mut parts);
        let (values, count) = read(&parts, voicer);
        assert_eq!(count, voices);
        let want: Vec<f32> = (1..=voices).map(|v| v as f32).collect();
        assert_eq!(&values[..voices], &want[..], "{voices} voices");
    }
}

/// A module no face watches publishes no voice values, and its count reads
/// 0: the cost is only for what is on screen (rule 2).
#[test]
fn an_unwatched_module_publishes_nothing() {
    let mut parts = engine();
    let (_, voicer) = polyphonic(&mut parts, 4.0);
    parts.controller.commit().unwrap();
    play(&mut parts);
    assert_eq!(read(&parts, voicer), ([0.0; MAX_VOICE_VALUES], 0));
}

/// Unwatching sets the count to 0 at the swap, so a stale count never
/// reads (rule 7).
#[test]
fn unwatching_clears_the_count() {
    let mut parts = engine();
    let (_, voicer) = polyphonic(&mut parts, 4.0);
    parts.controller.watch_voices(voicer, true).unwrap();
    parts.controller.commit().unwrap();
    play(&mut parts);
    assert_eq!(read(&parts, voicer).1, 4);
    parts.controller.watch_voices(voicer, false).unwrap();
    parts.controller.commit().unwrap();
    play(&mut parts);
    assert_eq!(read(&parts, voicer).1, 0);
}

/// A narrower width lowers the count at once (rule 7).
#[test]
fn a_narrower_width_lowers_the_count() {
    let mut parts = engine();
    let (bundle, voicer) = polyphonic(&mut parts, 8.0);
    parts.controller.watch_voices(voicer, true).unwrap();
    parts.controller.commit().unwrap();
    play(&mut parts);
    assert_eq!(read(&parts, voicer).1, 8);
    parts.controller.set_param(bundle, 0, 3.0).unwrap();
    parts.controller.commit().unwrap();
    play(&mut parts);
    let (values, count) = read(&parts, voicer);
    assert_eq!(count, 3);
    assert_eq!(&values[..3], &[1.0, 2.0, 3.0]);
}

/// A module with no display value for each voice is refused, and a removed
/// module takes its watch with it.
#[test]
fn only_a_module_with_voice_values_is_watched() {
    let mut parts = engine();
    let (bundle, voicer) = polyphonic(&mut parts, 4.0);
    assert!(parts.controller.watch_voices(bundle, true).is_err());
    assert!(parts.controller.voice_source(bundle).is_none());
    parts.controller.watch_voices(voicer, true).unwrap();
    parts.controller.remove_module(voicer).unwrap();
    parts.controller.commit().unwrap();
    play(&mut parts);
    assert!(parts.controller.voice_source(voicer).is_none());
}

/// Voice 1's value is its display value, and reading voices takes no
/// trigger from it: the plain display reads the same (rule 5).
#[test]
fn voice_one_is_the_display_value() {
    let mut parts = engine();
    let (_, voicer) = polyphonic(&mut parts, 4.0);
    parts.controller.watch_voices(voicer, true).unwrap();
    parts.controller.commit().unwrap();
    play(&mut parts);
    let source = parts.controller.display_source(voicer, 1).unwrap();
    assert_eq!(
        parts.controller.display_reader().read(source),
        read(&parts, voicer).0[0]
    );
}

/// Voice values only read: the sound of every voice is bit-identical with a
/// watch and without, and with a watch turned on and off while it plays
/// (rule 6). The scope hears the sum of all four voices, so a voice copy
/// that `displays` changed would show.
#[test]
fn a_watch_never_changes_the_sound() {
    let render = |watched: bool| {
        let mut parts = engine();
        let (_, voicer) = polyphonic(&mut parts, 4.0);
        let sum = parts.controller.add_module(&SUM).unwrap();
        parts
            .controller
            .connect_ports(
                voicer,
                kudelma_core::output!(VOICER, "out"),
                sum,
                kudelma_core::input!(SUM, "in"),
            )
            .unwrap();
        let out = kudelma_core::OutputRef { module: sum, port: 0 };
        let scope = parts.controller.add_probe(out, ProbeKind::Scope).unwrap();
        parts.controller.commit().unwrap();
        let (mut left, mut right) = (vec![0.0; 77], vec![0.0; 77]);
        let mut samples = Vec::new();
        for block in 0..40 {
            // On for blocks 10 to 29, so a watch that starts and stops
            // while it plays is checked too.
            if watched && (block == 10 || block == 30) {
                parts.controller.watch_voices(voicer, block == 10).unwrap();
                parts.controller.commit().unwrap();
            }
            parts.engine.process(&mut left, &mut right);
            for chunk in parts.telemetry.scope() {
                assert_eq!(chunk.probe, scope);
                samples.extend(chunk.samples().iter().copied());
            }
        }
        samples
    };
    let plain = render(false);
    assert_eq!(plain.len(), 40 * 77);
    // Four voices of 1 to 4 plus their counts: never silent.
    assert!(plain.iter().all(|&s| s > 10.0), "{:?}", &plain[..4]);
    let watched = render(true);
    let bits = |v: &[f32]| v.iter().map(|s| s.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&watched), bits(&plain));
}

/// Watching, reading, and unwatching never allocate on the audio thread,
/// while widths and modules change.
#[test]
fn voice_values_never_allocate_on_the_audio_thread() {
    let mut parts = engine();
    let (mut left, mut right) = (vec![0.0; 512], vec![0.0; 512]);
    let mut voicers = Vec::new();
    for i in 0..120usize {
        // Control thread: allocation allowed here.
        if i % 4 == 0 {
            let (bundle, voicer) = polyphonic(&mut parts, (1 + i % 16) as f32);
            parts.controller.watch_voices(voicer, i % 8 == 0).unwrap();
            voicers.push((bundle, voicer));
        }
        if i % 7 == 0
            && voicers.len() > 2
            && let Some((bundle, voicer)) = voicers.pop()
        {
            parts.controller.remove_module(voicer).unwrap();
            parts.controller.remove_module(bundle).unwrap();
        }
        if let Some(&(bundle, voicer)) = voicers.first() {
            parts.controller.set_param(bundle, 0, (1 + i % 16) as f32).unwrap();
            parts.controller.watch_voices(voicer, i % 3 != 0).unwrap();
        }
        parts.controller.commit().unwrap();
        let frames = [1, 63, 64, 65, 512][i % 5];

        // Audio thread: no allocation allowed.
        assert_no_alloc(|| {
            parts.engine.process(&mut left[..frames], &mut right[..frames]);
        });
        for &(_, voicer) in &voicers {
            let _ = read(&parts, voicer);
        }
    }
}

/// A voice's own source reads its cell, and the count's place reads the
/// count, so the light thread reads each voice as one light; a voice past
/// the count reads 0 (telemetry.md, Voice values, rule 9).
#[test]
fn a_voice_source_reads_one_cell() {
    let mut parts = engine();
    let (_, voicer) = polyphonic(&mut parts, 3.0);
    parts.controller.watch_voices(voicer, true).unwrap();
    parts.controller.commit().unwrap();
    play(&mut parts);
    assert_eq!(parts.controller.watched_voices().collect::<Vec<_>>(), vec![voicer]);
    let source = parts.controller.display_source(voicer, 1).unwrap();
    let reader = parts.controller.display_reader();
    let read = |voice: usize| reader.read(source.voice(voice).unwrap());
    assert_eq!([read(0), read(1), read(2), read(3)], [1.0, 2.0, 3.0, 0.0]);
    assert_eq!(read(MAX_VOICE_VALUES), 3.0);
    assert!(source.voice(MAX_VOICE_VALUES + 1).is_none());
    let level = parts.controller.display_source(voicer, 0).unwrap();
    assert!(level.voice(0).is_none(), "only a Voices value reads by voice");
}
