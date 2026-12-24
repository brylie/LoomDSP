//! The safety stage on the final output (ADR-0019). Each test is an
//! acceptance criterion of `docs/design/output-safety.md`.

use crate::common;

use common::*;
use kudelma_core::safety::{CEILING, FADE_SECONDS, LOOKAHEAD_SECONDS, samples};
use kudelma_core::{EngineConfig, EngineParts, ModuleId, OutputSafety, ProbeKind, create_engine, input, output, param};
use kudelma_modules::{io, level, math, osc, phase};
use std::sync::atomic::Ordering;

const MODES: [OutputSafety; 3] = [OutputSafety::LowLatency, OutputSafety::Clean, OutputSafety::Off];
const BLOCKS: [usize; 3] = [1, 77, 512];

fn engine(mode: OutputSafety, sample_rate: f32) -> EngineParts {
    let config = EngineConfig {
        output_safety: mode,
        ..EngineConfig::with_sample_rate(sample_rate)
    };
    create_engine(kudelma_modules::registry(), config)
}

/// Patches output `port` of `source` into both sides of an Audio Out.
fn play(parts: &mut EngineParts, source: ModuleId, port: kudelma_core::OutputKey) {
    let c = &mut parts.controller;
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(source, port, out, input!(io::AUDIO_OUT, "in")).unwrap();
}

/// A Constant of `value` into Audio Out.
fn constant(mode: OutputSafety, value: f32) -> EngineParts {
    let mut parts = engine(mode, SAMPLE_RATE);
    let c = &mut parts.controller;
    let constant = c.add_module(&math::CONSTANT).unwrap();
    set_wide(c, constant, param!(math::CONSTANT, "value"), value);
    play(&mut parts, constant, output!(math::CONSTANT, "out"));
    parts.controller.commit().unwrap();
    parts
}

/// Noise at `gain` into Audio Out, and the Scale that sets its level.
fn noise(mode: OutputSafety, gain: f32) -> (EngineParts, ModuleId) {
    let mut parts = engine(mode, SAMPLE_RATE);
    let c = &mut parts.controller;
    let noise = c.add_module(&osc::NOISE).unwrap();
    let scale = c.add_module(&level::SCALE).unwrap();
    c.connect_ports(noise, output!(osc::NOISE, "out"), scale, input!(level::SCALE, "in"))
        .unwrap();
    set_wide(c, scale, param!(level::SCALE, "factor"), gain);
    play(&mut parts, scale, output!(level::SCALE, "out"));
    parts.controller.commit().unwrap();
    (parts, scale)
}

/// Renders at every block size in [`BLOCKS`], checks they agree bit for
/// bit, and returns the left channel.
fn render_all(mut make: impl FnMut() -> EngineParts, frames: usize) -> Vec<f32> {
    let renders: Vec<_> = BLOCKS.iter().map(|&b| render(&mut make(), frames, b, &[])).collect();
    for (render, block) in renders.iter().zip(BLOCKS) {
        assert_eq!(render.0, render.1, "both sides play the same");
        assert_eq!(render, &renders[0], "block size {block} matches block size 1");
    }
    renders.into_iter().next().unwrap().0
}

/// The first frame from `start` where `signal` is above `threshold` in size.
fn first_above(signal: &[f32], start: usize, threshold: f32) -> usize {
    start + signal[start..].iter().position(|x| x.abs() > threshold).unwrap()
}

#[test]
fn dc_is_removed() {
    for mode in [OutputSafety::LowLatency, OutputSafety::Clean] {
        let left = render_all(|| constant(mode, 1.0), 36_000);
        assert!(left[..12_000].iter().any(|&x| x > 0.5), "{mode:?}: the step is heard");
        assert!(
            left[24_000..].iter().all(|x| x.abs() < 0.001),
            "{mode:?}: the offset is gone after 0.5 s"
        );
    }
    let left = render_all(|| constant(OutputSafety::Off, 1.0), 12_000);
    assert!(left[2_000..].iter().all(|&x| x == 1.0), "Off keeps DC");
}

#[test]
fn full_scale_noise_is_held_under_the_ceiling() {
    for mode in [OutputSafety::LowLatency, OutputSafety::Clean] {
        let left = render_all(|| noise(mode, 4.0).0, 24_000);
        assert!(left.iter().all(|x| x.abs() <= CEILING), "{mode:?}");
        let peak = left.iter().fold(0.0f32, |p, x| p.max(x.abs()));
        assert!(peak > 0.8 * CEILING, "{mode:?}: still loud, only limited ({peak})");
    }
}

#[test]
fn each_mode_adds_its_latency() {
    for sample_rate in [44_100.0, 48_000.0] {
        for mode in MODES {
            // A trigger once per cycle of a Phase at 5 octaves below middle C,
            // scaled to 0.5: impulses under the ceiling.
            let mut parts = engine(mode, sample_rate);
            let c = &mut parts.controller;
            let phase = c.add_module(&phase::PHASE).unwrap();
            let trigger = c.add_module(&phase::PHASE_TRIGGER).unwrap();
            let scale = c.add_module(&level::SCALE).unwrap();
            c.set(phase, param!(phase::PHASE, "octave"), -5.0).unwrap();
            c.set(scale, param!(level::SCALE, "factor"), 0.5).unwrap();
            c.connect_ports(
                phase,
                output!(phase::PHASE, "phase"),
                trigger,
                input!(phase::PHASE_TRIGGER, "phase"),
            )
            .unwrap();
            c.connect_ports(
                trigger,
                output!(phase::PHASE_TRIGGER, "trigger"),
                scale,
                input!(level::SCALE, "in"),
            )
            .unwrap();
            let port = c.output(scale, output!(level::SCALE, "out")).unwrap();
            c.add_probe(port, ProbeKind::Scope).unwrap();
            play(&mut parts, scale, output!(level::SCALE, "out"));
            parts.controller.commit().unwrap();

            let (left, _) = render(&mut parts, 24_000, 128, &[]);
            let probed: Vec<f32> = parts.telemetry.scope().flat_map(|c| c.samples().to_vec()).collect();
            // After the fade-in and the limiter's recovery from any impulse
            // in it.
            let start = 12_000;
            let sent = first_above(&probed, start, 0.25);
            let heard = first_above(&left, start, 0.25);
            let expected = match mode {
                OutputSafety::Clean => samples(LOOKAHEAD_SECONDS, sample_rate),
                _ => 0,
            };
            assert_eq!(heard - sent, expected, "{mode:?} at {sample_rate} Hz");
        }
    }
}

#[test]
fn audio_fades_in_when_a_patch_loads() {
    let length = samples(FADE_SECONDS, SAMPLE_RATE);
    for mode in MODES {
        // Each mode's patch at 0.5, which no mode limits.
        let left = render_all(|| constant(mode, 0.5), 2 * length);
        assert_eq!(left[0], 0.0, "{mode:?}: the first sample is silent");
    }
    // With the stage off the output is the signal times the fade, so the
    // fade shows exactly: a straight line from 0 to 1 over 10 ms.
    let (mut parts, mul) = noise(OutputSafety::Off, 0.9);
    let port = parts.controller.output(mul, output!(level::SCALE, "out")).unwrap();
    parts.controller.add_probe(port, ProbeKind::Scope).unwrap();
    parts.controller.commit().unwrap();
    let (left, _) = render(&mut parts, 2 * length, 128, &[]);
    let probed: Vec<f32> = parts.telemetry.scope().flat_map(|c| c.samples().to_vec()).collect();
    for (i, (&out, &signal)) in left.iter().zip(&probed).enumerate() {
        let gain = (i as f32 / length as f32).min(1.0);
        assert_eq!(out, signal * gain, "frame {i}");
    }
}

#[test]
fn off_is_the_raw_output_clipped() {
    let (mut parts, mul) = noise(OutputSafety::Off, 4.0);
    let port = parts.controller.output(mul, output!(level::SCALE, "out")).unwrap();
    parts.controller.add_probe(port, ProbeKind::Scope).unwrap();
    parts.controller.commit().unwrap();
    let (left, _) = render(&mut parts, 4_800, 128, &[]);
    let probed: Vec<f32> = parts.telemetry.scope().flat_map(|c| c.samples().to_vec()).collect();
    let after_fade = samples(FADE_SECONDS, SAMPLE_RATE);
    for i in after_fade..left.len() {
        assert_eq!(left[i], probed[i].clamp(-1.0, 1.0), "frame {i}");
    }
}

#[test]
fn renders_are_bit_identical_in_every_mode() {
    // NFR-SND-02
    for mode in MODES {
        let a = render(&mut noise(mode, 4.0).0, 9_600, 128, &[]);
        let b = render(&mut noise(mode, 4.0).0, 9_600, 128, &[]);
        assert_eq!(a, b, "{mode:?}");
    }
}

#[test]
fn a_mode_change_dips_to_silence_and_comes_back() {
    let length = samples(FADE_SECONDS, SAMPLE_RATE);
    let (mut parts, _) = noise(OutputSafety::LowLatency, 0.5);
    render(&mut parts, 4_800, 128, &[]);
    parts.controller.set_output_safety(OutputSafety::Clean).unwrap();
    let (left, _) = render(&mut parts, 4_800, 128, &[]);
    let silent = left.iter().position(|&x| x == 0.0).unwrap();
    assert!(silent <= length + 1, "dips within the fade ({silent})");
    // The fade-out is a straight line down, so no sample is louder than
    // the signal at that point of the fade.
    for (i, x) in left[..silent].iter().enumerate() {
        assert!(x.abs() <= 0.5 * (1.0 - i as f32 / length as f32) + 0.03, "frame {i}");
    }
    assert!(rms(&left[3_000..]) > 0.1, "and plays again in the new mode");
}

/// A frame that every size in [`BLOCKS`] reaches at a buffer boundary, so a
/// command sent there lands on the same sample at every size.
const ON_EVERY_BOUNDARY: usize = 77 * 512;

/// Renders `frames` frames, asks for a fade-out, and renders `after` more,
/// at every size in [`BLOCKS`]. Checks the sizes agree and returns the left
/// channel after the request, with whether the engine said it was silent.
fn fade_out_all(mode: OutputSafety, value: f32, frames: usize, after: usize) -> (Vec<f32>, bool) {
    let mut results = Vec::new();
    for block in BLOCKS {
        let mut parts = constant(mode, value);
        render(&mut parts, frames, block, &[]);
        assert!(!parts.engine.is_silent(), "not silent before the request");
        parts.controller.fade_out().unwrap();
        let (left, right) = render(&mut parts, after, block, &[]);
        assert_eq!(left, right, "both sides fade together");
        results.push((left, parts.engine.is_silent()));
    }
    for (result, block) in results.iter().zip(BLOCKS) {
        assert_eq!(result, &results[0], "block size {block} matches block size 1");
    }
    results.swap_remove(0)
}

#[test]
fn audio_fades_out_before_the_engine_stops() {
    let length = samples(FADE_SECONDS, SAMPLE_RATE);
    let after = 3 * length;
    for mode in MODES {
        let (faded, silent) = fade_out_all(mode, 0.5, ON_EVERY_BOUNDARY, after);
        assert!(silent, "{mode:?}: the engine reports silence");
        // The same engine without the fade-out.
        let mut plain = constant(mode, 0.5);
        render(&mut plain, ON_EVERY_BOUNDARY, 512, &[]);
        let (plain, _) = render(&mut plain, after, 512, &[]);
        for (i, (&out, &signal)) in faded.iter().zip(&plain).enumerate() {
            // A straight line from 1 to 0 over 10 ms, then 0.
            let gain = length.saturating_sub(i) as f32 / length as f32;
            assert_eq!(out, signal * gain, "{mode:?}, frame {i}");
        }
        assert!(faded[length..].iter().all(|&x| x == 0.0), "{mode:?}: stays silent");
    }
    // In Off the held offset itself falls in a straight line: no thump.
    let (faded, _) = fade_out_all(OutputSafety::Off, 0.5, ON_EVERY_BOUNDARY, after);
    let step = 0.5 / length as f32;
    assert!(faded.windows(2).all(|w| (w[0] - w[1]).abs() <= step + 1e-6));
    assert_eq!(faded[0], 0.5, "it starts where the output was");
}

#[test]
fn a_fade_out_starts_from_the_gain_it_has_reached() {
    let length = samples(FADE_SECONDS, SAMPLE_RATE);
    // Half way up the fade-in. 240 frames at 48 kHz, a whole number of
    // buffers of 1 and of 240 frames.
    let half = length / 2;
    for block in [1, half] {
        let mut parts = constant(OutputSafety::Off, 0.5);
        let (rising, _) = render(&mut parts, half, block, &[]);
        parts.controller.fade_out().unwrap();
        let (falling, _) = render(&mut parts, length, block, &[]);
        let last = rising[half - 1];
        assert!((last - 0.25).abs() < 0.01, "half way up ({last})");
        // It goes on from there, and down, never back to full level. The
        // Constant's own smoothing still moves the signal a little, so allow
        // a little more than one fade step.
        let step = 1.5 * 0.5 / length as f32;
        assert!((falling[0] - last).abs() <= step, "block {block}");
        assert!(falling.windows(2).all(|w| w[1] <= w[0]), "block {block}");
        assert!(falling[half + 1..].iter().all(|&x| x == 0.0), "block {block}");
        assert!(parts.engine.is_silent());
    }

    // During a mode-change dip it keeps going down, and does not come back
    // in the new mode.
    let mut parts = constant(OutputSafety::Off, 0.5);
    render(&mut parts, 4 * length, 128, &[]);
    parts.controller.set_output_safety(OutputSafety::LowLatency).unwrap();
    let (dipping, _) = render(&mut parts, half, half, &[]);
    parts.controller.fade_out().unwrap();
    let (falling, _) = render(&mut parts, 4 * length, 128, &[]);
    assert!(dipping.windows(2).all(|w| w[1] <= w[0]));
    assert!(falling[0] <= dipping[half - 1] + 1.5 * 0.5 / length as f32);
    assert!(falling[half + 1..].iter().all(|&x| x == 0.0), "it does not come back");
}

/// A host restart starts a new ten-millisecond fade at every block size.
#[test]
fn a_restarted_stream_fades_in_again() {
    let length = samples(FADE_SECONDS, SAMPLE_RATE);
    let mut results = Vec::new();
    for block in BLOCKS {
        let mut parts = constant(OutputSafety::Off, 0.5);
        let mut restart = parts.engine.restart_fade_sender();
        render(&mut parts, 4096, block, &[]);
        // Multiple notices before the next buffer coalesce into one fade.
        restart.request();
        restart.request();
        let (left, right) = render(&mut parts, length + 32, block, &[]);
        assert_eq!(left, right);
        for (frame, &sample) in left.iter().enumerate() {
            let gain = frame.min(length) as f32 / length as f32;
            assert_eq!(sample, 0.5 * gain, "frame {frame}, block {block}");
        }
        results.push(left);
    }
    assert!(results.iter().all(|samples| samples == &results[0]));
}

/// A restart request cannot undo an already requested stop.
#[test]
fn a_restart_does_not_cancel_a_stop() {
    let mut parts = constant(OutputSafety::Off, 0.5);
    let mut restart = parts.engine.restart_fade_sender();
    render(&mut parts, 4096, 128, &[]);
    parts.controller.fade_out().unwrap();
    restart.request();
    let (left, right) = render(&mut parts, 1024, 128, &[]);
    assert_eq!(left, right);
    assert!(parts.engine.is_silent());
    assert!(left[480..].iter().all(|&sample| sample == 0.0));
    restart.request();
    let (left, _) = render(&mut parts, 128, 128, &[]);
    assert!(left.iter().all(|&sample| sample == 0.0));
}

/// Restart fades are block invariant with each safety mode enabled.
#[test]
fn a_restarted_stream_fades_with_every_safety_mode() {
    for mode in MODES {
        let mut results = Vec::new();
        for block in BLOCKS {
            let (mut parts, _) = noise(mode, 0.3);
            let mut restart = parts.engine.restart_fade_sender();
            render(&mut parts, 4096, block, &[]);
            restart.request();
            let (left, right) = render(&mut parts, 1024, block, &[]);
            assert_eq!(left[0], 0.0, "{mode:?}, block {block}");
            assert_eq!(left, right);
            assert!(left[600..].iter().any(|sample| sample.abs() > 0.01));
            results.push(left);
        }
        assert!(results.iter().all(|samples| samples == &results[0]), "{mode:?}");
    }
}

/// A restart during a panic completes the reset before resuming sound.
#[test]
fn a_restart_during_panic_starts_after_the_reset() {
    let mut parts = constant(OutputSafety::Off, 0.5);
    let mut restart = parts.engine.restart_fade_sender();
    render(&mut parts, 4096, 128, &[]);
    parts.controller.panic();
    render(&mut parts, 64, 64, &[]);
    restart.request();
    let (left, right) = render(&mut parts, 1024, 128, &[]);
    assert_eq!(left[0], 0.0);
    assert_eq!(left, right);
    assert_eq!(left[1023], 0.5);
}

/// A restart changes only output gain, not the running noise sequence.
#[test]
fn a_restart_keeps_the_running_module_state() {
    let (mut resumed, _) = noise(OutputSafety::Off, 0.3);
    let (mut uninterrupted, _) = noise(OutputSafety::Off, 0.3);
    let mut restart = resumed.engine.restart_fade_sender();
    render(&mut resumed, 4096, 128, &[]);
    render(&mut uninterrupted, 4096, 128, &[]);
    restart.request();
    let (faded, _) = render(&mut resumed, 1024, 77, &[]);
    let (plain, _) = render(&mut uninterrupted, 1024, 77, &[]);
    let length = samples(FADE_SECONDS, SAMPLE_RATE);
    for (frame, (&actual, &source)) in faded.iter().zip(&plain).enumerate() {
        let gain = frame.min(length) as f32 / length as f32;
        assert_eq!(actual, source * gain, "frame {frame}");
    }
}

/// A runaway feedback loop holds at the largest finite value (ADR-0037), so it
/// makes no bad samples. In every mode it must still raise a warning, or it goes
/// quiet with nothing to say why (panels spec, Silenced and clipped output).
#[test]
fn a_runaway_loop_raises_the_clipped_warning() {
    const FRAMES: usize = 48_000;
    for mode in MODES {
        let mut parts = engine(mode, SAMPLE_RATE);
        let c = &mut parts.controller;
        let shift = c.add_module(&level::SCALE).unwrap();
        let scale = c.add_module(&level::SCALE).unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(shift, param!(level::SCALE, "offset"), 1.0).unwrap();
        c.set_range(scale, 0, kudelma_core::ParamRange::new(-10.0, 10.0))
            .unwrap();
        c.set(scale, param!(level::SCALE, "factor"), 10.0).unwrap();
        c.connect_ports(shift, output!(level::SCALE, "out"), scale, input!(level::SCALE, "in"))
            .unwrap();
        c.connect_ports(scale, output!(level::SCALE, "out"), shift, input!(level::SCALE, "in"))
            .unwrap();
        c.connect_ports(scale, output!(level::SCALE, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        render(&mut parts, FRAMES, 128, &[]);
        let stats = parts.controller.stats();
        let (silenced, clipped) = (
            stats.output_silenced.load(Ordering::Relaxed),
            stats.output_clipped.load(Ordering::Relaxed),
        );
        assert_eq!(silenced, 0, "{mode:?}");
        assert!(clipped > 0, "{mode:?}");
        assert!(
            clipped <= 2 * FRAMES as u64,
            "{mode:?}: each sample counts once, {clipped}"
        );
    }
}
