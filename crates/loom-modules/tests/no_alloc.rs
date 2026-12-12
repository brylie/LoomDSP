//! NFR-RT-06: the audio path must never allocate or free.
//!
//! This test binary installs an allocator that aborts if any allocation or
//! deallocation happens inside `assert_no_alloc`. Every call to
//! `Engine::process` runs inside it, while the control side edits the graph
//! between buffers (where allocation is allowed). Every output is probed, so
//! telemetry runs too, both while the UI drains it and while its queues are
//! full (FR-VIS-04, NFR-RT-07).
//!
//! `every_module_never_allocates` runs `process` for every built-in DSP
//! module, so a new module is checked as soon as it is in `ALL`, whether or
//! not an example patch uses it.
//!
//! The check is active in debug builds, which is how `cargo test` runs.
//! `assert_no_alloc` has no `AllocDisabler` in release builds, so this file is
//! empty there: a release build could not abort on allocation anyway.

#![cfg(debug_assertions)]

mod common;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use common::*;
use loom_core::{
    EngineConfig, InputRef, MidiControl, MidiEvent, OutputRef, OutputSafety, ProbeKind, TimeSignature, create_engine,
};
use std::io::Write;

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// Unknown-module processing and schedule swaps never allocate on the audio thread.
#[test]
fn unknown_module_never_allocates() {
    let mut parts = load("subtractive.ron");
    let id = parts
        .controller
        .add_unknown(loom_core::UnknownModule {
            kind: "future.effect@1".into(),
            params: Default::default(),
            ranges: Default::default(),
            data: Default::default(),
            inputs: vec!["in".into()],
            outputs: vec!["out".into()],
            parameters: vec![],
        })
        .unwrap();
    parts
        .controller
        .connect_named(loom_core::ModuleId(8), "out", id, "in")
        .unwrap();
    parts
        .controller
        .connect_named(id, "out", loom_core::ModuleId(9), "in")
        .unwrap();
    parts.controller.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    for _ in 0..4 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
}

/// `copy_state_from` runs on the audio thread when a module turns stereo,
/// so it must not allocate or free (stereo spec, rule 26). Checked for every
/// built-in DSP module, between two instances that have both run.
#[test]
fn copying_state_never_allocates() {
    let config = loom_core::ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 512,
    };
    for descriptor in loom_modules::ALL {
        let Some(factory) = descriptor.role.factory() else {
            continue;
        };
        let running = factory(&config);
        let mut copy = factory(&config);
        assert_no_alloc(|| copy.copy_state_from(&*running));
    }
}

/// `process` never allocates for any built-in DSP module, including modules
/// that no example patch uses (CONTRIBUTING.md, Rules for audio code).
///
/// Each module runs alone in its own engine, so a failure points at one
/// module. A fast LFO feeds every input, so gates cross their threshold and
/// audio inputs carry a tone. Every output has a probe, so the module is
/// scheduled (FR-GRAPH-09). Between buffers every parameter moves across its
/// range, so smoothing and the paths that react to a new value run too.
///
/// An allocation aborts the whole test binary, so no test result names the
/// module. Run with `LOOM_TRACE_NO_ALLOC=1` to print each module's ID before
/// it runs: the last ID printed is the one that allocated.
#[test]
fn every_module_never_allocates() {
    let trace = std::env::var_os("LOOM_TRACE_NO_ALLOC").is_some();
    // The Buffer Reader is added by its ID while it is a test module, with
    // the shared test audio in its slot (buffer-reader.md, rule 22).
    let reader = &loom_modules::sample::READER;
    let modules = loom_modules::ALL
        .iter()
        .copied()
        .chain(std::iter::once(reader))
        .filter(|descriptor| descriptor.role.factory().is_some());
    for descriptor in modules {
        // Not `eprintln!`: the test harness captures that, and an abort
        // throws captured output away.
        if trace {
            let _ = writeln!(std::io::stderr(), "every_module_never_allocates: {}", descriptor.id);
        }

        let mut parts = create_engine(registry_with_reader(), EngineConfig::with_sample_rate(SAMPLE_RATE));
        let controller = &mut parts.controller;
        // A patch has exactly one Transport, and the engine starts with it.
        let module = match controller.transport_module() {
            Some(transport) if descriptor.id == "loom.clock.transport" => transport,
            _ => controller.add_module(descriptor.id).unwrap(),
        };
        // The shared test audio in each audio slot; other slots keep their
        // defaults.
        for (index, data) in slot_data(descriptor).into_iter().enumerate() {
            if matches!(data, loom_core::SlotData::Buffer(_)) {
                controller.set_data(module, index, data).unwrap();
            }
        }
        let lfo = controller.add_module("loom.mod.lfo").unwrap();
        controller.set_param_named(lfo, "rate", 30.0).unwrap();
        let wave = controller.output_ref(lfo, "out").unwrap();
        for port in 0..descriptor.inputs.len() {
            controller.connect(wave, InputRef { module, port }).unwrap();
        }
        for port in 0..descriptor.outputs.len() {
            controller
                .add_probe(OutputRef { module, port }, ProbeKind::MeterAndScope)
                .unwrap();
        }
        controller.commit().unwrap();

        let mut left = vec![0.0; 1024];
        let mut right = vec![0.0; 1024];
        for i in 0..60usize {
            // Control thread: allocation allowed here.
            for (index, param) in descriptor.params.iter().enumerate() {
                let step = ((i + 3 * index) % 10) as f32 / 9.0;
                parts
                    .controller
                    .set_param(module, index, param.min + (param.max - param.min) * step)
                    .unwrap();
            }
            parts.controller.commit().unwrap();
            parts.telemetry.meters().for_each(drop);
            parts.telemetry.scope().for_each(drop);
            let frames = [1, 32, 128, 129, 1024][i % 5];

            // Audio thread: no allocation allowed.
            assert_no_alloc(|| {
                parts.engine.process(&mut left[..frames], &mut right[..frames]);
            });
        }
    }
}

/// The worst burst for a Gate Shaper: far more edges than it has room for, with
/// a falling delay, so for the first ~0.36 s each gate goes to the front of a
/// full queue and the last one is dropped; after that the delay falls more
/// slowly than time passes, and the gates go to the back. In From input mode,
/// each fall of the input gives a waiting gate its length.
#[test]
fn a_gate_shaper_burst_never_allocates() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let pitch = c.add_module("loom.phase.generator").unwrap();
    c.set_param_named(pitch, "octave", 5.5).unwrap();
    let edges = c.add_module("loom.osc.sine").unwrap();
    c.connect_named(pitch, "phase", edges, "phase").unwrap();
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    c.set_param_named(lfo, "shape", 3.0).unwrap();
    let shaper = c.add_module("loom.gate.shaper").unwrap();
    c.connect_named(edges, "out", shaper, "gate").unwrap();
    c.set_param_named(shaper, "length_mode", 2.0).unwrap();
    c.set_param_named(shaper, "delay", 2.0).unwrap();
    c.add_assignment_named(lfo, "out", shaper, "delay", 0.5).unwrap();
    let gate = c.output_ref(shaper, "gate").unwrap();
    c.add_probe(gate, ProbeKind::Meter).unwrap();
    c.commit().unwrap();
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    let (mut kept, mut dropped) = (0, 0);
    // The delay is on the time mapping, with the knob at 2 s, the top of its
    // travel. The ramp starts at 0, so the delay falls from 2 s to about
    // 45 ms in the first half second, and a gate that rises later starts
    // earlier, until about 0.36 s. Only 512 gates fit, the ones that start
    // first, and all of them start before 0.65 s. The ones before them,
    // which would start after that, are dropped. The test catches a queue
    // of 8192, whose gates play there; a queue of 2048 still drops them all
    // before 0.65 s, so it would pass. Then the delay jumps to 2 s and stays
    // there, so no later gate starts before 1 s.
    for block in 0..(2.0 * SAMPLE_RATE) as usize / 512 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
        let high = parts.telemetry.meters().any(|reading| reading.peak > 0.0);
        let seconds = (block * 512) as f32 / SAMPLE_RATE;
        if (0.5..0.6).contains(&seconds) {
            kept += usize::from(high);
        } else if (0.65..0.95).contains(&seconds) {
            dropped += usize::from(high);
        }
    }
    assert!(kept > 0, "no gate played");
    assert_eq!(dropped, 0, "the queue was never full");
}

#[test]
fn audio_thread_never_allocates() {
    for patch in [
        "sine.ron",
        "subtractive.ron",
        "fm-feedback.ron",
        "fm-feedback-delay1.ron",
        "plucked-string.ron",
        "polysynth.ron",
    ] {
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
        let mut left = vec![0.0; 1024];
        let mut right = vec![0.0; 1024];
        let mut extra = Vec::new();
        for i in 0..400usize {
            // Control thread: allocation allowed here.
            if i % 7 == 0 {
                let id = parts.controller.add_module("loom.filter.multimode").unwrap();
                let lowpass = parts.controller.output_ref(id, "low_pass").unwrap();
                parts.controller.add_probe(lowpass, ProbeKind::Scope).unwrap();
                // A pair comes and goes too, with the queue drained and full.
                let pair = parts.controller.add_probe_pair(lowpass, lowpass, None).unwrap();
                if i % 3 == 0 {
                    parts.controller.remove_probe(pair).unwrap();
                }
                extra.push(id);
            }
            // Close the loop a buffer later, once the filter has run. The
            // inserted delay is new, so the swap starts it from the old
            // schedule's last low-pass value (live patching spec, rule 5).
            if i % 7 == 1
                && let Some(&id) = extra.last()
            {
                parts.controller.connect_named(id, "low_pass", id, "in").unwrap();
            }
            if i % 11 == 0
                && let Some(id) = extra.pop()
            {
                parts.controller.remove_module(id).unwrap();
            }
            // Assignments compile into the schedule and are filled on the
            // audio thread, so adding and removing them here must not make
            // `process` allocate.
            if i % 9 == 0
                && let Some(&id) = extra.last()
            {
                parts
                    .controller
                    .add_assignment_named(id, "low_pass", id, "cutoff", 0.2)
                    .unwrap();
            }
            // MIDI mappings compile into the schedule too, and control
            // changes set parameters on the audio thread.
            if i % 9 == 4
                && let Some(&id) = extra.last()
            {
                let control = MidiControl {
                    channel: 0,
                    controller: (i / 9 % 128) as u8,
                };
                parts.controller.map_midi_named(control, id, "cutoff").unwrap();
                // Each mode has its own path through the engine's tables.
                let mode = match i / 9 % 3 {
                    0 => loom_core::MidiMode::Absolute,
                    1 => loom_core::MidiMode::Pickup,
                    _ => loom_core::MidiMode::Relative(loom_core::MidiEncoding::Offset64),
                };
                let index = parts
                    .controller
                    .graph()
                    .node(id)
                    .unwrap()
                    .descriptor
                    .param_index("cutoff")
                    .unwrap();
                parts
                    .controller
                    .set_midi_options(
                        id,
                        index,
                        loom_core::MidiMappingOptions {
                            mode,
                            ..loom_core::MidiMappingOptions::DEFAULT
                        },
                    )
                    .unwrap();
                // An exposed range narrows what MIDI sweeps, and changes
                // under running mappings, so schedules swap with new spans.
                let limit = if i / 9 % 2 == 0 {
                    loom_core::ParamRange::new(200.0, 2000.0)
                } else {
                    loom_core::ParamRange::new(500.0, 1000.0)
                };
                parts.controller.set_limits([(id, index, limit)]).unwrap();
            }
            if i % 3 == 0 {
                parts
                    .midi
                    .send(MidiEvent::control_change(0, 0, (i / 9 % 128) as u8, (i % 128) as u8));
            }
            if i % 17 == 0 {
                let id = parts.controller.graph().assignments().next().map(|(id, _)| id);
                if let Some(id) = id {
                    parts.controller.set_assignment_depth(id, -0.15).unwrap();
                }
            }
            parts.controller.commit().unwrap();
            if i % 50 == 0 {
                parts.midi.send(MidiEvent::note_on(3, 0, 60 + (i % 12) as u8, 90));
            }
            if i % 50 == 25 {
                parts.midi.send(MidiEvent::note_off(0, 0, 60 + ((i - 25) % 12) as u8));
            }
            // Transport changes are applied on the audio thread too.
            match i % 13 {
                3 => {
                    parts.controller.set_tempo(60.0 + i as f64).unwrap();
                }
                5 => parts.controller.set_running(i % 2 == 0).unwrap(),
                8 => parts.controller.reset_transport().unwrap(),
                11 => parts.controller.set_time_signature(TimeSignature::new(7, 8)).unwrap(),
                _ => {}
            }
            // The Transport module's parameters and inputs ask the engine
            // for changes on the audio thread, and a cable on `run` splits
            // blocks on the transport grid (clock.md, rule 11).
            if let Some(transport) = parts.controller.transport_module() {
                match i % 29 {
                    2 => drop(
                        parts
                            .controller
                            .set_param_named(transport, "tempo", 90.0 + i as f32 % 50.0),
                    ),
                    6 => drop(parts.controller.set_param_named(transport, "beats", (1 + i % 7) as f32)),
                    9 => drop(parts.controller.set_param_named(transport, "reset", (i % 2) as f32)),
                    12 => {
                        let lfo = parts.controller.add_module("loom.mod.lfo").unwrap();
                        parts.controller.set_param_named(lfo, "shape", 4.0).unwrap();
                        parts.controller.set_param_named(lfo, "rate", 40.0).unwrap();
                        parts.controller.connect_named(lfo, "out", transport, "run").unwrap();
                        parts.controller.connect_named(lfo, "out", transport, "reset").unwrap();
                    }
                    20 => {
                        // The run cable goes, so blocks stop splitting.
                        let lfo = parts.controller.graph().cables().find(|(_, to)| to.module == transport);
                        if let Some((from, _)) = lfo {
                            parts.controller.remove_module(from.module).unwrap();
                        }
                    }
                    _ => {}
                }
            }
            // So are safety mode changes (ADR-0019), whose fade spans buffers.
            if i % 19 == 0 {
                let mode = [OutputSafety::Clean, OutputSafety::Off, OutputSafety::LowLatency][i / 19 % 3];
                parts.controller.set_output_safety(mode).unwrap();
            }
            // Panic (panic.md) runs on the audio thread, and its reset can
            // fall inside a buffer. It also runs from its MIDI trigger.
            if i % 23 == 0 {
                parts.controller.panic();
            }
            // MIDI inputs come and go (device-changes.md): the engine
            // tracks their notes and releases them without allocating.
            let input = loom_core::MidiInputId(1 + (i / 10 % 3) as u16);
            if i % 10 == 0 {
                parts.controller.open_midi_input(input).unwrap();
            }
            if i % 10 == 3 {
                parts.midi.send(MidiEvent::note_on(0, 0, 64, 90).from_input(input));
            }
            if i % 10 == 7 {
                parts.controller.release_midi_input(input).unwrap();
            }
            if i == 0 {
                let trigger = loom_core::PanicTrigger::Note { channel: 0, note: 62 };
                parts.controller.set_panic_trigger(Some(trigger)).unwrap();
            }
            // Drain telemetry for a while, then let the queues fill up.
            if i < 200 {
                parts.telemetry.meters().for_each(drop);
                parts.telemetry.scope().for_each(drop);
                parts.telemetry.pairs().for_each(drop);
            }
            let frames = [1, 32, 128, 129, 1024][i % 5];

            // Audio thread: no allocation allowed.
            assert_no_alloc(|| {
                parts.engine.process(&mut left[..frames], &mut right[..frames]);
            });
        }
        // The fade-out before a stop (rule 14) is applied on the audio
        // thread too, and runs until the engine is silent.
        parts.controller.fade_out().unwrap();
        for frames in [1, 128, 1024] {
            assert_no_alloc(|| {
                parts.engine.process(&mut left[..frames], &mut right[..frames]);
            });
        }
        assert!(parts.engine.is_silent());
        let stats = parts.controller.stats();
        assert!(stats.dropped_scope.load(std::sync::atomic::Ordering::Relaxed) > 0);
    }
}

/// Checks that `loom.fx.delay-line` and `loom.filter.all-pass` never allocate on the
/// audio thread while their `time` and `gain` parameters and `time` input
/// cables change during playback.
#[test]
fn delay_and_allpass_never_allocate_while_sweeping_parameters_and_inputs() {
    let mut parts = load("sine.ron");
    let c = &mut parts.controller;
    let voice = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == "loom.level.amplifier")
        .map(|(id, _)| id)
        .expect("sine.ron has a VCA");
    let out = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == "loom.io.audio-out")
        .map(|(id, _)| id)
        .expect("sine.ron has an audio-out");
    let lfo_phase = c.add_module("loom.phase.generator").unwrap();
    let lfo = c.add_module("loom.osc.sine").unwrap();
    let lfo_scale = c.add_module("loom.level.factor-offset").unwrap();
    let delay = c.add_module("loom.fx.delay-line").unwrap();
    let allpass = c.add_module("loom.filter.all-pass").unwrap();
    c.set_param_named(lfo_scale, "factor", 0.005).unwrap();
    c.connect_named(lfo_phase, "phase", lfo, "phase").unwrap();
    c.connect_named(lfo, "out", lfo_scale, "in").unwrap();
    // Feed the sine voice through the delay line and all-pass in series, with
    // audio-rate time modulation on both.
    c.connect_named(voice, "out", delay, "in").unwrap();
    c.connect_named(lfo_scale, "out", delay, "time").unwrap();
    c.connect_named(delay, "out", allpass, "in").unwrap();
    c.connect_named(lfo_scale, "out", allpass, "time").unwrap();
    c.connect_named(allpass, "out", out, "in").unwrap();
    c.commit().unwrap();

    let mut left = vec![0.0; 1024];
    let mut right = vec![0.0; 1024];
    parts.midi.send(MidiEvent::note_on(0, 0, 60, 100));
    for i in 0..200usize {
        // Control thread: sweep delay time across the full 0.1 ms .. 2.0 s range
        // and all-pass feedback across -0.95 .. 0.95.
        let delay_time = 0.0001 + (i as f32 / 199.0) * 1.9999;
        let ap_time = 0.0001 + ((199 - i) as f32 / 199.0) * 0.1999;
        let ap_feedback = -0.95 + (i as f32 / 199.0) * 1.9;
        parts.controller.set_param_named(delay, "time", delay_time).unwrap();
        parts.controller.set_param_named(allpass, "time", ap_time).unwrap();
        parts
            .controller
            .set_param_named(allpass, "feedback", ap_feedback)
            .unwrap();
        parts.controller.commit().unwrap();

        let frames = [1, 32, 77, 128, 1024][i % 5];
        assert_no_alloc(|| {
            parts.engine.process(&mut left[..frames], &mut right[..frames]);
        });
    }
}

/// The stereo Delay never allocates while its mode, time, time mode, note,
/// and every knob change, and while the tempo moves a time in Notes
/// (delay-effect.md, acceptance). The shared sweep above never moves the
/// tempo.
#[test]
fn the_delay_never_allocates_while_the_tempo_moves() {
    let mut parts = load("sine.ron");
    let c = &mut parts.controller;
    let voice = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == "loom.level.amplifier")
        .map(|(id, _)| id)
        .expect("sine.ron has a VCA");
    let out = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == "loom.io.audio-out")
        .map(|(id, _)| id)
        .expect("sine.ron has an audio-out");
    let delay = c.add_module("loom.fx.delay").unwrap();
    c.connect_named(voice, "out", delay, "in").unwrap();
    c.connect_named(delay, "out", out, "in").unwrap();
    c.set_param_named(delay, "feedback", 0.9).unwrap();
    c.commit().unwrap();

    let mut left = vec![0.0; 1024];
    let mut right = vec![0.0; 1024];
    parts.midi.send(MidiEvent::note_on(0, 0, 60, 100));
    for i in 0..180usize {
        // Control thread: allocation allowed here.
        let c = &mut parts.controller;
        // Every mode, by its number, so a new mode is cycled too.
        c.set_param_named(delay, "mode", (i / 30) as f32).unwrap();
        c.set_param_named(delay, "time_mode", (i / 30 % 2) as f32).unwrap();
        c.set_param_named(delay, "note", (i % 17) as f32).unwrap();
        c.set_param_named(delay, "change", (i / 15 % 2) as f32).unwrap();
        c.set_param_named(delay, "interval", (i / 7 % 3) as f32).unwrap();
        c.set_param_named(delay, "taps", 1.0 + (i % 4) as f32).unwrap();
        c.set_param_named(delay, "time", 0.001 + (i % 9) as f32 * 0.9).unwrap();
        c.set_param_named(delay, "tone", (i % 5) as f32 * 0.5 - 1.0).unwrap();
        c.set_param_named(delay, "wobble", (i % 3) as f32 * 0.5).unwrap();
        c.set_param_named(delay, "diffusion", (i % 4) as f32 * 0.33).unwrap();
        c.set_param_named(delay, "spread", (i % 6) as f32 * 0.2).unwrap();
        c.set_param_named(delay, "mix", (i % 7) as f32 / 6.0).unwrap();
        c.set_tempo(20.0 + (i % 11) as f64 * 25.0).unwrap();
        c.commit().unwrap();

        let frames = [1, 32, 77, 128, 1024][i % 5];
        assert_no_alloc(|| {
            parts.engine.process(&mut left[..frames], &mut right[..frames]);
        });
    }
}

/// The Reverb never allocates while its mode, size, and every knob change,
/// and an LFO moves the mode within blocks, so the lengths glide, the early
/// taps, Cloud's all-passes in the lines, Shimmer's path and its intervals,
/// and the network and Spring crossfade, and the absorption is worked out
/// again, at many block sizes (reverb.md, rule 22).
#[test]
fn the_reverb_never_allocates_while_its_knobs_move() {
    let mut parts = load("sine.ron");
    let c = &mut parts.controller;
    let voice = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == "loom.level.amplifier")
        .map(|(id, _)| id)
        .expect("sine.ron has a VCA");
    let out = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == "loom.io.audio-out")
        .map(|(id, _)| id)
        .expect("sine.ron has an audio-out");
    let reverb = c.add_module("loom.fx.reverb").unwrap();
    c.connect_named(voice, "out", reverb, "in").unwrap();
    c.connect_named(reverb, "out", out, "in").unwrap();
    // An LFO on the mode as well, so the mode also moves inside a block.
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    c.set_param_named(lfo, "rate", 7.0).unwrap();
    c.add_assignment_named(lfo, "out", reverb, "mode", 1.0).unwrap();
    c.commit().unwrap();

    let mut left = vec![0.0; 1024];
    let mut right = vec![0.0; 1024];
    parts.midi.send(MidiEvent::note_on(0, 0, 60, 100));
    for i in 0..180usize {
        // Control thread: allocation allowed here.
        let c = &mut parts.controller;
        // Every mode, by its number, changing every few blocks.
        c.set_param_named(reverb, "mode", (i / 5 % 6) as f32).unwrap();
        c.set_param_named(reverb, "interval", (i / 3 % 3) as f32).unwrap();
        c.set_param_named(reverb, "shimmer", (i % 4) as f32 * 0.33).unwrap();
        c.set_param_named(reverb, "size", (i % 11) as f32 * 0.1).unwrap();
        c.set_param_named(reverb, "decay", 0.1 + (i % 7) as f32 * 9.0).unwrap();
        c.set_param_named(reverb, "pre_delay", (i % 6) as f32 * 0.05).unwrap();
        c.set_param_named(reverb, "diffusion", (i % 4) as f32 * 0.33).unwrap();
        c.set_param_named(reverb, "damping", (i % 5) as f32 * 0.25).unwrap();
        c.set_param_named(reverb, "modulation", (i % 3) as f32 * 0.5).unwrap();
        c.set_param_named(reverb, "mix", (i % 7) as f32 / 6.0).unwrap();
        // Output is a factor: -12 dB to +12 dB in 6 dB steps.
        let output = 10f32.powf(((i % 5) as f32 * 6.0 - 12.0) / 20.0);
        c.set_param_named(reverb, "output", output).unwrap();
        c.commit().unwrap();

        let frames = [1, 32, 77, 128, 1024][i % 5];
        assert_no_alloc(|| {
            parts.engine.process(&mut left[..frames], &mut right[..frames]);
        });
    }
}

/// Voice assigner at 8 voices and `unison` 2, fed by an 8-voice Note input,
/// with more notes than voices so stealing runs, and a count edit from 8 to
/// 4, never allocates on the audio thread. The shared suite runs it only at
/// its default of one voice.
#[test]
fn voice_assigner_never_allocates_at_eight_voices() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let note = c.add_module("loom.io.midi-note").unwrap();
    c.set_param_named(note, "voices", 8.0).unwrap();
    c.set_param_named(note, "mode", 0.0).unwrap();
    let assign = c.add_module("loom.voice.assign").unwrap();
    c.set_param_named(assign, "voices", 8.0).unwrap();
    c.set_param_named(assign, "mode", 0.0).unwrap();
    c.set_param_named(assign, "unison", 2.0).unwrap();
    let saw = c.add_module("loom.osc.saw").unwrap();
    let merge = c.add_module("loom.voice.merge").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    for port in ["pitch", "gate", "velocity", "pressure", "timbre"] {
        c.connect_named(note, port, assign, port).unwrap();
    }
    c.connect_named(assign, "pitch", saw, "pitch").unwrap();
    c.connect_named(saw, "out", merge, "in").unwrap();
    c.connect_named(assign, "gate", merge, "gate").unwrap();
    c.connect_named(merge, "out", out, "in").unwrap();
    c.commit().unwrap();
    let mut left = vec![0.0; 512];
    let mut right = vec![0.0; 512];
    for i in 0..40usize {
        if i == 20 {
            parts.controller.set_param_named(assign, "voices", 4.0).unwrap();
            parts.controller.commit().unwrap();
        }
        let key = 48 + (i % 12) as u8;
        parts.midi.send(MidiEvent::note_on(0, 0, key, 100));
        if i % 3 == 0 {
            parts.midi.send(MidiEvent::note_off(7, 0, key.wrapping_sub(5)));
        }
        let frames = [1, 77, 128, 512][i % 4];
        assert_no_alloc(|| parts.engine.process(&mut left[..frames], &mut right[..frames]));
    }
}

/// Installing, reading, and removing an input ring never allocates or frees
/// on the audio thread, including an underrun and an overrun correction.
#[test]
fn audio_input_never_allocates_on_the_audio_thread() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let (mut writer, reader) = loom_core::audio_input::input_ring(128, 2);
    let c = &mut parts.controller;
    let input = c.add_module("loom.io.audio-in").unwrap();
    let output = c.output_ref(input, "out").unwrap();
    c.add_probe(output, ProbeKind::Meter).unwrap();
    c.set_audio_input(Some(reader)).unwrap();
    c.commit().unwrap();
    for _ in 0..300 {
        assert!(writer.push([0.25; 8]));
    }
    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    parts.controller.set_audio_input(None).unwrap();
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    parts.controller.collect_garbage();
}

/// Receiving a stream restart command never allocates on the audio thread.
#[test]
fn restarting_the_output_fade_never_allocates() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let mut restart = parts.engine.restart_fade_sender();
    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    restart.request();
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
}

/// A slot swap and its finish are ordinary graph edits on the control
/// side: the audio thread runs both parts and the swap fade with no
/// allocation, and the finish only swaps a schedule (sub-patches.md,
/// Acceptance criteria, Engine).
#[test]
fn a_slot_swap_never_allocates() {
    use loom_patch::{FlatIds, Hierarchy, Layout, Patch};
    let text = r#"Patch(
        version: 1,
        modules: [
            PatchModule(id: 1, kind: "loom.osc.noise@1"),
            PatchModule(id: 2, kind: "loom.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 300.0}),
            PatchModule(id: 3, kind: "loom.io.audio-out@1"),
            PatchModule(id: 4, kind: "loom.clock.transport@1"),
            PatchModule(id: 9, kind: "loom.struct.slot@1", slot: Some(Slot(role: "loom.role.filter@1", part: Some(2)))),
        ],
        cables: [
            PatchCable(from: (1, "out"), to: (9, "in")),
            PatchCable(from: (9, "out"), to: (3, "in")),
        ],
    )"#;
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let patch = Patch::from_ron(text).unwrap();
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut parts.controller, &mut ids).unwrap();
    let mut hierarchy =
        Hierarchy::from_patch(&patch, parts.controller.graph(), ids, parts.controller.registry()).unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    let layout = |_: u32| Layout::default();
    hierarchy
        .swap_to_module(
            &mut parts.controller,
            &layout,
            loom_core::ModuleId(9),
            "loom.filter.ladder@1",
        )
        .unwrap();
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.collect_garbage();
}

/// Remove part fades a filter out to the empty slot's thru: the audio
/// thread runs the part, the dry signal, and the Linear fade with no
/// allocation, and the finish only swaps a schedule (sub-patches.md, Empty
/// slots).
#[test]
fn remove_part_never_allocates() {
    use loom_patch::{FlatIds, Hierarchy, Layout, Patch};
    let text = r#"Patch(
        version: 1,
        modules: [
            PatchModule(id: 1, kind: "loom.osc.noise@1"),
            PatchModule(id: 2, kind: "loom.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 300.0}),
            PatchModule(id: 3, kind: "loom.io.audio-out@1"),
            PatchModule(id: 4, kind: "loom.clock.transport@1"),
            PatchModule(id: 9, kind: "loom.struct.slot@1", slot: Some(Slot(role: "loom.role.filter@1", part: Some(2)))),
        ],
        cables: [
            PatchCable(from: (1, "out"), to: (9, "in")),
            PatchCable(from: (9, "out"), to: (3, "in")),
        ],
    )"#;
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let patch = Patch::from_ron(text).unwrap();
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut parts.controller, &mut ids).unwrap();
    let mut hierarchy =
        Hierarchy::from_patch(&patch, parts.controller.graph(), ids, parts.controller.registry()).unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    let layout = |_: u32| Layout::default();
    hierarchy
        .swap_to_empty(&mut parts.controller, &layout, loom_core::ModuleId(9))
        .unwrap();
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    assert!(left.iter().any(|v| v.abs() > 0.01), "the noise passes through");
    parts.controller.collect_garbage();
}

/// A select change crossfades on the audio thread with no allocation, from
/// a set Member value and from Member modulated at audio rate, and so does
/// a stack whose copies follow one MIDI mapping (sub-patches.md, Acceptance
/// criteria, Engine).
#[test]
fn a_select_change_never_allocates() {
    use loom_patch::flatten::{ADDED_STEP, MEMBER_STEP};
    use loom_patch::{FlatIds, ModulePath, Patch};
    let member = |key: &str, kind: &str| {
        format!(
            r#""{key}": SubPatch(
                metadata: Metadata(name: "{key}"),
                modules: [
                    PatchModule(id: 1, kind: "{kind}"),
                    PatchModule(id: 2, kind: "loom.struct.output@1", label: Some("out")),
                ],
                cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
            ),"#
        )
    };
    let text = format!(
        r#"Patch(
        version: 1,
        subpatches: {{
            "select": SubPatch(
                metadata: Metadata(name: "Select"),
                mode: Select,
                members: [1, 2, 3],
                modules: [
                    PatchModule(id: 1, kind: "loom.struct.subpatch@1", subpatch: Some("a")),
                    PatchModule(id: 2, kind: "loom.struct.subpatch@1", subpatch: Some("b")),
                    PatchModule(id: 3, kind: "loom.struct.subpatch@1", subpatch: Some("c")),
                ],
            ),
            {}{}{}
        }},
        modules: [
            PatchModule(id: 7, kind: "loom.struct.subpatch@1", subpatch: Some("select")),
            PatchModule(id: 8, kind: "loom.mod.lfo@1"),
            PatchModule(id: 9, kind: "loom.io.audio-out@1"),
            PatchModule(id: 10, kind: "loom.clock.transport@1"),
        ],
        cables: [PatchCable(from: (7, "out"), to: (9, "in"))],
        midi: [PatchMidiMapping(target: (7, "member"), channel: 0, controller: 21)],
    )"#,
        member("a", "loom.osc.noise@1"),
        member("b", "loom.math.constant@1"),
        member("c", "loom.osc.noise@1"),
    );
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let mut ids = FlatIds::new();
    Patch::from_ron(&text)
        .unwrap()
        .load_with_ids(&mut parts.controller, &mut ids)
        .unwrap();
    let member = ids.get(&ModulePath(vec![7, ADDED_STEP + MEMBER_STEP])).unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    for value in [2.0, 3.0, 1.0, 2.0] {
        parts.controller.set_param(member, 0, value).unwrap();
        assert_no_alloc(|| parts.engine.process(&mut left[..7], &mut right[..7]));
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    assert!(parts.midi.send(loom_core::MidiEvent::control_change(0, 0, 21, 127)));
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    // Member modulated at audio rate: the fade reverses and waits per sample.
    parts
        .controller
        .add_assignment_named(loom_core::ModuleId(8), "out", member, "member", 1.0)
        .unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..8 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.collect_garbage();
}

/// Cable fades add no allocation on the audio thread (live patching spec,
/// rule 9): a plug, a pull, and a move, the audio output's cable pulled, an
/// assignment added and removed, a swap during a fade, two swaps before one
/// block, and a panic during a fade.
#[test]
fn cable_fades_never_allocate() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let phase = c.add_module("loom.phase.generator").unwrap();
    let sine = c.add_module("loom.osc.sine").unwrap();
    let svf = c.add_module("loom.filter.multimode").unwrap();
    let other = c.add_module("loom.osc.saw").unwrap();
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(phase, "phase", sine, "phase").unwrap();
    c.connect_named(svf, "low_pass", out, "in").unwrap();
    c.commit().unwrap();
    let svf_in = c.input_ref(svf, "in").unwrap();
    let out_in = c.input_ref(out, "in").unwrap();
    let mut left = [0.0; 256];
    let mut right = [0.0; 256];
    let play = |parts: &mut loom_core::EngineParts| {
        let mut left = [0.0; 256];
        let mut right = [0.0; 256];
        for _ in 0..3 {
            assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
        }
        parts.controller.collect_garbage();
    };
    play(&mut parts);
    type Edit = fn(&mut loom_core::Controller, [loom_core::ModuleId; 5], [InputRef; 2]);
    let edits: [Edit; 7] = [
        |c, [sine, ..], [svf_in, _]| {
            c.connect(c.output_ref(sine, "out").unwrap(), svf_in).unwrap();
        },
        |c, [_, _, other, ..], [svf_in, _]| {
            c.connect(c.output_ref(other, "out").unwrap(), svf_in).unwrap();
        },
        |c, _, [svf_in, _]| {
            c.disconnect(svf_in).unwrap();
        },
        |c, [_, svf, _, lfo, _], _| {
            c.add_assignment_named(lfo, "out", svf, "cutoff", 0.5).unwrap();
        },
        |c, _, _| {
            let ids: Vec<_> = c.graph().assignments().map(|(id, _)| id).collect();
            for id in ids {
                c.remove_assignment(id).unwrap();
            }
        },
        |c, _, [_, out_in]| {
            c.disconnect(out_in).unwrap();
        },
        |c, [_, svf, ..], [_, out_in]| {
            c.connect(c.output_ref(svf, "low_pass").unwrap(), out_in).unwrap();
        },
    ];
    let modules = [sine, svf, other, lfo, out];
    let inputs = [svf_in, out_in];
    for edit in edits {
        edit(&mut parts.controller, modules, inputs);
        parts.controller.commit().unwrap();
        play(&mut parts);
    }
    // A swap during a fade, and two swaps before one block.
    edits[0](&mut parts.controller, modules, inputs);
    parts.controller.commit().unwrap();
    assert_no_alloc(|| parts.engine.process(&mut left[..16], &mut right[..16]));
    edits[1](&mut parts.controller, modules, inputs);
    parts.controller.commit().unwrap();
    edits[2](&mut parts.controller, modules, inputs);
    parts.controller.commit().unwrap();
    play(&mut parts);
    // A panic during a fade ends every fade.
    edits[0](&mut parts.controller, modules, inputs);
    parts.controller.commit().unwrap();
    assert_no_alloc(|| parts.engine.process(&mut left[..16], &mut right[..16]));
    parts.controller.panic();
    for _ in 0..200 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.collect_garbage();
    assert!(
        parts
            .controller
            .stats()
            .cable_fades_settled
            .load(std::sync::atomic::Ordering::Relaxed)
            > 0,
        "the fades settle"
    );
}

/// Assignment changes start setting blends on the audio thread with no
/// allocation: a burst of depth, polarity, and on/off changes during a
/// blend, during a swap's fade, and around a swap that brings back other
/// settings, as undo does (live patching spec, rule 9, #762).
#[test]
fn assignment_changes_never_allocate() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let noise = c.add_module("loom.osc.noise").unwrap();
    let svf = c.add_module("loom.filter.multimode").unwrap();
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    let other = c.add_module("loom.mod.lfo").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(noise, "out", svf, "in").unwrap();
    c.connect_named(svf, "low_pass", out, "in").unwrap();
    let first = c.add_assignment_named(lfo, "out", svf, "cutoff", 0.5).unwrap();
    let second = c.add_assignment_named(other, "out", svf, "resonance", 0.3).unwrap();
    c.commit().unwrap();
    let mut left = [0.0; 256];
    let mut right = [0.0; 256];
    for _ in 0..3 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    let burst = |c: &mut loom_core::Controller| {
        for step in 0..16 {
            let depth = step as f32 / 16.0 - 0.5;
            c.set_assignment_depth(first, depth).unwrap();
            c.set_assignment_depth(second, -depth).unwrap();
        }
        c.set_assignment_polarity(first, Some(loom_core::Polarity::Unipolar))
            .unwrap();
        c.set_assignment_enabled(second, false).unwrap();
        c.set_assignment_enabled(second, true).unwrap();
    };
    // During a blend: each burst lands 16 frames into the last one's blend.
    for _ in 0..4 {
        burst(&mut parts.controller);
        assert_no_alloc(|| parts.engine.process(&mut left[..16], &mut right[..16]));
    }
    // During a swap's fade: a moved source fades, and the burst blends on
    // top of it.
    let to = parts.controller.output_ref(other, "out").unwrap();
    let param = parts
        .controller
        .graph()
        .node(svf)
        .unwrap()
        .descriptor
        .param_index("cutoff")
        .unwrap();
    parts.controller.retarget_assignment(first, to, svf, param).unwrap();
    parts.controller.commit().unwrap();
    assert_no_alloc(|| parts.engine.process(&mut left[..16], &mut right[..16]));
    burst(&mut parts.controller);
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    // A swap that brings back other settings, as undo does, in the same
    // batch as a burst.
    let mut assignment = *parts.controller.graph().assignment(second).unwrap();
    parts.controller.remove_assignment(second).unwrap();
    assignment.depth = 0.9;
    parts.controller.restore_assignment(second, assignment).unwrap();
    burst(&mut parts.controller);
    parts.controller.commit().unwrap();
    for _ in 0..3 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.collect_garbage();
}

/// Phase cable changes add no allocation on the audio thread (live
/// patching spec, rule 9, #763): a phase plugged into a Phase Shift before
/// a Sine, moved, and pulled, and the Sine's own phase cable plugged and
/// pulled, each fading the filter and the assignment the Sine drives, one
/// of them during another's fade.
#[test]
fn phase_cable_changes_never_allocate() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let first = c.add_module("loom.phase.generator").unwrap();
    let other = c.add_module("loom.phase.generator").unwrap();
    let shift = c.add_module("loom.phase.shift").unwrap();
    let sine = c.add_module("loom.osc.sine").unwrap();
    let svf = c.add_module("loom.filter.multimode").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(shift, "phase", sine, "phase").unwrap();
    c.connect_named(sine, "out", svf, "in").unwrap();
    c.connect_named(svf, "low_pass", out, "in").unwrap();
    c.add_assignment_named(sine, "out", svf, "cutoff", 0.3).unwrap();
    let probe = c.output_ref(other, "phase").unwrap();
    c.add_probe(probe, loom_core::ProbeKind::Meter).unwrap();
    c.commit().unwrap();
    let shift_in = c.input_ref(shift, "phase").unwrap();
    let sine_in = c.input_ref(sine, "phase").unwrap();
    let mut left = [0.0; 256];
    let mut right = [0.0; 256];
    for _ in 0..3 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    let edits: [(Option<loom_core::ModuleId>, InputRef); 5] = [
        (Some(first), shift_in),
        (Some(other), shift_in),
        (None, shift_in),
        (None, sine_in),
        (Some(other), sine_in),
    ];
    for (from, to) in edits {
        let c = &mut parts.controller;
        match from {
            Some(from) => {
                c.connect(c.output_ref(from, "phase").unwrap(), to).unwrap();
            }
            None => {
                c.disconnect(to).unwrap();
            }
        }
        assert!(c.commit().unwrap().cable_fades > 0, "the Sine's readers fade");
        // The next edit lands during this one's fade.
        assert_no_alloc(|| parts.engine.process(&mut left[..16], &mut right[..16]));
    }
    for _ in 0..3 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.collect_garbage();
}

/// A swap inside a stack of four, with a spread on the slot's cutoff, adds
/// each copy's part and fade on the control thread: the audio thread
/// allocates nothing through the fade or the finish (ADR-0044), nor
/// through Remove part and a swap back into the empty slot, which fade in
/// every copy too (ADR-0046).
#[test]
fn a_slot_swap_inside_a_stack_never_allocates() {
    use loom_patch::{FlatIds, Hierarchy, Layout, ModulePath, Patch};
    let text = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Stacked slot"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            mode: Stack,
            copies: 4,
            spread: {"cutoff": 0.2},
            modules: [
                PatchModule(id: 1, kind: "loom.struct.input@1", label: Some("in")),
                PatchModule(id: 3, kind: "loom.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 2000.0}),
                PatchModule(id: 4, kind: "loom.struct.output@1", label: Some("out")),
                PatchModule(id: 9, kind: "loom.struct.slot@1", slot: Some(Slot(role: "loom.role.filter@1", part: Some(3)))),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (9, "in")),
                PatchCable(from: (9, "out"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "cutoff", module: 9, param: "cutoff")],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "loom.osc.sine@1"),
        PatchModule(id: 2, kind: "loom.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 3, kind: "loom.io.audio-out@1"),
        PatchModule(id: 4, kind: "loom.clock.transport@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
"#;
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let patch = Patch::from_ron(text).unwrap();
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut parts.controller, &mut ids).unwrap();
    let mut hierarchy =
        Hierarchy::from_patch(&patch, parts.controller.graph(), ids, parts.controller.registry()).unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    let layout = |_: u32| Layout::default();
    let slot = hierarchy.id_at(&ModulePath::top(2), 9).unwrap();
    hierarchy
        .swap_to_module(&mut parts.controller, &layout, slot, "loom.filter.ladder@1")
        .unwrap();
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..2 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    // Out of the slot and back in, each fading in every copy from or to
    // its own thru signal (ADR-0046).
    let emptied = hierarchy.swap_to_empty(&mut parts.controller, &layout, slot).unwrap();
    assert!(emptied.gone.is_empty(), "every copy fades out");
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    hierarchy
        .swap_to_module(&mut parts.controller, &layout, slot, "loom.filter.multimode@2")
        .unwrap();
    assert_eq!(hierarchy.fading_slots().len(), 1, "every copy fades in");
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..4 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    hierarchy.finish_all_fades(&mut parts.controller);
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    for _ in 0..2 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
}

/// Bundle merge exercises all modes while the MIDI configuration timeline changes.
#[test]
fn polyphonic_midi_and_merge_never_allocate() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let note = c.add_module("loom.io.midi-note").unwrap();
    c.set_param_named(note, "voices", 8.0).unwrap();
    c.open_midi_input(loom_core::MidiInputId(1)).unwrap();
    let merge = c.add_module("loom.voice.merge").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(note, "pitch", merge, "in").unwrap();
    c.connect_named(note, "gate", merge, "gate").unwrap();
    c.connect_named(merge, "out", out, "in").unwrap();
    c.commit().unwrap();
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    for mode in 0..5 {
        parts.controller.set_param_named(merge, "mode", mode as f32).unwrap();
        for (controller, value) in [(101, 0), (100, 6), (6, 8)] {
            assert!(
                parts
                    .midi
                    .send(MidiEvent::control_change(0, 0, controller, value).from_input(loom_core::MidiInputId(1)))
            );
        }
        for voice in 0..8u8 {
            assert!(
                parts
                    .midi
                    .send(MidiEvent::note_on(20, voice + 1, 60 + voice, 100).from_input(loom_core::MidiInputId(1)))
            );
            assert!(
                parts.midi.send(
                    MidiEvent::poly_pressure(77, voice + 1, 60 + voice, 90).from_input(loom_core::MidiInputId(1))
                )
            );
        }
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    }
    parts.controller.release_midi_input(loom_core::MidiInputId(1)).unwrap();
    assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
}

/// Draining an oversized edit and retiring it in batches never allocates or leaks.
#[test]
fn staged_graph_edits_never_allocate_on_the_audio_thread() {
    use std::sync::atomic::Ordering;
    let mut parts = create_engine(
        loom_modules::registry(),
        EngineConfig {
            command_capacity: 3,
            ..EngineConfig::default()
        },
    );
    let mut ids = Vec::new();
    for _ in 0..8 {
        ids.push(parts.controller.add_module("loom.math.constant").unwrap());
    }
    for removing in [false, true] {
        if removing {
            for &id in &ids {
                parts.controller.remove_module(id).unwrap();
            }
        }
        for _ in 0..8 {
            let finished = parts.controller.commit().is_ok();
            assert_no_alloc(|| parts.engine.process(&mut [0.0; 64], &mut [0.0; 64]));
            if finished {
                break;
            }
        }
        assert!(!parts.controller.has_uncommitted_changes());
        assert_eq!(parts.controller.stats().leaked.load(Ordering::Relaxed), 0);
    }
}

/// A control change can wait across callbacks and split the next one with no allocation.
#[test]
fn queued_mapped_controls_never_allocate_on_the_audio_thread() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::default());
    let target = parts.controller.add_module("loom.math.constant").unwrap();
    let control = MidiControl {
        channel: 0,
        controller: 74,
    };
    parts.controller.map_midi(control, target, 0).unwrap();
    parts.controller.commit().unwrap();
    parts.midi.send(MidiEvent::control_change(7, 0, 74, 127));
    assert_no_alloc(|| parts.engine.process(&mut [0.0; 17], &mut [0.0; 17]));
    assert_no_alloc(|| parts.engine.process(&mut [0.0; 64], &mut [0.0; 64]));
    assert_eq!(parts.controller.sync_midi(), [(target, 0)]);
}

/// Overflowed releases advance across callbacks without allocation, including
/// when multiple keyboards have many releases due and only one event fits.
#[test]
fn deferred_midi_releases_never_allocate() {
    let mut parts = create_engine(
        loom_modules::registry(),
        EngineConfig {
            midi_capacity: 1,
            ..EngineConfig::default()
        },
    );
    let inputs = [loom_core::MidiInputId(1), loom_core::MidiInputId(63)];
    for input in inputs {
        parts.controller.open_midi_input(input).unwrap();
        for (channel, note) in [(0, 0), (0, 127), (15, 127)] {
            assert!(
                parts
                    .midi
                    .send(MidiEvent::note_on(0, channel, note, 100).from_input(input))
            );
            parts.engine.process(&mut [0.0; 1], &mut [0.0; 1]);
        }
    }
    assert!(parts.midi.send(MidiEvent::control_change(0, 0, 1, 0)));
    for input in inputs {
        for (channel, note) in [(0, 0), (0, 127), (15, 127)] {
            assert_no_alloc(|| assert!(parts.midi.send(MidiEvent::note_off(0, channel, note).from_input(input))));
        }
    }
    // New CC traffic keeps trying to fill the ordinary queue.
    for _ in 0..16 {
        parts.midi.send(MidiEvent::control_change(0, 0, 1, 0));
        assert_no_alloc(|| parts.engine.process(&mut [0.0; 1], &mut [0.0; 1]));
    }
    for input in inputs {
        assert_eq!(parts.engine.held_notes(input), Some(0));
    }
}

/// Divide counting its guard events and its clips never allocates: one
/// Divide's B sits at 0, so its guard holds, and another divides a value
/// held at the largest `f32` by 0.5, so its result clips (module-faces.md,
/// How the counts are kept).
#[test]
fn divide_counting_never_allocates() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    // x = 10 * (x + 1) each sample: held at the largest f32 within a block.
    let shift = c.add_module("loom.level.factor-offset").unwrap();
    let scale = c.add_module("loom.level.factor-offset").unwrap();
    c.set_param_named(shift, "offset", 1.0).unwrap();
    c.set_range(scale, 0, loom_core::ParamRange::new(-10.0, 10.0)).unwrap();
    c.set_param_named(scale, "factor", 10.0).unwrap();
    c.connect_named(shift, "out", scale, "in").unwrap();
    c.connect_named(scale, "out", shift, "in").unwrap();
    let half = c.add_module("loom.math.constant").unwrap();
    c.set_param_named(half, "value", 0.5).unwrap();
    let zero = c.add_module("loom.math.constant").unwrap();
    let clipping = c.add_module("loom.math.divide").unwrap();
    c.connect_named(scale, "out", clipping, "a").unwrap();
    c.connect_named(half, "out", clipping, "b").unwrap();
    let guarding = c.add_module("loom.math.divide").unwrap();
    c.connect_named(half, "out", guarding, "a").unwrap();
    c.connect_named(zero, "out", guarding, "b").unwrap();
    for module in [clipping, guarding] {
        c.add_probe(OutputRef { module, port: 0 }, ProbeKind::Meter).unwrap();
    }
    c.commit().unwrap();
    let mut left = vec![0.0; 256];
    let mut right = vec![0.0; 256];
    for i in 0..40usize {
        parts.telemetry.meters().for_each(drop);
        let frames = [1, 77, 256][i % 3];
        assert_no_alloc(|| parts.engine.process(&mut left[..frames], &mut right[..frames]));
    }
    let reader = parts.controller.display_reader();
    let count = |module, index| {
        let source = parts.controller.display_source(module, index).unwrap();
        reader.read(source)
    };
    assert_eq!(count(guarding, 0), 1.0, "one guard event");
    assert_eq!(count(clipping, 1), 1.0, "one clip");
}

/// Swapping data in, dropping the last control-side handle to it, and removing
/// the module never free on the audio thread: the engine's copy of the old
/// audio is the last one, and it goes back to the control thread.
#[test]
fn module_data_never_allocates() {
    use loom_core::{Buffer, SlotData};
    let mut registry = loom_core::Registry::new();
    loom_modules::register_all(&mut registry).unwrap();
    loom_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(std::sync::Arc::new(registry), EngineConfig::default());
    let c = &mut parts.controller;
    let reader = c.add_module("test.data").unwrap();
    let voices = c.add_module("test.voices").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.set_param_named(voices, "voices", 8.0).unwrap();
    c.connect_named(voices, "out", reader, "position").unwrap();
    c.connect_named(reader, "out", out, "in").unwrap();
    c.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    let mut run = |parts: &mut loom_core::EngineParts| {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    };
    run(&mut parts);
    for _ in 0..4 {
        // The graph holds the only handle outside the engine, and drops it
        // at the next change.
        for (index, channels) in [(0, 2), (2, 1)] {
            let audio = Buffer::new(vec![vec![0.5; 100]; channels], 48_000.0);
            let data = SlotData::Buffer(std::sync::Arc::new(audio));
            parts.controller.set_data(reader, index, data).unwrap();
        }
        run(&mut parts);
    }
    parts.controller.set_data(reader, 0, SlotData::Empty).unwrap();
    run(&mut parts);
    parts.controller.remove_module(reader).unwrap();
    parts.controller.commit().unwrap();
    run(&mut parts);
    run(&mut parts);
    parts.controller.collect_garbage();
}

/// Reading a wavetable, swapping in new tables and their levels, and removing
/// the module never allocate or free on the audio thread: each old table goes
/// back to the control thread with its levels.
#[test]
fn wavetable_levels_never_allocate() {
    use loom_core::{Buffer, SlotData};
    let mut registry = loom_core::Registry::new();
    loom_modules::register_all(&mut registry).unwrap();
    loom_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(std::sync::Arc::new(registry), EngineConfig::default());
    let c = &mut parts.controller;
    let reader = c.add_module("test.data").unwrap();
    let voices = c.add_module("test.voices").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.set_param_named(voices, "voices", 8.0).unwrap();
    c.connect_named(voices, "out", reader, "position").unwrap();
    c.connect_named(reader, "table", out, "in").unwrap();
    c.commit().unwrap();
    c.build_levels_now().unwrap();
    let slot = loom_modules::test_modules::DATA.data_index("wavetable").unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    let mut run = |parts: &mut loom_core::EngineParts| {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    };
    run(&mut parts);
    for frames in [1, 3, 2] {
        let audio = Buffer::new(vec![vec![0.5; frames * 2_048]], 48_000.0);
        let data = SlotData::Buffer(std::sync::Arc::new(audio));
        parts.controller.set_data(reader, slot, data).unwrap();
        run(&mut parts);
        parts.controller.build_levels_now().unwrap();
        run(&mut parts);
    }
    parts.controller.remove_module(reader).unwrap();
    parts.controller.commit().unwrap();
    run(&mut parts);
    run(&mut parts);
    parts.controller.collect_garbage();
}

/// As [`module_data_never_allocates`], for curves and patterns, with a chord
/// whose name this build does not know.
#[test]
fn curves_and_patterns_never_allocate() {
    use loom_core::{Chord, ChordRoot, ChordShape, Curve, CurvePoint, Lane, Pattern, SlotData, Step};
    use std::sync::Arc;
    let mut registry = loom_core::Registry::new();
    loom_modules::register_all(&mut registry).unwrap();
    loom_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(Arc::new(registry), EngineConfig::default());
    let c = &mut parts.controller;
    let sequence = c.add_module("test.sequence").unwrap();
    let voices = c.add_module("test.voices").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.set_param_named(voices, "voices", 8.0).unwrap();
    c.connect_named(voices, "out", sequence, "position").unwrap();
    let mix = c.add_module("loom.mix.mixer").unwrap();
    for (port, input) in [("out", "in1"), ("steps", "in2"), ("chord", "in3"), ("notes", "in4")] {
        c.connect_named(sequence, port, mix, input).unwrap();
    }
    c.connect_named(mix, "out", out, "in").unwrap();
    c.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    let mut run = |parts: &mut loom_core::EngineParts| {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
    };
    run(&mut parts);
    let set = |parts: &mut loom_core::EngineParts, slot: &str, value: SlotData| {
        let index = loom_modules::test_modules::SEQUENCE.data_index(slot).unwrap();
        parts.controller.set_data(sequence, index, value).unwrap();
    };
    for round in 1..5 {
        // The graph holds the only handle outside the engine, and drops it
        // at the next change.
        let value = round as f32 / 8.0;
        let points = vec![CurvePoint::new(0.0, value), CurvePoint::new(1.0, value)];
        let (curve, _) = Curve::new(points, [("hold".to_string(), 1)]);
        set(&mut parts, "curve", SlotData::Curve(Arc::new(curve)));
        let steps = vec![
            Step {
                on: true,
                value,
                ..Step::DEFAULT
            };
            16
        ];
        let chord = Chord {
            root: ChordRoot::Unknown(0),
            shape: ChordShape::Unknown(1),
            inversion: None,
            octave_spread: None,
        };
        let lanes = vec![
            Lane::Steps(steps),
            Lane::Steps(Vec::new()),
            Lane::Steps(Vec::new()),
            Lane::Chords(vec![Some(chord.into()); 16]),
        ];
        let (pattern, _) = Pattern::new(lanes, vec!["H".into(), "power".into()]);
        set(&mut parts, "pattern", SlotData::Pattern(Arc::new(pattern)));
        set(&mut parts, "clip", SlotData::Notes(Arc::new(full_clip(0.0, value))));
        run(&mut parts);
    }
    for slot in ["curve", "shape", "pattern", "scale", "clip"] {
        set(&mut parts, slot, SlotData::Empty);
    }
    run(&mut parts);
    parts.controller.remove_module(sequence).unwrap();
    parts.controller.commit().unwrap();
    run(&mut parts);
    run(&mut parts);
    parts.controller.collect_garbage();
}

/// A clip with as many notes as fit, all of them in the first beat and each with
/// its own pitch, from `pitch` up.
fn full_clip(pitch: f32, length: f32) -> loom_core::Notes {
    let notes = (0..loom_core::Notes::MAX_NOTES).map(|index| loom_core::Note {
        pitch: pitch + index as f32 * 0.01,
        start: index as f32 / 1024.0,
        length,
        velocity: 1.0,
        chance: 1.0,
    });
    loom_core::Notes::new(notes.collect()).0
}

/// Notes play without allocating, also when more of them sound than one clip has,
/// and so does taking over the state of another copy.
#[test]
fn notes_never_allocate() {
    let clips = [full_clip(-20.0, 7.0), full_clip(0.0, 0.7), full_clip(20.0, 0.0)];
    let mut player = loom_core::NotePlayer::new();
    let mut copy = loom_core::NotePlayer::new();
    let mut events = 0;
    let mut made_room = 0;
    assert_no_alloc(|| {
        for (number, clip) in clips.iter().cycle().take(6).enumerate() {
            // The notes of the first clip last through all the others.
            let mut playing = player.with(clip, if number == 0 { 8.0 } else { 1.0 });
            for frame in 0..200 {
                playing.go_to(number as f64 + f64::from(frame) / 200.0, |event| {
                    events += 1;
                    // No note of the second clip ends by itself so early.
                    let early = number == 1 && frame < 130;
                    made_room += u32::from(early && matches!(event, loom_core::NoteEvent::End { .. }));
                    true
                });
            }
            copy.clone_from(&player);
        }
        for (position, jumps) in [(7.25, false), (2.0, false), (9.0, true)] {
            let mut playing = player.with(&clips[2], 1.0);
            playing.go_to(position, |_| true);
            if jumps {
                playing.jump_to(position, |_| true);
            }
        }
        player.reset();
    });
    assert!(events > 6_000, "{events}");
    assert!(made_room > 500, "{made_room}");
}

/// A key change on a bar trigger, a follower and two pitch quantisers reading
/// the new scale on the same sample, and a data edit that swaps the patch's
/// scale tables never allocate on the audio thread (scale-and-tuning.md,
/// acceptance criterion 9).
#[test]
fn switching_scales_never_allocates() {
    let mut registry = loom_core::Registry::new();
    loom_modules::register_all(&mut registry).unwrap();
    loom_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(
        std::sync::Arc::new(registry),
        EngineConfig::with_sample_rate(SAMPLE_RATE),
    );
    let c = &mut parts.controller;
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(300.0).unwrap();
    c.set_running(true).unwrap();
    let scale = c.add_module("loom.pitch.scale").unwrap();
    let bar = c.add_module("loom.phase.trigger").unwrap();
    let follower = c.add_module("test.follow").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.set_param_named(scale, "scales", 8.0).unwrap();
    c.set_param_named(scale, "root2", 7.0).unwrap();
    c.connect_named(bar, "trigger", scale, "clock").unwrap();
    // A quantiser following the patch scale, and one on its own scale in On
    // trigger mode, both snapping the follower's root.
    let quantiser = c.add_module("loom.pitch.quantise").unwrap();
    let own = c.add_module("loom.pitch.quantise").unwrap();
    c.set_param_named(own, "scale", 1.0).unwrap();
    c.set_param_named(own, "mode", 1.0).unwrap();
    c.connect_named(follower, "root", quantiser, "in").unwrap();
    c.connect_named(follower, "root", own, "in").unwrap();
    c.connect_named(bar, "trigger", own, "trigger").unwrap();
    c.connect_named(quantiser, "out", out, "in").unwrap();
    c.add_probe(
        OutputRef {
            module: own,
            port: loom_modules::pitch::QUANTISE.output_index("out").unwrap(),
        },
        ProbeKind::Meter,
    )
    .unwrap();
    c.add_probe(
        OutputRef {
            module: scale,
            port: loom_modules::pitch::SCALE.output_index("scale").unwrap(),
        },
        ProbeKind::Scope,
    )
    .unwrap();
    c.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    for _ in 0..64 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
        parts.controller.collect_garbage();
    }
    let index = loom_modules::pitch::SCALE.data_index("scales").unwrap();
    let steps = (0..12)
        .map(|class| loom_core::Step {
            on: [0, 2, 4, 5, 7, 9, 11].contains(&class),
            ..loom_core::Step::DEFAULT
        })
        .collect();
    let (pattern, _) = loom_core::Pattern::new(vec![loom_core::Lane::Steps(steps)], Vec::new());
    parts
        .controller
        .set_data(scale, index, loom_core::SlotData::Pattern(std::sync::Arc::new(pattern)))
        .unwrap();
    for _ in 0..64 {
        assert_no_alloc(|| parts.engine.process(&mut left, &mut right));
        parts.controller.collect_garbage();
    }
}

/// Chord with a filled lane, stepping 64 times a bar while a Scale and
/// Tuning module switches key on every bar, never allocates on the audio
/// thread: not on a chord change, not on a scale-step chord, not on a Rest,
/// and not when the lane is edited while it plays (p2-modules.md, Chord,
/// criterion on allocation).
#[test]
fn chord_changes_never_allocate() {
    use loom_core::{Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern, SlotData};
    use std::sync::Arc;
    let chord = |root: ChordRoot, shape: &str, inversion: Option<u8>| {
        ChordEntry::Chord(Chord {
            root,
            shape: ChordShape::parse(shape).unwrap(),
            inversion,
            octave_spread: Some(1),
        })
    };
    let name = |text: &str| ChordRoot::Name(NoteName::parse(text).unwrap());
    let lane = |round: u8| {
        let steps = vec![
            Some(chord(name("C"), "major", Some(2))),
            Some(chord(name("A"), "minor", None)),
            Some(chord(ChordRoot::Degree(5 + round % 3), "scale7", None)),
            Some(ChordEntry::Rest),
            None,
            Some(chord(name("G"), "7", Some(round % 4))),
        ];
        SlotData::Pattern(Arc::new(Pattern::new(vec![Lane::Chords(steps)], Vec::new()).0))
    };
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(300.0).unwrap();
    c.set_running(true).unwrap();
    let scale = c.add_module("loom.pitch.scale").unwrap();
    c.set_param_named(scale, "scales", 3.0).unwrap();
    let bar = c.add_module("loom.phase.trigger").unwrap();
    c.connect_named(bar, "trigger", scale, "clock").unwrap();
    let player = c.add_module("loom.note.chord").unwrap();
    c.set_param_named(player, "division", 64.0).unwrap();
    c.set_param_named(player, "steps", 6.0).unwrap();
    c.set_param_named(player, "voices", 3.0).unwrap();
    let index = loom_modules::note::CHORD.data_index("chords").unwrap();
    c.set_data(player, index, lane(0)).unwrap();
    let merge = c.add_module("loom.voice.merge").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(player, "pitch", merge, "in").unwrap();
    c.connect_named(player, "gate", merge, "gate").unwrap();
    c.connect_named(merge, "out", out, "in").unwrap();
    c.commit().unwrap();
    let mut left = vec![0.0; 512];
    let mut right = vec![0.0; 512];
    for i in 0..48usize {
        if i % 8 == 4 {
            // Control thread: an edit while the lane plays.
            parts.controller.set_data(player, index, lane(i as u8)).unwrap();
        }
        parts.controller.collect_garbage();
        let frames = [1, 77, 128, 512][i % 4];
        assert_no_alloc(|| parts.engine.process(&mut left[..frames], &mut right[..frames]));
    }
}

/// The four note sources with many keys and full lists never allocate on the
/// audio thread: a 16-voice Note input holds up to 16 keys at once and moves
/// through 48 pitches, with a burst of 16 keys on one frame every 50 calls,
/// so the Arpeggiator sorts a full set over four octaves, Strum spreads
/// 16-note chords, Note repeat fills its list with Echo copies,
/// and Note hold fills its 32-note list with ten-second notes.
#[test]
fn note_sources_never_allocate_with_full_lists() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let note = c.add_module("loom.io.midi-note").unwrap();
    c.set_param_named(note, "voices", 16.0).unwrap();
    let arp = c.add_module("loom.note.arpeggiator").unwrap();
    c.set_param_named(arp, "octaves", 4.0).unwrap();
    c.set_param_named(arp, "pattern", 2.0).unwrap();
    let strum = c.add_module("loom.note.strum").unwrap();
    c.set_param_named(strum, "voices", 16.0).unwrap();
    c.set_param_named(strum, "direction", 3.0).unwrap();
    let repeat = c.add_module("loom.note.repeat").unwrap();
    c.set_param_named(repeat, "voices", 16.0).unwrap();
    c.set_param_named(repeat, "repeats", 16.0).unwrap();
    c.set_param_named(repeat, "time", 0.001).unwrap();
    let hold = c.add_module("loom.note.hold").unwrap();
    c.set_param_named(hold, "voices", 16.0).unwrap();
    c.set_param_named(hold, "length_mode", 1.0).unwrap();
    c.set_param_named(hold, "length", 10.0).unwrap();
    for source in [arp, strum, repeat, hold] {
        for port in ["pitch", "gate", "velocity", "pressure", "timbre"] {
            // The Arpeggiator has no pressure or timbre input.
            if source == arp && matches!(port, "pressure" | "timbre") {
                continue;
            }
            c.connect_named(note, port, source, port).expect("a note input");
        }
        for port in ["pitch", "gate"] {
            let output = c.output_ref(source, port).unwrap();
            c.add_probe(output, ProbeKind::MeterAndScope).unwrap();
        }
    }
    c.set_running(true).unwrap();
    c.commit().unwrap();
    let mut left = vec![0.0; 512];
    let mut right = vec![0.0; 512];
    for i in 0..400usize {
        // Control thread: allocation allowed here.
        if i % 50 == 24 {
            // Every key up, so the burst on the next call starts from none.
            for key in 36..84u8 {
                parts.midi.send(MidiEvent::note_off(0, 0, key));
            }
        } else if i % 50 == 25 {
            // A burst: 16 keys down on one frame, so Strum spreads a 16-note
            // chord.
            for key in 0..16u8 {
                parts.midi.send(MidiEvent::note_on(0, 0, 40 + 2 * key, 100));
            }
        } else {
            let key = 36 + (i % 48) as u8;
            parts.midi.send(MidiEvent::note_on(0, 0, key, 40 + (i % 80) as u8));
            if i >= 16 {
                parts.midi.send(MidiEvent::note_off(0, 0, 36 + ((i - 16) % 48) as u8));
            }
        }
        parts.telemetry.meters().for_each(drop);
        parts.telemetry.scope().for_each(drop);
        let frames = [1, 77, 128, 512][i % 4];
        // Audio thread: no allocation allowed.
        assert_no_alloc(|| parts.engine.process(&mut left[..frames], &mut right[..frames]));
    }
}
