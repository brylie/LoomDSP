//! The meter on what an Audio Out module plays: every voice summed on each
//! side, before the output safety stage (telemetry.md, How it works, step 3;
//! polyphony.md, rule 9).

use crate::common;

use common::*;
use kudelma_core::{
    EngineConfig, EngineParts, KudelmaError, MeterReading, ModuleId, OutputSafety, ProbeId, ProbeKind, ProbeTarget,
    Registry, create_engine, input, output, param,
};
use kudelma_modules::{io, level, math, mix, osc, phase, register_all, test_modules};
use std::sync::Arc;

/// Host buffer sizes.
const BLOCKS: [usize; 3] = [1, 77, 512];

/// Frames after which the output's fade-in is over, so the output is the sum
/// itself.
const OPEN: usize = 9_600;

/// All modules and the bundle test source, with output safety off, so the
/// output is what reaches the safety stage while it stays within -1 to 1.
fn engine() -> EngineParts {
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    create_engine(Arc::new(registry), config)
}

/// What feeds Audio Out in a test.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cable {
    /// One voice, mono.
    One,
    /// Five voices, mono, each at its own level.
    Bundle,
    /// Five voices, each on both sides, louder on one.
    StereoBundle,
}

/// A sine through an Amplifier whose level is a bundle of `voices` steady
/// values, `value` for the first and 0.01 more for each after it. Returns the
/// Amplifier.
fn voices(parts: &mut EngineParts, voices: f32, value: f32) -> ModuleId {
    let c = &mut parts.controller;
    let phase = c.add_module(&phase::PHASE).unwrap();
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    let source = c.add_module(&test_modules::VOICES).unwrap();
    let amp = c.add_module(&level::AMP).unwrap();
    c.set(source, param!(test_modules::VOICES, "voices"), voices).unwrap();
    c.set(source, param!(test_modules::VOICES, "value"), value).unwrap();
    c.connect_ports(
        phase,
        output!(phase::PHASE, "phase"),
        sine,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.connect_ports(sine, output!(osc::OSCILLATOR, "out"), amp, input!(level::AMP, "in"))
        .unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        amp,
        input!(level::AMP, "level"),
    )
    .unwrap();
    amp
}

/// Plugs `cable` into a new Audio Out, and puts a probe on what it plays.
fn plug(parts: &mut EngineParts, cable: Cable) -> (ModuleId, ProbeId) {
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    let count = if cable == Cable::One { 1.0 } else { 5.0 };
    let amp = voices(parts, count, 0.05);
    let c = &mut parts.controller;
    if cable == Cable::StereoBundle {
        let pan = c.add_module(&mix::PAN).unwrap();
        c.set(pan, param!(mix::PAN, "pan"), 0.4).unwrap();
        c.connect_ports(amp, output!(level::AMP, "out"), pan, input!(mix::PAN, "in"))
            .unwrap();
        c.connect_ports(pan, output!(mix::PAN, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    } else {
        c.connect_ports(amp, output!(level::AMP, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    }
    let probe = c.add_probe(ProbeTarget::Played(out), ProbeKind::Meter).unwrap();
    (out, probe)
}

/// Runs `frames` frames in buffers of `block`. Returns both sides, and the
/// readings with their frames counted from the first one rendered here.
fn run(parts: &mut EngineParts, frames: usize, block: usize) -> (Vec<f32>, Vec<f32>, Vec<MeterReading>) {
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    let mut readings = Vec::new();
    for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        parts.engine.process(l, r);
        readings.extend(parts.telemetry.meters());
    }
    let start = readings.first().map_or(0, |r: &MeterReading| r.frame);
    for reading in &mut readings {
        reading.frame -= start;
    }
    (left, right, readings)
}

/// The peak and RMS of a block of the output, worked out as every meter does.
fn level_of(samples: &[f32]) -> (f32, f32) {
    let peak = samples.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
    let sum = samples.iter().fold(0.0f32, |sum, x| sum + x * x);
    (peak, (sum / samples.len() as f32).sqrt())
}

/// Checks that each of `probe`'s readings is exactly the level of the same
/// frames of the output, and that the readings cover every frame.
fn assert_reads_the_output(
    probe: ProbeId,
    (left, right, readings): &(Vec<f32>, Vec<f32>, Vec<MeterReading>),
    what: &str,
) {
    let mut covered = 0;
    for reading in readings.iter().filter(|r| r.probe == probe) {
        let frames = reading.frame as usize..reading.frame as usize + reading.frames as usize;
        covered += frames.len();
        assert_eq!(
            (reading.peak, reading.rms),
            level_of(&left[frames.clone()]),
            "{what}: left at {frames:?}"
        );
        assert_eq!(
            reading.right,
            Some(level_of(&right[frames.clone()])),
            "{what}: right at {frames:?}"
        );
        assert_eq!(reading.last, left[frames.end - 1], "{what}: last at {frames:?}");
    }
    assert_eq!(covered, left.len(), "{what}: every frame is read once");
}

/// With one Audio Out, the reading is exactly the level of what the safety
/// stage gets: for one voice, a bundle, and a stereo bundle, and while the
/// cable fades to silence and back, at block sizes 1, 77, and 512.
#[test]
fn the_played_level_is_the_main_outputs_level() {
    for block in BLOCKS {
        for cable in [Cable::One, Cable::Bundle, Cable::StereoBundle] {
            let what = format!("{cable:?}, block {block}");
            let mut parts = engine();
            let (out, probe) = plug(&mut parts, cable);
            parts.controller.commit().unwrap();
            run(&mut parts, OPEN, block);
            let heard = run(&mut parts, 2_048, block);
            assert!(level_of(&heard.0).0 > 0.04, "{what}: it plays");
            assert_reads_the_output(probe, &heard, &what);
            assert_eq!(heard.0 == heard.1, cable != Cable::StereoBundle, "{what}: the sides");

            // The cable goes: every voice fades out, and then it reads 0.
            let into = parts.controller.input(out, input!(io::AUDIO_OUT, "in")).unwrap();
            let from = parts.controller.graph().source_of(into).unwrap();
            parts.controller.disconnect(into).unwrap();
            parts.controller.commit().unwrap();
            let fading = run(&mut parts, 1_024, block);
            assert!(level_of(&fading.0).0 > 0.0, "{what}: it fades");
            assert_reads_the_output(probe, &fading, &format!("{what}, fading out"));
            let silent = run(&mut parts, 512, block);
            for reading in silent.2.iter().filter(|r| r.probe == probe) {
                assert_eq!((reading.peak, reading.rms, reading.right), (0.0, 0.0, Some((0.0, 0.0))));
            }

            // And comes back.
            parts.controller.connect(from, into).unwrap();
            parts.controller.commit().unwrap();
            let rising = run(&mut parts, 1_024, block);
            assert!(level_of(&rising.0).0 > 0.0, "{what}: it rises");
            assert_reads_the_output(probe, &rising, &format!("{what}, fading in"));
        }
    }
}

/// Voices that are each under 0 dB and pass it together read over 0 dB. A
/// probe on the output that feeds the cable reads voice 1 alone.
#[test]
fn a_chord_reads_as_loud_as_it_plays() {
    let mut parts = engine();
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    let amp = voices(&mut parts, 5.0, 0.4);
    let c = &mut parts.controller;
    c.connect_ports(amp, output!(level::AMP, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    let played = c.add_probe(ProbeTarget::Played(out), ProbeKind::Meter).unwrap();
    let from = c.output(amp, output!(level::AMP, "out")).unwrap();
    let fed = c.add_probe(from, ProbeKind::Meter).unwrap();
    c.commit().unwrap();
    let (_, _, readings) = run(&mut parts, OPEN, 512);
    let peak = |probe| {
        let of = readings.iter().filter(|r| r.probe == probe);
        of.fold(0.0f32, |peak, r| peak.max(r.peak))
    };
    assert!(peak(fed) < 0.45, "voice 1 reads {}", peak(fed));
    assert!(peak(played) > 1.9, "the chord reads {}", peak(played));
}

/// Each of two Audio Outs reads what it plays itself, not the total.
#[test]
fn each_audio_out_reads_its_own_level() {
    let mut parts = engine();
    let (mut probes, mut levels) = (Vec::new(), Vec::new());
    for value in [0.1, 0.3] {
        let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
        let amp = voices(&mut parts, 1.0, value);
        let c = &mut parts.controller;
        c.connect_ports(amp, output!(level::AMP, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        probes.push(c.add_probe(ProbeTarget::Played(out), ProbeKind::Meter).unwrap());
    }
    parts.controller.commit().unwrap();
    let (_, _, readings) = run(&mut parts, OPEN, 512);
    for probe in probes {
        let of = readings.iter().filter(|r| r.probe == probe);
        levels.push(of.fold(0.0f32, |peak, r| peak.max(r.peak)));
    }
    assert!((levels[0] - 0.1).abs() < 0.01, "{levels:?}");
    assert!((levels[1] - 0.3).abs() < 0.01, "{levels:?}");
}

/// The buffers a played level reads still hold the block that played, in a
/// patch that would reuse them if the compiler ever did: two Audio Outs read
/// one output's buffer, and a chain of 40 modules reads it too and runs
/// after it. Both play the same, so each reads exactly half of the sum, in
/// mono and in stereo, at block sizes 1, 77, and 512.
#[test]
fn the_played_level_holds_where_buffers_are_shared() {
    for block in BLOCKS {
        for cable in [Cable::One, Cable::StereoBundle] {
            let what = format!("{cable:?}, block {block}");
            let mut parts = engine();
            let (first, one) = plug(&mut parts, cable);
            let c = &mut parts.controller;
            let into = c.input(first, input!(io::AUDIO_OUT, "in")).unwrap();
            let from = c.graph().source_of(into).unwrap();
            if cable == Cable::StereoBundle {
                // One voice on both sides: more voices would round apart.
                let source = c
                    .graph()
                    .nodes()
                    .find(|(_, n)| n.descriptor.id == test_modules::VOICES.id);
                let source = source.unwrap().0;
                c.set(source, param!(test_modules::VOICES, "voices"), 1.0).unwrap();
            }
            let second = c.add_module(&io::AUDIO_OUT).unwrap();
            let into = c.input(second, input!(io::AUDIO_OUT, "in")).unwrap();
            c.connect(from, into).unwrap();
            let two = c.add_probe(ProbeTarget::Played(second), ProbeKind::Meter).unwrap();
            // The chain ends in a third Audio Out, at no level, so all of it
            // runs and none of it is heard.
            let mut last = from;
            for step in 0..40 {
                let scale = c.add_module(&level::SCALE).unwrap();
                let factor = if step == 39 { 0.0 } else { 0.9 };
                c.set(scale, param!(level::SCALE, "depth"), factor).unwrap();
                let into = c.input(scale, input!(level::SCALE, "in")).unwrap();
                c.connect(last, into).unwrap();
                last = c.output(scale, output!(level::SCALE, "out")).unwrap();
            }
            let third = c.add_module(&io::AUDIO_OUT).unwrap();
            let into = c.input(third, input!(io::AUDIO_OUT, "in")).unwrap();
            c.connect(last, into).unwrap();
            c.commit().unwrap();

            run(&mut parts, OPEN, block);
            let (mut left, mut right, readings) = run(&mut parts, 2_048, block);
            assert!(
                level_of(&left).0 > 0.03 && level_of(&right).0 > 0.05,
                "{what}: it plays"
            );
            for sample in left.iter_mut().chain(&mut right) {
                *sample *= 0.5;
            }
            let half = (left, right, readings);
            assert_reads_the_output(one, &half, &format!("{what}, the first"));
            assert_reads_the_output(two, &half, &format!("{what}, the second"));
        }
    }
}

/// Voices that are each finite and together too large for a number read as
/// infinite: the sum is judged, because that is what the module plays.
#[test]
fn finite_voices_with_an_infinite_sum_read_as_infinite() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let one = c.add_module(&math::CONSTANT).unwrap();
    c.set(one, param!(math::CONSTANT, "value"), 1.0).unwrap();
    // One and one, then seven squarings: 2 to the power 128 is past the
    // largest number, so the last product is held at it, and it is still
    // finite.
    let two = c.add_module(&math::ADD).unwrap();
    for side in [input!(math::ADD, "a"), input!(math::ADD, "b")] {
        c.connect_ports(one, output!(math::CONSTANT, "out"), two, side).unwrap();
    }
    let mut from = c.output(two, output!(math::ADD, "out")).unwrap();
    for _ in 0..7 {
        let square = c.add_module(&math::MUL).unwrap();
        for side in [input!(math::MUL, "a"), input!(math::MUL, "b")] {
            let into = c.input(square, side).unwrap();
            c.connect(from, into).unwrap();
        }
        from = c.output(square, output!(math::MUL, "out")).unwrap();
    }
    let source = c.add_module(&test_modules::VOICES).unwrap();
    c.set(source, param!(test_modules::VOICES, "voices"), 2.0).unwrap();
    let into = c.input(source, input!(test_modules::VOICES, "in")).unwrap();
    c.connect(from, into).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        source,
        output!(test_modules::VOICES, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    let played = c.add_probe(ProbeTarget::Played(out), ProbeKind::Meter).unwrap();
    let voice = c.output(source, output!(test_modules::VOICES, "out")).unwrap();
    let voice = c.add_probe(voice, ProbeKind::Meter).unwrap();
    c.commit().unwrap();
    let (_, _, readings) = run(&mut parts, 512, 512);
    let last = |probe| readings.iter().rfind(|r| r.probe == probe).unwrap();
    assert!(
        last(voice).peak.is_finite() && last(voice).peak > 1e38,
        "{:?}",
        last(voice)
    );
    assert_eq!(last(played).peak, f32::INFINITY);
}

/// The probe changes no sample of the output, and goes with its module. Only
/// an audio output has a played level, and it is a meter, never a scope.
#[test]
fn a_played_probe_only_reads() {
    let render = |probed: bool| {
        let mut parts = engine();
        let (_, probe) = plug(&mut parts, Cable::StereoBundle);
        if !probed {
            parts.controller.remove_probe(probe).unwrap();
        }
        parts.controller.commit().unwrap();
        let (left, right, readings) = run(&mut parts, 4_096, 77);
        assert_eq!(!readings.is_empty(), probed);
        (left, right)
    };
    assert_eq!(render(true), render(false), "bit for bit the same");

    let mut parts = engine();
    let (out, probe) = plug(&mut parts, Cable::One);
    let c = &mut parts.controller;
    for kind in [ProbeKind::Scope, ProbeKind::MeterAndScope] {
        let refused = c.add_probe(ProbeTarget::Played(out), kind);
        assert!(matches!(refused, Err(KudelmaError::PlayedIsMeterOnly(id)) if id == out));
    }
    let amp = c.add_module(&level::AMP).unwrap();
    let refused = c.add_probe(ProbeTarget::Played(amp), ProbeKind::Meter);
    assert!(matches!(refused, Err(KudelmaError::NotAnAudioOutput(id)) if id == amp));
    c.remove_module(out).unwrap();
    assert_eq!(c.probe(probe), None, "removed with its module");
}

/// Audio Out as it was with no Level: the engine plays it at full level.
static BARE_OUT: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
    id: "test.bare-out",
    params: &[],
    role: kudelma_core::ModuleRole::AudioOutput(None),
    ..io::AUDIO_OUT
};

/// An engine with [`BARE_OUT`], and output safety in `mode`.
fn engine_in(mode: OutputSafety) -> EngineParts {
    let mut registry = Registry::new();
    register_all(&mut registry).unwrap();
    test_modules::register(&mut registry).unwrap();
    registry.register(&BARE_OUT).unwrap();
    let config = EngineConfig {
        output_safety: mode,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    create_engine(Arc::new(registry), config)
}

/// Five voices at `value`, each on both sides, into `out` at `level`.
fn chord_into(mode: OutputSafety, out: &'static kudelma_core::ModuleDescriptor, value: f32) -> (EngineParts, ModuleId) {
    let mut parts = engine_in(mode);
    let id = parts.controller.add_module(out).unwrap();
    let amp = voices(&mut parts, 5.0, value);
    let c = &mut parts.controller;
    let pan = c.add_module(&mix::PAN).unwrap();
    c.set(pan, param!(mix::PAN, "pan"), 0.4).unwrap();
    c.connect_ports(amp, output!(level::AMP, "out"), pan, input!(mix::PAN, "in"))
        .unwrap();
    let from = c.output(pan, output!(mix::PAN, "out")).unwrap();
    c.connect(from, kudelma_core::InputRef { module: id, port: 0 }).unwrap();
    c.commit().unwrap();
    (parts, id)
}

/// Audio Out's Level.
const LEVEL: kudelma_core::ParamKey = param!(io::AUDIO_OUT, "level");

/// At 0 dB the output is bit for bit what it is with no Level at all, from
/// the first frame (output-safety.md, rule 12).
#[test]
fn a_level_of_0_db_changes_no_bit() {
    for mode in [OutputSafety::Off, OutputSafety::LowLatency] {
        let [bare, own] = [&BARE_OUT, &io::AUDIO_OUT].map(|out| {
            let (mut parts, _) = chord_into(mode, out, 0.05);
            let (left, right, _) = run(&mut parts, OPEN, 512);
            left.into_iter().chain(right).map(f32::to_bits).collect::<Vec<_>>()
        });
        assert!(bare == own, "{mode:?}");
    }
}

/// Level scales every voice on both sides, and the meter reads the level
/// after it, at every block size.
#[test]
fn level_scales_what_plays_and_the_meter_follows() {
    for block in BLOCKS {
        let full = {
            let (mut parts, _) = chord_into(OutputSafety::Off, &io::AUDIO_OUT, 0.05);
            run(&mut parts, OPEN, block);
            run(&mut parts, 2_048, block)
        };
        let (mut parts, out) = chord_into(OutputSafety::Off, &io::AUDIO_OUT, 0.05);
        let c = &mut parts.controller;
        c.set(out, LEVEL, 0.5).unwrap();
        let probe = c.add_probe(ProbeTarget::Played(out), ProbeKind::Meter).unwrap();
        c.commit().unwrap();
        run(&mut parts, OPEN, block);
        let half = run(&mut parts, 2_048, block);
        assert!(level_of(&half.0).0 > 0.02, "block {block}: it plays");
        let halved = |side: &[f32]| side.iter().map(|x| x * 0.5).collect::<Vec<_>>();
        assert_eq!(half.0, halved(&full.0), "block {block}: left");
        assert_eq!(half.1, halved(&full.1), "block {block}: right");
        assert_reads_the_output(probe, &half, &format!("block {block}"));

        parts.controller.set(out, LEVEL, 0.0).unwrap();
        run(&mut parts, OPEN, block);
        assert_eq!(
            level_of(&run(&mut parts, 512, block).0),
            (0.0, 0.0),
            "at the bottom it is silent"
        );
    }
}

/// A change of Level glides, with no step, and the same at every block size.
#[test]
fn level_glides_the_same_at_every_block_size() {
    /// A whole number of buffers of every size.
    const FRAMES: usize = 77 * 512;
    let runs = BLOCKS.map(|block| {
        let mut parts = engine();
        let c = &mut parts.controller;
        let steady = c.add_module(&math::CONSTANT).unwrap();
        c.set(steady, param!(math::CONSTANT, "value"), 0.5).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        let from = c.output(steady, output!(math::CONSTANT, "out")).unwrap();
        c.connect(from, kudelma_core::InputRef { module: out, port: 0 })
            .unwrap();
        c.commit().unwrap();
        run(&mut parts, FRAMES, block);
        parts.controller.set(out, LEVEL, 0.0).unwrap();
        run(&mut parts, FRAMES, block).0
    });
    assert_eq!(runs[0], runs[1]);
    assert_eq!(runs[0], runs[2]);
    let step = runs[0].windows(2).fold(0.0f32, |most, w| most.max((w[1] - w[0]).abs()));
    assert!(
        runs[0][0] > 0.45 && step < 0.02,
        "it starts at {} and steps {step}",
        runs[0][0]
    );
    assert_eq!(runs[0].last(), Some(&0.0));
}

/// Level comes before the safety stage: turned up, the stage still holds the
/// output under its ceiling.
#[test]
fn output_safety_holds_a_level_turned_up() {
    let peak = |mode| {
        let (mut parts, out) = chord_into(mode, &io::AUDIO_OUT, 0.15);
        parts.controller.set(out, LEVEL, 2.0).unwrap();
        run(&mut parts, OPEN, 512);
        level_of(&run(&mut parts, 4_096, 512).1).0
    };
    assert_eq!(peak(OutputSafety::Off), 1.0, "with no stage it clips");
    assert!(peak(OutputSafety::LowLatency) < 0.8913, "the stage holds it");
}

/// An assignment moves Level as it moves any parameter.
#[test]
fn an_assignment_moves_level() {
    let (mut parts, out) = chord_into(OutputSafety::Off, &io::AUDIO_OUT, 0.05);
    let c = &mut parts.controller;
    let steady = c.add_module(&math::CONSTANT).unwrap();
    c.set(steady, param!(math::CONSTANT, "value"), -1.0).unwrap();
    let from = c.output(steady, output!(math::CONSTANT, "out")).unwrap();
    c.add_assignment(from, out, LEVEL.index(), 1.0).unwrap();
    c.commit().unwrap();
    run(&mut parts, OPEN, 512);
    assert_eq!(level_of(&run(&mut parts, 512, 512).0).0, 0.0, "pulled to the bottom");
}

/// A saved Level is there from the first frame a patch plays: it does not
/// glide down from 0 dB.
#[test]
fn a_saved_level_plays_from_the_first_frame() {
    let play = |level: f32| {
        let text = format!(
            r#"Patch(version: 1, modules: [
                PatchModule(id: 1, kind: "{}", params: {{"value": 0.5}}),
                PatchModule(id: 2, kind: "{}", params: {{"level": {level}}}),
            ], cables: [PatchCable(from: (1, "out"), to: (2, "in"))])"#,
            math::CONSTANT.kind(),
            io::AUDIO_OUT.kind(),
        );
        let config = EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::with_sample_rate(SAMPLE_RATE)
        };
        let mut prepared = kudelma_patch::Patch::from_ron(&text)
            .unwrap()
            .prepare(kudelma_modules::registry(), config, None)
            .unwrap();
        run(&mut prepared.parts, OPEN, 512).0
    };
    let full = play(1.0);
    assert!(full[1] > 0.0 && *full.last().unwrap() == 0.5, "it plays");
    // A quarter is exact in binary, so every frame can match to the bit.
    assert_eq!(play(0.25), full.iter().map(|x| x * 0.25).collect::<Vec<_>>());
}

/// An edit elsewhere, and a new number of voices, leave a Level where it is:
/// no frame plays louder.
#[test]
fn an_edit_leaves_level_where_it_is() {
    let play = |level: f32| {
        let mut parts = engine();
        let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
        let amp = voices(&mut parts, 5.0, 0.05);
        let c = &mut parts.controller;
        c.connect_ports(amp, output!(level::AMP, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.set(out, LEVEL, level).unwrap();
        c.commit().unwrap();
        let mut played = run(&mut parts, OPEN, 512).0;
        // A module beside it, then another cable into the same jack.
        let steady = parts.controller.add_module(&math::CONSTANT).unwrap();
        parts.controller.commit().unwrap();
        played.extend(run(&mut parts, 2_048, 512).0);
        let c = &mut parts.controller;
        c.set(steady, param!(math::CONSTANT, "value"), 0.125).unwrap();
        c.connect_ports(steady, output!(math::CONSTANT, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        played.extend(run(&mut parts, 2_048, 512).0);
        assert!(level_of(&played).0 > 0.01, "it plays");
        played
    };
    assert_eq!(play(0.25), play(1.0).iter().map(|x| x * 0.25).collect::<Vec<_>>());
}

/// Each Audio Out has its own Level.
#[test]
fn each_audio_out_has_its_own_level() {
    let mut parts = engine();
    let c = &mut parts.controller;
    for (value, level) in [(0.5, 0.25), (0.125, 2.0)] {
        let steady = c.add_module(&math::CONSTANT).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(steady, param!(math::CONSTANT, "value"), value).unwrap();
        c.set(out, LEVEL, level).unwrap();
        c.connect_ports(steady, output!(math::CONSTANT, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    }
    c.commit().unwrap();
    run(&mut parts, OPEN, 512);
    assert_eq!(run(&mut parts, 512, 512).0, [0.375; 512]);
}

/// A moving assignment reaches Level in the same frame, though its source was
/// added after the Audio Out: the output is the same at every block size.
#[test]
fn a_moving_assignment_reaches_level_in_the_same_frame() {
    /// A whole number of buffers of every size.
    const FRAMES: usize = 77 * 512;
    let runs = BLOCKS.map(|block| {
        let mut parts = engine();
        let c = &mut parts.controller;
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        let steady = c.add_module(&math::CONSTANT).unwrap();
        c.set(steady, param!(math::CONSTANT, "value"), 0.25).unwrap();
        c.connect_ports(steady, output!(math::CONSTANT, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        let phase = c.add_module(&phase::PHASE).unwrap();
        let sine = c.add_module(&osc::OSCILLATOR).unwrap();
        c.connect_ports(
            phase,
            output!(phase::PHASE, "phase"),
            sine,
            input!(osc::OSCILLATOR, "phase"),
        )
        .unwrap();
        let from = c.output(sine, output!(osc::OSCILLATOR, "out")).unwrap();
        c.add_assignment(from, out, LEVEL.index(), 0.25).unwrap();
        c.commit().unwrap();
        run(&mut parts, FRAMES, block).0
    });
    let settled = &runs[0][OPEN..];
    let least = settled.iter().fold(f32::MAX, |least, x| least.min(*x));
    assert!(level_of(settled).0 - least > 0.1, "it moves");
    assert_eq!(runs[0], runs[1]);
    assert_eq!(runs[0], runs[2]);
}

/// Measures what Level costs at 0 dB, on one voice at the app's block size:
/// `cargo test --release -p kudelma-modules --test integration -- --ignored
/// --nocapture what_level_costs`.
#[test]
#[ignore = "a measurement, run by hand in a release build"]
fn what_level_costs() {
    let time = |out| {
        let (mut parts, _) = chord_into(OutputSafety::LowLatency, out, 0.05);
        run(&mut parts, OPEN, 512);
        let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
        let mut times: Vec<_> = (0..4_000)
            .map(|_| {
                let start = std::time::Instant::now();
                parts.engine.process(&mut left, &mut right);
                start.elapsed()
            })
            .collect();
        times.sort_unstable();
        times[times.len() / 2]
    };
    for _ in 0..3 {
        println!(
            "512 frames: {:?} with no Level, {:?} with it",
            time(&BARE_OUT),
            time(&io::AUDIO_OUT)
        );
    }
}
