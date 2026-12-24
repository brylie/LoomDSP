//! State probes (`docs/design/telemetry.md`, State probes): a module's own
//! points reach the telemetry in order at any block size and in a feedback
//! loop, from its first voice, with lost points counted, never changing the
//! sound, and never allocating on the audio thread.
//!
//! A binary of its own, because it installs a global allocator.

#[cfg(debug_assertions)]
use assert_no_alloc::AllocDisabler;
use assert_no_alloc::assert_no_alloc;
use kudelma_core::{
    Channels, EngineConfig, EngineParts, Module, ModuleDescriptor, ModuleId, ModuleRole, PairChunk, PairKind, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProbeKind, ProcessContext, Registry, SignalType, StateRing,
    StateSink, Widget, create_engine,
};
use std::sync::Arc;
use std::sync::atomic::Ordering;

// `AllocDisabler` exists only in debug builds; in release the check is a no-op.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// The walker's ring: room for 1,024 points, a full block at the largest
/// block these tests use but one.
const RING: usize = 1024;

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

/// `test.walker`: counts its frames, outputs its input plus a thousandth of
/// the count, and makes one state point per frame: the count across, and
/// which copy it is up (100 times its voice count, plus 10 times its side,
/// plus its one-based voice).
static WALKER: ModuleDescriptor = ModuleDescriptor {
    id: "test.walker",
    version: 1,
    name: "Walker",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Makes one state point per frame.",
    inputs: &[port("in", Channels::PerChannel)],
    outputs: &[port("out", Channels::PerChannel)],
    params: &[],
    role: ModuleRole::Dsp(|_| {
        Box::new(Walker {
            count: 0,
            ring: StateRing::new(),
        })
    }),
    panel: Panel::new(6, 7, &[Widget::xy_state(0, 0)]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The walker's state.
struct Walker {
    /// Frames run.
    count: u32,
    /// Points not yet given to a state probe.
    ring: StateRing<RING>,
}

impl Module for Walker {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([input], [out]) = io.split::<1, 1>();
        let who = (100 * ctx.voice_count() + 10 * ctx.channel() + ctx.voice()) as f32;
        for (out, &input) in out.iter_mut().zip(input.iter()) {
            self.count += 1;
            *out = input + self.count as f32 * 0.001;
            self.ring.push([self.count as f32, who]);
        }
    }

    fn state_points(&mut self, sink: &mut StateSink<'_>) {
        self.ring.drain_into(sink);
    }
}

/// `test.voices`: a bundle of 4 voices of 0, to make the walker polyphonic.
static VOICES: ModuleDescriptor = ModuleDescriptor {
    id: "test.voices",
    name: "Voices",
    description: "Four voices of 0.",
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
    panel: Panel::new(3, 2, &[]),
    ..WALKER
};

/// Writes nothing: every voice reads 0.
struct Silent;

impl Module for Silent {
    fn process(&mut self, _: &ProcessContext<'_>, _: &mut PortIo<'_>) {}
}

/// An engine with the walker and the bundle, at this largest block.
fn engine(max_block: usize) -> EngineParts {
    let mut registry = Registry::new();
    registry.register(&WALKER).unwrap();
    registry.register(&VOICES).unwrap();
    let config = EngineConfig {
        max_block,
        scope_capacity: 16_384,
        pair_capacity: 4096,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    create_engine(Arc::new(registry), config)
}

/// Plays `frames` frames in buffers of `block`, and gives every pair chunk
/// that arrived, in order.
fn play(parts: &mut EngineParts, frames: usize, block: usize) -> Vec<PairChunk> {
    let (mut left, mut right) = (vec![0.0; block], vec![0.0; block]);
    let mut chunks = Vec::new();
    let mut done = 0;
    while done < frames {
        let n = block.min(frames - done);
        parts.engine.process(&mut left[..n], &mut right[..n]);
        chunks.extend(parts.telemetry.pairs());
        done += n;
    }
    chunks
}

/// The points of a state probe's chunks, after checking that their numbers
/// run on with no gap from 0.
fn points_in_order(chunks: &[PairChunk]) -> Vec<[f32; 2]> {
    let mut next = 0;
    let mut points = Vec::new();
    for chunk in chunks {
        let PairKind::State { first } = chunk.kind else {
            panic!("a state probe sends state chunks");
        };
        assert_eq!(first, next, "no gap");
        next += u64::from(chunk.len);
        points.extend(chunk.pairs());
    }
    points
}

/// Every point arrives once, in order, with its number, whatever the block
/// size, so a reader sees no gap that is not one.
#[test]
fn points_arrive_in_order_at_any_block_size() {
    for block in [1, 77, 512] {
        let mut parts = engine(512);
        let walker = parts.controller.add_module(&WALKER).unwrap();
        parts.controller.add_state_probe(walker).unwrap();
        parts.controller.commit().unwrap();
        let points = points_in_order(&play(&mut parts, 2048, block));
        let counts: Vec<f32> = points.iter().map(|p| p[0]).collect();
        assert_eq!(
            counts,
            (1..=2048).map(|n| n as f32).collect::<Vec<_>>(),
            "block {block}"
        );
        assert_eq!(parts.controller.stats().dropped_pairs.load(Ordering::Relaxed), 0);
    }
}

/// In a feedback loop the module runs one frame at a time, and every point
/// still arrives, in order.
#[test]
fn a_module_in_a_feedback_loop_sends_every_point() {
    let mut parts = engine(512);
    let c = &mut parts.controller;
    let walker = c.add_module(&WALKER).unwrap();
    c.connect_ports(
        walker,
        kudelma_core::output!(WALKER, "out"),
        walker,
        kudelma_core::input!(WALKER, "in"),
    )
    .unwrap();
    c.add_state_probe(walker).unwrap();
    c.commit().unwrap();
    let points = points_in_order(&play(&mut parts, 1024, 256));
    assert_eq!(points.len(), 1024);
    assert_eq!(points[1023][0], 1024.0);
}

/// A polyphonic module's state comes from its first voice (voice 1, the
/// original instance) and left side, as its display values do (polyphony.md:
/// displays show voice 1).
#[test]
fn the_points_come_from_the_first_voice() {
    let mut parts = engine(512);
    let c = &mut parts.controller;
    let voices = c.add_module(&VOICES).unwrap();
    let walker = c.add_module(&WALKER).unwrap();
    c.connect_ports(
        voices,
        kudelma_core::output!(VOICES, "out"),
        walker,
        kudelma_core::input!(WALKER, "in"),
    )
    .unwrap();
    c.add_state_probe(walker).unwrap();
    c.commit().unwrap();
    let points = points_in_order(&play(&mut parts, 512, 128));
    assert_eq!(points.len(), 512, "one voice's points, not four");
    // 4 voices, side 0, voice 1: the walker runs as four copies, and the
    // probe reads the original.
    assert!(points.iter().all(|p| p[1] == 401.0), "{:?}", &points[..4]);
}

/// A block with more points than the module's ring holds loses the oldest:
/// the numbers jump over them, so a reader sees the gap, and the engine
/// counts it as a drop.
#[test]
fn points_past_the_ring_are_lost_and_counted() {
    let mut parts = engine(2048);
    let walker = parts.controller.add_module(&WALKER).unwrap();
    parts.controller.add_state_probe(walker).unwrap();
    parts.controller.commit().unwrap();
    let chunks = play(&mut parts, 2048, 2048);
    let PairKind::State { first } = chunks[0].kind else {
        panic!("a state chunk");
    };
    assert_eq!(first, (2048 - RING) as u64, "the oldest points are skipped");
    assert_eq!(chunks[0].pairs().next().unwrap()[0], (2048 - RING + 1) as f32);
    assert!(parts.controller.stats().dropped_pairs.load(Ordering::Relaxed) > 0);
    // The next block carries on from there with no gap.
    let next = play(&mut parts, 64, 64);
    let PairKind::State { first } = next[0].kind else {
        panic!("a state chunk");
    };
    assert_eq!(first, 2048);
}

/// A full queue drops whole chunks and counts them, and the points' numbers
/// show the gap.
#[test]
fn a_full_queue_drops_state_chunks_and_counts_them() {
    let mut registry = Registry::new();
    registry.register(&WALKER).unwrap();
    let config = EngineConfig {
        max_block: 512,
        pair_capacity: 4,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = create_engine(Arc::new(registry), config);
    let walker = parts.controller.add_module(&WALKER).unwrap();
    parts.controller.add_state_probe(walker).unwrap();
    parts.controller.commit().unwrap();
    let (mut left, mut right) = (vec![0.0; 512], vec![0.0; 512]);
    parts.engine.process(&mut left, &mut right);
    assert!(parts.controller.stats().dropped_pairs.load(Ordering::Relaxed) > 0);
    assert_eq!(parts.telemetry.pairs().count(), 4);
    parts.engine.process(&mut left, &mut right);
    let PairKind::State { first } = parts.telemetry.pairs().next().unwrap().kind else {
        panic!("a state chunk");
    };
    assert_eq!(first, 512, "the dropped points are still numbered");
}

/// Reading the state only drains the module's ring: the module plays the
/// same, bit for bit, with a state probe and without one.
#[test]
fn a_state_probe_reads_and_never_changes_the_sound() {
    let render = |probed: bool| {
        let mut parts = engine(512);
        let walker = parts.controller.add_module(&WALKER).unwrap();
        let out = kudelma_core::OutputRef {
            module: walker,
            port: 0,
        };
        let scope = parts.controller.add_probe(out, ProbeKind::Scope).unwrap();
        if probed {
            parts.controller.add_state_probe(walker).unwrap();
        }
        parts.controller.commit().unwrap();
        let (mut left, mut right) = (vec![0.0; 77], vec![0.0; 77]);
        let mut samples = Vec::new();
        for _ in 0..40 {
            parts.engine.process(&mut left, &mut right);
            for chunk in parts.telemetry.scope() {
                assert_eq!(chunk.probe, scope);
                samples.extend_from_slice(chunk.samples());
            }
            let _ = parts.telemetry.pairs().count();
        }
        samples
    };
    let plain = render(false);
    assert_eq!(plain.len(), 40 * 77);
    assert_eq!(render(true), plain);
}

/// A state probe keeps counting across a schedule swap, so an edit elsewhere
/// in the patch shows no gap.
#[test]
fn the_count_carries_over_a_swap() {
    let mut parts = engine(512);
    let walker = parts.controller.add_module(&WALKER).unwrap();
    parts.controller.add_state_probe(walker).unwrap();
    parts.controller.commit().unwrap();
    let mut chunks = play(&mut parts, 256, 128);
    parts.controller.add_module(&WALKER).unwrap();
    parts.controller.commit().unwrap();
    chunks.extend(play(&mut parts, 256, 128));
    assert_eq!(points_in_order(&chunks).len(), 512);
}

/// Removing the module removes its state probe.
#[test]
fn a_state_probe_goes_with_its_module() {
    let mut parts = engine(512);
    let walker = parts.controller.add_module(&WALKER).unwrap();
    let probe = parts.controller.add_state_probe(walker).unwrap();
    assert!(parts.controller.has_probe_pair(probe));
    parts.controller.remove_module(walker).unwrap();
    assert!(!parts.controller.has_probe_pair(probe));
    assert!(parts.controller.add_state_probe(ModuleId(99)).is_err());
}

/// Adding, reading, and removing state probes never allocates on the audio
/// thread, with the queue drained and full.
#[test]
fn state_probes_never_allocate_on_the_audio_thread() {
    let mut parts = engine(1024);
    let (mut left, mut right) = (vec![0.0; 1024], vec![0.0; 1024]);
    let mut walkers = Vec::new();
    for i in 0..200usize {
        // Control thread: allocation allowed here.
        if i % 3 == 0 {
            let walker = parts.controller.add_module(&WALKER).unwrap();
            let probe = parts.controller.add_state_probe(walker).unwrap();
            if i % 9 == 0 {
                parts.controller.remove_probe(probe).unwrap();
            }
            walkers.push(walker);
        }
        if i % 5 == 0
            && walkers.len() > 2
            && let Some(id) = walkers.pop()
        {
            parts.controller.remove_module(id).unwrap();
        }
        parts.controller.commit().unwrap();
        if i % 2 == 0 {
            let _ = parts.telemetry.pairs().count();
        }
        let frames = [1, 63, 64, 65, 1024][i % 5];

        // Audio thread: no allocation allowed.
        assert_no_alloc(|| {
            parts.engine.process(&mut left[..frames], &mut right[..frames]);
        });
    }
}
