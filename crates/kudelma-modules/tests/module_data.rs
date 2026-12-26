//! Module data in a running engine (`docs/design/module-data.md`): what a
//! module reads, when a change is heard, and which copies share it.

use kudelma_core::{
    Buffer, Chord, ChordRoot, ChordShape, Curve, CurvePoint, DataKind, EngineConfig, EngineParts, KudelmaError,
    ModuleId, Note, Notes, OutputSafety, Pattern, Registry, SlotData, Step, create_engine, data, input, output, param,
};
use kudelma_modules::{io, mix, register_all, test_modules};
use kudelma_test::{Harness, Signal};
use std::sync::Arc;

/// A module a player can add has no audio slot that takes a file: each of
/// its audio slots is a wavetable slot of built-in tables only, until each
/// audio file can state its author, licence, and source (A4b), and a save
/// encodes audio off the UI thread (A4a-3). A4b removes this test
/// (module-data.md, Built-in tables only).
#[test]
fn no_shipped_module_takes_an_audio_file() {
    for descriptor in kudelma_modules::registry().iter() {
        for slot in descriptor.data {
            if let DataKind::Buffer(limits) = slot.kind {
                assert!(
                    limits.wavetable && !limits.files,
                    "{} \"{}\" takes an audio file",
                    descriptor.id,
                    slot.name
                );
            }
        }
    }
}

/// A shipped wavetable slot refuses audio, as a file read into memory and
/// as a file named for loading, and keeps playing its built-in table. A
/// built-in table goes in (module-data.md, Built-in tables only).
#[test]
fn a_shipped_wavetable_slot_refuses_a_file() {
    let mut parts = engine(EngineConfig::default());
    let c = &mut parts.controller;
    let slots = [
        (
            &kudelma_modules::osc::WAVETABLE,
            kudelma_core::data_index!(kudelma_modules::osc::WAVETABLE, "table"),
        ),
        (
            &kudelma_modules::lfo::LFO,
            kudelma_core::data_index!(kudelma_modules::lfo::LFO, "table"),
        ),
    ];
    for (descriptor, slot) in slots {
        let module = c.add_module(descriptor).unwrap();
        let audio = Arc::new(Buffer::new(vec![vec![0.5; 2_048]], 48_000.0));
        let refused = c.set_data(module, slot, SlotData::Buffer(audio)).unwrap_err();
        assert!(
            refused.to_string().contains("the slot plays built-in tables only"),
            "{refused}"
        );
        let file = SlotData::File(Arc::new(kudelma_core::AudioFile {
            file: "tables/pad.flac".into(),
            frame_length: Some(2_048),
            slices: Vec::new(),
            scale: kudelma_core::Scale::default(),
            base: None,
        }));
        assert!(c.set_data(module, slot, file).is_err());
        let held = c.graph().node(module).unwrap().data(slot).cloned();
        assert!(matches!(held, Some(SlotData::Empty)), "{held:?}");
        c.set_data(module, slot, SlotData::Builtin(kudelma_core::Builtin::Harmonics))
            .unwrap();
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
    let reader = c.add_module(&test_modules::DATA).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        reader,
        output!(test_modules::DATA, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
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
        c.set_data(reader, data!(test_modules::DATA, "audio").index(), audio(&[&[0.25]]))
            .unwrap();
        let (left, right) = render(&mut parts, 512, block);
        assert_eq!(left, [0.25; 512], "block {block}");
        assert_eq!(right, [0.25; 512], "mono audio plays on both sides, block {block}");
        let c = &mut parts.controller;
        c.set_data(reader, data!(test_modules::DATA, "scratch").index(), audio(&[&[0.5]]))
            .unwrap();
        c.set_data(reader, data!(test_modules::DATA, "audio").index(), SlotData::Empty)
            .unwrap();
        assert_eq!(render(&mut parts, 512, block).0, [0.5; 512], "block {block}");
    }
}

/// The module harness lends data too, with the same result at each block size.
#[test]
fn the_harness_lends_data() {
    let render = Harness::new(&test_modules::DATA)
        .frames(SETTLE)
        .data(data!(test_modules::DATA, "audio"), audio(&[&[0.0, 0.25, 0.5]]))
        .input(
            input!(test_modules::DATA, "position"),
            Signal::from_fn(|frame| (frame % 3) as f32 / 2.0),
        )
        .render();
    let expected: Vec<f32> = (0..SETTLE).map(|frame| (frame % 3) as f32 * 0.25).collect();
    assert_eq!(render.output(output!(test_modules::DATA, "out")), expected);
}

/// Voice copies share one allocation, and each reads its own place in it.
/// A change reaches all of them in the same block.
#[test]
fn voice_copies_share_data_and_change_together() {
    let mut parts = engine(EngineConfig::default());
    let reader = reader(&mut parts);
    let c = &mut parts.controller;
    let voices = c.add_module(&test_modules::VOICES).unwrap();
    c.set(voices, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    // Voice `v` reads frame `v + 1` of 101.
    c.connect_ports(
        voices,
        output!(test_modules::VOICES, "out"),
        reader,
        input!(test_modules::DATA, "position"),
    )
    .unwrap();
    let ramp: Vec<f32> = (0..101).map(|n| n as f32 / 128.0).collect();
    let buffer = Arc::new(Buffer::new(vec![ramp.clone()], 48_000.0));
    c.set_data(
        reader,
        data!(test_modules::DATA, "audio").index(),
        SlotData::Buffer(Arc::clone(&buffer)),
    )
    .unwrap();
    // The copies are made here, after the data was set.
    c.commit().unwrap();
    assert_eq!(render(&mut parts, SETTLE, 512).0[SETTLE - 512..], [36.0 / 128.0; 512]);
    parts.controller.collect_garbage();
    assert_eq!(Arc::strong_count(&buffer), 10, "this test, the graph, and 8 copies");

    let half = audio(&[&ramp.iter().map(|x| x / 2.0).collect::<Vec<_>>()]);
    parts
        .controller
        .set_data(reader, data!(test_modules::DATA, "audio").index(), half)
        .unwrap();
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
    let join = c.add_module(&mix::JOIN).unwrap();
    c.connect_ports(
        join,
        output!(mix::JOIN, "out"),
        reader,
        input!(test_modules::DATA, "position"),
    )
    .unwrap();
    c.commit().unwrap();
    let buffer = Arc::new(Buffer::new(vec![vec![0.25], vec![-0.5]], 48_000.0));
    c.set_data(
        reader,
        data!(test_modules::DATA, "audio").index(),
        SlotData::Buffer(Arc::clone(&buffer)),
    )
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
    let reader = c.add_module(&test_modules::DATA).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        reader,
        output!(test_modules::DATA, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    for _ in 0..100 {
        c.set_data(reader, data!(test_modules::DATA, "audio").index(), audio(&[&[0.25]]))
            .unwrap();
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
    let at = data!(test_modules::DATA, "audio").index();
    c.set_data_all(vec![(first, at, set(0.25)), (second, at, set(0.5))])
        .unwrap();
    assert_eq!(render(&mut parts, SETTLE, 512).0[SETTLE - 512..], [0.75; 512]);

    let revision = parts.controller.data_revision();
    let long = audio(&[&vec![0.0; 96_001]]);
    let bad: [(ModuleId, usize, SlotData); 5] = [
        (second, at, long),
        (second, data!(test_modules::DATA, "table").index(), audio(&[&[0.0; 3]])),
        (
            second,
            data!(test_modules::DATA, "scratch").index(),
            audio(&[&[0.0], &[0.0]]),
        ),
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
    let at = data!(test_modules::DATA, "audio").index();
    let mut last = 0.0;
    let error = loop {
        let next = last + 1.0 / 64.0;
        match c.set_data(reader, at, audio(&[&[next]])) {
            Ok(()) => last = next,
            Err(error) => break error,
        }
    };
    assert!(matches!(error, KudelmaError::QueueFull), "{error}");
    let held = |c: &kudelma_core::Controller| {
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
    c.set_data(
        reader,
        data!(test_modules::DATA, "audio").index(),
        SlotData::Buffer(Arc::clone(&buffer)),
    )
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
    c.set_data(
        reader,
        data!(test_modules::DATA, "audio").index(),
        audio(&[&[0.25; 480]]),
    )
    .unwrap();
    c.set_data(reader, data!(test_modules::DATA, "table").index(), audio(&[&[0.5; 4]]))
        .unwrap();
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
    assert_eq!((module, index), (reader, data!(test_modules::DATA, "audio").index()));
    let old = c.graph().node(module).unwrap().data(index).unwrap().buffer().unwrap();
    let converted = Buffer::convert(Arc::clone(old.source()), &limits, 44_100.0, &|| false).unwrap();
    c.set_data(module, index, SlotData::Buffer(Arc::new(converted)))
        .unwrap();
    assert!(c.audio_to_convert().is_empty());
    // Frame 0 of the converted audio, next to the silence before it.
    assert!(render(&mut parts, 512, 512).0[0] > 0.6);
}

/// A curve through `points`, with its `hold` marker on point `hold`.
fn curve(points: &[(f32, f32)], hold: Option<usize>) -> SlotData {
    let points = points.iter().map(|&(x, y)| CurvePoint::new(x, y)).collect();
    let (curve, cut) = Curve::new(points, hold.map(|point| ("hold".to_string(), point)));
    assert!(cut.is_nothing());
    SlotData::Curve(Arc::new(curve))
}

/// A pattern with a step in each lane of `test.sequence`.
fn pattern() -> SlotData {
    let chord = Chord {
        root: ChordRoot::Degree(5),
        shape: ChordShape::Scale7,
        inversion: Some(0),
        octave_spread: None,
    };
    let step = Step {
        on: true,
        value: 0.5,
        chance: 0.5,
        repeat: 2,
        accent: true,
    };
    let gate = Step {
        on: true,
        ..Step::DEFAULT
    };
    let value = Step {
        value: 0.25,
        ..Step::DEFAULT
    };
    let pattern = Pattern::empty().with_step(0, 0, step).unwrap();
    let pattern = pattern.with_step(1, 0, gate).unwrap();
    let pattern = pattern.with_step(2, 0, value).unwrap();
    SlotData::Pattern(Arc::new(pattern.with_chord(3, 0, Some(chord.into())).unwrap()))
}

/// `test.sequence` into the audio output from `port`, committed.
fn sequence(parts: &mut EngineParts, port: kudelma_core::OutputKey) -> ModuleId {
    let c = &mut parts.controller;
    let sequence = c.add_module(&test_modules::SEQUENCE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(sequence, port, out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    sequence
}

/// What the harness reads from `port` of `test.sequence` with `data`.
fn read(port: kudelma_core::OutputKey, position: f32, data: &[(kudelma_core::DataKey, SlotData)]) -> f32 {
    let mut harness = Harness::new(&test_modules::SEQUENCE)
        .frames(SETTLE)
        .input(input!(test_modules::SEQUENCE, "position"), Signal::constant(position));
    for (slot, value) in data {
        harness = harness.data(*slot, value.clone());
    }
    let render = harness.check_block_sizes();
    let first = render.output(port)[0];
    assert!(render.output(port).iter().all(|&x| x == first));
    first
}

/// A module reads its curves and patterns, and a slot that was never set reads
/// as its default, at any block size.
#[test]
fn a_module_reads_curves_and_patterns() {
    // The straight curve, read between its points, and the triangle that the
    // other slot declares, at its peak.
    assert_eq!(read(output!(test_modules::SEQUENCE, "out"), 0.5, &[]), 0.5 + 1.0);
    assert_eq!(read(output!(test_modules::SEQUENCE, "out"), 0.25, &[]), 0.25 + 0.5);
    assert_eq!(read(output!(test_modules::SEQUENCE, "out"), 0.0, &[]), 0.0);
    let drawn = curve(&[(0.0, 0.25), (0.5, 0.5), (1.0, 0.0)], Some(1));
    assert_eq!(
        read(
            output!(test_modules::SEQUENCE, "out"),
            0.0,
            &[(data!(test_modules::SEQUENCE, "curve"), drawn)]
        ),
        0.25 + 0.0 + 0.5
    );
    // Nothing set, and the first three steps of the scale on.
    assert_eq!(read(output!(test_modules::SEQUENCE, "steps"), 0.0, &[]), 0.125);
    assert_eq!(read(output!(test_modules::SEQUENCE, "steps"), 0.5, &[]), 0.0);
    assert_eq!(read(output!(test_modules::SEQUENCE, "chord"), 0.0, &[]), 0.0);
    let set = pattern();
    let first = 1.0 + 2.0 + 0.5 * 4.0 + 0.5 * 8.0 + 16.0;
    let steps = read(
        output!(test_modules::SEQUENCE, "steps"),
        0.0,
        &[(data!(test_modules::SEQUENCE, "pattern"), set.clone())],
    );
    assert_eq!(steps, first + 100.0 + 0.25 * 4.0 * 10_000.0 + 0.125);
    assert_eq!(
        read(
            output!(test_modules::SEQUENCE, "chord"),
            0.0,
            &[(data!(test_modules::SEQUENCE, "pattern"), set)]
        ),
        500.0 + 4_000.0 + 10_000.0
    );
}

/// A changed curve is heard from the first frame of the next block, at any
/// block size, and setting the default is the same as never setting one.
#[test]
fn a_drawn_curve_is_heard_at_the_next_block() {
    for block in BLOCKS {
        let mut parts = engine(EngineConfig::default());
        let module = sequence(&mut parts, output!(test_modules::SEQUENCE, "out"));
        assert!(render(&mut parts, SETTLE, block).0.iter().all(|&x| x == 0.0));
        let c = &mut parts.controller;
        c.set_data(
            module,
            data!(test_modules::SEQUENCE, "curve").index(),
            curve(&[(0.0, 0.25), (1.0, 0.5)], None),
        )
        .unwrap();
        assert_eq!(render(&mut parts, 512, block).0, [0.25; 512], "block {block}");
        let c = &mut parts.controller;
        c.set_data(
            module,
            data!(test_modules::SEQUENCE, "curve").index(),
            curve(&[(0.0, 0.0), (1.0, 1.0)], None),
        )
        .unwrap();
        let node = c.graph().node(module).unwrap();
        assert_eq!(
            node.data(data!(test_modules::SEQUENCE, "curve").index()),
            Some(&SlotData::Empty)
        );
        assert_eq!(render(&mut parts, 512, block).0, [0.0; 512], "block {block}");
        // The other slot's default is not the kind's own.
        let flat = curve(&[(0.0, 0.5), (1.0, 0.5)], None);
        let c = &mut parts.controller;
        c.set_data(module, data!(test_modules::SEQUENCE, "shape").index(), flat)
            .unwrap();
        assert_eq!(render(&mut parts, 512, block).0, [0.5; 512], "block {block}");
        let c = &mut parts.controller;
        c.set_data(module, data!(test_modules::SEQUENCE, "shape").index(), SlotData::Empty)
            .unwrap();
        assert_eq!(render(&mut parts, 512, block).0, [0.0; 512], "block {block}");
    }
}

/// Voice copies share one curve and one pattern, and all of them give the old
/// ones back.
#[test]
fn voice_copies_share_curves_and_patterns() {
    let mut parts = engine(EngineConfig::default());
    let module = sequence(&mut parts, output!(test_modules::SEQUENCE, "out"));
    let c = &mut parts.controller;
    let voices = c.add_module(&test_modules::VOICES).unwrap();
    c.set(voices, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.connect_ports(
        voices,
        output!(test_modules::VOICES, "out"),
        module,
        input!(test_modules::SEQUENCE, "position"),
    )
    .unwrap();
    let values = [
        (
            data!(test_modules::SEQUENCE, "curve"),
            curve(&[(0.0, 0.25), (1.0, 0.25)], None),
        ),
        (data!(test_modules::SEQUENCE, "pattern"), pattern()),
    ];
    for (slot, value) in &values {
        c.set_data(module, slot.index(), value.clone()).unwrap();
    }
    c.commit().unwrap();
    render(&mut parts, SETTLE, 512);
    parts.controller.collect_garbage();
    let held = |value: &SlotData| match value {
        SlotData::Curve(curve) => Arc::strong_count(curve),
        SlotData::Pattern(pattern) => Arc::strong_count(pattern),
        _ => unreachable!(),
    };
    for (slot, value) in &values {
        assert_eq!(held(value), 10, "{slot}: this test, the graph, and 8 copies");
    }
    for (slot, _) in &values {
        let c = &mut parts.controller;
        c.set_data(module, slot.index(), SlotData::Empty).unwrap();
    }
    render(&mut parts, 512, 512);
    parts.controller.collect_garbage();
    for (slot, value) in &values {
        assert_eq!(held(value), 1, "{slot}: every copy gave it back");
    }
}

/// A value of another kind than the slot's, or one that its slot has no room
/// for, is refused, and nothing changes.
#[test]
fn a_value_of_another_kind_is_refused() {
    let mut parts = engine(EngineConfig::default());
    let module = sequence(&mut parts, output!(test_modules::SEQUENCE, "out"));
    let long = Pattern::empty().with_step(
        0,
        16,
        Step {
            on: true,
            ..Step::DEFAULT
        },
    );
    let long = SlotData::Pattern(Arc::new(long.unwrap()));
    for (slot, value) in [
        (data!(test_modules::SEQUENCE, "curve"), pattern()),
        (
            data!(test_modules::SEQUENCE, "pattern"),
            curve(&[(0.0, 0.5), (1.0, 0.5)], None),
        ),
        (data!(test_modules::SEQUENCE, "curve"), audio(&[&[0.5]])),
        (data!(test_modules::SEQUENCE, "scale"), pattern()),
        (data!(test_modules::SEQUENCE, "pattern"), long),
    ] {
        let error = parts.controller.set_data(module, slot.index(), value);
        assert!(matches!(error, Err(KudelmaError::DataDoesNotFit { .. })), "{slot}");
        let node = parts.controller.graph().node(module).unwrap();
        assert_eq!(node.data(slot.index()), Some(&SlotData::Empty));
    }
}

/// A clip of notes, each a pitch, a start, and a length.
fn clip(notes: &[(f32, f32, f32)]) -> SlotData {
    let note = |&(pitch, start, length): &(f32, f32, f32)| Note {
        pitch,
        start,
        length,
        velocity: 1.0,
        chance: 1.0,
    };
    let (clip, cut) = Notes::new(notes.iter().map(note).collect());
    assert!(cut.is_nothing());
    SlotData::Notes(Arc::new(clip))
}

/// Frames in each beat of the clips below.
const BEAT: usize = 100;

/// The frames on which `test.sequence` has events with `notes`, and the events,
/// as hexadecimal digits: `1` to `7` for the start of a note, and `9` to `f` for
/// its end, so a clip has 7 notes at most. The output is the same at each block
/// size.
fn events(notes: SlotData, beats: usize) -> Vec<(usize, String)> {
    events_along(notes, beats, |frame| frame as f32 / BEAT as f32)
}

/// [`events`], with the beat of each frame.
fn events_along(notes: SlotData, beats: usize, beat: impl Fn(usize) -> f32 + 'static) -> Vec<(usize, String)> {
    if let SlotData::Notes(clip) = &notes {
        assert!(clip.notes().len() <= 7, "an eighth note has the digit of another event");
    }
    let render = Harness::new(&test_modules::SEQUENCE)
        .frames(beats * BEAT + 1)
        .input(input!(test_modules::SEQUENCE, "beat"), Signal::from_fn(beat))
        .data(data!(test_modules::SEQUENCE, "clip"), notes)
        .check_block_sizes();
    let frames = render
        .output(output!(test_modules::SEQUENCE, "notes"))
        .iter()
        .enumerate();
    frames
        .filter(|(_, events)| **events > 0.0)
        .map(|(frame, &events)| (frame, format!("{:x}", events as u32)))
        .collect()
}

/// A module reads its notes in the stored order: the ends of earlier notes, then
/// starts, then the ends of notes with no length, each on its frame.
#[test]
fn a_module_reads_notes_in_order() {
    let notes = clip(&[(0.2, 1.0, 0.0), (0.1, 0.0, 1.0), (0.0, 1.0, 0.5)]);
    let expected = [(0, "2"), (100, "a139"), (150, "b")];
    assert_eq!(
        events(notes, 2),
        expected.map(|(frame, text)| (frame, text.to_string()))
    );
    assert_eq!(events(SlotData::Empty, 2), []);
    // Of more than a sample can hold, the last are exact.
    let chord = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6].map(|pitch| (pitch, 0.0, 2.0));
    assert_eq!(events(clip(&chord), 1), [(0, "234567".to_string())]);
}

/// A note is held across the loop point, and one as long as the loop is struck
/// again on the frame where it ends.
#[test]
fn a_module_holds_notes_across_the_loop() {
    let held = clip(&[(0.0, 3.5, 1.0)]);
    let expected = [(350, "1"), (450, "9"), (750, "1"), (850, "9")];
    assert_eq!(events(held, 9), expected.map(|(frame, text)| (frame, text.to_string())));
    let whole = clip(&[(0.0, 0.5, 4.0)]);
    let expected = [(50, "1"), (450, "91"), (850, "91")];
    assert_eq!(
        events(whole, 9),
        expected.map(|(frame, text)| (frame, text.to_string()))
    );
}

/// A module whose beat falls plays the clip backward: a note starts at its end
/// and ends at its start. Where the beat turns inside a note, it sounds on.
#[test]
fn a_module_plays_notes_backward() {
    let notes = clip(&[(0.0, 0.5, 1.0), (0.1, 2.0, 1.0)]);
    // Up to beat 2.5, back to 0, and up again.
    let beat = |frame: usize| match frame {
        0..=250 => frame as f32 / BEAT as f32,
        251..=500 => (500 - frame) as f32 / BEAT as f32,
        _ => (frame - 500) as f32 / BEAT as f32,
    };
    let expected = [
        (50, "1"),
        (150, "9"),
        (200, "2"),
        // Beat 2, on the way back.
        (300, "a"),
        (350, "1"),
        (450, "9"),
        (550, "1"),
        (650, "9"),
        (700, "2"),
    ];
    assert_eq!(
        events_along(notes, 7, beat),
        expected.map(|(frame, text)| (frame, text.to_string()))
    );
}

/// An end does nothing after a later start of its pitch.
#[test]
fn a_module_ignores_the_end_of_a_note_struck_again() {
    let notes = clip(&[(0.0, 0.0, 2.0), (0.0, 1.0, 1.5)]);
    let expected = [(0, "1"), (100, "2"), (250, "a")];
    assert_eq!(
        events(notes, 3),
        expected.map(|(frame, text)| (frame, text.to_string()))
    );
}

/// The engine shares a clip with the graph, plays nothing that its start is past,
/// and gives the clip back.
#[test]
fn a_clip_is_shared_and_given_back() {
    for block in BLOCKS {
        let mut parts = engine(EngineConfig::default());
        let module = sequence(&mut parts, output!(test_modules::SEQUENCE, "notes"));
        render(&mut parts, SETTLE, block);
        let clip = clip(&[(0.0, 0.0, 1.0)]);
        let SlotData::Notes(held) = &clip else { panic!() };
        let c = &mut parts.controller;
        c.set_data(module, data!(test_modules::SEQUENCE, "clip").index(), clip.clone())
            .unwrap();
        // The beat stays at 0, where the clip was already.
        assert_eq!(render(&mut parts, 512, block).0, [0.0; 512], "block {block}");
        assert_eq!(Arc::strong_count(held), 3, "this test, the graph, and 1 instance");
        let c = &mut parts.controller;
        c.set_data(module, data!(test_modules::SEQUENCE, "clip").index(), SlotData::Empty)
            .unwrap();
        render(&mut parts, 512, block);
        parts.controller.collect_garbage();
        assert_eq!(Arc::strong_count(held), 1, "block {block}");
    }
}
