//! Acceptance tests of the Delay (`loom.fx.delay`), through the module API
//! (`docs/design/delay-effect.md`, Acceptance criteria). The loop's parts have
//! their own tests in `loom-dsp` (`echo`).

use loom_core::{TimeSignature, TransportSettings};
use loom_modules::fx::delay::DELAY;
use loom_test::{Harness, Render, Signal};

const RATE: f32 = 48_000.0;

/// Clean, Tape, and Diffuse, by number.
const MODES: [f32; 3] = [0.0, 1.0, 2.0];

/// A one-sample impulse of `size` at frame 0.
fn impulse(size: f32) -> Signal {
    Signal::from_fn(move |frame| if frame == 0 { size } else { 0.0 })
}

/// A Delay with every knob at a plain setting: Clean, no feedback, only the
/// echoes heard, nothing crossed.
fn plain(seconds: f64) -> Harness {
    Harness::new(&DELAY)
        .sample_rate(RATE)
        .seconds(seconds)
        .param("feedback", 0.0)
        .param("mix", 1.0)
        .param("spread", 0.0)
}

/// The same signal on both sides of `in`.
fn both(harness: Harness, left: Signal, right: Signal) -> Harness {
    harness.stereo_input("in", [left, right])
}

/// One side of `out`.
fn side(render: &Render, side: usize) -> &[f32] {
    render.voice_output("out", 0, side)
}

/// The frames of a side that are not 0, with their values.
fn nonzero(signal: &[f32]) -> Vec<(usize, f32)> {
    signal.iter().copied().enumerate().filter(|&(_, x)| x != 0.0).collect()
}

/// Root mean square of a slice.
fn rms(signal: &[f32]) -> f32 {
    (signal.iter().map(|x| x * x).sum::<f32>() / signal.len() as f32).sqrt()
}

/// An impulse at the soft limit's knee comes out once, at exactly the time in
/// samples, with its own value. Every write passes the soft limit (rule 15),
/// so a louder impulse comes out bent.
#[test]
fn an_impulse_comes_out_once_at_the_time() {
    let render = both(plain(0.05), impulse(0.5), impulse(0.5))
        .param("time", 0.01)
        .render();
    for s in 0..2 {
        assert_eq!(nonzero(side(&render, s)), vec![(480, 0.5)], "side {s}");
    }
}

/// With feedback 50%, each repeat is exactly half the last, below the knee.
#[test]
fn each_repeat_is_exactly_half_the_last() {
    let render = both(plain(0.1), impulse(0.4), impulse(0.4))
        .param("time", 0.01)
        .param("feedback", 50.0)
        .render();
    let left = side(&render, 0);
    let repeats: Vec<(usize, f32)> = nonzero(left);
    assert_eq!(repeats.len(), 9, "{repeats:?}");
    for (k, &(frame, value)) in repeats.iter().enumerate() {
        assert_eq!(frame, 480 * (k + 1));
        assert_eq!(value, 0.4 * 0.5f32.powi(k as i32), "repeat {k}");
    }
}

/// At 100% feedback, Clean holds a burst below the knee for a minute, and
/// Diffuse holds a quiet one, within 0.1 dB.
#[test]
fn feedback_at_100_percent_holds_below_the_knee() {
    // Clean: a burst at -7 dBFS, 10 ms long, every repeat an exact copy.
    let burst = |level: f32| {
        Signal::from_fn(move |frame| {
            if frame < 480 {
                level * (frame as f32 * 0.3).sin()
            } else {
                0.0
            }
        })
    };
    for (mode, level) in [(0.0, 10f32.powf(-7.0 / 20.0)), (2.0, 10f32.powf(-40.0 / 20.0))] {
        let render = both(plain(61.0), burst(level), burst(level))
            .param("mode", mode)
            .param("time", 0.5)
            .param("feedback", 100.0)
            .param("tone", 0.0)
            .render();
        let left = side(&render, 0);
        // Diffuse's all-passes delay each frequency by its own amount, so the
        // energy moves across the edges of one period from pass to pass. Over
        // 20 periods that evens out, and what is left is the loop's loss.
        let window = 20 * 24_000;
        let first = rms(&left[24_000..24_000 + window]);
        let last = rms(&left[left.len() - window..]);
        let drift = 20.0 * (last / first).log10();
        assert!(drift.abs() < 0.1, "mode {mode}: {drift} dB after a minute");
        assert!(left.iter().all(|x| x.abs() <= 0.5), "mode {mode}: above the knee");
    }
}

/// Full-scale noise at 100% feedback for a minute, at +24 dB: every output
/// sample is finite and within rule 17's bound.
#[test]
fn the_output_is_bounded_at_full_feedback() {
    let noise = |seed: u32| {
        Signal::from_fn(move |frame| {
            let mut x = (frame as u32).wrapping_mul(0x9E37_79B9) ^ seed;
            x ^= x >> 15;
            x = x.wrapping_mul(0x85EB_CA6B);
            x ^= x >> 13;
            (x as f32 / u32::MAX as f32) * 2.0 - 1.0
        })
    };
    let gain = 10f32.powf(24.0 / 20.0);
    let theta = 0.3 * core::f32::consts::FRAC_PI_2;
    for mode in MODES {
        // Clean and Diffuse settle on whole samples; Tape reads between them.
        let wet = if mode == 1.0 { 1.25 } else { 1.0 };
        let render = both(plain(60.0), noise(1), noise(2))
            .param("mode", mode)
            .param("feedback", 100.0)
            .param("mix", 0.3)
            .param("output", 24.0)
            .param("spread", 50.0)
            .render();
        for s in 0..2 {
            for &y in side(&render, s) {
                assert!(y.is_finite());
                assert!(
                    y.abs() <= gain * (theta.cos() + wet * theta.sin()) * 1.0001,
                    "mode {mode}: {y}"
                );
            }
        }
    }
}

/// Below 100% feedback, a tail falls 60 dB within the time feedback alone
/// predicts, plus 1 s, in every mode.
#[test]
fn a_tail_falls_as_feedback_predicts() {
    let (time, feedback) = (0.1_f64, 0.7_f64);
    // Repeats until the level is 60 dB down, each `time` apart.
    let predicted = time * (0.001_f64.ln() / feedback.ln()).ceil();
    let burst = || {
        Signal::from_fn(|frame| {
            if frame < 480 {
                0.4 * (frame as f32 * 0.2).sin()
            } else {
                0.0
            }
        })
    };
    for mode in MODES {
        let render = both(plain(predicted + 2.0), burst(), burst())
            .param("mode", mode)
            .param("time", time as f32)
            .param("feedback", 70.0)
            .render();
        let left = side(&render, 0);
        let start = ((predicted + 1.0) * f64::from(RATE)) as usize;
        let peak = left[..4_800 + 480].iter().fold(0.0f32, |top, x| top.max(x.abs()));
        let tail = left[start..].iter().fold(0.0f32, |top, x| top.max(x.abs()));
        assert!(tail <= peak * 0.001, "mode {mode}: tail {tail} against {peak}");
    }
}

/// A target 1 sample or more away starts a 30 ms raised-cosine crossfade:
/// with a sine in the buffer, no output step passes the sine's own largest
/// step plus `2A sin(π / 2N)`, at 44.1 and 48 kHz.
#[test]
fn a_fade_never_clicks() {
    for rate in [44_100.0_f32, 48_000.0] {
        let amplitude = 0.4f32;
        let step = 2.0 * core::f32::consts::PI * 220.0 / rate;
        let sine = move || Signal::from_fn(move |frame| amplitude * (frame as f32 * step).sin());
        let render = both(
            Harness::new(&DELAY)
                .sample_rate(rate)
                .seconds(1.0)
                .param("feedback", 0.0)
                .param("mix", 1.0),
            sine(),
            sine(),
        )
        .param("time", 0.1)
        .param_at(0.5, "time", 0.2337)
        .render();
        let left = side(&render, 0);
        let n = (0.030 * f64::from(rate)).round() as f32;
        let largest = amplitude * 2.0 * (step / 2.0).sin();
        let bound = largest + 2.0 * amplitude * (core::f32::consts::PI / (2.0 * n)).sin();
        let from = (0.11 * f64::from(rate)) as usize;
        let worst = left[from..]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(worst <= bound * 1.0001, "{rate}: step {worst} against {bound}");
    }
}

/// Spread 100%: an impulse on the left echoes left, right, left, right, each
/// on one side only and each positive. Spread 50%: from the second repeat on,
/// the two sides are the same.
#[test]
fn spread_bounces_and_centres() {
    let render = both(plain(0.06), impulse(0.4), Signal::constant(0.0))
        .param("time", 0.01)
        .param("feedback", 50.0)
        .param("spread", 100.0)
        .render();
    let (left, right) = (side(&render, 0), side(&render, 1));
    for k in 1..=4 {
        let frame = 480 * k;
        let (on, off) = if k % 2 == 1 { (left, right) } else { (right, left) };
        assert!(on[frame] > 0.0, "repeat {k}");
        assert_eq!(off[frame], 0.0, "repeat {k}");
    }
    assert_eq!(nonzero(left).len() + nonzero(right).len(), 5);

    let render = both(plain(0.06), impulse(0.4), Signal::constant(0.0))
        .param("time", 0.01)
        .param("feedback", 50.0)
        .param("spread", 50.0)
        .render();
    let (left, right) = (side(&render, 0), side(&render, 1));
    assert!(left[480] > 0.0 && right[480] == 0.0);
    for k in 2..=5 {
        assert_eq!(left[480 * k], right[480 * k], "repeat {k}");
        assert!(left[480 * k] > 0.0);
    }
}

/// The mix is equal power: uncorrelated dry and wet at equal power keep
/// their power at 50%, within 0.1 dB.
#[test]
fn the_mix_is_equal_power() {
    // A long delay of noise is uncorrelated with the noise now.
    let noise = || {
        Signal::from_fn(|frame| {
            let mut x = (frame as u32).wrapping_mul(0x9E37_79B9);
            x ^= x >> 16;
            x = x.wrapping_mul(0x7FEB_352D);
            x ^= x >> 15;
            ((x as f32 / u32::MAX as f32) * 2.0 - 1.0) * 0.3
        })
    };
    let power = |mix: f32| {
        let render = both(plain(2.0), noise(), noise())
            .param("time", 0.5)
            .param("mix", mix)
            .render();
        let left = side(&render, 0);
        rms(&left[48_000..]).powi(2)
    };
    let (dry, half, wet) = (power(0.0), power(0.5), power(1.0));
    for (name, other) in [("dry", dry), ("wet", wet)] {
        let db = 10.0 * (half / other).log10();
        assert!(db.abs() < 0.1, "{name}: {db} dB");
    }
}

/// A mono input gives equal sides at Spread 0 in Clean.
#[test]
fn a_mono_input_gives_equal_sides() {
    // A mono cable reaches both sides of a Stereo input as the same signal.
    let mono = || Signal::from_fn(|frame| (frame as f32 * 0.01).sin() * 0.3);
    let render = Harness::new(&DELAY)
        .sample_rate(RATE)
        .seconds(0.3)
        .stereo_input("in", [mono(), mono()])
        .param("feedback", 60.0)
        .render();
    assert_eq!(side(&render, 0), side(&render, 1));
}

/// In Notes, the time is the note at the tempo, and a time past 8 s is held:
/// at 120 BPM a dotted eighth is 0.375 s.
#[test]
fn notes_follow_the_tempo() {
    let at = |tempo: f64| TransportSettings {
        tempo,
        time_signature: TimeSignature::FOUR_FOUR,
        running: false,
    };
    let render = both(plain(0.5), impulse(0.5), impulse(0.5))
        .param("time_mode", 1.0)
        .transport(at(120.0))
        .render();
    assert_eq!(nonzero(side(&render, 0)), vec![(18_000, 0.5)]);
}

/// Every mode gives the same output at block sizes 1, 77, and 512, while
/// knobs move.
#[test]
fn every_mode_is_block_size_invariant() {
    for mode in MODES {
        let burst = Signal::from_fn(|frame| {
            if frame % 7_000 < 600 {
                (frame as f32 * 0.05).sin() * 0.6
            } else {
                0.0
            }
        });
        Harness::new(&DELAY)
            .sample_rate(RATE)
            .seconds(1.0)
            .input("in", burst)
            .param("mode", mode)
            .param("time", 0.08)
            .param("feedback", 80.0)
            .param("spread", 40.0)
            .param_at(0.3, "time", 0.051)
            .param_at(0.4, "tone", -0.5)
            .param_at(0.6, "change", 1.0)
            .param_at(0.7, "time", 0.13)
            .check_block_sizes();
    }
}

/// A mode change while echoes play keeps them, and adds no step larger than
/// the signal's own.
#[test]
fn a_mode_change_keeps_the_echoes() {
    // A burst with a raised-cosine envelope, so it has no step of its own.
    let sine = || {
        Signal::from_fn(|frame| {
            if frame < 4_800 {
                let envelope = 0.5 - 0.5 * (frame as f32 * core::f32::consts::TAU / 4_800.0).cos();
                (frame as f32 * 0.03).sin() * 0.3 * envelope
            } else {
                0.0
            }
        })
    };
    for (from, to) in [(0.0, 1.0), (1.0, 2.0), (2.0, 0.0), (0.0, 2.0)] {
        let render = Harness::new(&DELAY)
            .sample_rate(RATE)
            .seconds(1.0)
            .input("in", sine())
            .param("mode", from)
            .param("time", 0.1)
            .param("feedback", 70.0)
            .param("mix", 1.0)
            .param_at(0.35, "mode", to)
            .render();
        let left = side(&render, 0);
        let worst = left.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        assert!(worst < 0.05, "{from} to {to}: step {worst}");
        let after = rms(&left[(0.4 * f64::from(RATE)) as usize..(0.5 * f64::from(RATE)) as usize]);
        assert!(after > 0.01, "{from} to {to}: echoes lost");
    }
}

/// The module resets, copies its state, and recovers from bad samples.
#[test]
fn reset_copy_and_recovery() {
    let harness = Harness::new(&DELAY)
        .sample_rate(RATE)
        .seconds(0.5)
        .input("in", Signal::from_fn(|frame| (frame as f32 * 0.02).sin() * 0.5))
        .param("mode", 1.0)
        .param("feedback", 70.0)
        .param("time", 0.05);
    harness.check_reset();
    harness.check_copy_state_repeatable(9_000);
    harness.check_non_finite_recovery();
}
