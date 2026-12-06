//! The Buffer Reader in Loop through the harness and the engine
//! (`docs/design/buffer-reader.md`): the reference renders of rule 20, the
//! seam of rule 21 through the module, and acceptance criteria 1, 2, and 5.
//! The read itself is tested in `loom-dsp` (`sample_read/tests.rs`), and the
//! markers' hold in `src/sample/tests.rs`.

use std::f64::consts::PI;
use std::sync::Arc;

use loom_core::{Buffer, EngineConfig, EngineParts, OutputSafety, SlotData, create_engine};
use loom_modules::sample::READER;
use loom_modules::test_modules::test_buffer;
use loom_test::{Harness, Signal, reference};

use crate::common::{SAMPLE_RATE, registry_with_reader};

/// "Equals the recording": 4 ulps of 0.5, an absolute bound.
const TOLERANCE: f32 = 2.4e-7;
/// The cut fixture's `start` and `end` in samples of the 1 s test audio: the
/// tone's trough and peak, so a hard wrap steps by about 1.0 (rule 21).
const CUT: (f64, f64) = (12_082.0, 35_919.0);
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
    Harness::new(&READER).seconds(seconds).data("audio", audio(SAMPLE_RATE))
}

/// Rule 20: Loop with no cable, a whole cycle of the default markers and its
/// hard wrap, at block sizes 1, 77, and 512.
#[test]
fn reference_loop() {
    reader(0.05)
        .param("start", 0.98)
        .check(reference!("buffer_reader_loop"));
}

/// Rule 20: a phase cable drives the read, here twice a second.
#[test]
fn reference_phase_cable() {
    reader(0.05)
        .input("phase", Signal::phase(2.0))
        .check(reference!("buffer_reader_phase_cable"));
}

/// Rule 20: a pitch cable sets the own phase's speed, gliding up an octave.
#[test]
fn reference_pitch_cable() {
    reader(0.05)
        .input("pitch", Signal::from_fn(|frame| frame as f32 / 2_400.0 * 0.1))
        .param("start", 0.2)
        .param("end", 0.21)
        .check(reference!("buffer_reader_pitch_cable"));
}

/// The cut fixture as shares of the 1 s test audio.
fn cut_shares() -> (f32, f32) {
    let frames = f64::from(SAMPLE_RATE);
    ((CUT.0 / frames) as f32, (CUT.1 / frames) as f32)
}

/// Rule 21 through the module: the cut fixture with a 10 ms fade before
/// `start`, over its seam, at block sizes 1, 77, and 512; every step is
/// within `√2·D + (π/F)·A + 1e-6`. The control, `crossfade` 0, breaks it.
#[test]
fn the_seam_holds_through_the_module() {
    let (start, end) = cut_shares();
    let seam = |crossfade: f32| {
        reader(0.6)
            .param("start", start)
            .param("end", end)
            .param("crossfade", crossfade)
            .check_block_sizes()
            .output("out")
            .to_vec()
    };
    let x = samples(SAMPLE_RATE);
    let fade = 480.0;
    let window = |edge: f64| {
        let (low, high) = ((edge - fade) as usize, (edge + fade) as usize + 1);
        let part = &x[low..high];
        let d = part
            .windows(2)
            .map(|w| f64::from((w[1] - w[0]).abs()))
            .fold(0.0, f64::max);
        let a = part.iter().map(|v| f64::from(v.abs())).fold(0.0, f64::max);
        (d, a)
    };
    let ((d0, a0), (d1, a1)) = (window(CUT.0), window(CUT.1));
    let bound = 2f64.sqrt() * d0.max(d1) + PI / fade * a0.max(a1) + 1e-6;
    let largest = |out: &[f32]| {
        out.windows(2)
            .map(|w| f64::from((w[1] - w[0]).abs()))
            .fold(0.0, f64::max)
    };
    assert!(
        largest(&seam(10.0)) <= bound,
        "{} against {bound}",
        largest(&seam(10.0))
    );
    assert!(largest(&seam(0.0)) > bound, "the control must break the bound");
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
            .data("audio", audio(rate))
            .render();
        for (k, &y) in render.output("out").iter().enumerate() {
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
fn engine() -> (EngineParts, loom_core::ModuleId) {
    let config = EngineConfig {
        max_block: 512,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(registry_with_reader(), config);
    let c = &mut parts.controller;
    c.add_module("loom.clock.transport").unwrap();
    let reader = c.add_module(READER.id).unwrap();
    c.set_data(reader, READER.data_index("audio").unwrap(), audio(SAMPLE_RATE))
        .unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(reader, "out", out, "in").unwrap();
    c.commit().unwrap();
    (parts, reader)
}

/// Renders `frames` frames in blocks of 128 and returns the left side.
fn render(parts: &mut EngineParts, frames: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames);
    let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
    while out.len() < frames {
        let n = 128.min(frames - out.len());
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
    c.connect_named(transport, "bar-phase", reader, "phase").unwrap();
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
    let render = reader(0.5).param_at(0.1, "end", 0.996).render();
    for (k, &y) in render.output("out").iter().enumerate() {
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
        let harness = reader(0.2).param_at(0.1, "start", 0.5013);
        let harness = if cable {
            harness.input("phase", Signal::phase(0.5))
        } else {
            harness
        };
        let out = harness.check_block_sizes().output("out").to_vec();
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
/// silence, a Clear steps to silence, and neither panics at block sizes 1
/// and 512.
#[test]
fn new_audio_fades_in_and_a_clear_is_silent() {
    let other = {
        let x = samples(SAMPLE_RATE);
        let reversed: Vec<f32> = x.iter().rev().copied().collect();
        SlotData::Buffer(Arc::new(Buffer::new(vec![reversed], SAMPLE_RATE)))
    };
    let slot = READER.data_index("audio").unwrap();
    for block in [1, 512] {
        let (mut parts, reader) = engine();
        let mut left = vec![0.0; block];
        let mut right = vec![0.0; block];
        for _ in 0..(2_048 / block) {
            parts.engine.process(&mut left, &mut right);
        }
        parts.controller.set_data(reader, slot, other.clone()).unwrap();
        let out = render(&mut parts, 2 * N5);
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
        let out = render(&mut parts, 1_024);
        assert!(
            out.iter().all(|&y| y == 0.0),
            "block {block}: a Clear is silent at once"
        );
    }
}
