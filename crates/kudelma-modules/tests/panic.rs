//! Panic in the engine. Each test is an acceptance criterion of
//! `docs/design/panic.md`.

use crate::common;

use common::*;
use kudelma_analysis::{max_step, peak};
use kudelma_core::safety::{FADE_SECONDS, samples};
use kudelma_core::{
    EngineConfig, EngineParts, MidiEvent, ModuleId, OutputSafety, PanicTrigger, ProbeKind, create_engine, data_index,
    input, output, param,
};
use kudelma_modules::{env, io, level, lfo, math, midi, osc, phase, sample, time};

const BLOCKS: [usize; 3] = [1, 77, 512];

/// Frames in one 10 ms fade.
fn fade() -> usize {
    samples(FADE_SECONDS, SAMPLE_RATE)
}

/// An empty engine with the safety stage in `mode`.
fn engine(mode: OutputSafety) -> EngineParts {
    let config = EngineConfig {
        output_safety: mode,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    create_engine(kudelma_modules::registry(), config)
}

/// Patches `source`'s `out` into both sides of an Audio Out, and commits.
fn play(parts: &mut EngineParts, source: ModuleId, port: kudelma_core::OutputKey) {
    let c = &mut parts.controller;
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(source, port, out, input!(io::AUDIO_OUT, "in")).unwrap();
    c.commit().unwrap();
}

/// A held note: MIDI Note's pitch plays a sine, its gate opens an ADSR,
/// and the ADSR sets the sine's level into Audio Out. Returns the ADSR.
fn held_note(mode: OutputSafety) -> (EngineParts, ModuleId) {
    let mut parts = engine(mode);
    let c = &mut parts.controller;
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    let adsr = c.add_module(&env::ENVELOPE).unwrap();
    let phase = c.add_module(&phase::PHASE).unwrap();
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    let vca = c.add_module(&math::MUL).unwrap();
    c.connect_ports(
        note,
        output!(midi::NOTE_IN, "gate"),
        adsr,
        input!(env::ENVELOPE, "gate"),
    )
    .unwrap();
    c.connect_ports(
        note,
        output!(midi::NOTE_IN, "pitch"),
        phase,
        input!(phase::PHASE, "pitch"),
    )
    .unwrap();
    c.connect_ports(
        phase,
        output!(phase::PHASE, "phase"),
        sine,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.connect_ports(sine, output!(osc::OSCILLATOR, "out"), vca, input!(math::MUL, "a"))
        .unwrap();
    c.connect_ports(adsr, output!(env::ENVELOPE, "out"), vca, input!(math::MUL, "b"))
        .unwrap();
    play(&mut parts, vca, output!(math::MUL, "out"));
    assert!(parts.midi.send(MidiEvent::note_on(0, 0, 60, 100)));
    (parts, adsr)
}

/// A fixed tone: Phase Generator into Sine, into Audio Out.
fn tone(mode: OutputSafety) -> EngineParts {
    let mut parts = engine(mode);
    let c = &mut parts.controller;
    let phase = c.add_module(&phase::PHASE).unwrap();
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    c.connect_ports(
        phase,
        output!(phase::PHASE, "phase"),
        sine,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    play(&mut parts, sine, output!(osc::OSCILLATOR, "out"));
    parts
}

/// Renders `frames` frames in host buffers of `block` frames. A buffer
/// also ends at `at`, so `act` runs before the buffer that starts there.
fn render_around(
    parts: &mut EngineParts,
    frames: usize,
    block: usize,
    at: usize,
    mut act: impl FnMut(&mut EngineParts),
) -> Vec<f32> {
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    let mut position = 0;
    while position < frames {
        let mut n = block.min(frames - position);
        if position < at {
            n = n.min(at - position);
        }
        if position == at {
            act(parts);
        }
        parts
            .engine
            .process(&mut left[position..position + n], &mut right[position..position + n]);
        position += n;
    }
    assert_eq!(left, right, "both sides play the same");
    left
}

/// Renders with a panic at frame `at`.
fn render_panic(parts: &mut EngineParts, frames: usize, block: usize, at: usize) -> Vec<f32> {
    render_around(parts, frames, block, at, |parts| parts.controller.panic())
}

/// The largest step a fade over `steady` audio may have: its own largest
/// step, plus one fade step times its peak (audio QA, as for the safety
/// stage's fades).
fn step_limit(steady: &[f32]) -> f32 {
    max_step(steady) + peak(steady) / fade() as f32 + 1e-6
}

/// A held note stops: the output reaches silence within 10 ms with no
/// click, the gate is low and the envelope at 0, so it stays silent after
/// the fade-in too.
#[test]
fn a_held_note_stops_without_a_click() {
    let at = 24_000;
    let frames = at + 6 * fade();
    for mode in [OutputSafety::LowLatency, OutputSafety::Off] {
        let (mut parts, _) = held_note(mode);
        let out = render_panic(&mut parts, frames, 128, at);
        assert!(
            peak(&out[at - fade()..at]) > 0.1,
            "{mode}: the note plays before the panic"
        );
        assert_eq!(out[at + fade()], 0.0, "{mode}: silent within 10 ms");
        let limit = step_limit(&out[at - fade()..at]);
        let step = max_step(&out[at - 1..=at + fade()]);
        assert!(step <= limit, "{mode}: fade-out step {step} > {limit}");
        assert!(
            out[at + fade()..].iter().all(|&x| x == 0.0),
            "{mode}: the gate is low and the envelope is at 0"
        );
    }
}

/// A delay with feedback that rings is cleared: after the fade its output
/// is 0 and stays 0.
#[test]
fn a_ringing_delay_is_cleared() {
    let mut parts = engine(OutputSafety::Off);
    let c = &mut parts.controller;
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    let adsr = c.add_module(&env::ENVELOPE).unwrap();
    let add = c.add_module(&math::ADD).unwrap();
    let delay = c.add_module(&time::DELAY).unwrap();
    let feedback = c.add_module(&level::SCALE).unwrap();
    c.connect_ports(
        note,
        output!(midi::NOTE_IN, "gate"),
        adsr,
        input!(env::ENVELOPE, "gate"),
    )
    .unwrap();
    c.connect_ports(adsr, output!(env::ENVELOPE, "out"), add, input!(math::ADD, "a"))
        .unwrap();
    c.connect_ports(delay, output!(time::DELAY, "out"), feedback, input!(level::SCALE, "in"))
        .unwrap();
    c.set(feedback, param!(level::SCALE, "depth"), 0.9).unwrap();
    c.connect_ports(feedback, output!(level::SCALE, "out"), add, input!(math::ADD, "b"))
        .unwrap();
    c.connect_ports(add, output!(math::ADD, "out"), delay, input!(time::DELAY, "in"))
        .unwrap();
    c.set(delay, param!(time::DELAY, "time"), 0.05).unwrap();
    play(&mut parts, delay, output!(time::DELAY, "out"));
    assert!(parts.midi.send(MidiEvent::note_on(0, 0, 60, 100)));
    let at = 48_000;
    let out = render_around(&mut parts, at + 48_000, 128, 4_800, |parts| {
        assert!(parts.midi.send(MidiEvent::note_off(0, 0, 60)));
    });
    // Ringing still, well after the note ended: then panic.
    assert!(peak(&out[at - 4_800..at]) > 0.05, "the delay rings");
    let mut parts_after = parts;
    let after = render_panic(&mut parts_after, 48_000, 128, 0);
    assert!(after[fade()..].iter().all(|&x| x == 0.0), "the delay is clear");
}

/// The transport keeps running at a continuous position: a Phase Ratio
/// that follows the bar reads the same with and without a panic.
#[test]
fn the_transport_keeps_running() {
    let render = |panic: bool| {
        let mut parts = engine(OutputSafety::Off);
        let scale = parts.controller.add_module(&phase::SCALE).unwrap();
        let bar = parts.controller.output(scale, output!(phase::SCALE, "phase")).unwrap();
        parts.controller.add_probe(bar, ProbeKind::Scope).unwrap();
        play(&mut parts, scale, output!(phase::SCALE, "phase"));
        let mut bars = Vec::new();
        let at = 10_000;
        render_around(&mut parts, 30_000, 256, at, |parts| {
            if panic {
                parts.controller.panic();
            }
        });
        for chunk in parts.telemetry.scope() {
            bars.extend_from_slice(&chunk.samples[..chunk.len as usize]);
        }
        bars
    };
    let still = render(false);
    assert_eq!(still.len(), 30_000);
    assert!(still[29_999] > still[0], "the bar moves");
    assert_eq!(render(true), still, "panic does not touch the transport");
}

/// The sound returns over 10 ms, and a tone at a fixed pitch restarts from
/// phase 0: after the reset frame the output is what a new engine plays.
#[test]
fn a_tone_restarts_from_phase_zero_and_fades_in() {
    for mode in [OutputSafety::LowLatency, OutputSafety::Clean, OutputSafety::Off] {
        let fresh = render_panic(&mut tone(mode), 4 * fade(), 128, usize::MAX);
        let at = 10_000;
        let out = render_panic(&mut tone(mode), at + 4 * fade(), 128, at);
        // The fade-in of the new engine is complete by now, so the fade
        // out takes exactly one fade, and the reset frame is `at + fade`.
        let reset = at + fade();
        assert_eq!(&out[reset..], &fresh[..out.len() - reset], "{mode}");
        assert_eq!(out[reset], 0.0, "{mode}: the fade-in starts at 0");
    }
}

/// A Buffer Reader playing the shared test audio into Audio Out, from an
/// engine whose registry holds the reader (buffer-reader.md, rule 22).
fn reader(mode: OutputSafety) -> EngineParts {
    let config = EngineConfig {
        output_safety: mode,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(registry_with_reader(), config);
    let c = &mut parts.controller;
    let reader = c.add_module(&sample::READER).unwrap();
    let slot = data_index!(sample::READER, "audio");
    c.set_data(reader, slot, test_audio(1)).unwrap();
    play(&mut parts, reader, output!(sample::READER, "out"));
    parts
}

/// A Buffer Reader restarts from `start` and fades in: after the reset
/// frame the output is what a new engine plays.
#[test]
fn a_buffer_reader_restarts_from_start_and_fades_in() {
    for mode in [OutputSafety::LowLatency, OutputSafety::Clean, OutputSafety::Off] {
        let fresh = render_panic(&mut reader(mode), 4 * fade(), 128, usize::MAX);
        let at = 10_000;
        let out = render_panic(&mut reader(mode), at + 4 * fade(), 128, at);
        let reset = at + fade();
        assert_eq!(&out[reset..], &fresh[..out.len() - reset], "{mode}");
        assert_eq!(out[reset], 0.0, "{mode}: the fade-in starts at 0");
    }
}

/// Output with a panic at frame N is the same at block sizes 1, 77, and
/// 512, including when N falls inside the engine's internal blocks.
#[test]
fn panic_is_the_same_at_every_block_size() {
    for at in [5_000, 5_077] {
        let renders: Vec<Vec<f32>> = BLOCKS
            .iter()
            .map(|&block| {
                let (mut parts, _) = held_note(OutputSafety::LowLatency);
                let phase = parts.controller.add_module(&phase::PHASE).unwrap();
                let sine = parts.controller.add_module(&osc::OSCILLATOR).unwrap();
                parts
                    .controller
                    .connect_ports(
                        phase,
                        output!(phase::PHASE, "phase"),
                        sine,
                        input!(osc::OSCILLATOR, "phase"),
                    )
                    .unwrap();
                parts.controller.commit().unwrap();
                render_panic(&mut parts, at + 4 * fade(), block, at)
            })
            .collect();
        for (render, block) in renders.iter().zip(BLOCKS) {
            assert_eq!(
                render, &renders[0],
                "block size {block} matches block size 1, panic at {at}"
            );
        }
    }
}

/// A panic while the output fades out before a stop does not bring the
/// sound back: the engine stays silent.
#[test]
fn panic_after_a_fade_out_stays_silent() {
    let mut parts = tone(OutputSafety::Off);
    let at = 10_000;
    let out = render_around(&mut parts, at + 4 * fade(), 128, at, |parts| {
        parts.controller.fade_out().unwrap();
        parts.controller.panic();
    });
    assert!(out[at + fade()..].iter().all(|&x| x == 0.0));
    assert!(parts.engine.is_silent());
}

/// A second panic during the fade is ignored: the silence is not longer.
#[test]
fn a_second_panic_during_the_fade_is_ignored() {
    let at = 10_000;
    let once = render_panic(&mut tone(OutputSafety::Off), at + 4 * fade(), 64, at);
    let mut parts = tone(OutputSafety::Off);
    let twice = render_around(&mut parts, at + 4 * fade(), 64, at, |parts| {
        parts.controller.panic();
        parts.controller.panic();
    });
    assert_eq!(once, twice);
    // And mashing it during the fade, one buffer later, changes nothing.
    let mut parts = tone(OutputSafety::Off);
    let mut mashed = render_panic(&mut parts, at + 64, 64, at);
    mashed.extend(render_panic(&mut parts, 4 * fade() - 64, 64, 0));
    assert_eq!(once, mashed);
}

/// The MIDI trigger: a control change of 127 on CC 123 runs panic, and a
/// value of 0 does nothing.
#[test]
fn a_midi_trigger_runs_panic() {
    let at = 10_000;
    let trigger = PanicTrigger::Cc {
        channel: 0,
        controller: 123,
    };
    let run = |value: u8| {
        let mut parts = tone(OutputSafety::Off);
        parts.controller.set_panic_trigger(Some(trigger)).unwrap();
        render_around(&mut parts, at + 4 * fade(), 128, at, |parts| {
            assert!(parts.midi.send(MidiEvent::control_change(0, 0, 123, value)));
        })
    };
    let reset = at + fade();
    let fired = run(127);
    assert_eq!(fired[reset], 0.0, "panic ran");
    let ignored = run(0);
    assert!(
        ignored[reset - 10..reset + 10].iter().any(|&x| x.abs() > 0.1),
        "no panic"
    );
}

/// Fills the command queue with ordinary edits until it refuses one.
fn fill_queue(parts: &mut EngineParts) {
    while parts.controller.set_running(true).is_ok() {}
}

/// A panic pressed while the command queue is full still runs: it is a
/// request the engine reads after the queue, not a command that can be
/// refused (panic.md, rule 1). The output is what a panic with room in
/// the queue gives.
#[test]
fn panic_runs_with_a_full_command_queue() {
    let at = 10_000;
    let once = render_panic(&mut tone(OutputSafety::Off), at + 4 * fade(), 128, at);
    let mut parts = tone(OutputSafety::Off);
    let full = render_around(&mut parts, at + 4 * fade(), 128, at, |parts| {
        fill_queue(parts);
        parts.controller.panic();
    });
    assert_eq!(full[at + fade()], 0.0, "panic ran");
    assert_eq!(full, once, "the same fade as with room in the queue");
}

/// A panic with a full queue gives the same output at block sizes 1, 77,
/// and 512.
#[test]
fn panic_with_a_full_queue_is_the_same_at_every_block_size() {
    let at = 5_077;
    let renders: Vec<Vec<f32>> = BLOCKS
        .iter()
        .map(|&block| {
            let (mut parts, _) = held_note(OutputSafety::LowLatency);
            render_around(&mut parts, at + 4 * fade(), block, at, |parts| {
                fill_queue(parts);
                parts.controller.panic();
            })
        })
        .collect();
    assert_eq!(renders[0][at + fade()], 0.0, "panic ran");
    for (render, block) in renders.iter().zip(BLOCKS) {
        assert_eq!(render, &renders[0], "block size {block} matches block size 1");
    }
}

/// A MIDI trigger and the panic key in the same buffer give one fade, not
/// two: the second is ignored as a panic during the fade is (rule 3).
#[test]
fn a_midi_and_a_key_panic_in_one_buffer_fade_once() {
    let at = 10_000;
    let trigger = PanicTrigger::Cc {
        channel: 0,
        controller: 123,
    };
    let once = render_panic(&mut tone(OutputSafety::Off), at + 4 * fade(), 128, at);
    let mut parts = tone(OutputSafety::Off);
    parts.controller.set_panic_trigger(Some(trigger)).unwrap();
    let both = render_around(&mut parts, at + 4 * fade(), 128, at, |parts| {
        assert!(parts.midi.send(MidiEvent::control_change(0, 0, 123, 127)));
        parts.controller.panic();
    });
    assert_eq!(both, once);
}

/// An LFO wave goes on through a panic when it plays in Time, and begins
/// again in Hertz, by the Rate mode it plays in and not the one its list
/// shows: here a modulation moves the mode by one choice.
#[test]
fn an_lfo_goes_through_a_panic_by_the_rate_mode_it_plays_in() {
    let at = 24_000;
    // A depth is a share of the list's range, 0 to 2, so 0.5 is one choice.
    for (set, depth, goes_on) in [(0.0, 0.5, true), (1.0, -0.5, false)] {
        let mut parts = engine(OutputSafety::Off);
        let c = &mut parts.controller;
        let amount = c.add_module(&math::CONSTANT).unwrap();
        set_wide(c, amount, param!(math::CONSTANT, "value"), 1.0);
        let wave = c.add_module(&lfo::LFO).unwrap();
        set_wide(c, wave, param!(lfo::LFO, "rate_mode"), set);
        set_wide(c, wave, param!(lfo::LFO, "time"), 60.0);
        c.assign(
            amount,
            output!(math::CONSTANT, "out"),
            wave,
            param!(lfo::LFO, "rate_mode"),
            depth,
        )
        .unwrap();
        play(&mut parts, wave, output!(lfo::LFO, "phase"));
        let out = render_panic(&mut parts, at + 6 * fade(), 128, at);
        let (before, after) = (out[at - 1], out[out.len() - 1]);
        assert_eq!(after > before, goes_on, "set to {set}: {before}, then {after}");
    }
}
