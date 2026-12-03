//! Module data in a running engine (`docs/design/module-data.md`): what a
//! module reads, when a change is heard, and which copies share it.

use loom_core::{
    Buffer, DataKind, EngineConfig, EngineParts, LoomError, ModuleId, OutputSafety, Registry, SlotData, create_engine,
};
use loom_modules::{register_all, test_modules};
use loom_test::{Harness, Signal};
use std::sync::Arc;

/// No module a player can add has an audio slot, for two reasons. A save encodes
/// new audio on the UI thread, and whole files are checked there too, until audio
/// is encoded as it loads and checked off that thread (A4a-3). And a patch has no
/// place for the rights to a player's file until each file states its author,
/// licence, and source (A4b). The later of the two, A4b, removes this test.
#[test]
fn no_shipped_module_has_an_audio_slot() {
    for descriptor in loom_modules::registry().iter() {
        let audio = descriptor
            .data
            .iter()
            .any(|slot| matches!(slot.kind, DataKind::Buffer(_)));
        assert!(!audio, "{} has an audio slot", descriptor.id);
    }
}

/// The block sizes the module test harness uses.
const BLOCKS: [usize; 3] = [1, 77, 512];
/// Longer than the output's fade-in.
const SETTLE: usize = 1024;

/// The built-ins and the test modules, with exact output values.
fn engine(config: EngineConfig) -> EngineParts {
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    create_engine(
        Arc::new(registry),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..config
        },
    )
}

/// An index of a data slot of `test.data`.
fn slot(name: &str) -> usize {
    test_modules::DATA.data_index(name).unwrap()
}

/// Audio whose samples are `values` in each channel.
fn audio(values: &[&[f32]]) -> SlotData {
    SlotData::Buffer(Arc::new(Buffer::new(
        values.iter().map(|channel| channel.to_vec()).collect(),
        48_000.0,
    )))
}

/// `test.data` into the audio output, committed.
fn reader(parts: &mut EngineParts) -> ModuleId {
    let c = &mut parts.controller;
    let reader = c.add_module("test.data").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(reader, "out", out, "in").unwrap();
    c.commit().unwrap();
    reader
}

/// Renders `frames` frames in blocks of `block`: the left and right channels.
fn render(parts: &mut EngineParts, frames: usize, block: usize) -> (Vec<f32>, Vec<f32>) {
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        parts.engine.process(l, r);
    }
    (left, right)
}

/// A module reads the sum of its slots, a slot at its default is silent, and a
/// change is heard from the first frame of the next block, at any block size.
#[test]
fn a_module_reads_the_data_it_was_given() {
    for block in BLOCKS {
        let mut parts = engine(EngineConfig::default());
        let reader = reader(&mut parts);
        assert!(render(&mut parts, SETTLE, block).0.iter().all(|&x| x == 0.0));
        let c = &mut parts.controller;
        c.set_data(reader, slot("audio"), audio(&[&[0.25]])).unwrap();
        let (left, right) = render(&mut parts, 512, block);
        assert_eq!(left, [0.25; 512], "block {block}");
        assert_eq!(right, [0.25; 512], "mono audio plays on both sides, block {block}");
        let c = &mut parts.controller;
        c.set_data(reader, slot("scratch"), audio(&[&[0.5]])).unwrap();
        c.set_data(reader, slot("audio"), SlotData::Empty).unwrap();
        assert_eq!(render(&mut parts, 512, block).0, [0.5; 512], "block {block}");
    }
}

/// The module harness lends data too, with the same result at each block size.
#[test]
fn the_harness_lends_data() {
    let render = Harness::new(&test_modules::DATA)
        .frames(SETTLE)
        .data("audio", audio(&[&[0.0, 0.25, 0.5]]))
        .input("position", Signal::from_fn(|frame| (frame % 3) as f32 / 2.0))
        .render();
    let expected: Vec<f32> = (0..SETTLE).map(|frame| (frame % 3) as f32 * 0.25).collect();
    assert_eq!(render.output("out"), expected);
}

/// Voice copies share one allocation, and each reads its own place in it.
/// A change reaches all of them in the same block.
#[test]
fn voice_copies_share_data_and_change_together() {
    let mut parts = engine(EngineConfig::default());
    let reader = reader(&mut parts);
    let c = &mut parts.controller;
    let voices = c.add_module("test.voices").unwrap();
    c.set_param_named(voices, "voices", 8.0).unwrap();
    // Voice `v` reads frame `v + 1` of 101.
    c.connect_named(voices, "out", reader, "position").unwrap();
    let ramp: Vec<f32> = (0..101).map(|n| n as f32 / 128.0).collect();
    let buffer = Arc::new(Buffer::new(vec![ramp.clone()], 48_000.0));
    c.set_data(reader, slot("audio"), SlotData::Buffer(Arc::clone(&buffer)))
        .unwrap();
    // The copies are made here, after the data was set.
    c.commit().unwrap();
    assert_eq!(render(&mut parts, SETTLE, 512).0[SETTLE - 512..], [36.0 / 128.0; 512]);
    parts.controller.collect_garbage();
    assert_eq!(Arc::strong_count(&buffer), 10, "this test, the graph, and 8 copies");

    let half = audio(&[&ramp.iter().map(|x| x / 2.0).collect::<Vec<_>>()]);
    parts.controller.set_data(reader, slot("audio"), half).unwrap();
    assert_eq!(render(&mut parts, 512, 512).0, [18.0 / 128.0; 512]);
    parts.controller.collect_garbage();
    assert_eq!(Arc::strong_count(&buffer), 1, "every copy gave the old audio back");
}

/// Each side of a stereo pair reads its own channel of shared audio.
#[test]
fn stereo_copies_read_their_own_side() {
    let mut parts = engine(EngineConfig::default());
    let reader = reader(&mut parts);
    let c = &mut parts.controller;
    let join = c.add_module("loom.mix.join").unwrap();
    c.connect_named(join, "out", reader, "position").unwrap();
    c.commit().unwrap();
    let buffer = Arc::new(Buffer::new(vec![vec![0.25], vec![-0.5]], 48_000.0));
    c.set_data(reader, slot("audio"), SlotData::Buffer(Arc::clone(&buffer)))
        .unwrap();
    let (left, right) = render(&mut parts, SETTLE, 512);
    assert_eq!(left[SETTLE - 512..], [0.25; 512]);
    assert_eq!(right[SETTLE - 512..], [-0.5; 512]);
    assert_eq!(Arc::strong_count(&buffer), 4, "this test, the graph, and 2 copies");
}

/// Data set between adding a module and the commit arrives with the module,
/// and takes no room in the command queue.
#[test]
fn a_module_not_yet_committed_takes_its_data_along() {
    let mut parts = engine(EngineConfig {
        command_capacity: 8,
        ..EngineConfig::default()
    });
    let c = &mut parts.controller;
    let reader = c.add_module("test.data").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(reader, "out", out, "in").unwrap();
    for _ in 0..100 {
        c.set_data(reader, slot("audio"), audio(&[&[0.25]])).unwrap();
    }
    c.commit().unwrap();
    assert_eq!(render(&mut parts, SETTLE, 512).0[SETTLE - 512..], [0.25; 512]);
}

/// One batch changes modules together, and a bad entry stops all of it.
#[test]
fn a_batch_changes_everything_or_nothing() {
    let mut parts = engine(EngineConfig::default());
    let first = reader(&mut parts);
    let second = reader(&mut parts);
    let c = &mut parts.controller;
    let set = |value: f32| audio(&[&[value]]);
    let at = slot("audio");
    c.set_data_all(vec![(first, at, set(0.25)), (second, at, set(0.5))])
        .unwrap();
    assert_eq!(render(&mut parts, SETTLE, 512).0[SETTLE - 512..], [0.75; 512]);

    let revision = parts.controller.data_revision();
    let long = audio(&[&vec![0.0; 96_001]]);
    let bad: [(ModuleId, usize, SlotData); 5] = [
        (second, at, long),
        (second, slot("table"), audio(&[&[0.0; 3]])),
        (second, slot("scratch"), audio(&[&[0.0], &[0.0]])),
        (second, 3, set(0.0)),
        (ModuleId(999), at, set(0.0)),
    ];
    for entry in bad {
        let error = parts.controller.set_data_all(vec![(first, at, set(-0.25)), entry]);
        assert!(error.is_err());
    }
    assert_eq!(parts.controller.data_revision(), revision);
    let node = parts.controller.graph().node(first).unwrap();
    assert_eq!(node.data(at).unwrap().buffer().unwrap().channel(0), [0.25]);
    assert_eq!(render(&mut parts, 512, 512).0, [0.75; 512]);
}

/// A full command queue refuses a change, and it can be made later.
#[test]
fn a_full_queue_changes_nothing() {
    let mut parts = engine(EngineConfig {
        command_capacity: 8,
        ..EngineConfig::default()
    });
    let reader = reader(&mut parts);
    render(&mut parts, SETTLE, 512);
    let c = &mut parts.controller;
    let at = slot("audio");
    let mut last = 0.0;
    let error = loop {
        let next = last + 1.0 / 64.0;
        match c.set_data(reader, at, audio(&[&[next]])) {
            Ok(()) => last = next,
            Err(error) => break error,
        }
    };
    assert!(matches!(error, LoomError::QueueFull), "{error}");
    let held = |c: &loom_core::Controller| {
        c.graph()
            .node(reader)
            .unwrap()
            .data(at)
            .unwrap()
            .buffer()
            .unwrap()
            .channel(0)[0]
    };
    assert_eq!(held(c), last, "the graph shows what the engine will play");
    assert_eq!(render(&mut parts, 512, 512).0, [last; 512]);
    parts.controller.set_data(reader, at, audio(&[&[0.5]])).unwrap();
    assert_eq!(render(&mut parts, 512, 512).0, [0.5; 512]);
}

/// A new engine plays the data the old one had, and shares its memory.
#[test]
fn a_rebuilt_engine_keeps_data() {
    let mut parts = engine(EngineConfig::default());
    let reader = reader(&mut parts);
    let buffer = Arc::new(Buffer::new(vec![vec![0.25]], 48_000.0));
    let c = &mut parts.controller;
    c.set_data(reader, slot("audio"), SlotData::Buffer(Arc::clone(&buffer)))
        .unwrap();
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        max_block: 256,
        ..EngineConfig::default()
    };
    let mut rebuilt = c.rebuild(config).unwrap();
    drop(parts);
    assert_eq!(render(&mut rebuilt, SETTLE, 256).0[SETTLE - 512..], [0.25; 512]);
    assert_eq!(Arc::strong_count(&buffer), 3, "this test, the graph, and 1 instance");
}

/// A new engine at another rate keeps the audio and is silent until it is
/// converted. Frames, which have no rate, play at once.
#[test]
fn audio_waits_for_its_conversion_after_a_rate_change() {
    let mut parts = engine(EngineConfig::default());
    let reader = reader(&mut parts);
    let c = &mut parts.controller;
    c.set_data(reader, slot("audio"), audio(&[&[0.25; 480]])).unwrap();
    c.set_data(reader, slot("table"), audio(&[&[0.5; 4]])).unwrap();
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(44_100.0)
    };
    let mut parts = c.rebuild(config).unwrap();
    assert_eq!(render(&mut parts, SETTLE, 512).0[SETTLE - 512..], [0.5; 512]);

    let c = &mut parts.controller;
    let [(module, index, limits)] = c.audio_to_convert()[..] else {
        panic!("one slot waits");
    };
    assert_eq!((module, index), (reader, slot("audio")));
    let old = c.graph().node(module).unwrap().data(index).unwrap().buffer().unwrap();
    let converted = Buffer::convert(Arc::clone(old.source()), &limits, 44_100.0, &|| false).unwrap();
    c.set_data(module, index, SlotData::Buffer(Arc::new(converted)))
        .unwrap();
    assert!(c.audio_to_convert().is_empty());
    // Frame 0 of the converted audio, next to the silence before it.
    assert!(render(&mut parts, 512, 512).0[0] > 0.6);
}
