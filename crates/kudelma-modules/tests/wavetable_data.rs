//! Wavetable levels in a running engine (`docs/design/wavetables.md`, rules
//! 13 to 16): the old table plays while new levels are built, places that
//! hold one table share one build, and a new engine builds nothing again.

use kudelma_core::{
    Buffer, Builtin, EngineConfig, EngineParts, ModuleId, OutputSafety, Registry, SlotData, TableKey, builtin_levels,
    create_engine, data, data_index, input, output, param,
};
use kudelma_modules::{io, math, mix, register_all, test_modules};
use std::sync::Arc;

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

/// The index of `test.wavetable`'s wavetable slot.
fn slot() -> usize {
    data_index!(test_modules::WAVETABLE, "wavetable")
}

/// Where each reader reads, as phase and as frame: a quarter cycle into a
/// quarter of the table, where Basic and Harmonics differ and neither is 0.
const POSITION: f32 = 0.25;

/// `test.wavetable`'s `table` into the audio output, read at [`POSITION`],
/// committed, with the levels of its built-in table built.
fn add_reader(parts: &mut EngineParts) -> ModuleId {
    let c = &mut parts.controller;
    let reader = c.add_module(&test_modules::WAVETABLE).unwrap();
    let position = c.add_module(&math::CONSTANT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(position, param!(math::CONSTANT, "value"), POSITION).unwrap();
    c.connect_ports(
        position,
        output!(math::CONSTANT, "out"),
        reader,
        input!(test_modules::WAVETABLE, "position"),
    )
    .unwrap();
    c.connect_ports(
        reader,
        output!(test_modules::WAVETABLE, "table"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.commit().unwrap();
    c.build_levels_now().unwrap();
    reader
}

/// A table of frames of 2,048 that are all `value`. Its level 0, the file's
/// own samples, reads `value` exactly at any phase.
fn table(value: f32, frames: usize) -> Arc<Buffer> {
    Arc::new(Buffer::new(vec![vec![value; frames * 2_048]], 48_000.0))
}

/// The last sample of the left side of `frames` frames, in blocks of 256.
fn play(parts: &mut EngineParts, frames: usize) -> f32 {
    sides(parts, frames).0
}

/// The last sample of both sides of `frames` frames, in blocks of 256.
fn sides(parts: &mut EngineParts, frames: usize) -> (f32, f32) {
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    for (l, r) in left.chunks_mut(256).zip(right.chunks_mut(256)) {
        parts.engine.process(l, r);
    }
    (left[frames - 1], right[frames - 1])
}

/// Rule 14: a new table's levels are built apart, and until they are set the
/// old table plays. The second table then plays.
#[test]
fn the_old_table_plays_until_the_new_levels_are_set() {
    let mut parts = engine(EngineConfig::default());
    let reader = add_reader(&mut parts);
    let c = &mut parts.controller;
    c.set_data(reader, slot(), SlotData::Buffer(table(0.5, 2))).unwrap();
    let [key] = &c.levels_to_build()[..] else {
        panic!("one table to build");
    };
    assert!(matches!(
        key,
        TableKey::Audio {
            frame_length: 2_048,
            ..
        }
    ));
    let levels = key.build(&|| false).unwrap();
    c.set_levels(key, &levels).unwrap();
    assert!(c.levels_to_build().is_empty());
    assert_eq!(play(&mut parts, SETTLE), 0.5);

    let c = &mut parts.controller;
    c.set_data(reader, slot(), SlotData::Buffer(table(-0.25, 1))).unwrap();
    assert_eq!(play(&mut parts, 512), 0.5, "the old table plays meanwhile");
    parts.controller.build_levels_now().unwrap();
    assert_eq!(play(&mut parts, 512), -0.25);
}

/// The table a picture reads is the one that plays: the old one until the
/// new levels are set, and none for a slot that is not there.
#[test]
fn the_playing_table_is_the_one_that_sounds() {
    let mut parts = engine(EngineConfig::default());
    let reader = add_reader(&mut parts);
    let c = &mut parts.controller;
    let frames = |c: &kudelma_core::Controller| {
        let table = c.playing_table(reader, slot()).expect("a table plays");
        table.view().expect("its levels").frames()
    };
    assert_eq!(frames(c), 4, "Basic");
    c.set_data(reader, slot(), SlotData::Buffer(table(0.5, 2))).unwrap();
    assert_eq!(frames(c), 4, "Basic plays until the levels are built");
    c.build_levels_now().unwrap();
    assert_eq!(frames(c), 2);
    assert!(c.playing_table(reader, slot() + 1).is_none());
}

/// A build that a later change replaced changes nothing: only the second
/// table's levels play.
#[test]
fn a_replaced_build_changes_nothing() {
    let mut parts = engine(EngineConfig::default());
    let reader = add_reader(&mut parts);
    let first = play(&mut parts, SETTLE);
    assert!(first.abs() > 0.1, "Basic plays: {first}");
    let c = &mut parts.controller;
    c.set_data(reader, slot(), SlotData::Buffer(table(0.5, 1))).unwrap();
    let stale = c.levels_to_build().remove(0);
    c.set_data(reader, slot(), SlotData::Buffer(table(-0.25, 1))).unwrap();
    let levels = stale.build(&|| false).unwrap();
    c.set_levels(&stale, &levels).unwrap();
    assert_eq!(play(&mut parts, 512), first, "the built-in table still plays");
    assert_eq!(parts.controller.levels_to_build().len(), 1);
    parts.controller.build_levels_now().unwrap();
    assert_eq!(play(&mut parts, 512), -0.25);
}

/// Rule 13: places that hold the same audio in frames of the same length
/// share one build, whatever their slice points. Another frame length is
/// another build.
#[test]
fn places_with_one_table_share_one_build() {
    let mut parts = engine(EngineConfig::default());
    let one = add_reader(&mut parts);
    let two = add_reader(&mut parts);
    // Below the engine's final clip, summed.
    let audio = table(0.25, 2);
    let c = &mut parts.controller;
    c.set_data(one, slot(), SlotData::Buffer(Arc::clone(&audio))).unwrap();
    c.set_data(two, slot(), SlotData::Buffer(Arc::new(audio.with_slices(vec![10]))))
        .unwrap();
    assert_eq!(c.levels_to_build().len(), 1, "one build for both");
    c.build_levels_now().unwrap();
    assert_eq!(play(&mut parts, SETTLE), 0.5, "both play: 0.25 each");

    let third = add_reader(&mut parts);
    let c = &mut parts.controller;
    c.set_data(third, slot(), SlotData::Buffer(Arc::new(audio.with_slices(vec![20]))))
        .unwrap();
    assert!(c.levels_to_build().is_empty(), "a later place shares the build");
    let halves = audio.with_frame_length(Some(1_024));
    c.set_data(third, slot(), SlotData::Buffer(Arc::new(halves))).unwrap();
    assert!(matches!(
        c.levels_to_build()[..],
        [TableKey::Audio {
            frame_length: 1_024,
            ..
        }]
    ));
    // Frames of 1,024 hold their own level 0, resized to 2,048.
    c.build_levels_now().unwrap();
    let all = play(&mut parts, 512);
    assert!((all - 0.75).abs() < 1e-5, "three places play 0.25 each: {all}");
}

/// Rule 16: a new engine, at another rate, plays the levels it had, and
/// builds nothing again. A table whose build was pending plays the old one
/// there too, not the built-in table.
#[test]
fn a_new_engine_keeps_the_levels() {
    let mut parts = engine(EngineConfig::default());
    let reader = add_reader(&mut parts);
    let c = &mut parts.controller;
    c.set_data(reader, slot(), SlotData::Buffer(table(0.5, 1))).unwrap();
    c.build_levels_now().unwrap();
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(44_100.0)
    };
    let mut rebuilt = c.rebuild(config).unwrap();
    assert!(rebuilt.controller.levels_to_build().is_empty());
    assert_eq!(play(&mut rebuilt, SETTLE), 0.5);

    let c = &mut rebuilt.controller;
    c.set_data(reader, slot(), SlotData::Buffer(table(-0.25, 1))).unwrap();
    let mut again = c.rebuild(config).unwrap();
    assert_eq!(play(&mut again, SETTLE), 0.5, "the old table, while the new one builds");
    assert_eq!(again.controller.levels_to_build().len(), 1);
}

/// A chosen built-in table plays once its levels are built, and until then
/// the table the place played. Its levels are built once for the process:
/// another place that chooses it plays it at once. A slot whose table is
/// removed plays its own built-in table again.
#[test]
fn a_builtin_table_is_built_once_for_every_place() {
    let mut parts = engine(EngineConfig::default());
    let reader = add_reader(&mut parts);
    let basic = play(&mut parts, SETTLE);
    let c = &mut parts.controller;
    c.set_data(reader, slot(), SlotData::Builtin(Builtin::Harmonics))
        .unwrap();
    c.build_levels_now().unwrap();
    assert!(builtin_levels(Builtin::Harmonics).is_some());
    assert!(c.levels_to_build().is_empty());
    let harmonics = play(&mut parts, 512);
    assert!(
        harmonics.abs() > 0.1 && (harmonics - basic).abs() > 0.1,
        "{basic} then {harmonics}"
    );

    // One place at a time, as two would pass the engine's final clip.
    parts.controller.remove_module(reader).unwrap();
    let other = add_reader(&mut parts);
    let c = &mut parts.controller;
    c.set_data(other, slot(), SlotData::Builtin(Builtin::Harmonics))
        .unwrap();
    assert!(c.levels_to_build().is_empty(), "built for the process");
    assert_eq!(play(&mut parts, 512), harmonics);
    let c = &mut parts.controller;
    c.set_data(other, slot(), SlotData::Empty).unwrap();
    assert!(c.levels_to_build().is_empty());
    assert_eq!(play(&mut parts, 512), basic);
}

/// A place is asked for until its levels reach it. Levels built into the
/// process's cache but never handed to the place, as when the command queue
/// was full, leave the old table playing and the table still listed. A copy
/// made meanwhile, here a stereo side, plays what its module plays, and both
/// sides change together. Pulse width is built by no other test in this
/// binary, so its cache starts empty under any test runner.
#[test]
fn a_builtin_table_is_asked_for_until_it_plays() {
    let mut parts = engine(EngineConfig::default());
    let reader = add_reader(&mut parts);
    let basic = play(&mut parts, SETTLE);
    assert!(builtin_levels(Builtin::PulseWidth).is_none(), "nothing else builds it");
    let c = &mut parts.controller;
    c.set_data(reader, slot(), SlotData::Builtin(Builtin::PulseWidth))
        .unwrap();
    let key = TableKey::Builtin(Builtin::PulseWidth);
    assert_eq!(c.levels_to_build(), std::slice::from_ref(&key));
    key.build(&|| false).unwrap();
    assert_eq!(c.levels_to_build(), std::slice::from_ref(&key), "still asked for");
    assert_eq!(play(&mut parts, 512), basic, "the old table plays");

    // A stereo cable into the position makes a right-side copy.
    let c = &mut parts.controller;
    let position = c.add_module(&math::CONSTANT).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    c.set(position, param!(math::CONSTANT, "value"), POSITION).unwrap();
    c.connect_ports(
        position,
        output!(math::CONSTANT, "out"),
        join,
        input!(mix::JOIN, "left"),
    )
    .unwrap();
    c.connect_ports(
        position,
        output!(math::CONSTANT, "out"),
        join,
        input!(mix::JOIN, "right"),
    )
    .unwrap();
    c.connect_ports(
        join,
        output!(mix::JOIN, "out"),
        reader,
        input!(test_modules::WAVETABLE, "position"),
    )
    .unwrap();
    c.commit().unwrap();
    assert_eq!(c.levels_to_build(), [key], "the copy does not take the place's table");
    assert_eq!(
        sides(&mut parts, SETTLE),
        (basic, basic),
        "both sides play the old table"
    );

    parts.controller.build_levels_now().unwrap();
    assert!(parts.controller.levels_to_build().is_empty());
    let (left, right) = sides(&mut parts, 512);
    assert_ne!(left, basic);
    assert_eq!(left, right, "both sides play pulse width");
}

/// The engine's value is never put in the graph.
#[test]
fn a_table_with_its_levels_is_refused() {
    let mut parts = engine(EngineConfig::default());
    let reader = add_reader(&mut parts);
    let levels = Arc::new(kudelma_core::Levels::builtin(Builtin::Basic));
    let value = SlotData::Wavetable(Arc::new(kudelma_core::Wavetable::new(
        SlotData::Builtin(Builtin::Basic),
        levels,
    )));
    assert!(parts.controller.set_data(reader, slot(), value).is_err());
}

/// The module harness builds a wavetable slot's levels itself, as a render
/// does, so what it plays never depends on what the process built before:
/// the slot's own table, and a table it is given.
#[test]
fn the_harness_builds_the_levels() {
    let harness = || {
        kudelma_test::Harness::new(&test_modules::WAVETABLE)
            .frames(SETTLE)
            .input(
                input!(test_modules::WAVETABLE, "position"),
                kudelma_test::Signal::constant(POSITION),
            )
    };
    let basic = harness().render();
    let harmonics = harness()
        .data(
            data!(test_modules::WAVETABLE, "wavetable"),
            SlotData::Builtin(Builtin::Harmonics),
        )
        .render();
    let (basic, harmonics) = (
        basic.output(output!(test_modules::WAVETABLE, "table"))[0],
        harmonics.output(output!(test_modules::WAVETABLE, "table"))[0],
    );
    assert!(
        basic.abs() > 0.1 && (harmonics - basic).abs() > 0.1,
        "{basic} then {harmonics}"
    );
}

/// A place added before its built-in table was built plays the slot's
/// default as it was then. A copy made after the table is built plays that
/// too, so the two sides never differ, and both change when the levels are
/// set. Under a runner that shares one process, Basic may be built before
/// the test starts: then both sides play it at once, and the claim holds
/// the same.
#[test]
fn a_copy_plays_what_its_module_plays_before_any_build() {
    let mut parts = engine(EngineConfig::default());
    let c = &mut parts.controller;
    let reader = c.add_module(&test_modules::WAVETABLE).unwrap();
    let position = c.add_module(&math::CONSTANT).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(position, param!(math::CONSTANT, "value"), POSITION).unwrap();
    c.connect_ports(
        position,
        output!(math::CONSTANT, "out"),
        join,
        input!(mix::JOIN, "left"),
    )
    .unwrap();
    c.connect_ports(
        position,
        output!(math::CONSTANT, "out"),
        join,
        input!(mix::JOIN, "right"),
    )
    .unwrap();
    c.connect_ports(
        join,
        output!(mix::JOIN, "out"),
        reader,
        input!(test_modules::WAVETABLE, "position"),
    )
    .unwrap();
    c.connect_ports(
        reader,
        output!(test_modules::WAVETABLE, "table"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    TableKey::Builtin(Builtin::Basic).build(&|| false).unwrap();
    c.commit().unwrap();
    let (left, right) = sides(&mut parts, SETTLE);
    assert_eq!(left, right, "the copy plays what its module plays");

    parts.controller.build_levels_now().unwrap();
    assert!(parts.controller.levels_to_build().is_empty());
    let (left, right) = sides(&mut parts, 512);
    assert!(left.abs() > 0.1, "Basic plays: {left}");
    assert_eq!(left, right);
}

/// The Wavetable oscillator gives the same output at block sizes 1, 77, and
/// 512 with `position` modulated at audio rate, and through a table's swap
/// and its ramp (`docs/design/wavetables.md`, the Sound criteria).
#[test]
fn the_oscillator_is_block_size_invariant_with_modulation_and_a_swap() {
    use kudelma_modules::osc;
    let table = data_index!(osc::WAVETABLE, "table");
    let run = |block: usize| {
        let mut parts = engine(EngineConfig::default());
        let c = &mut parts.controller;
        let wave = c.add_module(&osc::WAVETABLE).unwrap();
        let modulator = c.add_module(&osc::OSCILLATOR).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(modulator, param!(osc::OSCILLATOR, "octave"), 3.0).unwrap();
        c.assign(
            modulator,
            output!(osc::OSCILLATOR, "out"),
            wave,
            param!(osc::WAVETABLE, "position"),
            0.5,
        )
        .unwrap();
        c.set(wave, param!(osc::WAVETABLE, "position"), 0.5).unwrap();
        c.set_data(wave, table, SlotData::Builtin(Builtin::Harmonics)).unwrap();
        c.connect_ports(wave, output!(osc::WAVETABLE, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        c.build_levels_now().unwrap();
        let mut heard = blocks(&mut parts, 4_096, block);
        // A swap, ramped over 5 ms from the held output. Not to Pulse width,
        // which `a_builtin_table_is_asked_for_until_it_plays` needs unbuilt.
        let c = &mut parts.controller;
        c.set_data(wave, table, SlotData::Builtin(Builtin::Basic)).unwrap();
        c.build_levels_now().unwrap();
        heard.extend(blocks(&mut parts, 2_048, block));
        heard
    };
    let one = run(1);
    assert!(one.iter().any(|v| v.abs() > 0.1), "it plays");
    for block in [77, 512] {
        let other = run(block);
        let same = one.iter().zip(&other).all(|(a, b)| a.to_bits() == b.to_bits());
        assert!(same, "blocks of {block} differ from blocks of 1");
    }
}

/// The left side of `frames` frames, in blocks of `block`.
fn blocks(parts: &mut EngineParts, frames: usize, block: usize) -> Vec<f32> {
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        parts.engine.process(l, r);
    }
    left
}

/// The LFO's Wavetable shape gives the same output at block sizes 1, 77,
/// and 512 with `shape` modulated across Wavetable both ways, so its
/// readers rest and start again on the same frames
/// (`docs/design/wavetables.md`, The LFO's Wavetable shape).
#[test]
fn the_lfo_is_block_size_invariant_with_its_shape_modulated() {
    use kudelma_modules::lfo::{self, LFO};
    let table = data_index!(LFO, "table");
    let run = |block: usize| {
        let mut parts = engine(EngineConfig::default());
        let c = &mut parts.controller;
        let wave = c.add_module(&LFO).unwrap();
        let modulator = c.add_module(&lfo::LFO).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(modulator, param!(lfo::LFO, "rate"), 23.0).unwrap();
        c.set(wave, param!(LFO, "rate"), 40.0).unwrap();
        c.set(wave, param!(LFO, "shape"), 4.0).unwrap();
        c.set(wave, param!(LFO, "position"), 0.37).unwrap();
        c.assign(modulator, output!(lfo::LFO, "out"), wave, param!(LFO, "shape"), 0.5)
            .unwrap();
        c.set_data(wave, table, SlotData::Builtin(Builtin::Harmonics)).unwrap();
        c.connect_ports(wave, output!(LFO, "out90"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        c.build_levels_now().unwrap();
        blocks(&mut parts, 12_000, block)
    };
    let one = run(1);
    let square = one.iter().filter(|v| v.abs() == 1.0).count();
    let table = one.iter().filter(|v| v.abs() > 0.05 && v.abs() < 0.95).count();
    assert!(square > 100 && table > 100, "it plays both shapes: {square} {table}");
    for block in [77, 512] {
        let other = run(block);
        let same = one.iter().zip(&other).all(|(a, b)| a.to_bits() == b.to_bits());
        assert!(same, "blocks of {block} differ from blocks of 1");
    }
}
