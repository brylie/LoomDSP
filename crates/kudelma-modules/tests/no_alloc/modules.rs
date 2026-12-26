//! Modules that never allocate on the audio thread, each in its busiest use.

use super::*;
use kudelma_core::{data, data_index, input, output, output_index, param};
use kudelma_modules::{
    fx, gate, io, level, lfo, math, midi, mix, note, osc, phase, pitch, seq, test_modules, time, voice,
};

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
/// module. Run with `KUDELMA_TRACE_NO_ALLOC=1` to print each module's ID before
/// it runs: the last ID printed is the one that allocated.
#[test]
fn every_module_never_allocates() {
    let trace = std::env::var_os("KUDELMA_TRACE_NO_ALLOC").is_some();
    // The modules that wait in the test modules are added by their IDs, the
    // reader with the shared test audio in its slot (buffer-reader.md,
    // rule 22).
    let modules = kudelma_modules::ALL
        .iter()
        .copied()
        .chain(WAITING)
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
            Some(transport) if core::ptr::eq(descriptor, &transport::TRANSPORT) => transport,
            _ => controller.add_module(descriptor).unwrap(),
        };
        // The shared test audio in each audio slot; other slots keep their
        // defaults.
        for (index, data) in slot_data(descriptor).into_iter().enumerate() {
            if matches!(data, kudelma_core::SlotData::Buffer(_)) {
                controller.set_data(module, index, data).unwrap();
            }
        }
        let lfo = controller.add_module(&lfo::LFO).unwrap();
        controller.set(lfo, param!(lfo::LFO, "rate"), 30.0).unwrap();
        let wave = controller.output(lfo, output!(lfo::LFO, "out")).unwrap();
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
            on_audio_thread(|| {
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
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let pitch = c.add_module(&phase::PHASE).unwrap();
    c.set(pitch, param!(phase::PHASE, "octave"), 5.5).unwrap();
    let edges = c.add_module(&osc::OSCILLATOR).unwrap();
    c.connect_ports(
        pitch,
        output!(phase::PHASE, "phase"),
        edges,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "shape"), 3.0).unwrap();
    let shaper = c.add_module(&gate::SHAPER).unwrap();
    c.connect_ports(
        edges,
        output!(osc::OSCILLATOR, "out"),
        shaper,
        input!(gate::SHAPER, "gate"),
    )
    .unwrap();
    c.set(shaper, param!(gate::SHAPER, "length_mode"), 2.0).unwrap();
    c.set(shaper, param!(gate::SHAPER, "delay"), 2.0).unwrap();
    c.assign(
        lfo,
        output!(lfo::LFO, "out"),
        shaper,
        param!(gate::SHAPER, "delay"),
        0.5,
    )
    .unwrap();
    let gate = c.output(shaper, output!(gate::SHAPER, "gate")).unwrap();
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
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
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

/// Checks that `core.fx.simple-delay` and `core.fx.diffuser` never allocate on the
/// audio thread while their `time` and `gain` parameters and `time` input
/// cables change during playback.
#[test]
fn delay_and_allpass_never_allocate_while_sweeping_parameters_and_inputs() {
    let mut parts = load("sine.ron");
    let c = &mut parts.controller;
    let voice = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == level::AMP.id)
        .map(|(id, _)| id)
        .expect("sine.ron has a VCA");
    let out = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == io::AUDIO_OUT.id)
        .map(|(id, _)| id)
        .expect("sine.ron has an audio-out");
    let lfo_phase = c.add_module(&phase::PHASE).unwrap();
    let lfo = c.add_module(&osc::OSCILLATOR).unwrap();
    let lfo_scale = c.add_module(&level::SCALE).unwrap();
    let delay = c.add_module(&time::DELAY).unwrap();
    let allpass = c.add_module(&time::ALLPASS).unwrap();
    c.set(lfo_scale, param!(level::SCALE, "depth"), 0.005).unwrap();
    c.connect_ports(
        lfo_phase,
        output!(phase::PHASE, "phase"),
        lfo,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.connect_ports(
        lfo,
        output!(osc::OSCILLATOR, "out"),
        lfo_scale,
        input!(level::SCALE, "in"),
    )
    .unwrap();
    // Feed the sine voice through the delay line and all-pass in series, with
    // audio-rate time modulation on both.
    c.connect_ports(voice, output!(level::AMP, "out"), delay, input!(time::DELAY, "in"))
        .unwrap();
    c.connect_ports(
        lfo_scale,
        output!(level::SCALE, "out"),
        delay,
        input!(time::DELAY, "time"),
    )
    .unwrap();
    c.connect_ports(delay, output!(time::DELAY, "out"), allpass, input!(time::ALLPASS, "in"))
        .unwrap();
    c.connect_ports(
        lfo_scale,
        output!(level::SCALE, "out"),
        allpass,
        input!(time::ALLPASS, "time"),
    )
    .unwrap();
    c.connect_ports(allpass, output!(time::ALLPASS, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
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
        parts
            .controller
            .set(delay, param!(time::DELAY, "time"), delay_time)
            .unwrap();
        // Every third step plays a note at the tempo in place of the knob.
        for (param, value) in [
            (param!(time::DELAY, "time_mode"), f32::from(u8::from(i % 3 == 2))),
            (param!(time::DELAY, "note"), (i % 20) as f32),
        ] {
            parts.controller.set(delay, param, value).unwrap();
        }
        parts
            .controller
            .set(allpass, param!(time::ALLPASS, "time"), ap_time)
            .unwrap();
        parts
            .controller
            .set(allpass, param!(time::ALLPASS, "feedback"), ap_feedback)
            .unwrap();
        parts.controller.commit().unwrap();

        let frames = [1, 32, 77, 128, 1024][i % 5];
        on_audio_thread(|| {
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
        .find(|(_, node)| node.descriptor.id == level::AMP.id)
        .map(|(id, _)| id)
        .expect("sine.ron has a VCA");
    let out = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == io::AUDIO_OUT.id)
        .map(|(id, _)| id)
        .expect("sine.ron has an audio-out");
    let delay = c.add_module(&fx::delay::DELAY).unwrap();
    c.connect_ports(voice, output!(level::AMP, "out"), delay, input!(fx::delay::DELAY, "in"))
        .unwrap();
    c.connect_ports(
        delay,
        output!(fx::delay::DELAY, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.set(delay, param!(fx::delay::DELAY, "feedback"), 0.9).unwrap();
    c.commit().unwrap();

    let mut left = vec![0.0; 1024];
    let mut right = vec![0.0; 1024];
    parts.midi.send(MidiEvent::note_on(0, 0, 60, 100));
    for i in 0..180usize {
        // Control thread: allocation allowed here.
        let c = &mut parts.controller;
        // Every mode, by its number, so a new mode is cycled too.
        c.set(delay, param!(fx::delay::DELAY, "mode"), (i / 30) as f32).unwrap();
        c.set(delay, param!(fx::delay::DELAY, "time_mode"), (i / 30 % 2) as f32)
            .unwrap();
        c.set(delay, param!(fx::delay::DELAY, "note"), (i % 17) as f32).unwrap();
        c.set(delay, param!(fx::delay::DELAY, "change"), (i / 15 % 2) as f32)
            .unwrap();
        c.set(delay, param!(fx::delay::DELAY, "interval"), (i / 7 % 3) as f32)
            .unwrap();
        c.set(delay, param!(fx::delay::DELAY, "taps"), 1.0 + (i % 4) as f32)
            .unwrap();
        c.set(delay, param!(fx::delay::DELAY, "time"), 0.001 + (i % 9) as f32 * 0.9)
            .unwrap();
        c.set(delay, param!(fx::delay::DELAY, "tone"), (i % 5) as f32 * 0.5 - 1.0)
            .unwrap();
        c.set(delay, param!(fx::delay::DELAY, "wobble"), (i % 3) as f32 * 0.5)
            .unwrap();
        c.set(delay, param!(fx::delay::DELAY, "diffusion"), (i % 4) as f32 * 0.33)
            .unwrap();
        c.set(delay, param!(fx::delay::DELAY, "spread"), (i % 6) as f32 * 0.2)
            .unwrap();
        c.set(delay, param!(fx::delay::DELAY, "mix"), (i % 7) as f32 / 6.0)
            .unwrap();
        c.set_tempo(20.0 + (i % 11) as f64 * 25.0).unwrap();
        c.commit().unwrap();

        let frames = [1, 32, 77, 128, 1024][i % 5];
        on_audio_thread(|| {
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
        .find(|(_, node)| node.descriptor.id == level::AMP.id)
        .map(|(id, _)| id)
        .expect("sine.ron has a VCA");
    let out = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == io::AUDIO_OUT.id)
        .map(|(id, _)| id)
        .expect("sine.ron has an audio-out");
    let reverb = c.add_module(&fx::reverb::REVERB).unwrap();
    c.connect_ports(
        voice,
        output!(level::AMP, "out"),
        reverb,
        input!(fx::reverb::REVERB, "in"),
    )
    .unwrap();
    c.connect_ports(
        reverb,
        output!(fx::reverb::REVERB, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    // An LFO on the mode as well, so the mode also moves inside a block.
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "rate"), 7.0).unwrap();
    c.assign(
        lfo,
        output!(lfo::LFO, "out"),
        reverb,
        param!(fx::reverb::REVERB, "mode"),
        1.0,
    )
    .unwrap();
    c.commit().unwrap();

    let mut left = vec![0.0; 1024];
    let mut right = vec![0.0; 1024];
    parts.midi.send(MidiEvent::note_on(0, 0, 60, 100));
    for i in 0..180usize {
        // Control thread: allocation allowed here.
        let c = &mut parts.controller;
        // Every mode, by its number, changing every few blocks.
        c.set(reverb, param!(fx::reverb::REVERB, "mode"), (i / 5 % 6) as f32)
            .unwrap();
        c.set(reverb, param!(fx::reverb::REVERB, "interval"), (i / 3 % 3) as f32)
            .unwrap();
        c.set(reverb, param!(fx::reverb::REVERB, "shimmer"), (i % 4) as f32 * 0.33)
            .unwrap();
        c.set(reverb, param!(fx::reverb::REVERB, "size"), (i % 11) as f32 * 0.1)
            .unwrap();
        c.set(reverb, param!(fx::reverb::REVERB, "decay"), 0.1 + (i % 7) as f32 * 9.0)
            .unwrap();
        c.set(reverb, param!(fx::reverb::REVERB, "pre_delay"), (i % 6) as f32 * 0.05)
            .unwrap();
        c.set(reverb, param!(fx::reverb::REVERB, "diffusion"), (i % 4) as f32 * 0.33)
            .unwrap();
        c.set(reverb, param!(fx::reverb::REVERB, "damping"), (i % 5) as f32 * 0.25)
            .unwrap();
        c.set(reverb, param!(fx::reverb::REVERB, "modulation"), (i % 3) as f32 * 0.5)
            .unwrap();
        c.set(reverb, param!(fx::reverb::REVERB, "mix"), (i % 7) as f32 / 6.0)
            .unwrap();
        // Output is a factor: -12 dB to +12 dB in 6 dB steps.
        let output = 10f32.powf(((i % 5) as f32 * 6.0 - 12.0) / 20.0);
        c.set(reverb, param!(fx::reverb::REVERB, "output"), output).unwrap();
        c.commit().unwrap();

        let frames = [1, 32, 77, 128, 1024][i % 5];
        on_audio_thread(|| {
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
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    c.set(note, param!(midi::NOTE_IN, "voices"), 8.0).unwrap();
    c.set(note, param!(midi::NOTE_IN, "mode"), 0.0).unwrap();
    let assign = c.add_module(&voice::ASSIGN).unwrap();
    c.set(assign, param!(voice::ASSIGN, "voices"), 8.0).unwrap();
    c.set(assign, param!(voice::ASSIGN, "mode"), 0.0).unwrap();
    c.set(assign, param!(voice::ASSIGN, "unison"), 2.0).unwrap();
    let saw = c.add_module(&osc::OSCILLATOR).unwrap();
    c.set(saw, param!(osc::OSCILLATOR, "shape"), 2.0).unwrap(); // Saw
    let merge = c.add_module(&voice::MERGE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    for (from, to) in [
        (output!(midi::NOTE_IN, "pitch"), input!(voice::ASSIGN, "pitch")),
        (output!(midi::NOTE_IN, "gate"), input!(voice::ASSIGN, "gate")),
        (output!(midi::NOTE_IN, "velocity"), input!(voice::ASSIGN, "velocity")),
        (output!(midi::NOTE_IN, "pressure"), input!(voice::ASSIGN, "pressure")),
        (output!(midi::NOTE_IN, "timbre"), input!(voice::ASSIGN, "timbre")),
    ] {
        c.connect_ports(note, from, assign, to).unwrap();
    }
    c.connect_ports(
        assign,
        output!(voice::ASSIGN, "pitch"),
        saw,
        input!(osc::OSCILLATOR, "pitch"),
    )
    .unwrap();
    c.connect_ports(saw, output!(osc::OSCILLATOR, "out"), merge, input!(voice::MERGE, "in"))
        .unwrap();
    c.connect_ports(
        assign,
        output!(voice::ASSIGN, "gate"),
        merge,
        input!(voice::MERGE, "gate"),
    )
    .unwrap();
    c.connect_ports(merge, output!(voice::MERGE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let mut left = vec![0.0; 512];
    let mut right = vec![0.0; 512];
    for i in 0..40usize {
        if i == 20 {
            parts
                .controller
                .set(assign, param!(voice::ASSIGN, "voices"), 4.0)
                .unwrap();
            parts.controller.commit().unwrap();
        }
        let key = 48 + (i % 12) as u8;
        parts.midi.send(MidiEvent::note_on(0, 0, key, 100));
        if i % 3 == 0 {
            parts.midi.send(MidiEvent::note_off(7, 0, key.wrapping_sub(5)));
        }
        let frames = [1, 77, 128, 512][i % 4];
        on_audio_thread(|| parts.engine.process(&mut left[..frames], &mut right[..frames]));
    }
}

/// Divide counting its guard events and its clips never allocates: one
/// Divide's B sits at 0, so its guard holds, and another divides a value
/// held at the largest `f32` by 0.5, so its result clips (module-faces.md,
/// How the counts are kept).
#[test]
fn divide_counting_never_allocates() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    // x = 10 * (x + 1) each sample: held at the largest f32 within a block.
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
    let half = c.add_module(&math::CONSTANT).unwrap();
    c.set(half, param!(math::CONSTANT, "value"), 0.5).unwrap();
    let zero = c.add_module(&math::CONSTANT).unwrap();
    let clipping = c.add_module(&math::DIV).unwrap();
    c.connect_ports(scale, output!(level::SCALE, "out"), clipping, input!(math::DIV, "a"))
        .unwrap();
    c.connect_ports(half, output!(math::CONSTANT, "out"), clipping, input!(math::DIV, "b"))
        .unwrap();
    let guarding = c.add_module(&math::DIV).unwrap();
    c.connect_ports(half, output!(math::CONSTANT, "out"), guarding, input!(math::DIV, "a"))
        .unwrap();
    c.connect_ports(zero, output!(math::CONSTANT, "out"), guarding, input!(math::DIV, "b"))
        .unwrap();
    for module in [clipping, guarding] {
        c.add_probe(OutputRef { module, port: 0 }, ProbeKind::Meter).unwrap();
    }
    c.commit().unwrap();
    let mut left = vec![0.0; 256];
    let mut right = vec![0.0; 256];
    for i in 0..40usize {
        parts.telemetry.meters().for_each(drop);
        let frames = [1, 77, 256][i % 3];
        on_audio_thread(|| parts.engine.process(&mut left[..frames], &mut right[..frames]));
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
    use kudelma_core::{Buffer, SlotData};
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(std::sync::Arc::new(registry), EngineConfig::default());
    let c = &mut parts.controller;
    let reader = c.add_module(&test_modules::DATA).unwrap();
    let voices = c.add_module(&test_modules::VOICES).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(voices, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.connect_ports(
        voices,
        output!(test_modules::VOICES, "out"),
        reader,
        input!(test_modules::DATA, "position"),
    )
    .unwrap();
    c.connect_ports(
        reader,
        output!(test_modules::DATA, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    let mut run = |parts: &mut kudelma_core::EngineParts| {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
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
    use kudelma_core::{Buffer, SlotData};
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(std::sync::Arc::new(registry), EngineConfig::default());
    let c = &mut parts.controller;
    let reader = c.add_module(&test_modules::WAVETABLE).unwrap();
    let voices = c.add_module(&test_modules::VOICES).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(voices, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.connect_ports(
        voices,
        output!(test_modules::VOICES, "out"),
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
    let slot = data_index!(test_modules::WAVETABLE, "wavetable");
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    let mut run = |parts: &mut kudelma_core::EngineParts| {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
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

/// The Wavetable oscillator, on eight voices, never allocates while a table
/// is swapped in and ramped over 5 ms, nor while the old table plays during a
/// build (`docs/design/wavetables.md`, rule 14).
#[test]
fn the_wavetable_oscillator_never_allocates_through_a_swap() {
    use kudelma_core::{Builtin, SlotData};
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(std::sync::Arc::new(registry), EngineConfig::default());
    let c = &mut parts.controller;
    let wave = c.add_module(&osc::WAVETABLE).unwrap();
    let voices = c.add_module(&test_modules::VOICES).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(voices, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.connect_ports(
        voices,
        output!(test_modules::VOICES, "out"),
        wave,
        input!(osc::WAVETABLE, "pitch"),
    )
    .unwrap();
    c.connect_ports(wave, output!(osc::WAVETABLE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    c.build_levels_now().unwrap();
    let slot = data_index!(osc::WAVETABLE, "table");
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    let mut run = |parts: &mut kudelma_core::EngineParts| {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    };
    run(&mut parts);
    let tables = [
        SlotData::Builtin(Builtin::Harmonics),
        SlotData::Builtin(Builtin::PulseWidth),
        SlotData::Builtin(Builtin::Basic),
    ];
    for data in tables {
        parts.controller.set_data(wave, slot, data).unwrap();
        // The old table plays while the new levels wait.
        run(&mut parts);
        parts.controller.build_levels_now().unwrap();
        // The swap and its ramp of 240 samples.
        run(&mut parts);
        run(&mut parts);
    }
    parts.controller.remove_module(wave).unwrap();
    parts.controller.commit().unwrap();
    run(&mut parts);
    run(&mut parts);
    parts.controller.collect_garbage();
}

/// As [`module_data_never_allocates`], for curves and patterns, with a chord
/// whose name this build does not know.
#[test]
fn curves_and_patterns_never_allocate() {
    use kudelma_core::{Chord, ChordRoot, ChordShape, Curve, CurvePoint, Lane, Pattern, SlotData, Step};
    use std::sync::Arc;
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(Arc::new(registry), EngineConfig::default());
    let c = &mut parts.controller;
    let sequence = c.add_module(&test_modules::SEQUENCE).unwrap();
    let voices = c.add_module(&test_modules::VOICES).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(voices, param!(test_modules::VOICES, "voices"), 8.0).unwrap();
    c.connect_ports(
        voices,
        output!(test_modules::VOICES, "out"),
        sequence,
        input!(test_modules::SEQUENCE, "position"),
    )
    .unwrap();
    let mix = c.add_module(&mix::MIXER).unwrap();
    for (port, input) in [
        (output!(test_modules::SEQUENCE, "out"), input!(mix::MIXER, "in1")),
        (output!(test_modules::SEQUENCE, "steps"), input!(mix::MIXER, "in2")),
        (output!(test_modules::SEQUENCE, "chord"), input!(mix::MIXER, "in3")),
        (output!(test_modules::SEQUENCE, "notes"), input!(mix::MIXER, "in4")),
    ] {
        c.connect_ports(sequence, port, mix, input).unwrap();
    }
    c.connect_ports(mix, output!(mix::MIXER, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    let mut run = |parts: &mut kudelma_core::EngineParts| {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
    };
    run(&mut parts);
    let set = |parts: &mut kudelma_core::EngineParts, slot: kudelma_core::DataKey, value: SlotData| {
        let index = slot.index();
        parts.controller.set_data(sequence, index, value).unwrap();
    };
    for round in 1..5 {
        // The graph holds the only handle outside the engine, and drops it
        // at the next change.
        let value = round as f32 / 8.0;
        let points = vec![CurvePoint::new(0.0, value), CurvePoint::new(1.0, value)];
        let (curve, _) = Curve::new(points, [("hold".to_string(), 1)]);
        set(
            &mut parts,
            data!(test_modules::SEQUENCE, "curve"),
            SlotData::Curve(Arc::new(curve)),
        );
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
        set(
            &mut parts,
            data!(test_modules::SEQUENCE, "pattern"),
            SlotData::Pattern(Arc::new(pattern)),
        );
        set(
            &mut parts,
            data!(test_modules::SEQUENCE, "clip"),
            SlotData::Notes(Arc::new(full_clip(0.0, value))),
        );
        run(&mut parts);
    }
    for slot in [
        data!(test_modules::SEQUENCE, "curve"),
        data!(test_modules::SEQUENCE, "shape"),
        data!(test_modules::SEQUENCE, "pattern"),
        data!(test_modules::SEQUENCE, "scale"),
        data!(test_modules::SEQUENCE, "clip"),
    ] {
        set(&mut parts, slot, SlotData::Empty);
    }
    run(&mut parts);
    parts.controller.remove_module(sequence).unwrap();
    parts.controller.commit().unwrap();
    run(&mut parts);
    run(&mut parts);
    parts.controller.collect_garbage();
}

/// A key change on a bar trigger, a follower and two pitch quantisers reading
/// the new scale on the same sample, and a data edit that swaps the patch's
/// scale tables never allocate on the audio thread (scale-and-tuning.md,
/// acceptance criterion 9).
#[test]
fn switching_scales_never_allocates() {
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(
        std::sync::Arc::new(registry),
        EngineConfig::with_sample_rate(SAMPLE_RATE),
    );
    let c = &mut parts.controller;
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(300.0).unwrap();
    c.set_running(true).unwrap();
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let bar = c.add_module(&phase::SCALE).unwrap();
    let follower = c.add_module(&test_modules::FOLLOW).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.set(scale, param!(pitch::SCALE, "scales"), 8.0).unwrap();
    c.set(scale, param!(pitch::SCALE, "root2"), 7.0).unwrap();
    c.connect_ports(
        bar,
        output!(phase::SCALE, "trigger"),
        scale,
        input!(pitch::SCALE, "trigger"),
    )
    .unwrap();
    // A quantiser following the patch scale, and one on its own scale in On
    // trigger mode, both snapping the follower's root.
    let quantiser = c.add_module(&pitch::QUANTISE).unwrap();
    let own = c.add_module(&pitch::QUANTISE).unwrap();
    c.set(own, param!(pitch::QUANTISE, "scale"), 1.0).unwrap();
    c.set(own, param!(pitch::QUANTISE, "mode"), 1.0).unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        quantiser,
        input!(pitch::QUANTISE, "in"),
    )
    .unwrap();
    c.connect_ports(
        follower,
        output!(test_modules::FOLLOW, "root"),
        own,
        input!(pitch::QUANTISE, "in"),
    )
    .unwrap();
    c.connect_ports(
        bar,
        output!(phase::SCALE, "trigger"),
        own,
        input!(pitch::QUANTISE, "trigger"),
    )
    .unwrap();
    c.connect_ports(
        quantiser,
        output!(pitch::QUANTISE, "out"),
        out,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.add_probe(
        OutputRef {
            module: own,
            port: output_index!(pitch::QUANTISE, "out"),
        },
        ProbeKind::Meter,
    )
    .unwrap();
    c.add_probe(
        OutputRef {
            module: scale,
            port: output_index!(pitch::SCALE, "scale"),
        },
        ProbeKind::Scope,
    )
    .unwrap();
    c.commit().unwrap();
    let mut left = [0.0; 512];
    let mut right = [0.0; 512];
    for _ in 0..64 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
        parts.controller.collect_garbage();
    }
    let index = data_index!(pitch::SCALE, "scales");
    let steps = (0..12)
        .map(|class| kudelma_core::Step {
            on: [0, 2, 4, 5, 7, 9, 11].contains(&class),
            ..kudelma_core::Step::DEFAULT
        })
        .collect();
    let (pattern, _) = kudelma_core::Pattern::new(vec![kudelma_core::Lane::Steps(steps)], Vec::new());
    parts
        .controller
        .set_data(
            scale,
            index,
            kudelma_core::SlotData::Pattern(std::sync::Arc::new(pattern)),
        )
        .unwrap();
    for _ in 0..64 {
        on_audio_thread(|| parts.engine.process(&mut left, &mut right));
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
    use kudelma_core::{Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern, SlotData};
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
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(300.0).unwrap();
    c.set_running(true).unwrap();
    let scale = c.add_module(&pitch::SCALE).unwrap();
    c.set(scale, param!(pitch::SCALE, "scales"), 3.0).unwrap();
    let bar = c.add_module(&phase::SCALE).unwrap();
    c.connect_ports(
        bar,
        output!(phase::SCALE, "trigger"),
        scale,
        input!(pitch::SCALE, "trigger"),
    )
    .unwrap();
    let player = c.add_module(&note::CHORD_SEQUENCER).unwrap();
    c.set(player, param!(note::CHORD_SEQUENCER, "division"), 64.0).unwrap();
    c.set(player, param!(note::CHORD_SEQUENCER, "steps"), 6.0).unwrap();
    c.set(player, param!(note::CHORD_SEQUENCER, "voices"), 3.0).unwrap();
    let index = data_index!(note::CHORD_SEQUENCER, "chords");
    c.set_data(player, index, lane(0)).unwrap();
    let merge = c.add_module(&voice::MERGE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        player,
        output!(note::CHORD_SEQUENCER, "pitch"),
        merge,
        input!(voice::MERGE, "in"),
    )
    .unwrap();
    c.connect_ports(
        player,
        output!(note::CHORD_SEQUENCER, "gate"),
        merge,
        input!(voice::MERGE, "gate"),
    )
    .unwrap();
    c.connect_ports(merge, output!(voice::MERGE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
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
        on_audio_thread(|| parts.engine.process(&mut left[..frames], &mut right[..frames]));
    }
}

/// The Multi-Lane Sequencer never allocates on the audio thread as its
/// lanes enter steps at four rates, draw their chances, and pick scale
/// notes on a Pitch lane while the patch's scale changes every bar, and
/// not when the pattern is edited while it plays (hard rule 1).
#[test]
fn sequencer_lanes_never_allocate() {
    use kudelma_core::{Lane, Pattern, SlotData, Step};
    use std::sync::Arc;
    let lanes = |round: u8| {
        let step = |i: usize| Step {
            on: !(i + usize::from(round)).is_multiple_of(3),
            value: i as f32 / 16.0,
            chance: 0.5,
            repeat: (i % 4) as u8 + 1,
            accent: i.is_multiple_of(5),
        };
        let lane = || Lane::Steps((0..16).map(step).collect());
        SlotData::Pattern(Arc::new(
            Pattern::new(vec![lane(), lane(), lane(), lane()], Vec::new()).0,
        ))
    };
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(300.0).unwrap();
    c.set_running(true).unwrap();
    let scale = c.add_module(&pitch::SCALE).unwrap();
    c.set(scale, param!(pitch::SCALE, "scales"), 3.0).unwrap();
    let bar = c.add_module(&phase::SCALE).unwrap();
    c.connect_ports(
        bar,
        output!(phase::SCALE, "trigger"),
        scale,
        input!(pitch::SCALE, "trigger"),
    )
    .unwrap();
    let player = c.add_module(&seq::LANES).unwrap();
    c.set(player, param!(seq::LANES, "division"), 64.0).unwrap();
    c.set(player, param!(seq::LANES, "steps1"), 5.0).unwrap();
    c.set(player, param!(seq::LANES, "rate2"), 6.0).unwrap();
    c.set(player, param!(seq::LANES, "rate3"), 0.0).unwrap();
    c.set(player, param!(seq::LANES, "rate4"), 1.0).unwrap();
    let index = data_index!(seq::LANES, "pattern");
    c.set_data(player, index, lanes(0)).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(player, output!(seq::LANES, "value2"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let mut left = vec![0.0; 512];
    let mut right = vec![0.0; 512];
    for i in 0..48usize {
        if i % 8 == 4 {
            // Control thread: an edit while the lanes play.
            parts.controller.set_data(player, index, lanes(i as u8)).unwrap();
        }
        parts.controller.collect_garbage();
        let frames = [1, 77, 128, 512][i % 4];
        on_audio_thread(|| parts.engine.process(&mut left[..frames], &mut right[..frames]));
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
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    c.set(note, param!(midi::NOTE_IN, "voices"), 16.0).unwrap();
    let arp = c.add_module(&note::ARPEGGIATOR).unwrap();
    c.set(arp, param!(note::ARPEGGIATOR, "octaves"), 4.0).unwrap();
    c.set(arp, param!(note::ARPEGGIATOR, "pattern"), 2.0).unwrap();
    let strum = c.add_module(&note::STRUM).unwrap();
    c.set(strum, param!(note::STRUM, "voices"), 16.0).unwrap();
    c.set(strum, param!(note::STRUM, "direction"), 3.0).unwrap();
    let repeat = c.add_module(&note::REPEAT).unwrap();
    c.set(repeat, param!(note::REPEAT, "voices"), 16.0).unwrap();
    c.set(repeat, param!(note::REPEAT, "repeats"), 16.0).unwrap();
    c.set(repeat, param!(note::REPEAT, "time"), 0.001).unwrap();
    let hold = c.add_module(&note::HOLD).unwrap();
    c.set(hold, param!(note::HOLD, "voices"), 16.0).unwrap();
    c.set(hold, param!(note::HOLD, "length_mode"), 1.0).unwrap();
    c.set(hold, param!(note::HOLD, "length"), 10.0).unwrap();
    let notes = [
        output!(midi::NOTE_IN, "pitch"),
        output!(midi::NOTE_IN, "gate"),
        output!(midi::NOTE_IN, "velocity"),
        output!(midi::NOTE_IN, "pressure"),
        output!(midi::NOTE_IN, "timbre"),
    ];
    /// A note effect's note inputs, in the order of `notes`, and its pitch
    /// and gate outputs.
    macro_rules! note_ports {
        ($d:path, [$($input:literal),*]) => {
            (&[$(input!($d, $input)),*][..], [output!($d, "pitch"), output!($d, "gate")])
        };
    }
    for (source, (inputs, outputs)) in [
        // The Arpeggiator has no pressure or timbre input.
        (arp, note_ports!(note::ARPEGGIATOR, ["pitch", "gate", "velocity"])),
        (
            strum,
            note_ports!(note::STRUM, ["pitch", "gate", "velocity", "pressure", "timbre"]),
        ),
        (
            repeat,
            note_ports!(note::REPEAT, ["pitch", "gate", "velocity", "pressure", "timbre"]),
        ),
        (
            hold,
            note_ports!(note::HOLD, ["pitch", "gate", "velocity", "pressure", "timbre"]),
        ),
    ] {
        for (&from, &to) in notes.iter().zip(inputs) {
            c.connect_ports(note, from, source, to).expect("a note input");
        }
        for port in outputs {
            let output = c.output(source, port).unwrap();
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
        on_audio_thread(|| parts.engine.process(&mut left[..frames], &mut right[..frames]));
    }
}

/// A change of an Oscillator's shape allocates nothing, on its own and
/// under hard sync: each shape in turn, and one that turns back inside the
/// fade.
#[test]
fn changing_an_oscillators_shape_does_not_allocate() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(SAMPLE_RATE));
    let c = &mut parts.controller;
    let wave = c.add_module(&osc::OSCILLATOR).unwrap();
    let synced = c.add_module(&osc::OSCILLATOR).unwrap();
    let master = c.add_module(&phase::PHASE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        master,
        output!(phase::PHASE, "phase"),
        synced,
        input!(osc::OSCILLATOR, "sync"),
    )
    .unwrap();
    for from in [wave, synced] {
        c.connect_ports(from, output!(osc::OSCILLATOR, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    }
    c.commit().unwrap();
    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    for shape in [1.0, 2.0, 3.0, 0.0, 3.0, 0.0] {
        for module in [wave, synced] {
            parts
                .controller
                .set(module, param!(osc::OSCILLATOR, "shape"), shape)
                .unwrap();
        }
        // 128 frames is about half a fade.
        for _ in 0..if shape == 3.0 { 1 } else { 4 } {
            on_audio_thread(|| parts.engine.process(&mut left, &mut right));
        }
    }
}
