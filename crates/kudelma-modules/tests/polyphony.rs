//! Bundle compilation and structural edits before the MIDI source exists.

#[expect(
    dead_code,
    unused_macros,
    unused_imports,
    reason = "this test binary uses only some of the shared helpers"
)]
mod common;

use kudelma_core::{
    EngineConfig, EngineParts, MidiControl, ModuleId, OutputSafety, Registry, Width, create_engine, display_index,
    input, output, output_index, param, param_index,
};
use kudelma_modules::{
    dynamics, env, filter, fx, gate, io, level, lfo, logic, math, midi, mix, osc, phase, rand, register_all, route,
    seq, test_modules, voice,
};
use std::sync::Arc;

#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATOR: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// All built-ins and the bundle test source, with exact output values.
fn engine_with(config: EngineConfig) -> EngineParts {
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    create_engine(Arc::new(registry), config)
}

/// An ordinary test engine with output safety disabled.
fn engine() -> EngineParts {
    engine_with(EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    })
}

/// Runs past the fade-in and returns one steady buffer, checking audio allocation.
fn render(parts: &mut EngineParts) -> [f32; 512] {
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    for _ in 0..3 {
        #[cfg(debug_assertions)]
        assert_no_alloc::assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
        #[cfg(not(debug_assertions))]
        parts.engine.process(&mut left, &mut right);
    }
    assert_eq!(left, right);
    left
}

/// A bundle source's structural count directly changes output width and Audio Out sums.
#[test]
fn a_structural_edit_recompiles_and_audio_out_sums_voices() {
    let mut parts = engine();
    let source = parts.controller.add_module(&test_modules::VOICES).unwrap();
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    parts
        .controller
        .connect_ports(
            source,
            output!(test_modules::VOICES, "out"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
    parts.controller.commit().unwrap();
    assert_eq!(render(&mut parts), [0.01; 512]);
    let revision = parts.controller.revision();
    parts
        .controller
        .set(source, param!(test_modules::VOICES, "voices"), 8.0)
        .unwrap();
    assert_eq!(parts.controller.revision(), revision.wrapping_add(1));
    let port = parts
        .controller
        .output(source, output!(test_modules::VOICES, "out"))
        .unwrap();
    assert_eq!(
        parts.controller.last_report().width(port),
        Width { voices: 8, sides: 1 }
    );
    let sum = (0..8).map(|voice| 0.01 + voice as f32 * 0.01).sum::<f32>();
    assert_eq!(render(&mut parts), [sum; 512]);
    parts
        .controller
        .set(source, param!(test_modules::VOICES, "voices"), 1.0)
        .unwrap();
    assert_eq!(render(&mut parts), [0.01; 512]);
}

/// Downmix control inputs copy per voice; a narrower bundle reads defaults beyond its end.
#[test]
fn ordinary_modules_copy_and_pad_narrower_bundles() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let four = c.add_module(&test_modules::VOICES).unwrap();
    let eight = c.add_module(&test_modules::VOICES).unwrap();
    let add = c.add_module(&math::ADD).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(four, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.set(eight, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.connect_ports(four, output!(test_modules::VOICES, "out"), add, input!(math::ADD, "a"))
        .unwrap();
    c.connect_ports(eight, output!(test_modules::VOICES, "out"), add, input!(math::ADD, "b"))
        .unwrap();
    c.connect_ports(add, output!(math::ADD, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(
        c.last_report()
            .width(c.output(add, output!(math::ADD, "out")).unwrap())
            .voices,
        8
    );
    let sum = (0..8)
        .map(|v| (0.01 + v as f32 * 0.01) + if v < 4 { 0.01 + v as f32 * 0.01 } else { 0.0 })
        .sum::<f32>();
    assert_eq!(render(&mut parts), [sum; 512]);
}

/// A mono source fans out to every copy, without making the source polyphonic.
#[test]
fn mono_fans_out_to_every_voice() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let bundle = c.add_module(&test_modules::VOICES).unwrap();
    let mono = c.add_module(&test_modules::LINEAR).unwrap();
    let add = c.add_module(&math::ADD).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(bundle, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(mono, param!(test_modules::LINEAR, "level"), 0.02).unwrap();
    c.connect_ports(
        bundle,
        output!(test_modules::VOICES, "out"),
        add,
        input!(math::ADD, "a"),
    )
    .unwrap();
    c.connect_ports(mono, output!(test_modules::LINEAR, "out"), add, input!(math::ADD, "b"))
        .unwrap();
    c.connect_ports(add, output!(math::ADD, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(
        c.last_report()
            .width(c.output(mono, output!(test_modules::LINEAR, "out")).unwrap()),
        Width::MONO
    );
    let sum = (0..8).map(|v| (0.01 + v as f32 * 0.01) + 0.02).sum::<f32>();
    assert_eq!(render(&mut parts), [sum; 512]);
}

/// The controller refuses audio-thread modulation and MIDI mappings on structure.
#[test]
fn structural_parameters_refuse_live_targets() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let error = c
        .assign(
            source,
            output!(test_modules::VOICES, "out"),
            source,
            param!(test_modules::VOICES, "voices"),
            0.5,
        )
        .unwrap_err();
    assert!(error.to_string().contains("voices"));
    let error = c
        .map_midi_param(
            MidiControl {
                channel: 0,
                controller: 12,
            },
            source,
            param!(test_modules::VOICES, "voices"),
        )
        .unwrap_err();
    assert!(error.to_string().contains("changes the graph"));
}

/// A shortage of copy slots leaves the old values, report, and sound in place.
#[test]
fn a_failed_structural_edit_preserves_the_running_graph() {
    let mut parts = engine_with(EngineConfig {
        max_modules: 4,
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    });
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let add = c.add_module(&math::ADD).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        add,
        input!(math::ADD, "a"),
    )
    .unwrap();
    c.connect_ports(add, output!(math::ADD, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let before = render(&mut parts);
    assert!(
        parts
            .controller
            .set(source, param!(test_modules::VOICES, "voices"), 8.0)
            .is_err()
    );
    let node = parts.controller.graph().node(source).unwrap();
    assert_eq!(node.params[param!(test_modules::VOICES, "voices").index()], 1.0);
    assert_eq!(
        parts.controller.last_report().width(
            parts
                .controller
                .output(source, output!(test_modules::VOICES, "out"))
                .unwrap()
        ),
        Width::MONO
    );
    assert_eq!(render(&mut parts), before);
}

/// A parameter assignment from a bundle does not widen its otherwise mono target.
#[test]
fn bundle_modulation_does_not_widen_its_target() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let target = c.add_module(&test_modules::LINEAR).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(source, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.assign(
        source,
        output!(test_modules::VOICES, "out"),
        target,
        param!(test_modules::LINEAR, "level"),
        0.5,
    )
    .unwrap();
    c.connect_ports(
        target,
        output!(test_modules::LINEAR, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.commit().unwrap();
    assert_eq!(
        c.last_report()
            .width(c.output(target, output!(test_modules::LINEAR, "out")).unwrap()),
        Width::MONO
    );
    assert!(render(&mut parts).iter().all(|value| value.is_finite()));
}

/// The harness feeds every voice and reads every output at all required block sizes.
#[test]
fn bundle_harness_checks_each_voice_and_live_capacity() {
    let harness = kudelma_test::Harness::new(&test_modules::VOICES)
        .frames(1024)
        .param(param!(test_modules::VOICES, "voices"), 8.0)
        .bundle_input(
            input!(test_modules::VOICES, "in"),
            (0..8)
                .map(|voice| kudelma_test::Signal::constant(voice as f32 * 0.02))
                .collect(),
        );
    let rendered = harness.check_block_sizes();
    for voice in 0..8 {
        let expected = 0.01 + voice as f32 * 0.01 + voice as f32 * 0.02;
        assert_eq!(
            rendered.voice_output(output!(test_modules::VOICES, "out"), voice, 0),
            &[expected; 1024]
        );
    }
    harness.check_reset();
    assert!(harness.check_copy_state(400));
    let resized = kudelma_test::Harness::new(&test_modules::VOICES)
        .frames(1024)
        .param(param!(test_modules::VOICES, "voices"), 8.0)
        .param_at(512.0 / 48_000.0, param!(test_modules::VOICES, "voices"), 4.0)
        .check_block_sizes();
    assert!(
        resized.voice_output(output!(test_modules::VOICES, "out"), 7, 0)[..512]
            .iter()
            .all(|&value| value > 0.0)
    );
    assert_eq!(
        &resized.voice_output(output!(test_modules::VOICES, "out"), 7, 0)[512..],
        &[0.0; 512]
    );
}

/// Feedback delays have separate state per voice and survive a width change.
#[test]
fn a_feedback_loop_carries_every_voice() {
    let mut parts = engine();
    // Finish the output fade before connecting the exact-value test graph.
    render(&mut parts);
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let add = c.add_module(&math::ADD).unwrap();
    let delay = c.add_module(&io::UNIT_DELAY).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(source, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        add,
        input!(math::ADD, "a"),
    )
    .unwrap();
    c.connect_ports(delay, output!(io::UNIT_DELAY, "out"), add, input!(math::ADD, "b"))
        .unwrap();
    c.connect_ports(add, output!(math::ADD, "out"), delay, input!(io::UNIT_DELAY, "in"))
        .unwrap();
    c.connect_ports(delay, output!(io::UNIT_DELAY, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(
        c.last_report()
            .width(c.output(delay, output!(io::UNIT_DELAY, "out")).unwrap())
            .voices,
        4
    );
    assert_eq!(c.last_report().loops.len(), 1);
    let mut state = [0.0; 8];
    let mut left = [0.0; 4];
    let mut right = [0.0; 4];
    #[cfg(debug_assertions)]
    assert_no_alloc::assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    #[cfg(not(debug_assertions))]
    parts.engine.process(&mut left, &mut right);
    for actual in left {
        assert_eq!(actual, state[..4].iter().sum::<f32>());
        for (voice, value) in state[..4].iter_mut().enumerate() {
            *value += 0.01 + voice as f32 * 0.01;
        }
    }
    assert_eq!(left, right);
    parts
        .controller
        .set(source, param!(test_modules::VOICES, "voices"), 8.0)
        .unwrap();
    for _ in 0..2 {
        let mut left = [0.0];
        let mut right = [0.0];
        #[cfg(debug_assertions)]
        assert_no_alloc::assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
        #[cfg(not(debug_assertions))]
        parts.engine.process(&mut left, &mut right);
        assert_eq!(left[0], state.iter().sum::<f32>());
        assert_eq!(left, right);
        for (voice, value) in state.iter_mut().enumerate() {
            *value += 0.01 + voice as f32 * 0.01;
        }
    }
}

/// Registry validation requires structural counts and still rejects Downmix outputs.
#[test]
fn voice_descriptors_require_structural_counts() {
    static MISSING: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
        params: &[],
        ..test_modules::VOICES
    };
    static DOWNMIX: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
        outputs: &[kudelma_core::PortSpec {
            channels: kudelma_core::Channels::Downmix,
            ..test_modules::VOICES.outputs[0]
        }],
        ..test_modules::VOICES
    };
    assert!(
        Registry::new()
            .register(&MISSING)
            .unwrap_err()
            .to_string()
            .contains("voices")
    );
    assert!(
        Registry::new()
            .register(&DOWNMIX)
            .unwrap_err()
            .to_string()
            .contains("Downmix")
    );
    Registry::new().register(&test_modules::VOICES).unwrap();
}

/// Stereo-aware modules run once per voice and preserve both sides of each voice.
#[test]
fn stereo_sides_multiply_with_voices_without_downmixing_them() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let left_source = c.add_module(&test_modules::VOICES).unwrap();
    let right_source = c.add_module(&test_modules::VOICES).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    let split = c.add_module(&mix::SPLIT).unwrap();
    let rejoin = c.add_module(&mix::JOIN).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(left_source, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(right_source, param!(test_modules::VOICES, "voices"), 4.0)
        .unwrap();
    c.connect_ports(
        left_source,
        output!(test_modules::VOICES, "out"),
        join,
        input!(mix::JOIN, "left"),
    )
    .unwrap();
    c.connect_ports(
        right_source,
        output!(test_modules::VOICES, "out"),
        join,
        input!(mix::JOIN, "right"),
    )
    .unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), split, input!(mix::SPLIT, "in"))
        .unwrap();
    c.connect_ports(split, output!(mix::SPLIT, "left"), rejoin, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(split, output!(mix::SPLIT, "right"), rejoin, input!(mix::JOIN, "right"))
        .unwrap();
    c.connect_ports(rejoin, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(
        c.last_report()
            .width(c.output(join, output!(mix::JOIN, "out")).unwrap()),
        Width { voices: 8, sides: 2 }
    );
    assert_eq!(
        c.last_report()
            .width(c.output(split, output!(mix::SPLIT, "left")).unwrap()),
        Width { voices: 8, sides: 1 }
    );
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    for _ in 0..3 {
        parts.engine.process(&mut left, &mut right);
    }
    let sum = |count| (0..count).map(|voice| 0.01 + voice as f32 * 0.01).sum::<f32>();
    assert_eq!(left, [sum(8); 512]);
    assert_eq!(right, [sum(4); 512]);
}

/// A sine per pitch, with adjacent voices one semitone apart.
fn tuned_sines(c: &mut kudelma_core::Controller, voices: f32, first_pitch: f32) -> ModuleId {
    let pitch = c.add_module(&test_modules::VOICES).unwrap();
    c.set(pitch, param!(test_modules::VOICES, "voices"), voices).unwrap();
    c.set(pitch, param!(test_modules::VOICES, "value"), first_pitch)
        .unwrap();
    let phase = c.add_module(&phase::PHASE).unwrap();
    let sine = c.add_module(&osc::SINE).unwrap();
    c.connect_ports(
        pitch,
        output!(test_modules::VOICES, "out"),
        phase,
        input!(phase::PHASE, "pitch"),
    )
    .unwrap();
    c.connect_ports(phase, output!(phase::PHASE, "phase"), sine, input!(osc::SINE, "phase"))
        .unwrap();
    sine
}

/// Plays one voice of the stereo chain, or its isolated mono reference
/// for the given side's starting pitch.
fn play_filtered_voice(voice: usize, block: usize, first_pitch: Option<f32>) -> [Vec<u32>; 2] {
    const PITCHES: [f32; 2] = [0.01, 0.13];
    const FRAMES: usize = 1024;
    let mut parts = engine();
    let c = &mut parts.controller;
    let (source, source_out) = if let Some(pitch) = first_pitch {
        (
            tuned_sines(c, 1.0, pitch + voice as f32 * 0.01),
            output!(osc::SINE, "out"),
        )
    } else {
        let left = tuned_sines(c, 8.0, PITCHES[0]);
        let right = tuned_sines(c, 8.0, PITCHES[1]);
        let join = c.add_module(&mix::JOIN).unwrap();
        c.connect_ports(left, output!(osc::SINE, "out"), join, input!(mix::JOIN, "left"))
            .unwrap();
        c.connect_ports(right, output!(osc::SINE, "out"), join, input!(mix::JOIN, "right"))
            .unwrap();
        (join, output!(mix::JOIN, "out"))
    };
    let filter = c.add_module(&filter::SVF).unwrap();
    let amplifier = c.add_module(&level::AMP).unwrap();
    c.set(amplifier, param!(level::AMP, "gain"), 0.25).unwrap();
    c.connect_ports(source, source_out, filter, input!(filter::SVF, "in"))
        .unwrap();
    c.connect_ports(
        filter,
        output!(filter::SVF, "low_pass"),
        amplifier,
        input!(level::AMP, "in"),
    )
    .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    if first_pitch.is_none() {
        let split = c.add_module(&voice::SPLIT).unwrap();
        c.set(split, param!(voice::SPLIT, "first"), (voice + 1) as f32).unwrap();
        c.connect_ports(amplifier, output!(level::AMP, "out"), split, input!(voice::SPLIT, "in"))
            .unwrap();
        c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    } else {
        c.connect_ports(amplifier, output!(level::AMP, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    }
    c.commit().unwrap();
    if first_pitch.is_none() {
        let report = c.last_report();
        for (module, port) in [
            (filter, output!(filter::SVF, "low_pass")),
            (amplifier, output!(level::AMP, "out")),
        ] {
            assert!(
                report.runs_per_channel(module),
                "{module:?} runs separately on each side"
            );
            let width = report.width(c.output(module, port).unwrap());
            assert_eq!(width, Width { voices: 8, sides: 2 }, "{module:?}: 16 copies");
        }
    }
    let mut left = [0.0_f32; FRAMES];
    let mut right = [0.0_f32; FRAMES];
    for (left, right) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        parts.engine.process(left, right);
    }
    [left.map(f32::to_bits).to_vec(), right.map(f32::to_bits).to_vec()]
}

/// Each of the 16 filter and amplifier copies sounds bit-identical to
/// processing its side alone, at every required block size.
#[test]
fn stereo_inside_eight_voices_matches_sixteen_mono_chains() {
    for voice in 0..8 {
        let [left, _] = play_filtered_voice(voice, 1, Some(0.01));
        let [right, _] = play_filtered_voice(voice, 1, Some(0.13));
        assert!(left.iter().any(|&sample| f32::from_bits(sample).abs() > 0.01));
        assert!(right.iter().any(|&sample| f32::from_bits(sample).abs() > 0.01));
        assert_ne!(left, right, "the two sides carry different signals");
        let expected = [left, right];
        for block in kudelma_test::BLOCK_SIZES {
            let actual = play_filtered_voice(voice, block, None);
            for (side, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
                let mismatch = actual.iter().zip(expected).position(|(a, b)| a != b);
                assert_eq!(
                    mismatch, None,
                    "voice {voice}, side {side}, block {block}: first differing frame"
                );
            }
        }
    }
}

/// Eight seeded copies differ and stay repeatable when the engine supplies voice identity.
#[test]
fn eight_seeded_voices_differ_and_repeat() {
    let play = || {
        let mut registry = Registry::new();
        register_all(&mut registry).unwrap();
        test_modules::register(&mut registry).unwrap();
        let mut parts = create_engine(
            Arc::new(registry),
            EngineConfig {
                output_safety: OutputSafety::Off,
                ..EngineConfig::default()
            },
        );
        let c = &mut parts.controller;
        let source = c.add_module(&test_modules::VOICES).unwrap();
        let random = c.add_module(&rand::RANDOM).unwrap();
        let split = c.add_module(&voice::SPLIT).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(source, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
        c.set(source, param!(test_modules::VOICES, "value"), 0.7).unwrap();
        c.connect_ports(
            source,
            output!(test_modules::VOICES, "out"),
            random,
            input!(rand::RANDOM, "trigger"),
        )
        .unwrap();
        c.connect_ports(random, output!(rand::RANDOM, "out"), split, input!(voice::SPLIT, "in"))
            .unwrap();
        c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        let mut values = Vec::new();
        for voice in 1..=8 {
            parts
                .controller
                .set(split, param!(voice::SPLIT, "first"), voice as f32)
                .unwrap();
            values.push(render(&mut parts)[511]);
        }
        values
    };
    let first = play();
    assert_eq!(play(), first);
    for (i, value) in first.iter().enumerate() {
        assert!(!first[..i].contains(value));
    }
}

/// Voice spread in Random gives both sides of a voice one offset (ADR-0045).
/// One 8-voice source feeds both inputs of Join, so each voice is stereo with
/// equal sides, and Voice spread runs as one copy per side of each voice. The
/// test reads each voice's two sides through Voice split's `out1`, with
/// `first` set to that voice, into Audio Out's left and right. Per voice, `out - in` is not 0, differs from the
/// other voices', and is the same on both sides. It compares `out - in`
/// because the source already differs per voice.
#[test]
fn voice_spread_gives_both_sides_of_a_voice_one_random_offset() {
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(
        Arc::new(registry),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::default()
        },
    );
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    let spread = c.add_module(&voice::SPREAD).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(source, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(spread, param!(voice::SPREAD, "mode"), 2.0).unwrap();
    c.set(spread, param!(voice::SPREAD, "amount"), 0.05).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        join,
        input!(mix::JOIN, "left"),
    )
    .unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        join,
        input!(mix::JOIN, "right"),
    )
    .unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), spread, input!(voice::SPREAD, "in"))
        .unwrap();
    c.connect_ports(spread, output!(voice::SPREAD, "out"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(
        c.last_report()
            .width(c.output(spread, output!(voice::SPREAD, "out")).unwrap()),
        Width { voices: 8, sides: 2 }
    );
    let mut offsets = Vec::new();
    for voice in 0..8 {
        parts
            .controller
            .set(split, param!(voice::SPLIT, "first"), voice as f32 + 1.0)
            .unwrap();
        let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
        for _ in 0..3 {
            parts.engine.process(&mut left, &mut right);
        }
        let input = 0.01 + voice as f32 * 0.01;
        let (left, right) = (left[511] - input, right[511] - input);
        assert_eq!(
            left.to_bits(),
            right.to_bits(),
            "voice {}: {left} and {right}",
            voice + 1
        );
        assert_ne!(left, 0.0, "voice {}", voice + 1);
        assert!(!offsets.contains(&left), "voice {} repeats {left}", voice + 1);
        offsets.push(left);
    }
}

/// Voice spread places its voices again when a running patch changes its
/// voice count. A 4-voice source feeds Voice spread, and Voice split reads
/// voice 2. In Even, voice 2 sits at its share of 4 voices, then at its share
/// of 8 once the source has 8, on the same running engine. In Random, voice
/// 2 keeps its offset, since its draw does not depend on the count.
#[test]
fn voice_spread_places_its_voices_again_when_the_count_changes() {
    let play = |mode: f32| {
        let mut parts = engine();
        let c = &mut parts.controller;
        let source = c.add_module(&test_modules::VOICES).unwrap();
        let spread = c.add_module(&voice::SPREAD).unwrap();
        let split = c.add_module(&voice::SPLIT).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(source, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
        c.set(spread, param!(voice::SPREAD, "mode"), mode).unwrap();
        c.set(spread, param!(voice::SPREAD, "amount"), 0.1).unwrap();
        c.set(split, param!(voice::SPLIT, "first"), 2.0).unwrap();
        c.connect_ports(
            source,
            output!(test_modules::VOICES, "out"),
            spread,
            input!(voice::SPREAD, "in"),
        )
        .unwrap();
        c.connect_ports(spread, output!(voice::SPREAD, "out"), split, input!(voice::SPLIT, "in"))
            .unwrap();
        c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        // `test.voices` gives voice 2 0.01 plus 0.01.
        let input = 0.01 + 0.01;
        let four = render(&mut parts)[511] - input;
        parts
            .controller
            .set(source, param!(test_modules::VOICES, "voices"), 8.0)
            .unwrap();
        let eight = render(&mut parts)[511] - input;
        (four, eight)
    };
    let (four, eight) = play(0.0);
    let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
    let expected = 0.1 * kudelma_dsp::blend::spread_offset(1, 4);
    assert!(close(four, expected), "Even, 4 voices: {four}, expected {expected}");
    let expected = 0.1 * kudelma_dsp::blend::spread_offset(1, 8);
    assert!(close(eight, expected), "Even, 8 voices: {eight}, expected {expected}");

    let (four, eight) = play(2.0);
    assert_ne!(four, 0.0, "Random gives voice 2 an offset");
    assert_eq!(four, eight, "Random keeps voice 2's offset");
}

/// A modulated `first` on Voice split moves its outputs on the sample. A gate
/// from Compare, high while a sine is above 0, raises `first` from 1 to 2, so
/// `out1` plays voice 2 while the gate is high. Join puts `out1` on the left
/// and the gate on the right, so the test compares them frame by frame.
#[test]
fn a_modulated_first_moves_the_split_outputs_on_the_sample() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let sine = c.add_module(&osc::SINE).unwrap();
    let compare = c.add_module(&logic::COMPARE).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(source, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        split,
        input!(voice::SPLIT, "in"),
    )
    .unwrap();
    c.connect_ports(sine, output!(osc::SINE, "out"), compare, input!(logic::COMPARE, "a"))
        .unwrap();
    // `first` spans 1 to 16, so a fifteenth of the way is one voice.
    c.assign(
        compare,
        output!(logic::COMPARE, "gate"),
        split,
        param!(voice::SPLIT, "first"),
        1.0 / 15.0,
    )
    .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), join, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(
        compare,
        output!(logic::COMPARE, "gate"),
        join,
        input!(mix::JOIN, "right"),
    )
    .unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    for _ in 0..3 {
        parts.engine.process(&mut left, &mut right);
    }
    let mut edges = 0;
    for frame in 0..512 {
        let expected = if right[frame] > 0.5 { 0.02 } else { 0.01 };
        assert_eq!(left[frame], expected, "frame {frame}, gate {}", right[frame]);
        if frame > 0 && right[frame] != right[frame - 1] {
            edges += 1;
        }
    }
    assert!(edges >= 4, "the gate changes inside the block: {edges} edges");
}

/// A stereo bundle into Voice split gives stereo outputs: each output carries
/// both sides of its voice. Two sources with different values make the sides
/// differ, and Audio Out shows `out3`'s two sides.
#[test]
fn a_stereo_bundle_gives_stereo_split_outputs() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let left_source = c.add_module(&test_modules::VOICES).unwrap();
    let right_source = c.add_module(&test_modules::VOICES).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(left_source, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(right_source, param!(test_modules::VOICES, "voices"), 8.0)
        .unwrap();
    c.set(right_source, param!(test_modules::VOICES, "value"), 0.5).unwrap();
    c.set(split, param!(voice::SPLIT, "first"), 2.0).unwrap();
    c.connect_ports(
        left_source,
        output!(test_modules::VOICES, "out"),
        join,
        input!(mix::JOIN, "left"),
    )
    .unwrap();
    c.connect_ports(
        right_source,
        output!(test_modules::VOICES, "out"),
        join,
        input!(mix::JOIN, "right"),
    )
    .unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out3"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    for key in [output!(voice::SPLIT, "out1"), output!(voice::SPLIT, "out8")] {
        assert_eq!(
            c.last_report().width(c.output(split, key).unwrap()),
            Width { voices: 1, sides: 2 },
            "{key}"
        );
    }
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    for _ in 0..3 {
        parts.engine.process(&mut left, &mut right);
    }
    // `out3` is voice 4: 0.03 above each source's value.
    assert_eq!(left, [0.01 + 0.03; 512]);
    assert_eq!(right, [0.5 + 0.03; 512]);
}

/// Queue pressure rejects a structural edit before changing graph values or schedule.
#[test]
fn a_full_command_queue_preserves_structural_values() {
    let mut parts = engine_with(EngineConfig {
        command_capacity: 4,
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    });
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let add = c.add_module(&math::ADD).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        add,
        input!(math::ADD, "a"),
    )
    .unwrap();
    c.connect_ports(add, output!(math::ADD, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let before = render(&mut parts);
    assert!(matches!(
        parts
            .controller
            .set(source, param!(test_modules::VOICES, "voices"), 8.0),
        Err(kudelma_core::KudelmaError::QueueFull)
    ));
    assert_eq!(parts.controller.graph().node(source).unwrap().params[0], 1.0);
    assert_eq!(render(&mut parts), before);
}

/// Invalid saved mappings are refused with their controller and parameter named.
#[test]
fn a_patch_mapping_a_structural_parameter_is_refused() {
    let patch = kudelma_patch::Patch::from_ron(
        r#"Patch(version: 1,
        modules: [(id: 1, kind: "test.voices@1")],
        midi: [(target: (1, "voices"), channel: 0, controller: 12)])"#,
    )
    .unwrap();
    let mut parts = engine();
    let message = patch.load_into(&mut parts.controller).unwrap_err().to_string();
    assert!(message.contains("CC 12") && message.contains("voices"), "{message}");
}

/// Stores a structural integer so its callback delivery can be observed in audio.
#[derive(Debug)]
struct StructuralMirror {
    enabled: bool,
}

/// A structural parameter need not be named voices to reach an existing instance.
static STRUCTURAL_MIRROR: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
    id: "test.structural-mirror",
    name: "Structural test mirror",
    inputs: &[],
    outputs: &[kudelma_core::PortSpec {
        channels: kudelma_core::Channels::PerChannel,
        ..test_modules::VOICES.outputs[0]
    }],
    params: &[kudelma_core::ParamSpec {
        name: "enabled",
        label: "Enabled",
        description: "A structural integer value.",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: kudelma_core::ParamOptions::DEFAULT,
    }
    .integer()
    .shapes_graph()],
    panel: kudelma_core::Panel::EMPTY,
    role: kudelma_core::ModuleRole::Dsp(|_| Box::new(StructuralMirror { enabled: false })),
    ..test_modules::VOICES
};

impl StructuralMirror {
    const ENABLED: usize = param_index!(STRUCTURAL_MIRROR, "enabled");
    const SIGNAL_OUT: usize = output_index!(STRUCTURAL_MIRROR, "out");
}

impl kudelma_core::Module for StructuralMirror {
    fn process(&mut self, _: &kudelma_core::ProcessContext<'_>, io: &mut kudelma_core::PortIo<'_>) {
        io.output(Self::SIGNAL_OUT).fill(if self.enabled { 1.0 } else { 0.0 });
    }
    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::ENABLED {
            self.enabled = value >= 0.5;
        }
    }
}

/// The schedule swap delivers a structural value to an already-running module.
#[test]
fn structural_values_reach_existing_instances_at_the_swap() {
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    registry.register(&STRUCTURAL_MIRROR).unwrap();
    let mut parts = create_engine(
        Arc::new(registry),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::default()
        },
    );
    let source = parts.controller.add_module(&STRUCTURAL_MIRROR).unwrap();
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    parts
        .controller
        .connect_ports(
            source,
            output!(STRUCTURAL_MIRROR, "out"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
    parts.controller.commit().unwrap();
    assert_eq!(render(&mut parts), [0.0; 512]);
    parts
        .controller
        .set(source, param!(STRUCTURAL_MIRROR, "enabled"), 1.0)
        .unwrap();
    assert_eq!(render(&mut parts), [1.0; 512]);
}

/// A missing phase voice uses OwnPhase while a real zero phase cable holds zero.
#[test]
fn narrower_phase_bundles_pad_with_own_phase() {
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(
        Arc::new(registry),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::default()
        },
    );
    let c = &mut parts.controller;
    let phases = c.add_module(&test_modules::VOICES).unwrap();
    let pitches = c.add_module(&test_modules::VOICES).unwrap();
    let sine = c.add_module(&osc::SINE).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(phases, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.set(phases, param!(test_modules::VOICES, "value"), 0.0).unwrap();
    c.set(pitches, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.connect_ports(
        phases,
        output!(test_modules::VOICES, "out"),
        sine,
        input!(osc::SINE, "phase"),
    )
    .unwrap();
    c.connect_ports(
        pitches,
        output!(test_modules::VOICES, "out"),
        sine,
        input!(osc::SINE, "pitch"),
    )
    .unwrap();
    c.connect_ports(sine, output!(osc::SINE, "out"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(render(&mut parts), [0.0; 512], "voice 1 has a real zero phase cable");
    parts.controller.set(split, param!(voice::SPLIT, "first"), 5.0).unwrap();
    let own = render(&mut parts);
    assert!(own.iter().any(|value| value.abs() > 0.5), "voice 5 runs its own phase");
}

/// A phase cable drives Euclidean Rhythm in Clock mode voice by voice: a
/// voice past a narrower phase cable counts as unplugged and waits for its
/// clock (ADR-0066).
#[test]
fn a_voice_past_a_narrower_phase_cable_keeps_its_mode() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let phases = c.add_module(&test_modules::VOICES).unwrap();
    let clocks = c.add_module(&test_modules::VOICES).unwrap();
    let euclid = c.add_module(&gate::EUCLID).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(phases, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    // The middle of 16 steps: step 9, a hit of 4 in 16.
    c.set(phases, param!(test_modules::VOICES, "value"), 0.5).unwrap();
    c.set(clocks, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(clocks, param!(test_modules::VOICES, "value"), 0.0).unwrap();
    c.set(euclid, param!(gate::EUCLID, "source"), 1.0).unwrap();
    c.connect_ports(
        phases,
        output!(test_modules::VOICES, "out"),
        euclid,
        input!(gate::EUCLID, "phase"),
    )
    .unwrap();
    c.connect_ports(
        clocks,
        output!(test_modules::VOICES, "out"),
        euclid,
        input!(gate::EUCLID, "clock"),
    )
    .unwrap();
    c.connect_ports(euclid, output!(gate::EUCLID, "gate"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(render(&mut parts), [1.0; 512], "voice 1 follows its phase cable");
    parts.controller.set(split, param!(voice::SPLIT, "first"), 5.0).unwrap();
    assert_eq!(render(&mut parts), [0.0; 512], "voice 5 waits for a clock");
}

/// A phase cable drives the Multi-lane Sequencer in Clock mode voice by
/// voice: a voice past a narrower phase cable counts as unplugged and
/// waits for its clock (ADR-0066). Lane 2's gates are all on in a new
/// module, so the gate shows which voices play.
#[test]
fn a_sequencer_voice_past_a_narrower_phase_cable_keeps_its_mode() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let phases = c.add_module(&test_modules::VOICES).unwrap();
    let clocks = c.add_module(&test_modules::VOICES).unwrap();
    let lanes = c.add_module(&seq::LANES).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(phases, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    // The start of step 9 of 16, where a gate is high.
    c.set(phases, param!(test_modules::VOICES, "value"), 0.5).unwrap();
    c.set(clocks, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(clocks, param!(test_modules::VOICES, "value"), 0.0).unwrap();
    c.set(lanes, param!(seq::LANES, "read"), 1.0).unwrap();
    c.connect_ports(
        phases,
        output!(test_modules::VOICES, "out"),
        lanes,
        input!(seq::LANES, "phase"),
    )
    .unwrap();
    c.connect_ports(
        clocks,
        output!(test_modules::VOICES, "out"),
        lanes,
        input!(seq::LANES, "clock"),
    )
    .unwrap();
    c.connect_ports(lanes, output!(seq::LANES, "gate2"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(render(&mut parts), [1.0; 512], "voice 1 follows its phase cable");
    parts.controller.set(split, param!(voice::SPLIT, "first"), 5.0).unwrap();
    assert_eq!(render(&mut parts), [0.0; 512], "voice 5 waits for a clock");
}

/// A phase chain whose individual copies can be read without summing them.
fn phase_engine() -> (EngineParts, kudelma_core::ModuleId, kudelma_core::ModuleId) {
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(
        Arc::new(registry),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::default()
        },
    );
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let phase = c.add_module(&phase::PHASE).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(source, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        phase,
        input!(phase::PHASE, "pitch"),
    )
    .unwrap();
    c.connect_ports(phase, output!(phase::PHASE, "phase"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    (parts, source, split)
}

/// Increasing width resets added voices while the original voice keeps its running phase.
#[test]
fn added_voices_start_reset_and_surviving_voices_keep_state() {
    let (mut playing, source, split) = phase_engine();
    let (mut reference, _, _) = phase_engine();
    assert_eq!(render(&mut playing), render(&mut reference));
    playing
        .controller
        .set(source, param!(test_modules::VOICES, "voices"), 8.0)
        .unwrap();
    playing
        .controller
        .set(split, param!(voice::SPLIT, "first"), 5.0)
        .unwrap();
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    #[cfg(debug_assertions)]
    assert_no_alloc::assert_no_alloc(|| playing.engine.process(&mut left, &mut right));
    #[cfg(not(debug_assertions))]
    playing.engine.process(&mut left, &mut right);
    assert_eq!(left[0], 0.0, "new voice 5 begins at reset phase");
    #[cfg(debug_assertions)]
    assert_no_alloc::assert_no_alloc(|| reference.engine.process(&mut left, &mut right));
    #[cfg(not(debug_assertions))]
    reference.engine.process(&mut left, &mut right);
    playing
        .controller
        .set(split, param!(voice::SPLIT, "first"), 1.0)
        .unwrap();
    let (mut actual, mut actual_right) = ([0.0; 512], [0.0; 512]);
    #[cfg(debug_assertions)]
    assert_no_alloc::assert_no_alloc(|| playing.engine.process(&mut actual, &mut actual_right));
    #[cfg(not(debug_assertions))]
    playing.engine.process(&mut actual, &mut actual_right);
    #[cfg(debug_assertions)]
    assert_no_alloc::assert_no_alloc(|| reference.engine.process(&mut left, &mut right));
    #[cfg(not(debug_assertions))]
    reference.engine.process(&mut left, &mut right);
    assert_eq!(actual, left, "voice 1 keeps the phase it had before the swap");
}

/// Shrinking returns every removed copy for reuse without freeing on the audio thread.
#[test]
fn removed_voice_copies_return_to_the_control_thread() {
    let mut parts = engine_with(EngineConfig {
        max_modules: 10,
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    });
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let add = c.add_module(&math::ADD).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        add,
        input!(math::ADD, "a"),
    )
    .unwrap();
    c.connect_ports(add, output!(math::ADD, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    render(&mut parts);
    for count in [8.0, 4.0, 8.0, 1.0, 8.0] {
        parts
            .controller
            .set(source, param!(test_modules::VOICES, "voices"), count)
            .unwrap();
        let sum = (0..count as usize).map(|voice| 0.01 + voice as f32 * 0.01).sum::<f32>();
        assert_eq!(render(&mut parts), [sum; 512]);
        parts.controller.collect_garbage();
    }
}

/// Rounded unchanged counts send ordinary edits without compiling or swapping.
#[test]
fn unchanged_structural_values_do_not_swap_schedules() {
    use std::sync::atomic::Ordering;
    let mut parts = engine();
    let source = parts.controller.add_module(&test_modules::VOICES).unwrap();
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    parts
        .controller
        .connect_ports(
            source,
            output!(test_modules::VOICES, "out"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
    parts.controller.commit().unwrap();
    render(&mut parts);
    let revision = parts.controller.revision();
    let swaps = parts.controller.stats().schedule_swaps.load(Ordering::Relaxed);
    parts
        .controller
        .set_params(
            source,
            &[
                (param_index!(test_modules::VOICES, "voices"), 1.4),
                (param_index!(test_modules::VOICES, "value"), 0.02),
            ],
        )
        .unwrap();
    assert_eq!(render(&mut parts), [0.02; 512]);
    assert_eq!(parts.controller.revision(), revision);
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), swaps);
}

/// A Voices output owns its capacity even when an ordinary input carries more voices.
#[test]
fn a_bundle_output_module_is_never_copied() {
    static SOURCE: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
        id: "test.bundle-source-with-input",
        inputs: &[kudelma_core::PortSpec {
            channels: kudelma_core::Channels::Downmix,
            ..test_modules::VOICES.inputs[0]
        }],
        ..test_modules::VOICES
    };
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    registry.register(&SOURCE).unwrap();
    let mut parts = create_engine(
        Arc::new(registry),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::default()
        },
    );
    let c = &mut parts.controller;
    let four = c.add_module(&test_modules::VOICES).unwrap();
    let two = c.add_module(&SOURCE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(four, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.set(two, param!(SOURCE, "voices"), 2.0).unwrap();
    // Downmix owns one input voice; the source fans that value out to both outputs.
    c.connect_ports(four, output!(test_modules::VOICES, "out"), two, input!(SOURCE, "in"))
        .unwrap();
    c.connect_ports(two, output!(SOURCE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(
        c.last_report()
            .width(c.output(two, output!(SOURCE, "out")).unwrap())
            .voices,
        2
    );
    assert_eq!(render(&mut parts), [(0.01f32 + 0.01) + (0.01 + 0.01 + 0.01); 512]);
}

/// Initial structural values leave siblings fresh, preserving their first reset.
#[test]
fn fresh_structural_edits_do_not_publish_an_incomplete_graph() {
    use std::sync::atomic::Ordering;
    let mut parts = engine_with(EngineConfig {
        command_capacity: 4,
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    });
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let smooth = c.add_module(&test_modules::SMOOTH).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set_params(
        source,
        &[
            (param_index!(test_modules::VOICES, "voices"), 8.0),
            (param_index!(test_modules::VOICES, "value"), 0.02),
        ],
    )
    .unwrap();
    c.set(smooth, param!(test_modules::SMOOTH, "level"), 0.25).unwrap();
    c.connect_ports(
        smooth,
        output!(test_modules::SMOOTH, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    assert!(c.has_uncommitted_changes());
    assert_eq!(c.stats().schedule_swaps.load(Ordering::Relaxed), 0);
    c.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    parts.engine.process(&mut left, &mut right);
    // After the fade, the very first buffer is already at the initial target.
    assert_eq!(left[511], 0.25);
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), 1);
}

/// An ordinary edit reaches copies queued before the swap had room.
#[test]
fn queued_voice_copies_start_with_the_latest_ordinary_value() {
    use kudelma_core::{KudelmaError, ProbeKind};
    let mut parts = engine_with(EngineConfig {
        command_capacity: 3,
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    });
    // Audio Out first, so its instance has left the queue.
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    parts.controller.commit().unwrap();
    render(&mut parts);
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let scale = c.add_module(&level::SCALE).unwrap();
    c.set(source, param!(test_modules::VOICES, "value"), 0.0).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        scale,
        input!(level::SCALE, "in"),
    )
    .unwrap();
    c.connect_ports(scale, output!(level::SCALE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(render(&mut parts), [0.0; 512]);

    let c = &mut parts.controller;
    let port = c.output(scale, output!(level::SCALE, "out")).unwrap();
    c.add_probe(port, ProbeKind::Scope).unwrap(); // Keep the width edit staged.
    c.set(source, param!(test_modules::VOICES, "voices"), 5.0).unwrap();
    assert!(matches!(c.commit(), Err(KudelmaError::QueueFull)));
    assert_eq!(c.slots_of(scale), 4, "three copies were already queued");
    assert!(matches!(
        c.set(scale, param!(level::SCALE, "offset"), 0.25),
        Err(KudelmaError::QueueFull)
    ));
    let node = c.graph().node(scale).unwrap();
    assert_eq!(node.params[param!(level::SCALE, "offset").index()], 0.0);
    assert_eq!(render(&mut parts), [0.0; 512]);

    let c = &mut parts.controller;
    c.set(scale, param!(level::SCALE, "offset"), 0.125).unwrap();
    assert_eq!(c.commit().unwrap().width(port).voices, 5);
    // The pending edit, one remaining insert, and the swap use all three
    // commands. Every voice, including the three queued early, adds 0.125.
    let sum = (0..5).map(|voice| voice as f32 * 0.01 + 0.125).sum::<f32>();
    assert_eq!(render(&mut parts), [sum; 512]);
}

/// Dirty live graphs keep count edits staged until their owner's explicit commit.
#[test]
fn dirty_live_graphs_do_not_publish_structural_edits_early() {
    use std::sync::atomic::Ordering;
    let mut parts = engine();
    let source = parts.controller.add_module(&test_modules::VOICES).unwrap();
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    parts
        .controller
        .connect_ports(
            source,
            output!(test_modules::VOICES, "out"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
    parts.controller.commit().unwrap();
    render(&mut parts);
    let swaps = parts.controller.stats().schedule_swaps.load(Ordering::Relaxed);
    let smooth = parts.controller.add_module(&test_modules::SMOOTH).unwrap();
    parts
        .controller
        .set(source, param!(test_modules::VOICES, "voices"), 8.0)
        .unwrap();
    parts
        .controller
        .set(smooth, param!(test_modules::SMOOTH, "level"), 0.25)
        .unwrap();
    assert_eq!(render(&mut parts), [0.01; 512]);
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), swaps);
    parts.controller.commit().unwrap();
    assert!(render(&mut parts)[511] > 0.3);
}

/// Several non-default source counts load with one swap and a bounded command queue.
#[test]
fn loading_polyphonic_sources_commits_once() {
    use std::sync::atomic::Ordering;
    let patch = kudelma_patch::Patch::from_ron(
        r#"Patch(version: 1, modules: [
        (id: 1, kind: "test.voices@1", params: {"voices": 8.0, "value": 0.02}),
        (id: 2, kind: "test.voices@1", params: {"voices": 8.0, "value": 0.03}),
        (id: 3, kind: "test.voices@1", params: {"voices": 8.0, "value": 0.04})])"#,
    )
    .unwrap();
    let mut parts = engine_with(EngineConfig {
        command_capacity: 5,
        ..EngineConfig::default()
    });
    patch.load_into(&mut parts.controller).unwrap();
    for id in 1..=3 {
        let node = parts
            .controller
            .graph()
            .node(kudelma_core::ModuleId(id))
            .expect("loaded source");
        assert_eq!(node.params[param_index!(test_modules::VOICES, "voices")], 8.0);
        assert_eq!(
            parts
                .controller
                .last_report()
                .width(
                    parts
                        .controller
                        .output(kudelma_core::ModuleId(id), output!(test_modules::VOICES, "out"))
                        .unwrap()
                )
                .voices,
            8
        );
    }
    render(&mut parts);
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), 1);
}

/// Flat insertion stages modules and links without publishing a schedule.
#[test]
fn adding_a_flat_polyphonic_patch_does_not_commit() {
    use std::sync::atomic::Ordering;
    let patch = kudelma_patch::Patch::from_ron(
        r#"Patch(version: 1, modules: [
        (id: 1, kind: "test.voices@1", params: {"voices": 8.0})])"#,
    )
    .unwrap();
    let mut parts = engine();
    let flat = patch
        .flatten(parts.controller.registry(), &mut kudelma_patch::flatten::FlatIds::new())
        .unwrap();
    flat.add_to(&mut parts.controller, &|id| kudelma_core::ModuleId(id.0 + 100))
        .unwrap();
    render(&mut parts);
    assert!(parts.controller.has_uncommitted_changes());
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), 0);
    parts.controller.commit().unwrap();
    render(&mut parts);
    assert_eq!(parts.controller.stats().schedule_swaps.load(Ordering::Relaxed), 1);
}

/// Unsynced MIDI cannot replace a batch's initial value on newly added voice copies.
#[test]
fn structural_batches_compile_the_screen_value_after_midi_feedback() {
    static MIRROR: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
        id: "test.poly-smooth",
        inputs: &[kudelma_core::PortSpec {
            channels: kudelma_core::Channels::Downmix,
            ..test_modules::VOICES.inputs[0]
        }],
        ..test_modules::SMOOTH
    };
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    registry.register(&MIRROR).unwrap();
    let mut parts = create_engine(
        Arc::new(registry),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::default()
        },
    );
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let mirror = c.add_module(&MIRROR).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        mirror,
        input!(MIRROR, "in"),
    )
    .unwrap();
    c.connect_ports(mirror, output!(MIRROR, "out"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.map_midi_param(
        MidiControl {
            channel: 0,
            controller: 12,
        },
        mirror,
        param!(MIRROR, "level"),
    )
    .unwrap();
    c.commit().unwrap();
    render(&mut parts);
    assert!(parts.midi.send(kudelma_core::MidiEvent::control_change(0, 0, 12, 127)));
    render(&mut parts);
    parts
        .controller
        .set_params_across(&[
            (source, param_index!(test_modules::VOICES, "voices"), 2.0),
            (mirror, param_index!(MIRROR, "level"), 0.25),
        ])
        .unwrap();
    parts.controller.set(split, param!(voice::SPLIT, "first"), 2.0).unwrap();
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    parts.engine.process(&mut left, &mut right);
    assert_eq!(left, [0.25; 512]);
    assert_eq!(
        parts.controller.graph().node(mirror).unwrap().params[param_index!(MIRROR, "level")],
        0.25
    );
}

/// Bundle-aware modules cannot declare inputs whose implicit copying cannot happen.
#[test]
fn bundle_descriptors_refuse_per_channel_and_stereo_inputs() {
    for channels in [kudelma_core::Channels::PerChannel, kudelma_core::Channels::Stereo] {
        let descriptor = kudelma_core::ModuleDescriptor {
            inputs: Box::leak(Box::new([kudelma_core::PortSpec {
                channels,
                ..test_modules::VOICES.inputs[0]
            }])),
            ..test_modules::VOICES
        };
        let message = Registry::new()
            .register(Box::leak(Box::new(descriptor)))
            .unwrap_err()
            .to_string();
        assert!(message.contains("Voices or Downmix"), "{message}");
    }
}

/// A hand-edited structural modulation error names the patch target before remapping.
#[test]
fn structural_modulation_errors_name_the_patch_target() {
    let patch = kudelma_patch::Patch::from_ron(
        r#"Patch(version: 1,
        modules: [(id: 1, kind: "test.linear@1"), (id: 7, kind: "test.voices@1")],
        modulation: [(source: (1, "out"), target: (7, "voices"), depth: 0.5)])"#,
    )
    .unwrap();
    let mut parts = engine();
    let flat = patch
        .flatten(parts.controller.registry(), &mut kudelma_patch::flatten::FlatIds::new())
        .unwrap();
    let error = flat
        .add_to(&mut parts.controller, &|id| kudelma_core::ModuleId(id.0 + 100))
        .unwrap_err();
    assert!(
        matches!(error, kudelma_patch::PatchError::StructuralModulationTarget {
        module: 7, ref param,
    } if param == "voices"),
        "{error}"
    );
}

/// A padded sidechain uses the local signal, while existing sidechain voices still key externally.
#[test]
fn padded_dynamics_sidechains_use_the_voices_own_signal() {
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(
        Arc::new(registry),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::default()
        },
    );
    let c = &mut parts.controller;
    let audio = c.add_module(&test_modules::VOICES).unwrap();
    let side = c.add_module(&test_modules::VOICES).unwrap();
    let dynamics = c.add_module(&dynamics::DYNAMICS).unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(audio, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(audio, param!(test_modules::VOICES, "value"), 0.7).unwrap();
    c.set(side, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.set(side, param!(test_modules::VOICES, "value"), 0.0).unwrap();
    c.connect_ports(
        audio,
        output!(test_modules::VOICES, "out"),
        dynamics,
        input!(dynamics::DYNAMICS, "in"),
    )
    .unwrap();
    c.connect_ports(
        side,
        output!(test_modules::VOICES, "out"),
        dynamics,
        input!(dynamics::DYNAMICS, "sidechain"),
    )
    .unwrap();
    c.connect_ports(
        dynamics,
        output!(dynamics::DYNAMICS, "factor"),
        split,
        input!(voice::SPLIT, "in"),
    )
    .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(
        render(&mut parts),
        [1.0; 512],
        "voice 1 keys from silent external input"
    );
    parts.controller.set(split, param!(voice::SPLIT, "first"), 5.0).unwrap();
    assert!(
        render(&mut parts).iter().all(|&gain| gain < 0.8),
        "voice 5 keys from its loud signal"
    );
}

/// A voice past the end of a narrower bundle on an input whose default is
/// a normal of 1 reads that 1: four level voices into an eight-voice
/// Amplifier leave voices 5 to 8 at unity (polyphony rule 6).
#[test]
fn a_voice_past_a_narrower_level_bundle_plays_at_unity() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let signal = c.add_module(&test_modules::VOICES).unwrap();
    let level = c.add_module(&test_modules::VOICES).unwrap();
    let amp = c.add_module(&level::AMP).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(signal, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(level, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.set(level, param!(test_modules::VOICES, "value"), 0.5).unwrap();
    c.connect_ports(
        signal,
        output!(test_modules::VOICES, "out"),
        amp,
        input!(level::AMP, "in"),
    )
    .unwrap();
    c.connect_ports(
        level,
        output!(test_modules::VOICES, "out"),
        amp,
        input!(level::AMP, "level"),
    )
    .unwrap();
    c.connect_ports(amp, output!(level::AMP, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let sum = (0..8)
        .map(|v| {
            let input = 0.01 + v as f32 * 0.01;
            let gain = if v < 4 { 0.5 + v as f32 * 0.01 } else { 1.0 };
            input * gain
        })
        .sum::<f32>();
    let played = render(&mut parts);
    assert!((played[511] - sum).abs() < 1e-6, "{} != {sum}", played[511]);
}

/// A bundle consumer reads the declared gate normal beyond a narrower cable.
/// Stereo control sides cannot widen a mono signal's merged output.
#[test]
fn merge_padding_and_stereo_width_come_from_the_signal_input() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let gates = c.add_module(&test_modules::VOICES).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    let merge = c.add_module(&voice::MERGE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(source, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.set(gates, param!(test_modules::VOICES, "voices"), 2.0).unwrap();
    c.set(merge, param!(voice::MERGE, "mode"), 4.0).unwrap();
    c.connect_ports(
        gates,
        output!(test_modules::VOICES, "out"),
        join,
        input!(mix::JOIN, "left"),
    )
    .unwrap();
    c.connect_ports(
        gates,
        output!(test_modules::VOICES, "out"),
        join,
        input!(mix::JOIN, "right"),
    )
    .unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        merge,
        input!(voice::MERGE, "in"),
    )
    .unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), merge, input!(voice::MERGE, "gate"))
        .unwrap();
    c.connect_ports(merge, output!(voice::MERGE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(
        c.last_report()
            .width(c.output(merge, output!(voice::MERGE, "out")).unwrap()),
        Width::MONO
    );
    assert_eq!(render(&mut parts), [0.04; 512]);
}

/// Removed voices forget gate history, so re-added normalled gates rise anew.
#[test]
fn merge_last_recognizes_readded_voices_after_count_edits() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let merge = c.add_module(&voice::MERGE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(source, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(merge, param!(voice::MERGE, "mode"), 2.0).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        merge,
        input!(voice::MERGE, "in"),
    )
    .unwrap();
    c.connect_ports(merge, output!(voice::MERGE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    assert_eq!(render(&mut parts), [0.01; 512]);
    parts
        .controller
        .set(source, param!(test_modules::VOICES, "voices"), 4.0)
        .unwrap();
    assert_eq!(render(&mut parts), [0.01; 512]);
    parts
        .controller
        .set(source, param!(test_modules::VOICES, "voices"), 8.0)
        .unwrap();
    assert_eq!(render(&mut parts), [0.01 + 4.0 * 0.01; 512]);
}

/// Removing the chosen voice selects an active survivor; a still-valid choice stays held.
#[test]
fn merge_reselects_only_when_a_width_edit_removes_its_choice() {
    for mode in [3.0, 4.0] {
        let mut parts = engine();
        let c = &mut parts.controller;
        let source = c.add_module(&midi::NOTE_IN).unwrap();
        let merge = c.add_module(&voice::MERGE).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(source, param!(midi::NOTE_IN, "voices"), 3.0).unwrap();
        c.set(source, param!(midi::NOTE_IN, "bend_range"), 24.0).unwrap();
        c.set(merge, param!(voice::MERGE, "mode"), mode).unwrap();
        c.connect_ports(
            source,
            output!(midi::NOTE_IN, "pitch"),
            merge,
            input!(voice::MERGE, "in"),
        )
        .unwrap();
        c.connect_ports(
            source,
            output!(midi::NOTE_IN, "gate"),
            merge,
            input!(voice::MERGE, "gate"),
        )
        .unwrap();
        c.connect_ports(merge, output!(voice::MERGE, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        render(&mut parts);
        for (channel, note) in [(0, 72), (1, 60), (2, 84)] {
            assert!(parts.midi.send(kudelma_core::MidiEvent::note_on(0, channel, note, 100)));
        }
        render(&mut parts);
        if mode == 4.0 {
            assert!(parts.midi.send(kudelma_core::MidiEvent::note_off(0, 1, 60)));
        } else {
            assert!(parts.midi.send(kudelma_core::MidiEvent::pitch_bend(0, 0, -8192)));
        }
        render(&mut parts);
        parts
            .controller
            .set(source, param!(midi::NOTE_IN, "voices"), 2.0)
            .unwrap();
        let expected = if mode == 4.0 {
            kudelma_core::signal::pitch::from_midi_note(72.0)
        } else {
            0.0
        };
        assert_eq!(render(&mut parts), [expected; 512], "mode {mode}");
    }
}

/// Retrigger on Voice merge: when a count edit removes the chosen voice and
/// another held voice takes over, `gate` is 0 for the first frame of the new
/// width and then high again. Legato stays high (#804).
#[test]
fn removing_the_chosen_voice_hands_off_in_retrigger() {
    for handoff in [0.0, 1.0] {
        let mut parts = engine();
        let c = &mut parts.controller;
        let source = c.add_module(&test_modules::VOICES).unwrap();
        let merge = c.add_module(&voice::MERGE).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(source, param!(test_modules::VOICES, "voices"), 3.0).unwrap();
        c.set(merge, param!(voice::MERGE, "mode"), 4.0).unwrap();
        c.set(merge, param!(voice::MERGE, "hand_off"), handoff).unwrap();
        c.connect_ports(
            source,
            output!(test_modules::VOICES, "out"),
            merge,
            input!(voice::MERGE, "in"),
        )
        .unwrap();
        c.connect_ports(merge, output!(voice::MERGE, "gate"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        // Every gate reads its normal of 1, so Highest holds voice 3.
        assert_eq!(render(&mut parts), [1.0; 512]);
        parts
            .controller
            .set(source, param!(test_modules::VOICES, "voices"), 2.0)
            .unwrap();
        let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
        parts.engine.process(&mut left, &mut right);
        let expected = if handoff == 1.0 { 0.0 } else { 1.0 };
        assert_eq!(left[0], expected, "handoff {handoff}");
        assert!(left[1..].iter().all(|v| *v == 1.0), "handoff {handoff}");
    }
}

/// The polysynth example's voice chain, by module ID: MIDI Note, Voice
/// Spread, Phase, Saw, Multimode Filter, Envelope, and Amplifier.
const POLYSYNTH_VOICE_CHAIN: [u32; 7] = [1, 2, 3, 4, 7, 8, 9];

/// The polysynth example's one-voice modules, by module ID: the LFO, the
/// Scale that sets its depth, and Voice Merge.
const POLYSYNTH_ONE_VOICE: [u32; 3] = [5, 6, 10];

/// The polysynth example's width of every output of `module`.
fn output_widths(parts: &EngineParts, module: u32) -> Vec<(&'static str, Width)> {
    let c = &parts.controller;
    let node = c.graph().node(ModuleId(module)).expect("module exists");
    node.descriptor
        .output_keys()
        .map(|key| {
            let output = c.output(ModuleId(module), key).expect("output exists");
            (key.name(), c.last_report().width(output))
        })
        .collect()
}

/// The shipped polysynth compiles with no feedback loop, nothing skipped, and
/// no stereo copies. Every output from MIDI Note through the Amplifier is 8
/// mono voices, and the LFO, its Scale, and Voice Merge give one mono
/// voice (polyphony.md, The shipped example). The variant with the `level`
/// cable is tested in `tests/polyphonic_midi.rs`.
#[test]
fn the_polysynth_example_compiles_to_eight_voices_and_no_loop() {
    let parts = common::load("polysynth.ron");
    let report = parts.controller.last_report();
    assert!(report.loops.is_empty(), "no feedback loops: {:?}", report.loops);
    assert!(report.skipped.is_empty(), "nothing skipped: {:?}", report.skipped);
    assert!(report.per_channel.is_empty(), "no stereo copies");
    assert!(report.stereo_outputs.is_empty(), "every output is mono");
    let eight = Width { voices: 8, sides: 1 };
    for module in POLYSYNTH_VOICE_CHAIN {
        for (name, width) in output_widths(&parts, module) {
            assert_eq!(width, eight, "module {module} output {name}");
        }
    }
    for module in POLYSYNTH_ONE_VOICE {
        for (name, width) in output_widths(&parts, module) {
            assert_eq!(width, Width::MONO, "module {module} output {name}");
        }
    }
}

/// -1 dBFS, the most the polysynth may peak with 8 notes held.
const MINUS_ONE_DBFS: f32 = 0.891;

/// Eight notes held on the polysynth peak under -1 dBFS. The notes are the
/// benchmark's (polyphony.md, The shipped example), all started on frame 0
/// and held for 5 s: the envelopes reach sustain in under 1 s, and the LFO's
/// 4 s cycle then runs once in full. Output safety is off, so the limiter
/// cannot hide an overshoot. The test also checks the chord is loud enough
/// to be a real check, so a silent patch cannot pass.
#[test]
fn eight_held_notes_on_the_polysynth_peak_under_minus_one_dbfs() {
    let peak = eight_held_notes_peak("polysynth.ron");
    assert!(peak < MINUS_ONE_DBFS, "8 notes peak at {peak}");
    assert!(peak > 0.25, "8 notes play: peak {peak}");
}

/// The peak of `patch` with the benchmark's 8 notes started on frame 0 and
/// held for 5 s, with output safety off.
fn eight_held_notes_peak(patch: &str) -> f32 {
    let mut parts = common::load_raw(patch);
    for note in [48, 52, 55, 59, 60, 64, 67, 71] {
        assert!(parts.midi.send(kudelma_core::MidiEvent::note_on(0, 0, note, 100)));
    }
    let frames = 5 * common::SAMPLE_RATE as usize;
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    for (l, r) in left.chunks_mut(512).zip(right.chunks_mut(512)) {
        parts.engine.process(l, r);
    }
    kudelma_analysis::peak(&left).max(kudelma_analysis::peak(&right))
}

/// The large reference patch's voice chain, by module ID: the Voice
/// Assigner (2) through the voice's output Amplifier (66), and MIDI Note (1)
/// before it (polyphony.md, The large reference patch).
const LARGE_VOICE_CHAIN: std::ops::RangeInclusive<u32> = 1..=66;

/// The large reference patch's module runs per block, which its benchmark
/// record states (docs/benchmarks): 553 when it was measured, and one more
/// since its vibrato depth became a Multiply then a Depth and Offset (ADR-0072).
const LARGE_RUNS_PER_BLOCK: usize = 554;

/// The large reference patch's Voice Merge. Every module from it on, and the
/// shared noise source and its filter just before it, gives one voice.
const LARGE_MERGE: u32 = 69;

/// The large reference patch compiles with no feedback loop and nothing
/// skipped. Every output from MIDI Note to the voice's output Amplifier is 8
/// mono voices, every other output is one voice, and its only stereo copies
/// are in the effects after Voice Merge.
#[test]
fn the_large_reference_patch_compiles_to_eight_voices_and_no_loop() {
    let parts = common::load("polysynth-large.ron");
    let report = parts.controller.last_report();
    assert!(report.loops.is_empty(), "no feedback loops: {:?}", report.loops);
    assert!(report.skipped.is_empty(), "nothing skipped: {:?}", report.skipped);
    for module in &report.per_channel {
        assert!(
            module.0 > LARGE_MERGE,
            "stereo copies only after Voice Merge: module {}",
            module.0
        );
    }
    let eight = Width { voices: 8, sides: 1 };
    let modules: Vec<u32> = parts.controller.graph().nodes().map(|(id, _)| id.0).collect();
    assert!(
        (90..=110).contains(&modules.len()),
        "about 100 modules: {}",
        modules.len()
    );
    // Module runs per block, as the benchmark record counts them: a module
    // with a bundle port runs once, any other once per voice of its widest
    // output, and twice that when it runs per side.
    let runs: usize = parts
        .controller
        .graph()
        .nodes()
        .map(|(id, node)| {
            let d = node.descriptor;
            let bundle = d
                .inputs
                .iter()
                .chain(d.outputs)
                .any(|p| p.channels == kudelma_core::Channels::Voices);
            let voices = output_widths(&parts, id.0)
                .iter()
                .map(|(_, w)| w.voices)
                .max()
                .unwrap_or(1);
            let sides = if report.per_channel.contains(&id) { 2 } else { 1 };
            if bundle { 1 } else { voices * sides }
        })
        .sum();
    assert_eq!(runs, LARGE_RUNS_PER_BLOCK, "module runs per block");
    for module in modules {
        for (name, width) in output_widths(&parts, module) {
            if LARGE_VOICE_CHAIN.contains(&module) {
                assert_eq!(width, eight, "module {module} output {name}");
            } else {
                assert_eq!(width.voices, 1, "module {module} output {name}");
            }
        }
    }
}

/// Eight held notes on the large reference patch peak under -1 dBFS, and are
/// loud enough that a silent patch cannot pass.
#[test]
fn eight_held_notes_on_the_large_reference_patch_peak_under_minus_one_dbfs() {
    let peak = eight_held_notes_peak("polysynth-large.ron");
    assert!(peak < MINUS_ONE_DBFS, "8 notes peak at {peak}");
    assert!(peak > 0.25, "8 notes play: peak {peak}");
}

/// Voice assigner with 8 input voices held, then its note inputs swapped for
/// 4-voice cables: the notes of input voices 5 to 8 end on the swap frame and
/// the others keep sounding. Its gate light is lit while a note is held. The
/// harness keeps one bundle width for a whole render, so this needs the
/// engine.
#[test]
fn voice_assigner_releases_the_input_voices_a_narrower_cable_drops() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let eight = c.add_module(&test_modules::VOICES).unwrap();
    c.set(eight, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.set(eight, param!(test_modules::VOICES, "value"), 1.0).unwrap();
    let four = c.add_module(&test_modules::VOICES).unwrap();
    c.set(four, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.set(four, param!(test_modules::VOICES, "value"), 1.0).unwrap();
    let assign = c.add_module(&voice::ASSIGN).unwrap();
    c.set(assign, param!(voice::ASSIGN, "voices"), 8.0).unwrap();
    c.set(assign, param!(voice::ASSIGN, "mode"), 0.0).unwrap();
    let merge = c.add_module(&voice::MERGE).unwrap();
    c.set(merge, param!(voice::MERGE, "mode"), 1.0).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        eight,
        output!(test_modules::VOICES, "out"),
        assign,
        input!(voice::ASSIGN, "pitch"),
    )
    .unwrap();
    c.connect_ports(
        eight,
        output!(test_modules::VOICES, "out"),
        assign,
        input!(voice::ASSIGN, "gate"),
    )
    .unwrap();
    c.connect_ports(
        assign,
        output!(voice::ASSIGN, "gate"),
        merge,
        input!(voice::MERGE, "in"),
    )
    .unwrap();
    c.connect_ports(merge, output!(voice::MERGE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let light = display_index!(voice::ASSIGN, "gate");
    assert_eq!(parts.controller.display(assign, light), Some(0.0));
    // All 8 gates high: their average is 1.
    assert!(render(&mut parts).iter().all(|v| *v == 1.0));
    assert_eq!(parts.controller.display(assign, light), Some(1.0));
    let c = &mut parts.controller;
    c.connect_ports(
        four,
        output!(test_modules::VOICES, "out"),
        assign,
        input!(voice::ASSIGN, "pitch"),
    )
    .unwrap();
    c.connect_ports(
        four,
        output!(test_modules::VOICES, "out"),
        assign,
        input!(voice::ASSIGN, "gate"),
    )
    .unwrap();
    c.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    parts.engine.process(&mut left, &mut right);
    // Input voices 5 to 8 end on the swap frame; 4 of 8 voices stay high.
    assert_eq!(left[0], 0.5);
    assert!(left.iter().all(|v| *v == 0.5));
}

/// The accepted minimum-input tie rule delays the lower ID's input.
#[test]
fn voice_level_feedback_delay_follows_the_declared_id_tie_break() {
    use kudelma_core::{MidiEvent, ProbeKind};
    const FRAMES: usize = 640;
    for note_first in [true, false] {
        for block in [1, 77, 512] {
            let mut parts = engine_with(EngineConfig {
                max_block: 512,
                output_safety: OutputSafety::Off,
                ..EngineConfig::default()
            });
            let c = &mut parts.controller;
            let (note, envelope) = if note_first {
                (
                    c.add_module(&midi::NOTE_IN).unwrap(),
                    c.add_module(&env::ENVELOPE).unwrap(),
                )
            } else {
                let env = c.add_module(&env::ENVELOPE).unwrap();
                (c.add_module(&midi::NOTE_IN).unwrap(), env)
            };
            let (note_gate, note_level) = (output!(midi::NOTE_IN, "gate"), input!(midi::NOTE_IN, "level"));
            let (envelope_gate, envelope_out) = (input!(env::ENVELOPE, "gate"), output!(env::ENVELOPE, "out"));
            c.set(note, param!(midi::NOTE_IN, "voices"), 8.0).unwrap();
            c.set(note, param!(midi::NOTE_IN, "mode"), 1.0).unwrap();
            c.connect_ports(note, note_gate, envelope, envelope_gate).unwrap();
            c.connect_ports(envelope, envelope_out, note, note_level).unwrap();
            let gate = c.output(note, note_gate).unwrap();
            let level = c.output(envelope, envelope_out).unwrap();
            let delayed = if note_first {
                (level, c.input(note, note_level).unwrap())
            } else {
                (gate, c.input(envelope, envelope_gate).unwrap())
            };
            let gate_probe = c.add_probe(gate, ProbeKind::Scope).unwrap();
            let level_probe = c.add_probe(level, ProbeKind::Scope).unwrap();
            assert_eq!(
                c.commit().unwrap().inserted_delays().copied().collect::<Vec<_>>(),
                [delayed]
            );
            let (mut gate_rise, mut level_rise) = (None, None);
            let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
            for start in (0..FRAMES).step_by(block) {
                let frames = block.min(FRAMES - start);
                if (start..start + frames).contains(&17) {
                    assert!(parts.midi.send(MidiEvent::note_on((17 - start) as u32, 0, 60, 100)));
                }
                parts.engine.process(&mut left[..frames], &mut right[..frames]);
                for chunk in parts.telemetry.scope() {
                    let found = if chunk.probe == gate_probe {
                        &mut gate_rise
                    } else {
                        assert_eq!(chunk.probe, level_probe);
                        &mut level_rise
                    };
                    if found.is_none()
                        && let Some(offset) = chunk.samples().iter().position(|&sample| sample > 0.0)
                    {
                        *found = Some(chunk.frame + offset as u64);
                    }
                }
            }
            assert_eq!(gate_rise, Some(17));
            assert_eq!(level_rise, Some(if note_first { 17 } else { 18 }));
        }
    }
}

/// Each voice of a free LFO restarts on its own `reset` gate. A rising ramp
/// plus a 2-voice bundle of 0 and 0.01 crosses the gate threshold 240 frames
/// sooner on voice 2, so its LFO restarts first, and from then on the two
/// voices run 240 frames apart: 0.035 of a cycle at 7 Hz.
#[test]
fn each_voice_of_an_lfo_resets_on_its_own_gate() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let voices = c.add_module(&test_modules::VOICES).unwrap();
    c.set(voices, param!(test_modules::VOICES, "voices"), 2.0).unwrap();
    c.set(voices, param!(test_modules::VOICES, "value"), 0.0).unwrap();
    // A ramp up at 1 Hz: 0 at the start, 0.2 a tenth of a second later.
    let ramp = c.add_module(&lfo::LFO).unwrap();
    c.set(ramp, param!(lfo::LFO, "shape"), 2.0).unwrap();
    let add = c.add_module(&math::ADD).unwrap();
    c.connect_ports(
        voices,
        output!(test_modules::VOICES, "out"),
        add,
        input!(math::ADD, "a"),
    )
    .unwrap();
    c.connect_ports(ramp, output!(lfo::LFO, "out"), add, input!(math::ADD, "b"))
        .unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "rate"), 7.0).unwrap();
    c.connect_ports(add, output!(math::ADD, "out"), lfo, input!(lfo::LFO, "reset"))
        .unwrap();
    let split = c.add_module(&voice::SPLIT).unwrap();
    c.connect_ports(lfo, output!(lfo::LFO, "phase"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), join, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out2"), join, input!(mix::JOIN, "right"))
        .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let (mut first, mut second) = (Vec::new(), Vec::new());
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    for _ in 0..12 {
        parts.engine.process(&mut left, &mut right);
        first.extend_from_slice(&left);
        second.extend_from_slice(&right);
    }
    // Before either gate, the voices are one wave.
    assert_eq!(first[1_000..4_000], second[1_000..4_000]);
    // After both, voice 2 is 240 frames behind voice 1's restart, so ahead.
    for frame in [5_200, 5_800] {
        let apart = (second[frame] - first[frame]).rem_euclid(1.0);
        assert!((apart - 0.035).abs() < 1e-3, "frame {frame}: {apart}");
    }
}

/// In the LFO Phase Spread example, LFO B in voice k of 8 plays the shared
/// free phase plus (k - 1)/8 of a cycle, on every frame of 2 s after the
/// output's fade-in: before any note, while
/// a chord of 8 is held, and after it ends, so the gate in Voice Spread
/// never moves a voice. The phases move at the free rate and stay apart,
/// and every block size gives the same frames (p1-modules.md, LFO, and the
/// example patch).
#[test]
fn the_phase_spread_example_keeps_each_voice_an_eighth_apart() {
    use crate::common::{self, Note};
    use kudelma_patch::{FlatIds, ModulePath};
    const FRAMES: usize = 96_000;
    const VOICES: usize = 8;
    // The phases are read through Audio Out, so the first 10 ms (480
    // frames) are scaled by output safety's fade-in, which runs in every
    // mode, Off included (output-safety.md, rule 8). It scales every voice
    // by the same gain, so the differences match only from frame 480. The
    // load's 5 ms cable fades end inside it. Twice the fade-in, for margin.
    const SETTLED: usize = 960;
    let notes: [Note; VOICES] = std::array::from_fn(|k| Note {
        note: 60 + k as u8,
        on: 4_800 + 3 * k,
        off: 48_000 + 1_000 * k,
    });
    // Voices `first` and `first + 1` of LFO B's phase, the end of the
    // route, on the left and right of Audio Out.
    let pair = |first: usize, block: usize| {
        let mut parts = engine();
        let mut ids = FlatIds::new();
        common::load_patch(&common::patch_path("lfo-phase-spread.ron"))
            .load_with_ids(&mut parts.controller, &mut ids)
            .expect("the example loads");
        let at = |id: u32| ids.get(&ModulePath(vec![id])).expect("module in the example");
        let c = &mut parts.controller;
        c.remove_module(at(12)).unwrap();
        let split = c.add_module(&voice::SPLIT).unwrap();
        c.set(split, param!(voice::SPLIT, "first"), first as f32).unwrap();
        // Module 6 is LFO B, module 13 the Audio Out.
        c.connect_ports(at(6), output!(lfo::LFO, "phase"), split, input!(voice::SPLIT, "in"))
            .unwrap();
        let join = c.add_module(&mix::JOIN).unwrap();
        c.connect_ports(split, output!(voice::SPLIT, "out1"), join, input!(mix::JOIN, "left"))
            .unwrap();
        c.connect_ports(split, output!(voice::SPLIT, "out2"), join, input!(mix::JOIN, "right"))
            .unwrap();
        c.connect_ports(join, output!(mix::JOIN, "out"), at(13), input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        common::render(&mut parts, FRAMES, block, &notes)
    };
    // Every voice, rendered two at a time.
    let all = |block: usize| -> Vec<Vec<f32>> {
        (1..=VOICES)
            .step_by(2)
            .flat_map(|first| {
                let (a, b) = pair(first, block);
                [a, b]
            })
            .collect()
    };
    let apart = |a: f32, b: f32, cycles: f32| {
        let d = (b - a - cycles).rem_euclid(1.0);
        d.min(1.0 - d)
    };
    let voices = all(512);
    for frame in SETTLED..FRAMES {
        for (k, voice) in voices.iter().enumerate().skip(1) {
            let off = apart(voices[0][frame], voice[frame], k as f32 / VOICES as f32);
            assert!(off < 1e-5, "frame {frame}, voice {}: {off}", k + 1);
        }
    }
    // A free 0.5 Hz phase: a quarter of a cycle every half second.
    assert!(apart(voices[0][24_000], voices[0][48_000], 0.25) < 1e-4);
    for block in [1, 77] {
        assert_eq!(all(block), voices, "block size {block}");
    }
}

/// A voice past the end of a narrower `modulator` bundle on the Ring
/// Modulator plays the module's own sine, though the input has a cable:
/// four voices of input and two of modulator leave voices 3 and 4 ringing
/// at Frequency's 100 Hz, while voices 1 and 2 take the cable (shapers.md,
/// rule 28). One voice would be mono, which every voice shares.
#[test]
fn a_voice_past_a_narrower_modulator_bundle_plays_the_own_sine() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let signal = c.add_module(&test_modules::VOICES).unwrap();
    let modulator = c.add_module(&test_modules::VOICES).unwrap();
    let ring = c.add_module(&fx::ring::RING).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(signal, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.set(modulator, param!(test_modules::VOICES, "voices"), 2.0).unwrap();
    c.set(modulator, param!(test_modules::VOICES, "value"), 0.5).unwrap();
    c.connect_ports(
        signal,
        output!(test_modules::VOICES, "out"),
        ring,
        input!(fx::ring::RING, "in"),
    )
    .unwrap();
    c.connect_ports(
        modulator,
        output!(test_modules::VOICES, "out"),
        ring,
        input!(fx::ring::RING, "modulator"),
    )
    .unwrap();
    c.connect_ports(ring, output!(fx::ring::RING, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let played = render(&mut parts);
    // Voice v of each source holds its value plus v hundredths.
    let cabled = 0.01 * 0.5 + 0.02 * 0.51;
    let own_voices = 0.03 + 0.04;
    // `render` returns the third buffer of 512 frames at 48 kHz.
    for (n, &sample) in played.iter().enumerate() {
        let frame = (1024 + n) as f64;
        let own = (std::f64::consts::TAU * 100.0 * frame / 48_000.0).sin();
        let expected = (cabled + own_voices * own) as f32;
        assert!((sample - expected).abs() < 1e-5, "frame {n}: {sample} != {expected}");
    }
}

/// A running `modulator` bundle that narrows from four voices to two
/// leaves voices 3 and 4 with no cable and no engine fade. Their Ring
/// copies fade from the last cable value to the own sine, so the output
/// never steps by more than the own sine moves (shapers.md, rule 28).
#[test]
fn a_narrowing_modulator_bundle_does_not_click() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let signal = c.add_module(&test_modules::VOICES).unwrap();
    let modulator = c.add_module(&test_modules::VOICES).unwrap();
    let ring = c.add_module(&fx::ring::RING).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(signal, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.set(modulator, param!(test_modules::VOICES, "voices"), 4.0).unwrap();
    c.set(modulator, param!(test_modules::VOICES, "value"), 0.5).unwrap();
    c.connect_ports(
        signal,
        output!(test_modules::VOICES, "out"),
        ring,
        input!(fx::ring::RING, "in"),
    )
    .unwrap();
    c.connect_ports(
        modulator,
        output!(test_modules::VOICES, "out"),
        ring,
        input!(fx::ring::RING, "modulator"),
    )
    .unwrap();
    c.connect_ports(ring, output!(fx::ring::RING, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let before = render(&mut parts);
    parts
        .controller
        .set(modulator, param!(test_modules::VOICES, "voices"), 2.0)
        .unwrap();
    parts.controller.commit().unwrap();
    let mut played = vec![before[511]];
    for _ in 0..2 {
        let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
        parts.engine.process(&mut left, &mut right);
        played.extend(left);
    }
    let step = played.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    // The own sine of voices 3 and 4 moves by at most 0.07 × 2π × 100 / 48000
    // per frame; a step to 0 would be 0.03 × 0.52 + 0.04 × 0.53 = 0.0368.
    assert!(step < 0.002, "the largest step is {step}");
}

/// Mute's gate decides only for the voices its cable carries: a voice past a
/// narrower gate bundle reads the default, counts as unplugged, and follows
/// the button (naming rule 16; ADR-0043, decision 1). The gate bundle has two
/// voices, since a one-voice cable feeds every copy (polyphony spec, rule 6).
/// The signal's voices are 0.1, 0.11, and 0.12, so each case's sum tells
/// which voices played, and the gate's are `gate` and `gate + 0.01`, both
/// high or both low.
#[test]
fn a_voice_past_a_narrower_mute_gate_follows_the_button() {
    // Gate high and button off: voices 1 and 2 are muted, voice 3 plays.
    // Gate low and button on: voices 1 and 2 play, voice 3 is muted.
    for (gate, button, want) in [(1.0f32, 0.0f32, 0.12f32), (0.0, 1.0, 0.21)] {
        let mut parts = engine();
        let c = &mut parts.controller;
        let signal = c.add_module(&test_modules::VOICES).unwrap();
        let gates = c.add_module(&test_modules::VOICES).unwrap();
        let mute = c.add_module(&route::MUTE).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(signal, param!(test_modules::VOICES, "voices"), 3.0).unwrap();
        c.set(signal, param!(test_modules::VOICES, "value"), 0.1).unwrap();
        c.set(gates, param!(test_modules::VOICES, "voices"), 2.0).unwrap();
        c.set(gates, param!(test_modules::VOICES, "value"), gate).unwrap();
        c.set(mute, param!(route::MUTE, "mute"), button).unwrap();
        let voices_out = output!(test_modules::VOICES, "out");
        c.connect_ports(signal, voices_out, mute, input!(route::MUTE, "in"))
            .unwrap();
        c.connect_ports(gates, voices_out, mute, input!(route::MUTE, "gate"))
            .unwrap();
        c.connect_ports(mute, output!(route::MUTE, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        let played = render(&mut parts);
        assert!(
            played.iter().all(|&v| (v - want).abs() < 1e-6),
            "gate {gate}, button {button}: {} != {want}",
            played[0]
        );
    }
}
