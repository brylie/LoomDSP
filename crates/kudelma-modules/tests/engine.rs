//! Engine behaviour tests using the example patches.

use crate::common;

use common::*;
use kudelma_core::{
    EngineConfig, EngineParts, KudelmaError, MidiEvent, ModuleId, OutputRef, OutputSafety, ProbeKind, create_engine,
    display, input, offline, output, param,
};
use kudelma_modules::{clock, env, io, level, lfo, math, midi, mix, osc, phase, time};
use std::sync::atomic::Ordering;

#[test]
fn sine_patch_plays_a_note_and_is_silent_without_one() {
    let mut parts = load("sine.ron");
    let (silent, _) = render(&mut parts, 4_800, 128, &[]);
    assert_eq!(rms(&silent), 0.0);

    let mut parts = load("sine.ron");
    let (left, right) = render(&mut parts, 48_000, 128, &one_note());
    assert!(rms(&left[1_000..20_000]) > 0.05, "note should be audible");
    assert_eq!(left, right, "mono into one side plays on both sides");
    assert!(rms(&left[40_000..]) < 1e-3, "note should have released");
}

#[test]
fn renders_are_bit_identical_across_runs() {
    // NFR-SND-02
    for patch in [
        "sine.ron",
        "subtractive.ron",
        "fm-feedback.ron",
        "plucked-string.ron",
        "modulation.ron",
        "polysynth.ron",
    ] {
        let a = render(&mut load(patch), 48_000, 256, &one_note());
        let b = render(&mut load(patch), 48_000, 256, &one_note());
        assert_eq!(a, b, "{patch}");
    }
}

/// Probes never change the sound (telemetry.md, rules 6 and 7): a patch
/// renders bit-identical with no probe and with a meter and scope probe on
/// every output and on the transport's bar and beat phases, which a face
/// adds (module-faces.md, The probe's reading).
#[test]
fn probes_leave_the_output_bit_identical() {
    for patch in ["subtractive.ron", "modulation.ron", "polysynth.ron"] {
        let plain = render(&mut load(patch), 24_000, 256, &one_note());
        let mut parts = load(patch);
        let outputs: Vec<OutputRef> = parts
            .controller
            .graph()
            .nodes()
            .flat_map(|(module, node)| (0..node.descriptor.outputs.len()).map(move |port| OutputRef { module, port }))
            .collect();
        for output in outputs {
            parts.controller.add_probe(output, ProbeKind::MeterAndScope).unwrap();
        }
        for target in [
            kudelma_core::ProbeTarget::BarPhase,
            kudelma_core::ProbeTarget::BeatPhase,
        ] {
            parts.controller.add_probe(target, ProbeKind::Meter).unwrap();
        }
        parts.controller.commit().unwrap();
        let probed = render(&mut parts, 24_000, 256, &one_note());
        assert_eq!(plain, probed, "{patch}");
    }
}

#[test]
fn output_does_not_depend_on_host_buffer_size() {
    // FR-GRAPH-04 and the M1 exit criterion: feedback sounds the same at
    // buffer sizes 32 and 1024.
    for patch in [
        "subtractive.ron",
        "fm-feedback.ron",
        "fm-feedback-delay1.ron",
        "plucked-string.ron",
        "modulation.ron",
        "polysynth.ron",
    ] {
        let small = render(&mut load(patch), 48_000, 32, &one_note());
        let large = render(&mut load(patch), 48_000, 1024, &one_note());
        let odd = render(&mut load(patch), 48_000, 77, &one_note());
        assert_eq!(small, large, "{patch}: 32 vs 1024");
        assert_eq!(small, odd, "{patch}: 32 vs 77");
        assert!(rms(&small.0) > 0.01, "{patch} should make sound");
    }
}

#[test]
fn feedback_fm_recovers_after_extreme_settings() {
    // #121: the feedback Depth and Offset's depth 10 and offset 10 push the loop's
    // pitch past the range of f32 Hz. The sound must come back when the
    // knobs do, and no NaN may reach the host on the way.
    let mut parts = load("fm-feedback.ron");
    // Both on -10 to 10, so the values are not clamped to the saved range.
    let wide = kudelma_core::ParamRange::new(-10.0, 10.0);
    for index in [0, 1] {
        parts.controller.set_range(ModuleId(5), index, wide).unwrap();
    }
    let note = [Note {
        note: 57,
        on: 0,
        off: usize::MAX,
    }];
    // Gain first, so the sine swings hard when the offset arrives. Both at
    // once can lock the loop at phase 0, where the sine is 0, and miss the bug.
    let (left, _) = render_with(&mut parts, 84_000, 512, &note, |position, parts| {
        let (gain, offset) = match position {
            24_000..36_000 => (10.0, 0.0),
            36_000..48_000 => (10.0, 10.0),
            _ => (0.08, 0.0),
        };
        parts.controller.set_param(ModuleId(5), 0, gain).unwrap();
        parts.controller.set_param(ModuleId(5), 1, offset).unwrap();
    });
    assert!(
        left.iter().all(|x| x.is_finite()),
        "no NaN or infinity reaches the host"
    );
    assert!(rms(&left[72_000..]) > 0.05, "the tone comes back");

    // After the extremes, the tone is the same periodic wave as before:
    // the loop has no stuck state, only a different phase.
    let before = &left[12_000..24_000];
    let after = &left[72_000..84_000];
    assert!((rms(before) - rms(after)).abs() < 0.01);
}

#[test]
fn final_output_is_clipped_and_never_non_finite() {
    // ADR-0007: audio is clipped only at the final output, to -1 to 1. With the
    // safety stage off, that is all that happens (ADR-0019). NaN and infinity
    // becoming silence there (#121) is `infinity_becomes_silence_at_the_output` in `kudelma-core`.
    let mut parts = load_raw("sine.ron");
    let c = &mut parts.controller;
    let constant = c.add_module(&math::CONSTANT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        constant,
        output!(math::CONSTANT, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    // The default control range is -1 to 1 (control-ranges.md).
    c.set_range(
        constant,
        param!(math::CONSTANT, "value").index(),
        kudelma_core::ParamRange::new(-5.0, 5.0),
    )
    .unwrap();
    c.set(constant, param!(math::CONSTANT, "value"), 5.0).unwrap();
    c.commit().unwrap();
    // Constant smooths its value, so look after the ramp.
    let (left, right) = render(&mut parts, 2_048, 128, &[]);
    assert!(
        left[1_024..].iter().chain(&right[1_024..]).all(|&x| x == 1.0),
        "5 clips to 1"
    );

    parts
        .controller
        .set(constant, param!(math::CONSTANT, "value"), -5.0)
        .unwrap();
    let (left, _) = render(&mut parts, 2_048, 128, &[]);
    assert!(left[1_024..].iter().all(|&x| x == -1.0), "-5 clips to -1");

    // x = 10 * (x + 1) each sample: it would pass f32's range in about 40 samples.
    let c = &mut parts.controller;
    c.remove_module(constant).unwrap();
    let shift = c.add_module(&level::SCALE).unwrap();
    let scale = c.add_module(&level::SCALE).unwrap();
    c.set(shift, param!(level::SCALE, "offset"), 1.0).unwrap();
    c.set_range(scale, 0, kudelma_core::ParamRange::new(-10.0, 10.0))
        .unwrap();
    c.set(scale, param!(level::SCALE, "depth"), 10.0).unwrap();
    c.connect_ports(shift, output!(level::SCALE, "out"), scale, input!(level::SCALE, "in"))
        .unwrap();
    c.connect_ports(scale, output!(level::SCALE, "out"), shift, input!(level::SCALE, "in"))
        .unwrap();
    c.connect_ports(scale, output!(level::SCALE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let (left, _) = render(&mut parts, 256, 128, &[]);
    assert!(left.iter().all(|x| x.is_finite()));
    // Scale holds an overflow at the largest finite value (module test
    // harness, All inputs at once), so the loop stays at full scale. It does not
    // reach infinity, which would be stuck there for good.
    assert!(
        left[100..].iter().all(|&x| x == 1.0),
        "the loop clips at 1 and stays there"
    );

    // The loop recovers when its gain falls: x = 0.1 * (x + 1) settles at 1/9.
    parts.controller.set(scale, param!(level::SCALE, "depth"), 0.1).unwrap();
    let (left, _) = render(&mut parts, 4_800, 128, &[]);
    let settled = left[4_799];
    assert!((settled - 1.0 / 9.0).abs() < 1e-4, "the loop recovers: {settled}");
}

#[test]
fn compiler_reports_feedback_loops() {
    let parts = load("subtractive.ron");
    assert!(parts.controller.last_report().loops.is_empty());

    let parts = load("fm-feedback.ron");
    let report = parts.controller.last_report();
    assert_eq!(report.loops.len(), 1);
    let feedback = &report.loops[0];
    assert_eq!(feedback.modules, vec![ModuleId(2), ModuleId(4), ModuleId(5)]);
    assert_eq!(feedback.inserted_delays.len(), 1);
    let (from, to) = feedback.inserted_delays[0];
    assert_eq!((from.module, to.module), (ModuleId(5), ModuleId(2)));

    // With an explicit unit delay, the compiler adds nothing.
    let parts = load("fm-feedback-delay1.ron");
    let report = parts.controller.last_report();
    assert_eq!(report.loops.len(), 1);
    assert!(report.loops[0].inserted_delays.is_empty());

    let parts = load("plucked-string.ron");
    let report = parts.controller.last_report();
    assert_eq!(report.loops.len(), 1);
    assert!(report.loops[0].inserted_delays.is_empty());
}

#[test]
fn explicit_and_automatic_delays_sound_the_same() {
    // The compiler breaks the loop at the same cable the user did, so the
    // two patches must render identically.
    let automatic = render(&mut load("fm-feedback.ron"), 48_000, 128, &one_note());
    let explicit = render(&mut load("fm-feedback-delay1.ron"), 48_000, 128, &one_note());
    assert_eq!(automatic, explicit);
}

#[test]
fn self_loop_gets_a_delay() {
    let mut parts = load("sine.ron");
    let c = &mut parts.controller;
    let scale = c.add_module(&level::SCALE).unwrap();
    c.connect_ports(scale, output!(level::SCALE, "out"), scale, input!(level::SCALE, "in"))
        .unwrap();
    let report = c.commit().unwrap().clone();
    assert_eq!(report.loops.len(), 1);
    assert_eq!(report.loops[0].modules, vec![scale]);
    assert_eq!(report.loops[0].inserted_delays.len(), 1);
    // An integrator with offset 1 counts up by one per sample.
    c.set(scale, param!(level::SCALE, "offset"), 1.0).unwrap();
    render(&mut parts, 256, 128, &[]);
}

#[test]
fn edits_during_playback_do_not_change_the_sound() {
    // Adding and removing modules that are not in the signal path must not
    // disturb anything that is: no reset state, no glitch (FR-GRAPH-02).
    let reference = render(&mut load("fm-feedback.ron"), 48_000, 128, &one_note());

    let mut parts = load("fm-feedback.ron");
    let mut extra = Vec::new();
    let edited = render_with(&mut parts, 48_000, 128, &one_note(), |position, parts| {
        let c = &mut parts.controller;
        match (position / 128) % 4 {
            0 => {
                let noise = c.add_module(&osc::NOISE).unwrap();
                let gain = c.add_module(&level::SCALE).unwrap();
                c.connect_ports(noise, output!(osc::NOISE, "out"), gain, input!(level::SCALE, "in"))
                    .unwrap();
                // A Depth and Offset at depth 0 that feeds nothing: the graph
                // changes, the sound must not.
                c.set(gain, param!(level::SCALE, "depth"), 0.0).unwrap();
                extra.push((noise, gain));
            }
            2 => {
                if let Some((noise, gain)) = extra.pop() {
                    c.remove_module(noise).unwrap();
                    c.remove_module(gain).unwrap();
                }
            }
            _ => {}
        }
        c.commit().unwrap();
    });
    assert_eq!(reference, edited);
    let stats = parts.controller.stats();
    assert_eq!(stats.leaked.load(std::sync::atomic::Ordering::Relaxed), 0);
    assert!(stats.schedule_swaps.load(std::sync::atomic::Ordering::Relaxed) > 100);
}

#[test]
fn unit_delay_state_survives_recompiles() {
    // Recompiling must carry delay state across, or loops would click.
    let reference = render(&mut load("fm-feedback-delay1.ron"), 9_600, 64, &one_note());
    let mut parts = load("fm-feedback-delay1.ron");
    let edited = render_with(&mut parts, 9_600, 64, &one_note(), |_, parts| {
        let c = &mut parts.controller;
        let id = c.add_module(&math::CONSTANT).unwrap();
        c.commit().unwrap();
        c.remove_module(id).unwrap();
        c.commit().unwrap();
    });
    assert_eq!(reference, edited);
}

#[test]
fn removed_modules_are_returned_for_freeing() {
    let mut parts = load("sine.ron");
    for _ in 0..50 {
        let id = parts.controller.add_module(&osc::NOISE).unwrap();
        parts.controller.commit().unwrap();
        render(&mut parts, 128, 128, &[]);
        parts.controller.remove_module(id).unwrap();
        parts.controller.commit().unwrap();
        render(&mut parts, 128, 128, &[]);
    }
    parts.controller.collect_garbage();
    let stats = parts.controller.stats();
    assert_eq!(stats.leaked.load(std::sync::atomic::Ordering::Relaxed), 0);
}

#[test]
fn scope_probe_reproduces_the_signal_and_meters_match_it() {
    // FR-VIS-04: the scope sees exactly what the port carries, and each meter
    // reading describes one block of it. The safety stage is off, so the
    // output is the port's signal (after the fade-in, which starts before
    // the note).
    let mut parts = load_raw("sine.ron");
    // sine.ron's module 5 is its Amplifier.
    let gain = parts
        .controller
        .output(ModuleId(5), output!(level::AMP, "out"))
        .unwrap();
    let probe = parts.controller.add_probe(gain, ProbeKind::MeterAndScope).unwrap();
    parts.controller.commit().unwrap();

    let mut scope = Vec::new();
    let mut meters = Vec::new();
    let mut drain = |parts: &mut EngineParts| {
        for chunk in parts.telemetry.scope() {
            assert_eq!(chunk.probe, probe);
            assert_eq!(chunk.frame, scope.len() as u64, "no gaps");
            scope.extend_from_slice(chunk.samples());
        }
        meters.extend(parts.telemetry.meters());
    };
    // 77 frames per buffer: blocks and scope chunks do not line up.
    let note = [Note {
        note: 57,
        on: 1_000,
        off: 24_000,
    }];
    let (left, _) = render_with(&mut parts, 24_000, 77, &note, |_, parts| drain(parts));
    drain(&mut parts);

    assert_eq!(scope, left, "the probed port feeds the output directly");
    let mut frame = 0;
    for reading in &meters {
        assert_eq!(reading.probe, probe);
        assert_eq!(reading.frame, frame);
        let block = &left[frame as usize..frame as usize + reading.frames as usize];
        let peak = block.iter().fold(0.0f32, |p, x| p.max(x.abs()));
        assert_eq!(reading.peak, peak);
        assert!((reading.rms - rms(block)).abs() < 1e-6);
        frame += u64::from(reading.frames);
    }
    assert_eq!(frame, 24_000);
    assert!(meters.iter().any(|m| m.peak > 0.1), "the note is metered");
    let stats = parts.controller.stats();
    assert_eq!(stats.dropped_meters.load(Ordering::Relaxed), 0);
    assert_eq!(stats.dropped_scope.load(Ordering::Relaxed), 0);
}

#[test]
fn probes_inside_feedback_loops_see_every_sample() {
    // Loop members run one sample at a time, into the same buffers.
    let mut parts = load("fm-feedback.ron");
    let probes: Vec<_> = [2, 4, 5]
        .into_iter()
        .map(|m| {
            // Each of these modules has one output.
            let port = OutputRef {
                module: ModuleId(m),
                port: 0,
            };
            parts.controller.add_probe(port, ProbeKind::Scope).unwrap()
        })
        .collect();
    parts.controller.commit().unwrap();
    render(&mut parts, 4_096, 128, &one_note());
    let mut signals = vec![Vec::new(); probes.len()];
    for chunk in parts.telemetry.scope() {
        let i = probes.iter().position(|p| *p == chunk.probe).unwrap();
        signals[i].extend_from_slice(chunk.samples());
    }
    for signal in &signals {
        assert_eq!(signal.len(), 4_096);
        assert!(rms(signal) > 0.0);
    }
    assert_eq!(parts.telemetry.meters().count(), 0, "scope only");
}

#[test]
fn full_telemetry_queues_drop_telemetry_not_audio() {
    // NFR-RT-07: a UI that stops reading loses meters, never sound.
    let reference = render(&mut load("sine.ron"), 9_600, 128, &one_note());

    let config = EngineConfig {
        meter_capacity: 4,
        scope_capacity: 4,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = load_with("sine.ron", config);
    // sine.ron's Sine, Envelope, and Amplifier.
    for (module, out) in [
        (3, output!(osc::OSCILLATOR, "out")),
        (4, output!(env::ENVELOPE, "out")),
        (5, output!(level::AMP, "out")),
    ] {
        let port = parts.controller.output(ModuleId(module), out).unwrap();
        parts.controller.add_probe(port, ProbeKind::MeterAndScope).unwrap();
    }
    parts.controller.commit().unwrap();
    let probed = render(&mut parts, 9_600, 128, &one_note());
    assert_eq!(reference, probed, "probes never change the sound");

    let stats = parts.controller.stats();
    assert!(stats.dropped_meters.load(Ordering::Relaxed) > 0);
    assert!(stats.dropped_scope.load(Ordering::Relaxed) > 0);
    // The oldest messages are kept, the newest dropped.
    let meters: Vec<_> = parts.telemetry.meters().collect();
    assert_eq!(meters.len(), 4);
    assert!(meters.iter().all(|m| m.frame < 256));
    let chunks: Vec<_> = parts.telemetry.scope().collect();
    assert_eq!(chunks.len(), 4);
    assert!(chunks.iter().all(|c| c.frame < 128));
}

#[test]
fn removing_a_probe_or_its_module_stops_telemetry() {
    let mut parts = load("sine.ron");
    let c = &mut parts.controller;
    // sine.ron's module 3 is its Sine, and module 4 its Envelope.
    let sine = c.output(ModuleId(3), output!(osc::OSCILLATOR, "out")).unwrap();
    let env = c.output(ModuleId(4), output!(env::ENVELOPE, "out")).unwrap();
    let a = c.add_probe(sine, ProbeKind::Meter).unwrap();
    let b = c.add_probe(env, ProbeKind::Meter).unwrap();
    assert!(c.has_uncommitted_changes(), "probes take effect at commit");
    c.commit().unwrap();
    assert_eq!(c.probe(a), Some((sine.into(), ProbeKind::Meter)));
    render(&mut parts, 128, 128, &[]);
    let probes: Vec<_> = parts.telemetry.meters().map(|m| m.probe).collect();
    assert_eq!(probes, vec![a, b]);

    let c = &mut parts.controller;
    c.remove_probe(a).unwrap();
    assert!(matches!(c.remove_probe(a), Err(KudelmaError::UnknownProbe(_))));
    c.remove_module(ModuleId(4)).unwrap();
    assert_eq!(c.probes().count(), 0, "removing a module removes its probes");
    c.commit().unwrap();
    render(&mut parts, 128, 128, &[]);
    assert_eq!(parts.telemetry.meters().count(), 0);

    let missing = OutputRef {
        module: ModuleId(3),
        port: 9,
    };
    assert!(parts.controller.add_probe(missing, ProbeKind::Meter).is_err());
}

/// Checks that `core.fx.simple-delay` in a feedback loop without an explicit
/// `core.route.one-sample-delay` gets 1 compiler-inserted unit delay and renders
/// identically across host buffer sizes 1, 32, 77, and 1024.
#[test]
fn delay_in_feedback_loop_gets_an_inserted_unit_delay_and_is_block_invariant() {
    // docs/design/delay.md, rule 10: `core.fx.simple-delay` is a normal DSP module,
    // not a `UnitDelay`. A cable loop without an explicit `core.route.one-sample-delay`
    // gets a 1-sample unit delay inserted by the compiler, so the loop period
    // is `delay_samples + 1`.
    let build = || {
        let config = EngineConfig {
            output_safety: kudelma_core::OutputSafety::Off,
            ..EngineConfig::with_sample_rate(1_000.0)
        };
        let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config);
        let c = &mut parts.controller;
        let trig = c.add_module(&phase::SCALE).unwrap();
        let add = c.add_module(&math::ADD).unwrap();
        let delay = c.add_module(&time::DELAY).unwrap();
        let feedback = c.add_module(&level::SCALE).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        // Default `time` is 0.2 s = 200 samples at 1,000 Hz (already settled).
        // With the inserted 1-sample unit delay on the return cable, echoes
        // are spaced by `200 + 1 = 201` samples.
        c.set(feedback, param!(level::SCALE, "depth"), 0.5).unwrap();
        c.connect_ports(trig, output!(phase::SCALE, "trigger"), add, input!(math::ADD, "a"))
            .unwrap();
        c.connect_ports(add, output!(math::ADD, "out"), delay, input!(time::DELAY, "in"))
            .unwrap();
        c.connect_ports(delay, output!(time::DELAY, "out"), feedback, input!(level::SCALE, "in"))
            .unwrap();
        c.connect_ports(feedback, output!(level::SCALE, "out"), add, input!(math::ADD, "b"))
            .unwrap();
        c.connect_ports(delay, output!(time::DELAY, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        let report = c.commit().unwrap().clone();
        assert_eq!(report.loops.len(), 1);
        assert_eq!(report.loops[0].inserted_delays.len(), 1);
        parts
    };

    let b1 = render(&mut build(), 1_024, 1, &[]);
    let b32 = render(&mut build(), 1_024, 32, &[]);
    let b77 = render(&mut build(), 1_024, 77, &[]);
    let b1024 = render(&mut build(), 1_024, 1_024, &[]);
    assert_eq!(b1, b32, "1 vs 32");
    assert_eq!(b32, b77, "32 vs 77");
    assert_eq!(b32, b1024, "32 vs 1024");

    // The phase trigger fires 1.0 on frame 0 (bar start).
    // First pass through the 200-sample delay line arrives at frame 200 (1.0),
    // second pass after `200 + 1 = 201` samples at frame 401 (0.5),
    // third pass at frame 602 (0.25).
    let left = &b32.0;
    assert!((left[200] - 1.0).abs() < 1e-4, "first echo at 200: {}", left[200]);
    assert!((left[401] - 0.5).abs() < 1e-3, "second echo at 401: {}", left[401]);
    assert!((left[602] - 0.25).abs() < 1e-3, "third echo at 602: {}", left[602]);
}

/// Checks stereo port channel declarations (`PerChannel` / `Downmix`) and
/// verifies that independent left and right delay and all-pass paths through
/// the engine process each channel without crosstalk.
#[test]
fn delay_and_allpass_ports_and_left_right_engine_paths_are_independent() {
    // ADR-0020 and docs/design/delay.md, Stereo: `in` and `out` are
    // `PerChannel`, `time` is `Downmix`.
    use kudelma_core::Channels;
    for descriptor in [&time::DELAY, &time::ALLPASS] {
        assert_eq!(descriptor.inputs[0].name, "in");
        assert_eq!(descriptor.inputs[0].channels, Channels::PerChannel);
        assert_eq!(descriptor.inputs[1].name, "time");
        assert_eq!(descriptor.inputs[1].channels, Channels::Downmix);
        assert_eq!(descriptor.outputs[0].name, "out");
        assert_eq!(descriptor.outputs[0].channels, Channels::PerChannel);
    }

    // Feed different left (sine) and right (saw) signals through a left and
    // right delay line and all-pass in the engine, and check that each output
    // channel equals that channel's input delayed, with no crosstalk.
    let build_dry_or_wet = |with_delays: bool| {
        let config = EngineConfig {
            output_safety: kudelma_core::OutputSafety::Off,
            ..EngineConfig::with_sample_rate(1_000.0)
        };
        let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config);
        let c = &mut parts.controller;
        let phase_l = c.add_module(&phase::PHASE).unwrap();
        let sine_l = c.add_module(&osc::OSCILLATOR).unwrap();
        let phase_r = c.add_module(&phase::PHASE).unwrap();
        let saw_r = c.add_module(&osc::OSCILLATOR).unwrap();
        c.set(saw_r, param!(osc::OSCILLATOR, "shape"), 2.0).unwrap(); // Saw
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        let join = c.add_module(&mix::JOIN).unwrap();
        c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.set(phase_r, param!(phase::PHASE, "tune"), 7.0).unwrap();
        c.connect_ports(
            phase_l,
            output!(phase::PHASE, "phase"),
            sine_l,
            input!(osc::OSCILLATOR, "phase"),
        )
        .unwrap();
        c.connect_ports(
            phase_r,
            output!(phase::PHASE, "phase"),
            saw_r,
            input!(osc::OSCILLATOR, "phase"),
        )
        .unwrap();
        if with_delays {
            // At 1,000 Hz, default `Delay.time` is 0.2 s (200 samples) and
            // default `Allpass.time` is 0.01 s (10 samples). With `gain = 0`,
            // the all-pass is a 10-sample delay, so each side is delayed by
            // `200 + 10 = 210` samples.
            let delay_l = c.add_module(&time::DELAY).unwrap();
            let ap_l = c.add_module(&time::ALLPASS).unwrap();
            let delay_r = c.add_module(&time::DELAY).unwrap();
            let ap_r = c.add_module(&time::ALLPASS).unwrap();
            c.set(ap_l, param!(time::ALLPASS, "feedback"), 0.0).unwrap();
            c.set(ap_r, param!(time::ALLPASS, "feedback"), 0.0).unwrap();
            c.connect_ports(
                sine_l,
                output!(osc::OSCILLATOR, "out"),
                delay_l,
                input!(time::DELAY, "in"),
            )
            .unwrap();
            c.connect_ports(delay_l, output!(time::DELAY, "out"), ap_l, input!(time::ALLPASS, "in"))
                .unwrap();
            c.connect_ports(ap_l, output!(time::ALLPASS, "out"), join, input!(mix::JOIN, "left"))
                .unwrap();
            c.connect_ports(
                saw_r,
                output!(osc::OSCILLATOR, "out"),
                delay_r,
                input!(time::DELAY, "in"),
            )
            .unwrap();
            c.connect_ports(delay_r, output!(time::DELAY, "out"), ap_r, input!(time::ALLPASS, "in"))
                .unwrap();
            c.connect_ports(ap_r, output!(time::ALLPASS, "out"), join, input!(mix::JOIN, "right"))
                .unwrap();
        } else {
            c.connect_ports(sine_l, output!(osc::OSCILLATOR, "out"), join, input!(mix::JOIN, "left"))
                .unwrap();
            c.connect_ports(saw_r, output!(osc::OSCILLATOR, "out"), join, input!(mix::JOIN, "right"))
                .unwrap();
        }
        c.commit().unwrap();
        render(&mut parts, 512, 64, &[])
    };

    let (dry_l, dry_r) = build_dry_or_wet(false);
    let (wet_l, wet_r) = build_dry_or_wet(true);
    assert_ne!(dry_l, dry_r, "left and right sources differ");
    // Wait past the 5 ms gain smoother on `ap_l` / `ap_r` (5 samples at 1 kHz)
    // plus the 210-sample total delay: from frame 220 onward, each channel
    // matches its own dry source shifted by 210 samples.
    for i in 220..512 {
        assert!(
            (wet_l[i] - dry_l[i - 210]).abs() < 1e-4,
            "left frame {i}: got {}, expected {}",
            wet_l[i],
            dry_l[i - 210]
        );
        assert!(
            (wet_r[i] - dry_r[i - 210]).abs() < 1e-4,
            "right frame {i}: got {}, expected {}",
            wet_r[i],
            dry_r[i - 210]
        );
    }
}

/// Checks that the assignments in `patch-library/patches/modulation.ron` change
/// the sound: the same patch with its `modulation` list removed plays
/// something different, and so does the patch with only the LFO or only
/// the envelope assignment removed, so each one is heard on its own
/// (#150, FR-MOD-01).
#[test]
fn modulation_patch_differs_from_the_same_patch_without_assignments() {
    let config = || EngineConfig {
        output_safety: kudelma_core::OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let patch = common::load_patch(&patch_path("modulation.ron"));
    assert_eq!(patch.modulation.len(), 2, "an LFO and an envelope on the cutoff");
    let play = |patch: &kudelma_patch::Patch| {
        let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config());
        patch.load_into(&mut parts.controller).expect("example patch is valid");
        render(&mut parts, 48_000, 128, &one_note()).0
    };
    let modulated = play(&patch);
    assert!(rms(&modulated[1_000..20_000]) > 0.01, "note should be audible");

    // The patch without the assignments named by `remove`, by source module.
    let without = |remove: &[u32]| {
        let mut changed = patch.clone();
        changed.modulation.retain(|m| !remove.contains(&m.source.0));
        assert_eq!(
            changed.modulation.len(),
            2 - remove.len(),
            "{remove:?} names assignments"
        );
        changed
    };
    for (what, remove) in [("both", &[5, 6][..]), ("the LFO", &[5][..]), ("the envelope", &[6][..])] {
        let other = play(&without(remove));
        let difference: Vec<f32> = modulated.iter().zip(&other).map(|(a, b)| a - b).collect();
        let difference = rms(&difference[1_000..20_000]);
        assert!(
            difference > 0.01,
            "removing {what} should change the sound, difference RMS {difference}"
        );
    }
}

/// Checks that `patch-library/patches/plucked-string.ron` rings at A3 (220 Hz).
#[test]
fn plucked_string_patch_rings_at_a3() {
    // docs/design/delay.md, Worked example: `plucked-string.ron` is tuned to
    // A3 (220 Hz at 48 kHz) once `time` (212.88 samples), `delay1` (1 sample),
    // and the 3,500 Hz Multimode Filter low-pass phase delay (~4.28 samples) are summed.
    let mut parts = load_raw("plucked-string.ron");
    let note = [Note {
        note: 57,
        on: 1_000,
        off: 24_000,
    }];
    let (left, _) = render(&mut parts, 48_000, 128, &note);
    // Measure pitch in the steady decaying tail after the noise burst settles
    // (frames 4,800..24,000 = 0.1 s..0.5 s) by finding the autocorrelation peak
    // around the expected 218-sample period.
    let tail = &left[4_800..24_000];
    let corr = |lag: usize| -> f64 {
        tail.iter()
            .zip(&tail[lag..])
            .map(|(&a, &b)| f64::from(a) * f64::from(b))
            .sum()
    };
    let best_lag = (200..=235)
        .max_by(|&a, &b| corr(a).partial_cmp(&corr(b)).unwrap())
        .unwrap();
    // Parabolic interpolation around `best_lag` for sub-sample period accuracy.
    let y0 = corr(best_lag - 1);
    let y1 = corr(best_lag);
    let y2 = corr(best_lag + 1);
    let delta = 0.5 * (y0 - y2) / (y0 - 2.0 * y1 + y2);
    let period_samples = best_lag as f64 + delta;
    let freq_hz = f64::from(SAMPLE_RATE) / period_samples;
    assert!(
        (freq_hz - 220.0).abs() < 0.5,
        "expected ~220.0 Hz, got {freq_hz:.2} Hz (period {period_samples:.2} samples)"
    );
}

/// Checks that `core.fx.simple-delay` and `core.fx.diffuser` stay bounded and
/// block-size invariant when modulated at audio rate through both the `time`
/// input cable and wireless parameter assignments on `time` and `gain`.
#[test]
fn delay_and_allpass_stay_bounded_and_block_invariant_under_audio_rate_modulation() {
    let build = |block_size: usize| -> (Vec<f32>, Vec<f32>) {
        let config = EngineConfig {
            output_safety: kudelma_core::OutputSafety::Off,
            ..EngineConfig::with_sample_rate(SAMPLE_RATE)
        };
        let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config);
        let c = &mut parts.controller;

        // Audio source: 220 Hz saw oscillator.
        let src_phase = c.add_module(&phase::PHASE).unwrap();
        let src = c.add_module(&osc::OSCILLATOR).unwrap();
        c.set(src, param!(osc::OSCILLATOR, "shape"), 2.0).unwrap(); // Saw
        c.connect_ports(
            src_phase,
            output!(phase::PHASE, "phase"),
            src,
            input!(osc::OSCILLATOR, "phase"),
        )
        .unwrap();

        // Audio-rate modulator (~440 Hz sine) driving both the `time` cable
        // (scaled to ±2 ms) and wireless assignments on `time` and `gain`.
        let mod_phase = c.add_module(&phase::PHASE).unwrap();
        c.set(mod_phase, param!(phase::PHASE, "tune"), 9.0).unwrap();
        let mod_osc = c.add_module(&osc::OSCILLATOR).unwrap();
        let mod_scale = c.add_module(&level::SCALE).unwrap();
        c.set(mod_scale, param!(level::SCALE, "depth"), 0.002).unwrap();
        c.connect_ports(
            mod_phase,
            output!(phase::PHASE, "phase"),
            mod_osc,
            input!(osc::OSCILLATOR, "phase"),
        )
        .unwrap();
        c.connect_ports(
            mod_osc,
            output!(osc::OSCILLATOR, "out"),
            mod_scale,
            input!(level::SCALE, "in"),
        )
        .unwrap();

        let delay = c.add_module(&time::DELAY).unwrap();
        c.set(delay, param!(time::DELAY, "time"), 0.008).unwrap();
        let allpass = c.add_module(&time::ALLPASS).unwrap();
        c.set(allpass, param!(time::ALLPASS, "time"), 0.008).unwrap();
        c.set(allpass, param!(time::ALLPASS, "feedback"), 0.9).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        let join = c.add_module(&mix::JOIN).unwrap();
        c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();

        c.connect_ports(src, output!(osc::OSCILLATOR, "out"), delay, input!(time::DELAY, "in"))
            .unwrap();
        c.connect_ports(
            mod_scale,
            output!(level::SCALE, "out"),
            delay,
            input!(time::DELAY, "time"),
        )
        .unwrap();
        c.connect_ports(
            src,
            output!(osc::OSCILLATOR, "out"),
            allpass,
            input!(time::ALLPASS, "in"),
        )
        .unwrap();
        c.connect_ports(
            mod_scale,
            output!(level::SCALE, "out"),
            allpass,
            input!(time::ALLPASS, "time"),
        )
        .unwrap();
        c.connect_ports(delay, output!(time::DELAY, "out"), join, input!(mix::JOIN, "left"))
            .unwrap();
        c.connect_ports(allpass, output!(time::ALLPASS, "out"), join, input!(mix::JOIN, "right"))
            .unwrap();

        c.assign(
            mod_osc,
            output!(osc::OSCILLATOR, "out"),
            delay,
            param!(time::DELAY, "time"),
            0.1,
        )
        .unwrap();
        c.assign(
            mod_osc,
            output!(osc::OSCILLATOR, "out"),
            allpass,
            param!(time::ALLPASS, "time"),
            0.1,
        )
        .unwrap();
        c.assign(
            mod_osc,
            output!(osc::OSCILLATOR, "out"),
            allpass,
            param!(time::ALLPASS, "feedback"),
            0.1,
        )
        .unwrap();

        let delay_ref = c.output(delay, output!(time::DELAY, "out")).unwrap();
        let allpass_ref = c.output(allpass, output!(time::ALLPASS, "out")).unwrap();
        let delay_probe = c.add_probe(delay_ref, ProbeKind::Scope).unwrap();
        let allpass_probe = c.add_probe(allpass_ref, ProbeKind::Scope).unwrap();
        c.commit().unwrap();

        let total_frames = 4_096;
        let mut left = vec![0.0f32; total_frames];
        let mut right = vec![0.0f32; total_frames];
        let mut offset = 0;
        let mut delay_unclipped = Vec::with_capacity(total_frames);
        let mut allpass_unclipped = Vec::with_capacity(total_frames);
        while offset < total_frames {
            let n = block_size.min(total_frames - offset);
            parts
                .engine
                .process(&mut left[offset..offset + n], &mut right[offset..offset + n]);
            for chunk in parts.telemetry.scope() {
                if chunk.probe == delay_probe {
                    delay_unclipped.extend_from_slice(chunk.samples());
                } else if chunk.probe == allpass_probe {
                    allpass_unclipped.extend_from_slice(chunk.samples());
                }
            }
            offset += n;
        }
        assert_eq!(delay_unclipped.len(), total_frames);
        assert_eq!(allpass_unclipped.len(), total_frames);
        (delay_unclipped, allpass_unclipped)
    };

    let (ref_delay, ref_allpass) = build(1);
    assert!(ref_delay.iter().all(|x| x.is_finite() && x.abs() <= 1.25 + 1e-5));
    assert!(ref_allpass.iter().all(|x| x.is_finite() && x.abs() < 10.0));
    for block in [32, 77, 512] {
        let (d, ap) = build(block);
        assert_eq!(d, ref_delay, "delay block size {block} differs from 1");
        assert_eq!(ap, ref_allpass, "allpass block size {block} differs from 1");
    }
}

/// MIDI Note runs with no cable, because its gate light shows what it
/// holds. So it follows every key while unplugged, and a cable added later
/// finds no stuck gate (FR-GRAPH-09). A noise source with no cable shows
/// nothing, so it is skipped.
#[test]
fn midi_note_runs_unconnected_and_a_noise_source_does_not() {
    let mut parts =
        kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let note = parts.controller.add_module(&midi::NOTE_IN).unwrap();
    let noise = parts.controller.add_module(&osc::NOISE).unwrap();
    let report = parts.controller.commit().unwrap();
    assert_eq!(report.skipped.iter().copied().collect::<Vec<_>>(), vec![noise]);

    let gate = display_index(&parts, note, display!(midi::NOTE_IN, "gate"));
    let held = Note {
        note: 60,
        on: 10,
        off: 10_000,
    };
    render(&mut parts, 128, 64, &[held]);
    assert_eq!(
        parts.controller.display(note, gate),
        Some(1.0),
        "the gate light follows the key"
    );
}

/// An engine running `max_block`-frame buffers with a Clock at 1/4 on the
/// left output and a Phase Ratio's trigger on the bar phase on the right. The LFO in
/// synced mode passes the bar phase on, since its phase input follows the
/// transport. The fade-in has played and the transport has been reset, so
/// the next frame is bar 1.
fn clock_against_bar(block: usize) -> EngineParts {
    let config = EngineConfig {
        max_block: block,
        output_safety: kudelma_core::OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    let clock = c.add_module(&clock::CLOCK).unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "sync"), 1.0).unwrap();
    let bar = c.add_module(&phase::SCALE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.connect_ports(clock, output!(clock::CLOCK, "trigger"), join, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(lfo, output!(lfo::LFO, "phase"), bar, input!(phase::SCALE, "phase"))
        .unwrap();
    c.connect_ports(bar, output!(phase::SCALE, "trigger"), join, input!(mix::JOIN, "right"))
        .unwrap();
    c.commit().unwrap();
    // Play past the fade-in, which runs even with the safety stage off.
    render(&mut parts, 1_024, block, &[]);
    parts.controller.reset_transport().unwrap();
    parts
}

/// Frames where `signal` is high.
fn highs(signal: &[f32]) -> Vec<usize> {
    signal
        .iter()
        .enumerate()
        .filter(|&(_, &x)| x > 0.5)
        .map(|(i, _)| i)
        .collect()
}

/// docs/design/clock.md, acceptance: Clock at 1/4 in 4/4 fires four
/// triggers per bar, in line with the bar phase wrap, at block sizes 1, 32,
/// and 1024.
#[test]
fn clock_quarter_notes_fire_four_per_bar_on_the_bar_line() {
    // Two bars at 120 BPM and 48 kHz, and one frame of the third.
    const BAR: usize = 96_000;
    let frames = 2 * BAR + 1;
    let reference = render(&mut clock_against_bar(1_024), frames, 1_024, &[]);
    let (clock, bar) = &reference;
    // Bar 1 fires on the reset; every beat after it fires too.
    let expected: Vec<usize> = (0..=8).map(|beat| beat * BAR / 4).collect();
    assert_eq!(highs(clock), expected);
    // The bar phase wraps at bars 2 and 3 (the reset to 0 is not a wrap),
    // and the Clock fires on the same frames.
    let bar_lines = highs(bar);
    assert_eq!(bar_lines, [BAR, 2 * BAR]);
    assert!(bar_lines.iter().all(|frame| clock[*frame] == 1.0));
    for block in [1, 32] {
        let other = render(&mut clock_against_bar(block), frames, block, &[]);
        assert_eq!(other, reference, "block size {block}");
    }
}

/// The Clock gives the same output at block sizes 1, 32, and 1024 through
/// a stop, a start, a tempo change, and a reset.
#[test]
fn clock_through_transport_changes_does_not_depend_on_block_size() {
    let run = |block: usize| {
        let mut parts = clock_against_bar(block);
        render_with(&mut parts, 80 * 1_024, block, &[], |frame, parts| {
            let controller = &mut parts.controller;
            match frame {
                10_240 => controller.set_running(false).unwrap(),
                20_480 => controller.set_running(true).unwrap(),
                30_720 => {
                    controller.set_tempo(97.0).unwrap();
                }
                40_960 => controller.reset_transport().unwrap(),
                _ => {}
            }
        })
    };
    let reference = run(1_024);
    // The reset at frame 40 960 fires bar 1 once, at once.
    assert_eq!(reference.0[40_960], 1.0);
    assert_eq!(reference.0[40_959], 0.0);
    for block in [1, 32] {
        assert_eq!(run(block), reference, "block size {block}");
    }
}

/// An offline render puts each event on its frame, at any buffer size: on the
/// first and last frame of a buffer, and two on one frame in the order given.
#[test]
fn offline_events_play_on_their_frames_at_any_block_size() {
    let on = |frame: usize, note: u8| (frame, MidiEvent::note_on(0, 0, note, 100));
    let off = |frame: usize, note: u8| (frame, MidiEvent::note_off(0, 0, note));
    // All after the 480 frames of the start's fade-in. 539 and 1 024 start
    // buffers, 615 and 1 023 end them. At 1 200 the note ends and starts again on
    // one frame: the gate falls for that frame. In the other order, at 1 400, the
    // note plays for one frame.
    let events = [
        on(539, 60),
        off(615, 60),
        on(1_023, 61),
        off(1_024, 61),
        on(1_100, 62),
        off(1_200, 62),
        on(1_200, 62),
        off(1_300, 62),
        on(1_400, 63),
        off(1_400, 63),
    ];
    let play = |block: usize| {
        let config = EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::with_sample_rate(SAMPLE_RATE)
        };
        let mut parts = create_engine(kudelma_modules::registry(), config);
        let c = &mut parts.controller;
        let note = c.add_module(&midi::NOTE_IN).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.connect_ports(note, output!(midi::NOTE_IN, "gate"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        let (mut left, mut right) = (vec![0.0; 1_500], vec![0.0; 1_500]);
        for (start, n) in offline::blocks(left.len(), block) {
            let buffer = start..start + n;
            let (left, right) = (&mut left[buffer.clone()], &mut right[buffer]);
            assert_eq!(offline::play_block(&mut parts, &events, start, left, right), 0);
        }
        left
    };
    let reference = play(512);
    let high: Vec<usize> = (0..reference.len()).filter(|&i| reference[i] > 0.5).collect();
    let spans = [539..615, 1_023..1_024, 1_100..1_200, 1_201..1_300, 1_400..1_401];
    let expected: Vec<usize> = spans.into_iter().flatten().collect();
    assert_eq!(high, expected);
    for block in [1, 77] {
        assert_eq!(play(block), reference, "block size {block}");
    }
}

/// The Envelope's End, patched back into its own Gate, repeats an AD every
/// attack plus decay: the cable's one frame of delay puts the new attack's
/// first step on the frame after the end (envelope.md, End). A button's
/// press, 1 for the first block, starts it.
#[test]
fn an_envelope_that_starts_itself_repeats() {
    let mut parts = create_engine(
        kudelma_modules::registry(),
        EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::with_sample_rate(SAMPLE_RATE)
        },
    );
    let c = &mut parts.controller;
    let press = c.add_module(&math::CONSTANT).unwrap();
    let either = c.add_module(&math::ADD).unwrap();
    let envelope = c.add_module(&env::ENVELOPE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(press, param!(math::CONSTANT, "value"), 1.0).unwrap();
    for (param, value) in [
        (param!(env::ENVELOPE, "mode"), 1.0),
        (param!(env::ENVELOPE, "attack"), 0.01),
        (param!(env::ENVELOPE, "decay"), 0.04),
    ] {
        c.set(envelope, param, value).unwrap();
    }
    let end = output!(env::ENVELOPE, "end");
    for (from, port, to, input) in [
        (press, output!(math::CONSTANT, "out"), either, input!(math::ADD, "a")),
        (envelope, end, either, input!(math::ADD, "b")),
        (
            either,
            output!(math::ADD, "out"),
            envelope,
            input!(env::ENVELOPE, "gate"),
        ),
        (envelope, end, out, input!(io::AUDIO_OUT, "in")),
    ] {
        c.connect_ports(from, port, to, input).unwrap();
    }
    c.commit().unwrap();
    let (mut played, _) = render(&mut parts, 256, 256, &[]);
    parts
        .controller
        .set(press, param!(math::CONSTANT, "value"), 0.0)
        .unwrap();
    parts.controller.commit().unwrap();
    played.extend(render(&mut parts, 24_000, 256, &[]).0);
    let ends: Vec<usize> = (0..played.len()).filter(|&i| played[i] > 0.0).collect();
    assert!(ends.len() >= 9, "it goes on: {ends:?}");
    let period = (0.05 * SAMPLE_RATE) as usize;
    for pair in ends.windows(2) {
        assert_eq!(pair[1] - pair[0], period, "{ends:?}");
    }
}
