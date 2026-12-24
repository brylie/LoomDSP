//! The Buffer Reader in Loop through the harness and the engine
//! (`docs/design/buffer-reader.md`): the reference renders of rule 20, the
//! seam of rule 21 through the module, and acceptance criteria 1, 2, and 5.
//! The read itself is tested in `kudelma-dsp` (`sample_read/tests.rs`), and the
//! markers' hold in `src/sample/tests.rs`.

use std::f64::consts::PI;
use std::sync::Arc;

use kudelma_core::{
    Buffer, EngineConfig, EngineParts, OutputSafety, SlotData, create_engine, data, data_index, input, output, param,
};
use kudelma_modules::sample::READER;
use kudelma_modules::test_modules::test_buffer;
use kudelma_test::{Harness, Signal, reference};

use crate::common::{SAMPLE_RATE, registry_with_reader};
use kudelma_modules::{io, lfo, math, transport};

/// "Equals the recording": 4 ulps of 0.5, an absolute bound.
const TOLERANCE: f32 = 2.4e-7;
/// The cut fixture's `start` and `end` in samples of the 1 s test audio: the
/// tone's trough and peak, so a hard wrap steps by about 1.0 (rule 21).
/// There is room for the whole fade on both sides, and it goes before
/// `start`.
const CUT: (f64, f64) = (12_082.0, 35_919.0);
/// A cut with only 82 samples before `start`, the tone's first trough, so
/// the fade goes after `end`.
const CUT_AFTER: (f64, f64) = (82.0, 35_918.0);
/// A cut with 82 samples of room on each side, less than the 480 of a
/// 10 ms fade.
const CUT_SHORT: (f64, f64) = (82.0, 47_918.0);
/// 5 ms at 48 kHz.
const N5: usize = 240;
/// Past the engine's 10 ms fade-in (ADR-0019), so the output is the
/// module's own.
const SETTLED: usize = 960;

/// The shared test audio at `rate`, mono, as slot data.
fn audio(rate: f32) -> SlotData {
    SlotData::Buffer(Arc::new(test_buffer(rate, 1)))
}

/// The samples of the test audio at `rate`.
fn samples(rate: f32) -> Vec<f32> {
    test_buffer(rate, 1).channel(0).to_vec()
}

/// A reader on the 1 s test audio for `seconds`.
fn reader(seconds: f64) -> Harness {
    Harness::new(&READER)
        .seconds(seconds)
        .data(data!(READER, "audio"), audio(SAMPLE_RATE))
}

/// Rule 20: Loop with no cable on a short loop, `start` 0.98 to the end: 960
/// samples, with the 10 ms fade over its seam, at block sizes 1, 77, and 512.
#[test]
fn reference_loop() {
    reader(0.05)
        .param(param!(READER, "start"), 0.98)
        .check(reference!("buffer_reader_loop"));
}

/// Rule 20: a phase cable drives the read through a faded seam. The loop is
/// `start` 0.2 to `end` 0.21, 480 samples, and the cable runs at 47 Hz: 0.47
/// of a sample a sample, so the cubic reads between samples, and about two
/// and a half wraps in the render.
#[test]
fn reference_phase_cable() {
    reader(0.05)
        .param(param!(READER, "start"), 0.2)
        .param(param!(READER, "end"), 0.21)
        .input(input!(READER, "phase"), Signal::phase(47.0))
        .check(reference!("buffer_reader_phase_cable"));
}

/// Rule 20: a pitch cable sets the own phase's speed, gliding up an octave.
#[test]
fn reference_pitch_cable() {
    reader(0.05)
        .input(
            input!(READER, "pitch"),
            Signal::from_fn(|frame| frame as f32 / 2_400.0 * 0.1),
        )
        .param(param!(READER, "start"), 0.2)
        .param(param!(READER, "end"), 0.21)
        .check(reference!("buffer_reader_pitch_cable"));
}

/// A reader on `cut`, as shares of the 1 s test audio, with `crossfade` in
/// ms, for `seconds`, checked at block sizes 1, 77, and 512.
fn seam(cut: (f64, f64), crossfade: f32, seconds: f64) -> Vec<f32> {
    let frames = f64::from(SAMPLE_RATE);
    reader(seconds)
        .param(param!(READER, "start"), (cut.0 / frames) as f32)
        .param(param!(READER, "end"), (cut.1 / frames) as f32)
        .param(param!(READER, "crossfade"), crossfade)
        .check_block_sizes()
        .output(output!(READER, "out"))
        .to_vec()
}

/// Rule 21's bound for `cut` with a fade of `fade` samples: `√2·D + (π/F)·A
/// + 1e-6`, with `D` the largest step and `A` the largest sample of the
/// recording within one fade of `start` and of `end`.
fn seam_bound(x: &[f32], cut: (f64, f64), fade: f64) -> f64 {
    let window = |edge: f64| {
        let low = (edge - fade).max(0.0) as usize;
        let high = ((edge + fade) as usize + 1).min(x.len());
        let part = &x[low..high];
        let d = part
            .windows(2)
            .map(|w| f64::from((w[1] - w[0]).abs()))
            .fold(0.0, f64::max);
        let a = part.iter().map(|v| f64::from(v.abs())).fold(0.0, f64::max);
        (d, a)
    };
    let ((d0, a0), (d1, a1)) = (window(cut.0), window(cut.1));
    2f64.sqrt() * d0.max(d1) + PI / fade * a0.max(a1) + 1e-6
}

/// The largest step from one output sample to the next.
fn largest_step(out: &[f32]) -> f64 {
    out.windows(2)
        .map(|w| f64::from((w[1] - w[0]).abs()))
        .fold(0.0, f64::max)
}

/// Rule 21 through the module, at pitch 0, over each cut's seam, at block
/// sizes 1, 77, and 512: the fade before `start`, the fade after `end`, and
/// a short room of 82 samples. Every step is within rule 21's bound. The
/// control, `crossfade` 0, breaks it.
#[test]
fn the_seam_holds_through_the_module() {
    let x = samples(SAMPLE_RATE);
    // The cut, its fade in samples, and a render long enough to pass the
    // seam: the read starts at `start` and wraps after one loop.
    let cases = [(CUT, 480.0, 0.6), (CUT_AFTER, 480.0, 0.9), (CUT_SHORT, 82.0, 1.1)];
    for (cut, fade, seconds) in cases {
        let bound = seam_bound(&x, cut, fade);
        let step = largest_step(&seam(cut, 10.0, seconds));
        assert!(step <= bound, "{cut:?}: step {step} against {bound}");
    }
    let bound = seam_bound(&x, CUT, 480.0);
    assert!(
        largest_step(&seam(CUT, 0.0, 0.6)) > bound,
        "the control must break the bound"
    );
}

/// Rule 21's last case through the module: the default markers wrap hard,
/// and at a pitch other than 0, where the cubic reads between samples, the
/// output is the recording read as a cycle, with the neighbours wrapped
/// round the loop (rule 8), sample for sample, through two wraps, at block
/// sizes 1, 77, and 512.
#[test]
fn the_default_markers_wrap_hard() {
    let x = samples(SAMPLE_RATE);
    let frames = x.len();
    // Up 7 semitones: 1.498 samples a sample.
    let speed = (7.0_f64 / 12.0).exp2();
    let out = reader(1.5)
        .param(param!(READER, "tune"), 7.0)
        .check_block_sizes()
        .output(output!(READER, "out"))
        .to_vec();
    let at = |i: i64| x[i.rem_euclid(frames as i64) as usize];
    for (k, &y) in out.iter().enumerate() {
        let place = (k as f64 * speed).rem_euclid(frames as f64);
        let i = place.floor() as i64;
        let t = (place - place.floor()) as f32;
        let want = kudelma_dsp::interpolate::catmull_rom(at(i - 1), at(i), at(i + 1), at(i + 2), t);
        assert!((y - want).abs() <= 1e-5, "sample {k}: {y} against {want}");
    }
}

/// Criterion 1: with no cables, at pitch 0, the output is the recording,
/// looped, over 3 cycles, at 44.1, 48, and 96 kHz.
#[test]
fn it_plays_the_recording_at_its_own_speed() {
    for rate in [44_100.0_f32, 48_000.0, 96_000.0] {
        let x = samples(rate);
        let render = Harness::new(&READER)
            .sample_rate(rate)
            .frames(3 * x.len())
            .data(data!(READER, "audio"), audio(rate))
            .render();
        for (k, &y) in render.output(output!(READER, "out")).iter().enumerate() {
            let want = x[k % x.len()];
            assert!(
                (y - want).abs() <= TOLERANCE,
                "{rate} Hz, sample {k}: {y} against {want}"
            );
        }
    }
}

/// An engine with a Transport and the reader on the test audio into an
/// Audio Out, with no output safety, so its output can be compared with the
/// recording.
fn engine() -> (EngineParts, kudelma_core::ModuleId) {
    let config = EngineConfig {
        max_block: 512,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(registry_with_reader(), config);
    let c = &mut parts.controller;
    c.add_module(&transport::TRANSPORT).unwrap();
    let reader = c.add_module(&READER).unwrap();
    c.set_data(reader, data_index!(READER, "audio"), audio(SAMPLE_RATE))
        .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(reader, output!(READER, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    (parts, reader)
}

/// Renders `frames` frames in blocks of 128 and returns the left side.
fn render(parts: &mut EngineParts, frames: usize) -> Vec<f32> {
    render_in(parts, frames, 128)
}

/// Renders `frames` frames in blocks of `block`, at most 512, and returns
/// the left side.
fn render_in(parts: &mut EngineParts, frames: usize, block: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames);
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    while out.len() < frames {
        let n = block.min(frames - out.len());
        parts.engine.process(&mut left[..n], &mut right[..n]);
        out.extend_from_slice(&left[..n]);
    }
    out
}

/// Criterion 2: a Clock's bar phase plays the loop once per bar, and a
/// tempo change follows. At 120 BPM in 4/4 a bar is 2 s, so the 1 s
/// recording plays at half speed; at 240 BPM a bar is 1 s, and it plays at
/// its own speed. The bar phase is `f32`, so the place is exact to about
/// 0.003 samples (rule 7), and the tone moves 0.03 a sample.
/// It is compared from the end of the engine's fade-in.
#[test]
fn a_bar_phase_plays_one_loop_per_bar() {
    let (mut parts, reader) = engine();
    let c = &mut parts.controller;
    let transport = c.transport_module().unwrap();
    c.connect_ports(
        transport,
        output!(transport::TRANSPORT, "bar_phase"),
        reader,
        input!(READER, "phase"),
    )
    .unwrap();
    c.set_tempo(120.0).unwrap();
    c.commit().unwrap();
    let x = samples(SAMPLE_RATE);
    let bar = 96_000;
    let out = render(&mut parts, bar);
    let close = |y: f32, want: f32| (y - want).abs() <= 5e-4;
    for k in (SETTLED..bar).step_by(2) {
        assert!(close(out[k], x[k / 2]), "sample {k}: {} against {}", out[k], x[k / 2]);
    }
    parts.controller.set_tempo(240.0).unwrap();
    let out = render(&mut parts, 48_000);
    for (j, &y) in out.iter().enumerate() {
        assert!(close(y, x[j]), "second bar, sample {j}: {y} against {}", x[j]);
    }
}

/// Criterion 5: moving `end` by less than 10 ms of the recording keeps the
/// read where it is, and once the glide is over, on a loop that does not
/// wrap during it, the output is still the recording.
#[test]
fn a_small_marker_move_keeps_the_read_in_place() {
    let x = samples(SAMPLE_RATE);
    let render = reader(0.5).param_at(0.1, param!(READER, "end"), 0.996).render();
    for (k, &y) in render.output(output!(READER, "out")).iter().enumerate() {
        assert!((y - x[k]).abs() <= TOLERANCE, "sample {k}: {y} against {}", x[k]);
    }
}

/// Criterion 5: a jump of `start` past 10 ms of the recording fades from the
/// old read to the new, with the own phase and with a cable: no step is
/// larger than one of the audio's own plus the fade's slope.
#[test]
fn a_marker_jump_fades() {
    let x = samples(SAMPLE_RATE);
    let d = x.windows(2).map(|w| f64::from((w[1] - w[0]).abs())).fold(0.0, f64::max);
    let a = x.iter().map(|v| f64::from(v.abs())).fold(0.0, f64::max);
    let bound = 2f64.sqrt() * d + 2f64.sqrt() * PI / N5 as f64 * a + 2.0 * d + 1e-6;
    let at = 4_800;
    for cable in [false, true] {
        // The own phase's read wraps into the new loop at p + L (rule 5);
        // L is 219.4 cycles of the tone, so the moved read sounds different.
        let harness = reader(0.2).param_at(0.1, param!(READER, "start"), 0.5013);
        let harness = if cable {
            harness.input(input!(READER, "phase"), Signal::phase(0.5))
        } else {
            harness
        };
        let out = harness.check_block_sizes().output(output!(READER, "out")).to_vec();
        let largest = out
            .windows(2)
            .map(|w| f64::from((w[1] - w[0]).abs()))
            .fold(0.0, f64::max);
        assert!(largest <= bound, "cable {cable}: step {largest} against {bound}");
        // A step of the read with no fade would be about the tone's whole
        // swing; across the jump the output moves no more than its bound.
        let jump = f64::from((out[at] - out[at - 1]).abs());
        assert!(jump <= bound, "cable {cable}: {jump}");
        // The read did move: after the fade it no longer plays the old place.
        let after = at + 2 * N5..at + 4 * N5;
        let unmoved = |k: usize| if cable { x[k / 2] } else { x[k] };
        let moved = after.clone().any(|k| (out[k] - unmoved(k)).abs() > 0.1);
        assert!(moved, "cable {cable}: the read stayed at its old place");
    }
}

/// New audio through the controller: a Load while playing fades in from
/// silence, a Clear steps to silence, and neither panics, at block sizes
/// 1, 77, and 512.
#[test]
fn new_audio_fades_in_and_a_clear_is_silent() {
    let other = {
        let x = samples(SAMPLE_RATE);
        let reversed: Vec<f32> = x.iter().rev().copied().collect();
        SlotData::Buffer(Arc::new(Buffer::new(vec![reversed], SAMPLE_RATE)))
    };
    let slot = data_index!(READER, "audio");
    for block in [1, 77, 512] {
        let (mut parts, reader) = engine();
        render_in(&mut parts, 2_048, block);
        parts.controller.set_data(reader, slot, other.clone()).unwrap();
        let out = render_in(&mut parts, 2 * N5, block);
        // The fade starts from silence: the first samples are far below the
        // tone's 0.5, and the steps are small.
        assert!(
            out[..8].iter().all(|y| y.abs() < 0.05),
            "block {block}: {:?}",
            &out[..8]
        );
        assert!(
            out[N5..].iter().any(|y| y.abs() > 0.4),
            "block {block}: it plays after the fade"
        );
        parts.controller.set_data(reader, slot, SlotData::Empty).unwrap();
        let out = render_in(&mut parts, 1_024, block);
        assert!(
            out.iter().all(|&y| y == 0.0),
            "block {block}: a Clear is silent at once"
        );
    }
}

/// Rule 4 with an assignment on `start`, at depth 0, and a phase cable held
/// at 0, so the read is at `start`. The engine does not glide an assigned
/// `start` (it has no `smooth`), so a large move reaches the hold as one
/// step and jumps: after the 5 ms fade the read is at the new place. A glide
/// would still be sweeping through the recording towards it.
#[test]
fn an_assigned_marker_still_jumps() {
    let (mut parts, reader) = engine();
    let c = &mut parts.controller;
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.assign(lfo, output!(lfo::LFO, "out"), reader, param!(READER, "start"), 0.0)
        .unwrap();
    let zero = c.add_module(&math::CONSTANT).unwrap();
    c.connect_ports(zero, output!(math::CONSTANT, "out"), reader, input!(READER, "phase"))
        .unwrap();
    c.commit().unwrap();
    let x = samples(SAMPLE_RATE);
    let out = render(&mut parts, 2 * SETTLED);
    assert!(
        (out[2 * SETTLED - 1] - x[0]).abs() <= TOLERANCE,
        "{}",
        out[2 * SETTLED - 1]
    );
    parts.controller.set(reader, param!(READER, "start"), 0.5013).unwrap();
    let out = render(&mut parts, 4 * N5);
    let want = x[24_062];
    for (k, &y) in out.iter().enumerate().skip(N5 + 128) {
        assert!((y - want).abs() <= TOLERANCE, "sample {k}: {y} against {want}");
    }
}

/// New audio snaps the markers to the first sample's targets, which an
/// assignment has moved from the knob. The second of two loads 128 samples
/// apart comes while the fade clock is busy: a snap to the knob would leave
/// a jump waiting, which would fade in when the clock is ready. The read
/// instead holds still at the moved `start` once the new audio has faded in.
#[test]
fn new_audio_snaps_to_the_modulated_markers() {
    let (mut parts, reader) = engine();
    let c = &mut parts.controller;
    let one = c.add_module(&math::CONSTANT).unwrap();
    c.set(one, param!(math::CONSTANT, "value"), 1.0).unwrap();
    c.assign(
        one,
        output!(math::CONSTANT, "out"),
        reader,
        param!(READER, "start"),
        0.5013,
    )
    .unwrap();
    let zero = c.add_module(&math::CONSTANT).unwrap();
    c.connect_ports(zero, output!(math::CONSTANT, "out"), reader, input!(READER, "phase"))
        .unwrap();
    c.commit().unwrap();
    render(&mut parts, 2 * SETTLED);
    let slot = data_index!(READER, "audio");
    let load = |parts: &mut EngineParts, samples: Vec<f32>| {
        let data = SlotData::Buffer(Arc::new(Buffer::new(vec![samples], SAMPLE_RATE)));
        parts.controller.set_data(reader, slot, data).unwrap();
    };
    load(&mut parts, samples(SAMPLE_RATE));
    render(&mut parts, 128);
    let reversed: Vec<f32> = samples(SAMPLE_RATE).into_iter().rev().collect();
    load(&mut parts, reversed.clone());
    let out = render(&mut parts, 4 * N5);
    // At 0.5013 the moved start is sample 24,062, where the tone is not
    // where it is at sample 0: at 24,000 it repeats, and the two starts
    // would sound the same.
    let (moved, knob) = (reversed[24_062], reversed[0]);
    assert!((moved - knob).abs() > 0.01, "the starts differ: {moved} against {knob}");
    let held = out[N5 + 16];
    assert!(
        (held - moved).abs() <= TOLERANCE,
        "the read is at the moved start: {held} against {moved}"
    );
    for (k, &y) in out.iter().enumerate().skip(N5 + 16) {
        assert_eq!(y, held, "sample {k}: a second fade");
    }
}
