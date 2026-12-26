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
//! Each region also runs under `kudelma_test::assert_no_blocking`, which fails on
//! a read or write system call, a sleep, or a wait on a held lock (hard rule
//! 1). It checks on Linux, where CI runs; elsewhere it only runs the region.
//!
//! The check is active in debug builds, which is how `cargo test` runs.
//! `assert_no_alloc` has no `AllocDisabler` in release builds, so this file is
//! empty there: a release build could not abort on allocation anyway.

#![cfg(debug_assertions)]

#[expect(
    dead_code,
    unused_macros,
    unused_imports,
    reason = "this test binary uses only some of the shared helpers"
)]
mod common;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use common::*;
use kudelma_core::{
    EngineConfig, InputRef, MidiControl, MidiEvent, OutputRef, OutputSafety, ProbeKind, TimeSignature, create_engine,
    input, output, param,
};
use kudelma_modules::{filter, io, lfo, math, midi, transport, voice};
use std::io::Write;

#[path = "no_alloc/chord_leading.rs"]
mod chord_leading;
#[path = "no_alloc/edits.rs"]
mod edits;
#[path = "no_alloc/modules.rs"]
mod modules;

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// Runs audio-thread code under both runtime checks of hard rule 1: no
/// allocation (`assert_no_alloc`) and no read, write, sleep, or wait
/// (`kudelma_test::assert_no_blocking`, which checks on Linux).
fn on_audio_thread<T>(region: impl FnOnce() -> T) -> T {
    kudelma_test::assert_no_blocking(|| assert_no_alloc(region))
}

/// Unknown-module processing and schedule swaps never allocate on the audio thread.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: an unknown module has no descriptor, so its ports go by name (ADR-0080)"
)]
fn unknown_module_never_allocates() {
    let mut parts = load("subtractive.ron");
    let id = parts
        .controller
        .add_unknown(kudelma_core::UnknownModule {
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
        .connect_named(kudelma_core::ModuleId(8), "out", id, "in")
        .unwrap();
    parts
        .controller
        .connect_named(id, "out", kudelma_core::ModuleId(9), "in")
        .unwrap();
    parts.controller.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    for _ in 0..4 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
}

/// `copy_state_from` runs on the audio thread when a module turns stereo,
/// so it must not allocate or free (stereo spec, rule 26). Checked for every
/// built-in DSP module, between two instances that have both run.
#[test]
fn copying_state_never_allocates() {
    let config = kudelma_core::ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 512,
    };
    for descriptor in kudelma_modules::ALL {
        let Some(factory) = descriptor.role.factory() else {
            continue;
        };
        let running = factory(&config);
        let mut copy = factory(&config);
        on_audio_thread(|| copy.copy_state_from(&*running));
    }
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
                let id = parts.controller.add_module(&filter::SVF).unwrap();
                let lowpass = parts.controller.output(id, output!(filter::SVF, "low_pass")).unwrap();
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
                parts
                    .controller
                    .connect_ports(id, output!(filter::SVF, "low_pass"), id, input!(filter::SVF, "in"))
                    .unwrap();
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
                    .assign(
                        id,
                        output!(filter::SVF, "low_pass"),
                        id,
                        param!(filter::SVF, "cutoff"),
                        0.2,
                    )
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
                parts
                    .controller
                    .map_midi_param(control, id, param!(filter::SVF, "cutoff"))
                    .unwrap();
                // Each mode has its own path through the engine's tables.
                let mode = match i / 9 % 3 {
                    0 => kudelma_core::MidiMode::Absolute,
                    1 => kudelma_core::MidiMode::Pickup,
                    _ => kudelma_core::MidiMode::Relative(kudelma_core::MidiEncoding::Offset64),
                };
                let index = param!(filter::SVF, "cutoff").index();
                parts
                    .controller
                    .set_midi_options(
                        id,
                        index,
                        kudelma_core::MidiMappingOptions {
                            mode,
                            ..kudelma_core::MidiMappingOptions::DEFAULT
                        },
                    )
                    .unwrap();
                // An exposed range narrows what MIDI sweeps, and changes
                // under running mappings, so schedules swap with new spans.
                let limit = if i / 9 % 2 == 0 {
                    kudelma_core::ParamRange::new(200.0, 2000.0)
                } else {
                    kudelma_core::ParamRange::new(500.0, 1000.0)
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
                    2 => drop(parts.controller.set(
                        transport,
                        param!(transport::TRANSPORT, "tempo"),
                        90.0 + i as f32 % 50.0,
                    )),
                    6 => drop(parts.controller.set(
                        transport,
                        param!(transport::TRANSPORT, "beats"),
                        (1 + i % 7) as f32,
                    )),
                    9 => drop(
                        parts
                            .controller
                            .set(transport, param!(transport::TRANSPORT, "reset"), (i % 2) as f32),
                    ),
                    12 => {
                        let lfo = parts.controller.add_module(&lfo::LFO).unwrap();
                        parts.controller.set(lfo, param!(lfo::LFO, "shape"), 4.0).unwrap();
                        parts.controller.set(lfo, param!(lfo::LFO, "rate"), 40.0).unwrap();
                        parts
                            .controller
                            .connect_ports(
                                lfo,
                                output!(lfo::LFO, "out"),
                                transport,
                                input!(transport::TRANSPORT, "run"),
                            )
                            .unwrap();
                        parts
                            .controller
                            .connect_ports(
                                lfo,
                                output!(lfo::LFO, "out"),
                                transport,
                                input!(transport::TRANSPORT, "reset"),
                            )
                            .unwrap();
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
            let input = kudelma_core::MidiInputId(1 + (i / 10 % 3) as u16);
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
                let trigger = kudelma_core::PanicTrigger::Note { channel: 0, note: 62 };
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
            on_audio_thread(|| {
                parts.engine.process(&mut left[..frames], &mut right[..frames]);
            });
        }
        // The fade-out before a stop (rule 14) is applied on the audio
        // thread too, and runs until the engine is silent.
        parts.controller.fade_out().unwrap();
        for frames in [1, 128, 1024] {
            on_audio_thread(|| {
                parts.engine.process(&mut left[..frames], &mut right[..frames]);
            });
        }
        assert!(parts.engine.is_silent());
        let stats = parts.controller.stats();
        assert!(stats.dropped_scope.load(std::sync::atomic::Ordering::Relaxed) > 0);
    }
}

/// Installing, reading, and removing an input ring never allocates or frees
/// on the audio thread, including an underrun and an overrun correction.
#[test]
fn audio_input_never_allocates_on_the_audio_thread() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let (mut writer, reader) = kudelma_core::audio_input::input_ring(128, 2);
    let c = &mut parts.controller;
    let input = c.add_module(&io::AUDIO_IN).unwrap();
    let output = c.output(input, output!(io::AUDIO_IN, "out")).unwrap();
    c.add_probe(output, ProbeKind::Meter).unwrap();
    c.set_audio_input(Some(reader)).unwrap();
    c.commit().unwrap();
    for _ in 0..300 {
        assert!(writer.push([0.25; 8]));
    }
    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    parts.controller.set_audio_input(None).unwrap();
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    parts.controller.collect_garbage();
}

/// Bundle merge exercises all modes while the MIDI configuration timeline changes.
#[test]
fn polyphonic_midi_and_merge_never_allocate() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    c.set(note, param!(midi::NOTE_IN, "voices"), 8.0).unwrap();
    c.open_midi_input(kudelma_core::MidiInputId(1)).unwrap();
    let merge = c.add_module(&voice::MERGE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(note, output!(midi::NOTE_IN, "pitch"), merge, input!(voice::MERGE, "in"))
        .unwrap();
    c.connect_ports(
        note,
        output!(midi::NOTE_IN, "gate"),
        merge,
        input!(voice::MERGE, "gate"),
    )
    .unwrap();
    c.connect_ports(merge, output!(voice::MERGE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    for mode in 0..5 {
        parts
            .controller
            .set(merge, param!(voice::MERGE, "mode"), mode as f32)
            .unwrap();
        for (controller, value) in [(101, 0), (100, 6), (6, 8)] {
            assert!(
                parts
                    .midi
                    .send(MidiEvent::control_change(0, 0, controller, value).from_input(kudelma_core::MidiInputId(1)))
            );
        }
        for voice in 0..8u8 {
            assert!(
                parts
                    .midi
                    .send(MidiEvent::note_on(20, voice + 1, 60 + voice, 100).from_input(kudelma_core::MidiInputId(1)))
            );
            assert!(parts.midi.send(
                MidiEvent::poly_pressure(77, voice + 1, 60 + voice, 90).from_input(kudelma_core::MidiInputId(1))
            ));
        }
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    }
    // The sustain pedal down on every channel, so the release below also
    // sends a full list of pedal ups (polyphony.md, The sustain pedal).
    for channel in 0..16u8 {
        assert!(
            parts
                .midi
                .send(MidiEvent::control_change(0, channel, 64, 127).from_input(kudelma_core::MidiInputId(1)))
        );
    }
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    parts
        .controller
        .release_midi_input(kudelma_core::MidiInputId(1))
        .unwrap();
    on_audio_thread(|| parts.engine.process(&mut left, &mut right));
}

/// A control change can wait across callbacks and split the next one with no allocation.
#[test]
fn queued_mapped_controls_never_allocate_on_the_audio_thread() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let target = parts.controller.add_module(&math::CONSTANT).unwrap();
    let control = MidiControl {
        channel: 0,
        controller: 74,
    };
    let value = param!(math::CONSTANT, "value").index();
    parts.controller.map_midi(control, target, value).unwrap();
    parts.controller.commit().unwrap();
    parts.midi.send(MidiEvent::control_change(7, 0, 74, 127));
    on_audio_thread(|| parts.engine.process(&mut [0.0; 17], &mut [0.0; 17]));
    on_audio_thread(|| parts.engine.process(&mut [0.0; 64], &mut [0.0; 64]));
    assert_eq!(parts.controller.sync_midi(), [(target, value)]);
}

/// Overflowed releases advance across callbacks without allocation, including
/// when multiple keyboards have many releases due and only one event fits.
#[test]
fn deferred_midi_releases_never_allocate() {
    let mut parts = create_engine(
        kudelma_modules::registry(),
        EngineConfig {
            midi_capacity: 1,
            ..EngineConfig::default()
        },
    );
    let inputs = [kudelma_core::MidiInputId(1), kudelma_core::MidiInputId(63)];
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
            on_audio_thread(|| assert!(parts.midi.send(MidiEvent::note_off(0, channel, note).from_input(input))));
        }
    }
    // New CC traffic keeps trying to fill the ordinary queue.
    for _ in 0..16 {
        parts.midi.send(MidiEvent::control_change(0, 0, 1, 0));
        on_audio_thread(|| parts.engine.process(&mut [0.0; 1], &mut [0.0; 1]));
    }
    for input in inputs {
        assert_eq!(parts.engine.held_notes(input), Some(0));
    }
}

/// A clip with as many notes as fit, all of them in the first beat and each with
/// its own pitch, from `pitch` up.
fn full_clip(pitch: f32, length: f32) -> kudelma_core::Notes {
    let notes = (0..kudelma_core::Notes::MAX_NOTES).map(|index| kudelma_core::Note {
        pitch: pitch + index as f32 * 0.01,
        start: index as f32 / 1024.0,
        length,
        velocity: 1.0,
        chance: 1.0,
    });
    kudelma_core::Notes::new(notes.collect()).0
}

/// Notes play without allocating, also when more of them sound than one clip has,
/// and so does taking over the state of another copy.
#[test]
fn notes_never_allocate() {
    let clips = [full_clip(-20.0, 7.0), full_clip(0.0, 0.7), full_clip(20.0, 0.0)];
    let mut player = kudelma_core::NotePlayer::new();
    let mut copy = kudelma_core::NotePlayer::new();
    let mut events = 0;
    let mut made_room = 0;
    on_audio_thread(|| {
        for (number, clip) in clips.iter().cycle().take(6).enumerate() {
            // The notes of the first clip last through all the others.
            let mut playing = player.with(clip, if number == 0 { 8.0 } else { 1.0 });
            for frame in 0..200 {
                playing.go_to(number as f64 + f64::from(frame) / 200.0, |event| {
                    events += 1;
                    // No note of the second clip ends by itself so early.
                    let early = number == 1 && frame < 130;
                    made_room += u32::from(early && matches!(event, kudelma_core::NoteEvent::End { .. }));
                    true
                });
            }
            copy.clone_from(&player);
        }
        // Backward, then into the middle of every note, and out again.
        for (clip, position, jumps) in [(2, 7.25, false), (1, 2.0, false), (1, 9.7, true), (0, 9.8, true)] {
            let mut playing = player.with(&clips[clip], 1.0);
            playing.go_to(position, |_| true);
            if jumps {
                playing.jump_to(position, 0.0, |_| true);
                playing.end_to(position + 0.1, |_| true);
            }
        }
        player.with(&clips[0], 1.0).stop(|_| true);
        player.reset();
    });
    assert!(events > 6_000, "{events}");
    assert!(made_room > 500, "{made_room}");
}
