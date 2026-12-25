//! Acceptance tests of the Delay (`core.fx.delay`), through the module API
//! (`docs/design/delay-effect.md`, Acceptance criteria). The loop's parts have
//! their own tests in `kudelma-dsp` (`echo`).

use crate::common::{Note, load_raw, render};
use kudelma_core::safety::DC_CUTOFF_HZ;
use kudelma_core::{TimeSignature, TransportSettings, input, output, param};
use kudelma_dsp::echo::{KNEE, soft_limit};
use kudelma_dsp::filter::dc_blocker::DcBlocker;
use kudelma_dsp::filter::svf::{self, Response};
use kudelma_modules::fx::delay::DELAY;
use kudelma_modules::{fx, io, level};
use kudelma_test::{Harness, Render, Signal};

const RATE: f32 = 48_000.0;

/// Clean, Tape, Diffuse, Analog, Reverse, and Shimmer, by number.
const MODES: [f32; 6] = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
/// Reverse, by number.
const REVERSE: f32 = 4.0;
/// Shimmer, by number.
const SHIMMER: f32 = 5.0;
/// Shimmer's intervals by number, with their ratios (rule 23).
const INTERVALS: [(f32, f64); 3] = [(0.0, 2.0), (1.0, 1.5), (2.0, 0.5)];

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
        .param(param!(DELAY, "feedback"), 0.0)
        .param(param!(DELAY, "mix"), 1.0)
        .param(param!(DELAY, "spread"), 0.0)
}

/// The same signal on both sides of `in`.
fn both(harness: Harness, left: Signal, right: Signal) -> Harness {
    harness.stereo_input(input!(DELAY, "in"), [left, right])
}

/// One side of `out`.
fn side(render: &Render, side: usize) -> &[f32] {
    render.voice_output(output!(DELAY, "out"), 0, side)
}

/// What the loop takes in for `input`: the signal with its offset removed
/// (rule 14). An exact copy is a copy of this.
fn blocked(input: &[f32]) -> Vec<f32> {
    let mut blocker = DcBlocker::new(DC_CUTOFF_HZ, RATE);
    input.iter().map(|&x| blocker.tick(x)).collect()
}

/// A one-sample impulse of `size` at frame 0, and its blocked form, over
/// `frames`.
fn blocked_impulse(size: f32, frames: usize) -> Vec<f32> {
    let mut input = vec![0.0; frames];
    input[0] = size;
    blocked(&input)
}

/// The frame of the largest sample in a range, and that sample.
fn loudest(signal: &[f32], from: usize, to: usize) -> (usize, f32) {
    (from..to).fold((from, 0.0f32), |(at, top), n| {
        if signal[n].abs() > top.abs() {
            (n, signal[n])
        } else {
            (at, top)
        }
    })
}

/// Root mean square of a slice.
fn rms(signal: &[f32]) -> f32 {
    (signal.iter().map(|x| x * x).sum::<f32>() / signal.len() as f32).sqrt()
}

/// An impulse at the soft limit's knee, 1, comes out at exactly the time in
/// samples, as the loop took it in: the blocked impulse, whose first sample
/// is 1 less 0.07%, delayed, with nothing before it. Every write passes the soft limit (rule 15), so a louder
/// impulse comes out bent, as `soft_limit` bends it.
#[test]
fn an_impulse_comes_out_once_at_the_time() {
    let frames = (0.05 * f64::from(RATE)) as usize;
    for size in [1.0_f32, 1.5] {
        let render = both(plain(0.05), impulse(size), impulse(size))
            .param(param!(DELAY, "time"), 0.01)
            .render();
        let input = blocked_impulse(size, frames);
        for s in 0..2 {
            let out = side(&render, s);
            assert!(out[..480].iter().all(|&x| x == 0.0), "side {s}: early");
            for n in 0..frames - 480 {
                assert_eq!(
                    out[480 + n],
                    soft_limit(input[n]),
                    "{size}, side {s}, frame {}",
                    480 + n
                );
            }
        }
    }
}

/// With feedback 50%, each pass is exactly half the last plus the input,
/// below the knee: `out[n + T] = input[n] + out[n] / 2`.
#[test]
fn each_repeat_is_exactly_half_the_last() {
    let frames = (0.1 * f64::from(RATE)) as usize;
    let render = both(plain(0.1), impulse(0.4), impulse(0.4))
        .param(param!(DELAY, "time"), 0.01)
        .param(param!(DELAY, "feedback"), 0.5)
        .render();
    let left = side(&render, 0);
    let input = blocked_impulse(0.4, frames);
    assert!(left[..480].iter().all(|&x| x == 0.0));
    for n in 0..frames - 480 {
        assert_eq!(left[n + 480], input[n] + 0.5 * left[n], "frame {}", n + 480);
    }
    for k in 1..=8 {
        assert!(
            (left[480 * k] - 0.4 * 0.5f32.powi(k as i32 - 1)).abs() < 1e-3,
            "repeat {k}"
        );
    }
}

/// At 100% feedback, Clean holds a burst below 0 dBFS for a minute, and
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
            .param(param!(DELAY, "mode"), mode)
            .param(param!(DELAY, "time"), 0.5)
            .param(param!(DELAY, "feedback"), 1.0)
            .param(param!(DELAY, "tone"), 0.0)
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
        assert!(left.iter().all(|x| x.abs() <= KNEE), "mode {mode}: above the knee");
    }
}

/// Full-scale noise at 100% feedback for a minute, at +12 dB, in `mode`
/// and, for Shimmer, at `interval`: every output sample is finite and
/// within rule 17's bound.
fn bounded_at_full_feedback(mode: f32, interval: f32) {
    let noise = |seed: u32| {
        Signal::from_fn(move |frame| {
            let mut x = (frame as u32).wrapping_mul(0x9E37_79B9) ^ seed;
            x ^= x >> 15;
            x = x.wrapping_mul(0x85EB_CA6B);
            x ^= x >> 13;
            (x as f32 / u32::MAX as f32) * 2.0 - 1.0
        })
    };
    let gain = 10f32.powf(12.0 / 20.0);
    let theta = 0.3 * core::f32::consts::FRAC_PI_2;
    // Every buffer sample is at most 2, and 4 taps' levels sum to 2.5.
    // Clean and Diffuse settle on whole samples; Tape and Analog read
    // between them as they wobble, up to 1.25 times. Reverse's two heads
    // sum to 1 on whole samples, one tap. Shimmer's main head reads whole
    // samples, its low-pass raises a peak by at most its L1 norm, 2.00
    // before Octave up and 2.16 before Fifth up, and its shifter's 4-point
    // reads by at most 1.25 (rule 17).
    let wet = match (mode as u32, interval as u32) {
        (1 | 3, _) => 6.25,
        (4, _) | (5, 2) => 2.5,
        (5, 0) => 5.0,
        (5, _) => 5.4,
        _ => 5.0,
    };
    let render = both(plain(60.0), noise(1), noise(2))
        .param(param!(DELAY, "mode"), mode)
        .param(param!(DELAY, "interval"), interval)
        .param(param!(DELAY, "taps"), 4.0)
        .param(param!(DELAY, "feedback"), 1.0)
        .param(param!(DELAY, "mix"), 0.3)
        .param(param!(DELAY, "output"), 3.981072)
        .param(param!(DELAY, "spread"), 0.5)
        .render();
    for s in 0..2 {
        for &y in side(&render, s) {
            assert!(y.is_finite());
            assert!(
                y.abs() <= gain * (theta.cos() + wet * theta.sin()) * 1.0001,
                "mode {mode}, interval {interval}: {y}"
            );
        }
    }
}

/// [`bounded_at_full_feedback`] in every mode and every interval, one test
/// each, so the test runner spreads the minute-long renders over its cores.
mod the_output_is_bounded_at_full_feedback {
    use super::*;

    const _: () = assert!(MODES.len() == 6 && INTERVALS.len() == 3, "one test per case");

    /// Clean.
    #[test]
    fn clean() {
        bounded_at_full_feedback(MODES[0], 0.0);
    }

    /// Tape.
    #[test]
    fn tape() {
        bounded_at_full_feedback(MODES[1], 0.0);
    }

    /// Diffuse.
    #[test]
    fn diffuse() {
        bounded_at_full_feedback(MODES[2], 0.0);
    }

    /// Analog.
    #[test]
    fn analog() {
        bounded_at_full_feedback(MODES[3], 0.0);
    }

    /// Reverse.
    #[test]
    fn reverse() {
        bounded_at_full_feedback(REVERSE, 0.0);
    }

    /// Shimmer, octave up.
    #[test]
    fn shimmer_octave_up() {
        bounded_at_full_feedback(SHIMMER, INTERVALS[0].0);
    }

    /// Shimmer, fifth up.
    #[test]
    fn shimmer_fifth_up() {
        bounded_at_full_feedback(SHIMMER, INTERVALS[1].0);
    }

    /// Shimmer, octave down.
    #[test]
    fn shimmer_octave_down() {
        bounded_at_full_feedback(SHIMMER, INTERVALS[2].0);
    }
}

/// Below 100% feedback, a tail falls 60 dB within the time feedback alone
/// predicts, plus 1 s, in every mode.
#[test]
fn a_tail_falls_as_feedback_predicts() {
    // A time long against Diffuse's smearing, so each echo stays near its place.
    let (time, feedback) = (0.5_f64, 0.7_f64);
    // Repeats until the level is 60 dB down, each `time` apart.
    let predicted = time * (0.001_f64.ln() / feedback.ln()).ceil();
    // A burst of 10 ms. Analog's loop low-pass sits at its 1.5 kHz hold at
    // this time, so its burst is at about 300 Hz, well under the cutoff,
    // where the loop's loss is small; the others' at 1.53 kHz.
    let burst = |step: f32| {
        Signal::from_fn(move |frame| {
            if frame < 480 {
                0.4 * (frame as f32 * step).sin()
            } else {
                0.0
            }
        })
    };
    for mode in MODES {
        let step = if mode as u32 == 3 { 0.04 } else { 0.2 };
        let render = both(plain(predicted + 2.0), burst(step), burst(step))
            .param(param!(DELAY, "mode"), mode)
            .param(param!(DELAY, "time"), time as f32)
            .param(param!(DELAY, "feedback"), 0.7)
            .render();
        let left = side(&render, 0);
        let start = ((predicted + 1.0) * f64::from(RATE)) as usize;
        let first = (time * f64::from(RATE)) as usize;
        let peak = left[..first + 480].iter().fold(0.0f32, |top, x| top.max(x.abs()));
        let tail = left[start..].iter().fold(0.0f32, |top, x| top.max(x.abs()));
        assert!(tail <= peak * 0.001, "mode {mode}: tail {tail} against {peak}");
        // Reverse's echoes are windowed pieces played backward, and
        // Shimmer's are moved in pitch, not copies at fixed levels, so only
        // the fall applies.
        if mode == REVERSE || mode == SHIMMER {
            continue;
        }
        // Nor faster: the energy from the third echo on is 0.7⁴ of the energy
        // from the first on, two passes less. Each sum starts half a time
        // before its echo and runs to the end, so Diffuse's smearing does not
        // move energy out of it. Tape's saturation and loss take some more:
        // about 25% for this burst.
        let from = |k: usize| {
            let start = ((k as f64 - 0.5) * time * f64::from(RATE)) as usize;
            left[start..].iter().map(|x| x * x).sum::<f32>()
        };
        let share = from(3) / from(1);
        let wanted = 0.7_f32.powi(4);
        // Analog's filters and roughness take a little at 300 Hz.
        let least = match mode as u32 {
            1 => 0.65,
            3 => 0.85,
            _ => 0.95,
        };
        assert!(
            (least * wanted..=1.1 * wanted).contains(&share),
            "mode {mode}: third echo {share}"
        );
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
                .param(param!(DELAY, "feedback"), 0.0)
                .param(param!(DELAY, "mix"), 1.0),
            sine(),
            sine(),
        )
        .param(param!(DELAY, "time"), 0.1)
        .param_at(0.5, param!(DELAY, "time"), 0.2337)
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

        // After the fade the head rests on the new time, to the sample.
        let click = (0.6 * f64::from(rate)) as usize;
        let render = both(
            Harness::new(&DELAY)
                .sample_rate(rate)
                .seconds(1.0)
                .param(param!(DELAY, "feedback"), 0.0)
                .param(param!(DELAY, "mix"), 1.0),
            Signal::from_fn(move |frame| if frame == click { 1.0 } else { 0.0 }),
            Signal::from_fn(move |frame| if frame == click { 1.0 } else { 0.0 }),
        )
        .param(param!(DELAY, "time"), 0.1)
        .param_at(0.5, param!(DELAY, "time"), 0.2337)
        .render();
        let landed = click + (0.2337 * f64::from(rate)).round() as usize;
        let first = DcBlocker::new(DC_CUTOFF_HZ, rate).tick(1.0);
        assert_eq!(side(&render, 0)[landed], first, "{rate}");
    }
}

/// Spread 100%: an impulse on the left echoes left, right, left, right, each
/// on one side only and each positive. Spread 50%: from the second repeat on,
/// the two sides are the same.
#[test]
fn spread_bounces_and_centres() {
    let render = both(plain(0.06), impulse(0.4), Signal::constant(0.0))
        .param(param!(DELAY, "time"), 0.01)
        .param(param!(DELAY, "feedback"), 0.5)
        .param(param!(DELAY, "spread"), 1.0)
        .render();
    let (left, right) = (side(&render, 0), side(&render, 1));
    for k in 1..=4 {
        let frame = 480 * k;
        let (on, off) = if k % 2 == 1 { (left, right) } else { (right, left) };
        assert!(on[frame] > 0.0, "repeat {k}");
        // Only the blocked input's small tail reaches the other side.
        assert!(off[frame].abs() < 1e-3, "repeat {k}");
    }

    let render = both(plain(0.06), impulse(0.4), Signal::constant(0.0))
        .param(param!(DELAY, "time"), 0.01)
        .param(param!(DELAY, "feedback"), 0.5)
        .param(param!(DELAY, "spread"), 0.5)
        .render();
    let (left, right) = (side(&render, 0), side(&render, 1));
    assert!(left[480] > 0.0 && right[480] == 0.0);
    for k in 2..=5 {
        // The same on both sides, but for the blocked input's small tail,
        // which enters the left side only.
        assert!((left[480 * k] - right[480 * k]).abs() < 1e-3, "repeat {k}");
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
            .param(param!(DELAY, "time"), 0.5)
            .param(param!(DELAY, "mix"), mix)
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

/// A mono cable into `in` reads on both sides, so both sides of `out` are
/// equal at Spread 0 in Clean. Through a Controller, so the engine feeds
/// the Stereo port a mono cable as a patch does.
#[test]
fn a_mono_input_gives_equal_sides() {
    let mut parts = load_raw("sine.ron");
    let c = &mut parts.controller;
    let find = |c: &kudelma_core::Controller, id: &str| {
        c.graph()
            .nodes()
            .find(|(_, node)| node.descriptor.id == id)
            .map(|(id, _)| id)
            .expect("sine.ron has it")
    };
    let (voice, out) = (find(c, level::AMP.id), find(c, io::AUDIO_OUT.id));
    let delay = c.add_module(&fx::delay::DELAY).unwrap();
    c.connect_ports(voice, output!(level::AMP, "out"), delay, input!(DELAY, "in"))
        .unwrap();
    c.connect_ports(delay, output!(DELAY, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.set(delay, param!(fx::delay::DELAY, "feedback"), 0.6).unwrap();
    c.commit().unwrap();
    let note = Note {
        note: 60,
        on: 0,
        off: 9_600,
    };
    let (left, right) = render(&mut parts, 48_000, 256, &[note]);
    assert!(rms(&left[24_000..]) > 1e-3, "the echoes play");
    assert_eq!(left, right);
}

/// Tone is a filter in the loop: at -1 a low-pass at 1 kHz and at +1 a
/// high-pass at 1 kHz, each one pass of the Svf's response (rule 18).
#[test]
fn tone_filters_each_pass() {
    for (tone, response) in [(-1.0_f32, Response::Low), (1.0, Response::High)] {
        for hz in [250.0_f32, 1_000.0, 4_000.0] {
            let step = core::f32::consts::TAU * hz / RATE;
            let sine = move || Signal::from_fn(move |frame| 0.1 * (frame as f32 * step).sin());
            let render = both(plain(1.0), sine(), sine())
                .param(param!(DELAY, "time"), 0.1)
                .param(param!(DELAY, "tone"), tone)
                .render();
            let wanted = svf::magnitude_db(response, 1_000.0, core::f32::consts::SQRT_2, hz, RATE);
            let got = 20.0 * (rms(&side(&render, 0)[24_000..]) / (0.1 / core::f32::consts::SQRT_2)).log10();
            assert!(
                (got - wanted).abs() < 0.1,
                "tone {tone} at {hz} Hz: {got} dB, the filter {wanted} dB"
            );
        }
    }
}

/// Tape's loss per pass, the saturation's two-sample average with it, is
/// 6 dB down at 6 kHz, as rule 20's low-pass at Q 0.5 alone is, at 44.1
/// and 48 kHz: the filter's Q makes up for the average.
#[test]
fn tapes_loss_with_its_average_is_6_db_down_at_6_khz() {
    for rate in [44_100.0_f32, 48_000.0] {
        let step = core::f32::consts::TAU * 6_000.0 / rate;
        let sine = move || Signal::from_fn(move |frame| 0.01 * (frame as f32 * step).sin());
        let render = both(plain(1.0).sample_rate(rate), sine(), sine())
            .param(param!(DELAY, "mode"), 1.0)
            .param(param!(DELAY, "wobble"), 0.0)
            .param(param!(DELAY, "time"), 0.1)
            .render();
        let settled = (0.5 * rate) as usize;
        let got = 20.0 * (rms(&side(&render, 0)[settled..]) / (0.01 / core::f32::consts::SQRT_2)).log10();
        assert!((got + 6.02).abs() < 0.1, "at {rate} Hz: {got} dB");
    }
}

/// At 8 kHz the loss's cutoff is held at 0.45 f_s and its damping at
/// `sqrt(2)`, so one pass of Tape has no peak: from 200 Hz up, each level is
/// at most the one below it, and none is above 0 dB (rule 20). With the full
/// make-up the Q was 3.2, and 3.6 kHz came out 2.2 dB above 3.24 kHz.
#[test]
fn tapes_loss_has_no_peak_at_8_khz() {
    let rate = 8_000.0_f32;
    let level = |hz: f32| {
        let step = core::f32::consts::TAU * hz / rate;
        let sine = move || Signal::from_fn(move |frame| 0.01 * (frame as f32 * step).sin());
        let render = both(plain(2.0).sample_rate(rate), sine(), sine())
            .param(param!(DELAY, "mode"), 1.0)
            .param(param!(DELAY, "wobble"), 0.0)
            .param(param!(DELAY, "time"), 0.1)
            .render();
        let settled = (0.5 * rate) as usize;
        20.0 * (rms(&side(&render, 0)[settled..]) / (0.01 / core::f32::consts::SQRT_2)).log10()
    };
    let mut last = f32::INFINITY;
    for hz in [
        200.0,
        500.0,
        1_000.0,
        2_000.0,
        2_500.0,
        3_000.0,
        3_240.0,
        3_400.0,
        3_600.0,
        3_800.0,
    ] {
        let got = level(hz);
        assert!(got < 0.01, "{hz} Hz: {got} dB");
        assert!(got < last + 0.02, "{hz} Hz: {got} dB, above the {last} dB below it");
        last = got;
    }
}

/// At 0% diffusion, Diffuse's first echo is one impulse at exactly the
/// time. At 100% it is smeared: no one sample holds much of its energy.
#[test]
fn diffuse_smears_its_echoes() {
    let frames = (0.2 * f64::from(RATE)) as usize;
    let echo = |diffusion: f32| {
        let render = both(plain(0.2), impulse(1.0), impulse(1.0))
            .param(param!(DELAY, "mode"), 2.0)
            .param(param!(DELAY, "time"), 0.05)
            .param(param!(DELAY, "diffusion"), diffusion)
            .render();
        side(&render, 0).to_vec()
    };
    let clear = echo(0.0);
    let input = blocked_impulse(1.0, frames);
    assert!(clear[..2_400].iter().all(|&x| x == 0.0));
    for n in 0..frames - 2_400 {
        assert_eq!(clear[2_400 + n], input[n], "frame {}", 2_400 + n);
    }
    let smeared = echo(1.0);
    let energy: f32 = smeared.iter().map(|x| x * x).sum();
    let (_, top) = loudest(&smeared, 0, frames);
    assert!(
        top * top < 0.1 * energy,
        "the largest sample holds {} of the energy",
        top * top / energy
    );
}

/// A narrow pulse has a large offset. The loop takes its input with the
/// offset removed, so at 90% feedback for 10 s the offset cannot climb to
/// the knee (rule 14). Without that, this pulse climbs to about 1.4.
#[test]
fn an_offset_cannot_climb_in_the_loop() {
    let pulse = || {
        Signal::from_fn(|frame| {
            let phase = (frame as f64 * 110.0 / f64::from(RATE)).fract();
            if phase < 0.1 { 0.15 } else { -0.15 }
        })
    };
    let render = both(plain(10.0), pulse(), pulse())
        .param(param!(DELAY, "time"), 0.1037)
        .param(param!(DELAY, "feedback"), 0.9)
        .render();
    let (_, top) = loudest(side(&render, 0), 0, 480_000);
    assert!(top.abs() < 0.6 * KNEE, "the loop reached {top}");
}

/// A glide follows the mode's time constant: 100 ms in Clean with Glide,
/// 250 ms in Tape (rule 10). A click written as the time moves comes back
/// where the one-pole glide puts the head.
#[test]
fn each_mode_glides_at_its_own_pace() {
    let change = 24_000usize;
    let (from, to) = (0.1_f64, 0.12_f64);
    for (mode, seconds) in [(0.0_f32, 0.1_f64), (1.0, 0.25), (3.0, 0.1)] {
        let click = || Signal::from_fn(move |frame| if frame == change { 0.5 } else { 0.0 });
        let render = both(plain(1.0), click(), click())
            .param(param!(DELAY, "mode"), mode)
            .param(param!(DELAY, "change"), 1.0)
            .param(param!(DELAY, "wobble"), 0.0)
            .param(param!(DELAY, "time"), from as f32)
            .param_at(0.5, param!(DELAY, "time"), to as f32)
            .render();
        let (heard, _) = loudest(side(&render, 0), change + 4_000, change + 7_000);
        // Where the head is k frames after the change, and the frame where it
        // reads the click back.
        let (d0, d1) = (from * f64::from(RATE), to * f64::from(RATE));
        let delay = |k: f64| d1 + (d0 - d1) * (-k / (seconds * f64::from(RATE))).exp();
        let expected = (0..8_000).map(|k| k as f64).find(|&k| k >= delay(k)).unwrap();
        let off = heard as f64 - (change as f64 + expected);
        assert!(off.abs() <= 3.0, "mode {mode}: heard {off} frames from the glide");
    }
}

/// A glide moves the head at most half a sample per sample, so even a jump
/// of 8 s never reads backward: an echo of a steady tone keeps its pitch
/// between 0.5 and 1.5 times, and the head arrives (rule 10).
#[test]
fn a_long_glide_never_runs_backward() {
    let hz = 200.0_f32;
    let step = core::f32::consts::TAU * hz / RATE;
    let sine = move || Signal::from_fn(move |frame| 0.3 * (frame as f32 * step).sin());
    let render = both(plain(24.0), sine(), sine())
        .param(param!(DELAY, "change"), 1.0)
        .param(param!(DELAY, "time"), 0.375)
        .param_at(1.0, param!(DELAY, "time"), 8.0)
        .render();
    let left = side(&render, 0);
    // Rising zero crossings give the pitch, period by period.
    let crossings: Vec<usize> = (48_000..left.len() - 1)
        .filter(|&n| left[n] <= 0.0 && left[n + 1] > 0.0)
        .collect();
    for pair in crossings.windows(2) {
        let pitch = RATE / (pair[1] - pair[0]) as f32 / hz;
        assert!((0.45..=1.55).contains(&pitch), "pitch {pitch} at frame {}", pair[0]);
    }
}

/// In Notes, the time is the note at the tempo, and a time past 16 s is held:
/// at 120 BPM a dotted eighth is 0.375 s.
#[test]
fn notes_follow_the_tempo() {
    let at = |tempo: f64| TransportSettings {
        tempo,
        time_signature: TimeSignature::FOUR_FOUR,
        running: false,
    };
    let render = both(plain(0.5), impulse(1.0), impulse(1.0))
        .param(param!(DELAY, "time_mode"), 1.0)
        .transport(at(120.0))
        .render();
    let left = side(&render, 0);
    assert!(left[..18_000].iter().all(|&x| x == 0.0));
    assert_eq!(left[18_000], blocked_impulse(1.0, 1)[0]);
}

/// Four bars at 60 BPM, and four dotted bars at 90, come back exactly 16 s
/// later, to the sample and bit for bit, with nothing before them, and the
/// render is the same at block sizes 1, 77, and 512 (rules 5 and 6).
#[test]
fn a_four_bar_echo_comes_back_after_16_seconds() {
    // The index of a note name in the Notes list.
    let note = |name: &str| {
        DELAY.params[param!(DELAY, "note").index()]
            .options
            .choices
            .iter()
            .position(|&n| n == name)
            .expect("a note name") as f32
    };
    for (name, tempo) in [("4 bars", 60.0), ("4 bars dotted", 90.0)] {
        let harness = || {
            both(plain(16.1), impulse(1.0), impulse(1.0))
                .param(param!(DELAY, "time_mode"), 1.0)
                .param(param!(DELAY, "note"), note(name))
                .transport(TransportSettings {
                    tempo,
                    time_signature: TimeSignature::FOUR_FOUR,
                    running: true,
                })
        };
        let render = harness().render();
        let left = side(&render, 0);
        let frames = 16 * RATE as usize;
        assert!(left[..frames].iter().all(|&x| x == 0.0), "{name}: early");
        assert_eq!(left[frames], blocked_impulse(1.0, 1)[0], "{name}");
        harness().check_block_sizes();
    }
}

/// Every mode gives the same output at block sizes 1, 77, and 512, while
/// knobs move and through a change to the next mode, so the blend runs
/// too (rule 28).
#[test]
fn every_mode_is_block_size_invariant() {
    for mode in MODES {
        let next = (mode + 1.0) % MODES.len() as f32;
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
            .input(input!(DELAY, "in"), burst)
            .param(param!(DELAY, "mode"), mode)
            .param(param!(DELAY, "time"), 0.08)
            .param(param!(DELAY, "feedback"), 0.8)
            .param(param!(DELAY, "spread"), 0.4)
            .param_at(0.3, param!(DELAY, "time"), 0.051)
            .param_at(0.4, param!(DELAY, "tone"), -0.5)
            .param(param!(DELAY, "taps"), 3.0)
            .param_at(0.45, param!(DELAY, "taps"), 2.0)
            .param_at(0.5, param!(DELAY, "mode"), next)
            .param_at(0.55, param!(DELAY, "interval"), 2.0)
            .param_at(0.6, param!(DELAY, "change"), 1.0)
            .param_at(0.65, param!(DELAY, "interval"), 1.0)
            .param_at(0.7, param!(DELAY, "time"), 0.13)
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
            .input(input!(DELAY, "in"), sine())
            .param(param!(DELAY, "mode"), from)
            .param(param!(DELAY, "time"), 0.1)
            .param(param!(DELAY, "feedback"), 0.7)
            .param(param!(DELAY, "mix"), 1.0)
            .param_at(0.35, param!(DELAY, "mode"), to)
            .render();
        let left = side(&render, 0);
        let worst = left.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        assert!(worst < 0.05, "{from} to {to}: step {worst}");
        let after = rms(&left[(0.4 * f64::from(RATE)) as usize..(0.5 * f64::from(RATE)) as usize]);
        assert!(after > 0.01, "{from} to {to}: echoes lost");
    }
}

/// A mode change, into or out of Diffuse with a loud signal playing, adds no
/// step to the echoes: each stage takes the square root of its share on its
/// input and on its output, so a cleared stage starts from silence and a
/// ringing one goes out silent. A second change while the
/// blend runs goes on from the blend's level: back to where it came from
/// with no step at all, or on to a third mode with only the smaller share's
/// small step (rule 28).
#[test]
fn a_mode_change_mid_blend_does_not_step() {
    // The sine's own largest step, 0.0045, and the fade's slope across two
    // colours 1.8 apart.
    const LEAVING_DIFFUSE: f32 = 0.0045 + 1.8 * core::f32::consts::PI / (2.0 * 1440.0);
    // A slow, loud sine still playing through both changes, where the modes'
    // colours differ by about 0.2, so a step in the written colour stands
    // well above the sine's own steps of 0.0045.
    let x = |frame: usize| {
        if frame < 14_400 {
            let envelope = 0.5 - 0.5 * (frame as f32 * core::f32::consts::TAU / 14_400.0).cos();
            (frame as f32 * 0.005).sin() * 0.9 * envelope
        } else {
            0.0
        }
    };
    let sine = || Signal::from_fn(x);
    // A third mode drops the stage with the smaller share at once, so the
    // step is about that share of the input at that frame. The bound adds
    // the sine's own step and 0.01 for the dropped stage's filters.
    let third = |at: f64| {
        let n = ((at - 0.15) * f64::from(RATE)).round() as f32;
        let level = 0.5 - 0.5 * (core::f32::consts::PI * n / 1440.0).cos();
        let dropped = if 2.0 * n < 1440.0 { level } else { 1.0 - level };
        0.0045 + dropped * x((at * f64::from(RATE)) as usize).abs() + 0.01
    };
    let cases = [
        // One change: into Diffuse, and into Tape.
        (0.0, 2.0, 2.0, 0.155, 0.005),
        (0.0, 1.0, 1.0, 0.155, 0.005),
        // Out of Diffuse, whose all-passes still ring when the blend ends.
        // Diffuse's echo is out of phase with the others' at this sine, so
        // the 30 ms fade between them adds its own slope: at most their
        // difference, 1.8, times the raised cosine's steepest step,
        // pi / (2 x 1440). Without the square roots this stepped by 0.45.
        (2.0, 0.0, 0.0, 0.155, LEAVING_DIFFUSE),
        (2.0, 1.0, 1.0, 0.155, LEAVING_DIFFUSE),
        // Back to Clean while the blend to Tape runs, and to Diffuse.
        (0.0, 1.0, 0.0, 0.155, 0.005),
        (0.0, 2.0, 0.0, 0.155, 0.005),
        // On to Diffuse while the blend to Tape runs, early and late in it.
        (0.0, 1.0, 2.0, 0.155, third(0.155)),
        (0.0, 1.0, 2.0, 0.17, third(0.17)),
    ];
    for (start, first, second, at, most) in cases {
        let render = Harness::new(&DELAY)
            .sample_rate(RATE)
            .seconds(0.6)
            .input(input!(DELAY, "in"), sine())
            .param(param!(DELAY, "mode"), start)
            .param(param!(DELAY, "time"), 0.1)
            .param(param!(DELAY, "feedback"), 0.0)
            .param(param!(DELAY, "mix"), 1.0)
            .param_at(0.15, param!(DELAY, "mode"), first)
            .param_at(at, param!(DELAY, "mode"), second)
            .render();
        let left = side(&render, 0);
        let worst = left.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        assert!(worst < most, "{start} to {first} to {second} at {at} s: step {worst}");
    }
}

/// The module resets, copies its state, and recovers from bad samples.
#[test]
fn reset_copy_and_recovery() {
    let harness = Harness::new(&DELAY)
        .sample_rate(RATE)
        .seconds(0.5)
        .input(
            input!(DELAY, "in"),
            Signal::from_fn(|frame| (frame as f32 * 0.02).sin() * 0.5),
        )
        .param(param!(DELAY, "mode"), 1.0)
        .param(param!(DELAY, "feedback"), 0.7)
        .param(param!(DELAY, "time"), 0.05);
    harness.check_reset();
    harness.check_copy_state_repeatable(9_000);
    harness.check_non_finite_recovery();
}

/// With 4 taps, an impulse comes out at a quarter, a half, three quarters,
/// and all of the time, at levels 1, 3/4, 1/2, and 1/4. The loop takes the
/// last tap at full level, so the next repeat's first tap is at the
/// feedback, as with one tap (rule 26). Every frame matches the taps
/// summed over the loop's buffer, `w[n] = b[n] + 0.5 w[n - T]`.
#[test]
fn taps_split_the_time_and_keep_the_feedback() {
    let frames = (0.25 * f64::from(RATE)) as usize;
    let render = both(plain(0.25), impulse(1.0), impulse(1.0))
        .param(param!(DELAY, "time"), 0.1)
        .param(param!(DELAY, "taps"), 4.0)
        .param(param!(DELAY, "feedback"), 0.5)
        .render();
    let out = side(&render, 0);
    let input = blocked_impulse(1.0, frames);
    let mut buffer = vec![0.0f32; frames];
    for n in 0..frames {
        buffer[n] = input[n] + if n >= 4_800 { 0.5 * buffer[n - 4_800] } else { 0.0 };
    }
    for n in 0..frames {
        let expected: f32 = [(1_200, 1.0), (2_400, 0.75), (3_600, 0.5), (4_800, 0.25)]
            .iter()
            .filter(|&&(delay, _)| n >= delay)
            .map(|&(delay, level)| level * buffer[n - delay])
            .sum();
        assert!((out[n] - expected).abs() < 1e-6, "frame {n}: {} vs {expected}", out[n]);
    }
    assert!(out[..1_200].iter().all(|&x| x == 0.0));
    assert!((out[6_000] - 0.5 * input[0]).abs() < 1e-3, "{}", out[6_000]);
}

/// A change from 2 taps to 3 crossfades the two sets over 30 ms: no output
/// step is larger than the sine's own largest step times the larger set's
/// levels, plus the fade's step across both sets (rules 11 and 26).
#[test]
fn a_new_number_of_taps_crossfades() {
    let (peak, step) = (0.5_f32, 0.004_f32);
    let sine = move || Signal::from_fn(move |frame| (frame as f32 * step).sin() * peak);
    for rate in [44_100.0_f32, 48_000.0] {
        let render = both(plain(1.0).sample_rate(rate), sine(), sine())
            .param(param!(DELAY, "time"), 0.2)
            .param(param!(DELAY, "taps"), 2.0)
            .param_at(0.5, param!(DELAY, "taps"), 3.0)
            .render();
        let left = side(&render, 0);
        let from = (0.3 * rate) as usize;
        let worst = left[from..]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max);
        let length = (0.030 * rate).round();
        let bound = 2.0 * peak * step + (core::f32::consts::PI / (2.0 * length)).sin() * (1.5 + 2.0) * peak;
        assert!(worst <= bound * 1.01, "at {rate} Hz: step {worst}, bound {bound}");
    }
}

/// In Glide, when the last tap arrives, inner taps left between samples
/// fade to their whole samples, so a 10 kHz sine in the buffer gets no
/// click from a half-sample jump (rule 26). A sine of slowly moving level
/// and phase keeps `y[n+1] - 2 cos(w) y[n] + y[n-1]` near 0; a tap that
/// jumps half a sample would make it about 0.16.
#[test]
fn inner_taps_reach_whole_samples_without_a_click() {
    let w = core::f32::consts::TAU * 10_000.0 / RATE;
    let sine = move || Signal::from_fn(move |frame| (frame as f32 * w).sin() * 0.25);
    for taps in [3.0, 4.0] {
        // 0.1003 s is 4814 samples: a third and a quarter of it fall between
        // samples.
        let render = both(plain(3.0), sine(), sine())
            .param(param!(DELAY, "time"), 0.1)
            .param(param!(DELAY, "change"), 1.0)
            .param(param!(DELAY, "taps"), taps)
            .param_at(0.3, param!(DELAY, "time"), 0.1003)
            .render();
        let left = side(&render, 0);
        let from = (0.2 * f64::from(RATE)) as usize;
        let worst = left[from..]
            .windows(3)
            .map(|y| (y[2] - 2.0 * w.cos() * y[1] + y[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(worst < 0.01, "{taps} taps: residual {worst}");
    }
}

/// Leaving Tape or Analog with 4 taps at full wobble keeps every tap where
/// the wobble put it, and the incoming mode's wobble starts from 0 on that
/// frame, so the read does not jump: to Clean, whose glide brings the taps
/// back, and between Tape and Analog, each way (rules 26 and 28).
#[test]
fn leaving_a_wobble_with_taps_does_not_step() {
    // A long burst, so the change can come at 0.625 s, where the wow's
    // 0.4 Hz sine is at its peak and moves the read furthest.
    const LONG: usize = 57_600;
    let sine = || {
        Signal::from_fn(|frame| {
            if frame < LONG {
                let envelope = 0.5 - 0.5 * (frame as f32 * core::f32::consts::TAU / LONG as f32).cos();
                (frame as f32 * 0.005).sin() * 0.9 * envelope
            } else {
                0.0
            }
        })
    };
    for (from, to) in [(1.0, 0.0), (1.0, 3.0), (3.0, 1.0), (3.0, 0.0)] {
        let render = Harness::new(&DELAY)
            .sample_rate(RATE)
            .seconds(1.4)
            .input(input!(DELAY, "in"), sine())
            .param(param!(DELAY, "mode"), from)
            .param(param!(DELAY, "time"), 0.12)
            .param(param!(DELAY, "taps"), 4.0)
            .param(param!(DELAY, "wobble"), 1.0)
            .param(param!(DELAY, "change"), 1.0)
            .param(param!(DELAY, "feedback"), 0.0)
            .param(param!(DELAY, "mix"), 1.0)
            .param_at(0.625, param!(DELAY, "mode"), to)
            .render();
        let left = side(&render, 0);
        let worst = left.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        // The sine's own step is 0.0045, and 4 taps' levels sum to 2.5.
        assert!(worst < 2.5 * 0.0045 + 0.005, "mode {from} to {to}: step {worst}");
    }
}

/// The largest step between two output samples from `from` seconds on.
fn worst_step(signal: &[f32], from: f32) -> f32 {
    signal[(from * RATE) as usize..]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max)
}

/// The Fade bound for a change of taps with a sine of `peak` moving `step`
/// radians a frame in the buffer: the sine's own step times the larger
/// set's levels, plus the fade's step across both sets (rules 11 and 26).
/// Reads between samples and the wobble's slope take up to rule 17's 1.25.
fn taps_fade_bound(peak: f32, step: f32, levels: (f32, f32)) -> f32 {
    let length = (0.030 * RATE).round();
    let fade = (core::f32::consts::PI / (2.0 * length)).sin() * (levels.0 + levels.1) * peak;
    1.25 * (levels.0.max(levels.1) * peak * step + fade)
}

/// Raising Taps in Tape or Analog at a time where the first tap's depth
/// falls, 60 ms with 1 to 4 taps at full wobble, crossfades the wobble with
/// the taps: each set holds the amount at its own first tap's depth, so no
/// output step passes the Fade bound (rules 20 and 26).
#[test]
fn a_new_number_of_taps_with_wobble_crossfades() {
    let (peak, step) = (0.5_f32, 0.004_f32);
    let sine = move || Signal::from_fn(move |frame| (frame as f32 * step).sin() * peak);
    for mode in [1.0, 3.0] {
        let render = both(plain(1.0), sine(), sine())
            .param(param!(DELAY, "mode"), mode)
            .param(param!(DELAY, "time"), 0.06)
            .param(param!(DELAY, "wobble"), 1.0)
            .param(param!(DELAY, "taps"), 1.0)
            .param_at(0.5, param!(DELAY, "taps"), 4.0)
            .render();
        let worst = worst_step(side(&render, 0), 0.3);
        let bound = taps_fade_bound(peak, step, (1.0, 2.5));
        assert!(worst <= bound, "mode {mode}: step {worst}, bound {bound}");
    }
}

/// Leaving Tape while the taps fade, Taps 2 to 3 and then Clean 5 ms later,
/// lets the fade go on: the old set does not drop out in one frame
/// (rule 26).
#[test]
fn leaving_tape_mid_taps_fade_does_not_step() {
    let (peak, step) = (0.5_f32, 0.004_f32);
    let sine = move || Signal::from_fn(move |frame| (frame as f32 * step).sin() * peak);
    let render = both(plain(1.0), sine(), sine())
        .param(param!(DELAY, "mode"), 1.0)
        .param(param!(DELAY, "time"), 0.2)
        .param(param!(DELAY, "taps"), 2.0)
        .param_at(0.5, param!(DELAY, "taps"), 3.0)
        .param_at(0.505, param!(DELAY, "mode"), 0.0)
        .render();
    let worst = worst_step(side(&render, 0), 0.3);
    let bound = taps_fade_bound(peak, step, (1.5, 2.0));
    assert!(worst <= bound, "step {worst}, bound {bound}");
}

/// The level of one frequency in a signal, by correlation over `signal`,
/// which should hold whole periods: the amplitude of a sine at `hz`.
fn level_at(signal: &[f32], hz: f32, rate: f32) -> f32 {
    let w = core::f64::consts::TAU * f64::from(hz) / f64::from(rate);
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (n, &x) in signal.iter().enumerate() {
        re += f64::from(x) * (w * n as f64).cos();
        im += f64::from(x) * (w * n as f64).sin();
    }
    (2.0 * (re * re + im * im).sqrt() / signal.len() as f64) as f32
}

/// One pass of Analog at a quiet level, in dB, at `hz` and `time`.
fn analog_pass_db(hz: f32, time: f32, rate: f32) -> f32 {
    let step = core::f32::consts::TAU * hz / rate;
    let sine = move || Signal::from_fn(move |frame| 0.01 * (frame as f32 * step).sin());
    let render = both(plain(time as f64 + 1.0).sample_rate(rate), sine(), sine())
        .param(param!(DELAY, "mode"), 3.0)
        .param(param!(DELAY, "wobble"), 0.0)
        .param(param!(DELAY, "time"), time)
        .render();
    let start = ((time + 0.5) * rate) as usize;
    let settled = &side(&render, 0)[start..start + rate as usize / 2];
    20.0 * (rms(settled) / (0.01 / core::f32::consts::SQRT_2)).log10()
}

/// Analog's loop low-pass is a 4th-order Butterworth at a third of the
/// clock, so one pass is 3 dB down there: at 0.1 s the clock is 20.48 kHz
/// and the cutoff 6.83 kHz; at 1 s it is held at 1.5 kHz. A longer time is
/// darker (rule 21).
#[test]
fn analogs_cutoff_follows_its_clock() {
    for (time, cutoff) in [(0.1_f32, 4096.0 / 0.6), (1.0, 1_500.0)] {
        let got = analog_pass_db(cutoff, time, RATE);
        assert!((got + 3.01).abs() < 0.2, "{time} s at {cutoff} Hz: {got} dB");
    }
    let short = analog_pass_db(4_000.0, 0.1, RATE);
    let long = analog_pass_db(4_000.0, 1.0, RATE);
    assert!(long < short - 20.0, "4 kHz: {short} dB at 0.1 s, {long} dB at 1 s");
}

/// At 8 kHz the cutoff is held at 0.45 f_s, and one pass has no peak: from
/// 1 kHz up each level is at most the one below it, and none is above 0 dB.
#[test]
fn analog_has_no_peak_at_8_khz() {
    let mut last = f32::INFINITY;
    for hz in [200.0, 500.0, 1_000.0, 2_000.0, 3_000.0, 3_400.0, 3_600.0, 3_800.0] {
        let got = analog_pass_db(hz, 0.01, 8_000.0);
        assert!(got < 0.01, "{hz} Hz: {got} dB");
        // Below 1 kHz the input's DC blocker and the 20 Hz high-pass still
        // take a few hundredths of a dB, so the level rises there.
        if hz >= 1_000.0 {
            assert!(got < last + 0.02, "{hz} Hz: {got} dB, above the {last} dB below it");
        }
        last = got;
    }
}

/// A full-scale 200 Hz sine's first echo has Analog's 4% distortion, its
/// harmonics well below the cutoff: within 3.6% to 4.2% (rule 21).
#[test]
fn analogs_first_echo_is_four_percent_rough() {
    let step = core::f32::consts::TAU * 200.0 / RATE;
    let sine = move || Signal::from_fn(move |frame| (frame as f32 * step).sin());
    let render = both(plain(1.6), sine(), sine())
        .param(param!(DELAY, "mode"), 3.0)
        .param(param!(DELAY, "wobble"), 0.0)
        .param(param!(DELAY, "time"), 0.375)
        .render();
    // 200 periods of 240 frames, from 0.5 s.
    let echo = &side(&render, 0)[24_000..72_000];
    let fundamental = level_at(echo, 200.0, RATE);
    let thd = (2..8)
        .map(|k| (level_at(echo, 200.0 * k as f32, RATE) / fundamental).powi(2))
        .sum::<f32>()
        .sqrt();
    assert!((0.036..=0.042).contains(&thd), "THD {thd}");
}

/// The even term makes a little DC on every pass, and the loop's 20 Hz
/// high-pass takes it out: a held tone with no DC of its own, at 100%
/// feedback for 10 s, keeps its DC under 0.001 (rule 21).
#[test]
fn analog_holds_no_dc_at_full_feedback() {
    let tone = || {
        Signal::from_fn(|frame| {
            if frame < 9_600 {
                let envelope = 0.5 - 0.5 * (frame as f32 * core::f32::consts::TAU / 9_600.0).cos();
                (frame as f32 * core::f32::consts::TAU * 300.0 / RATE).sin() * 0.9 * envelope
            } else {
                0.0
            }
        })
    };
    let render = both(plain(10.0), tone(), tone())
        .param(param!(DELAY, "mode"), 3.0)
        .param(param!(DELAY, "time"), 0.1)
        .param(param!(DELAY, "feedback"), 1.0)
        .render();
    let left = side(&render, 0);
    for second in 1..10 {
        let window = &left[second * 48_000..(second + 1) * 48_000];
        let dc = window.iter().map(|&x| f64::from(x)).sum::<f64>() / window.len() as f64;
        assert!(dc.abs() < 0.001, "second {second}: DC {dc}");
    }
}

/// Analog resets, copies its state, and recovers from bad samples.
#[test]
fn analog_resets_and_copies() {
    let harness = Harness::new(&DELAY)
        .sample_rate(RATE)
        .seconds(0.6)
        .input(
            input!(DELAY, "in"),
            Signal::from_fn(|frame| (frame as f32 * 0.05).sin() * 0.5),
        )
        .param(param!(DELAY, "mode"), 3.0)
        .param(param!(DELAY, "feedback"), 0.7)
        .param(param!(DELAY, "time"), 0.05)
        .param(param!(DELAY, "taps"), 2.0);
    harness.check_reset();
    harness.check_copy_state_repeatable(9_000);
    harness.check_non_finite_recovery();
}

/// Reverse and Shimmer reset, copy their state, and recover from bad
/// samples. The copy is taken at 9000 frames, in the middle of a half of
/// Reverse's window clock (halves of 1200 frames), and must play on bit for
/// bit as the original, so a Reverser that was not copied fails. A copy
/// inside Shimmer's interval blend is in the module's unit tests, since the
/// harness cannot replay a scheduled change.
#[test]
fn reverse_and_shimmer_reset_and_copy() {
    for mode in [REVERSE, SHIMMER] {
        let harness = Harness::new(&DELAY)
            .sample_rate(RATE)
            .seconds(0.6)
            .input(
                input!(DELAY, "in"),
                Signal::from_fn(|frame| (frame as f32 * 0.03).sin() * 0.5),
            )
            .param(param!(DELAY, "mode"), mode)
            .param(param!(DELAY, "feedback"), 0.7)
            .param(param!(DELAY, "time"), 0.05);
        harness.check_reset();
        assert!(harness.check_copy_state(9_000), "mode {mode}");
        harness.check_copy_state_repeatable(9_000);
        harness.check_non_finite_recovery();
    }
}

/// Seeded white noise from -`size` to `size` for the first `seconds`, then
/// silence.
fn noise_burst(seed: u32, seconds: f32, size: f32) -> Signal {
    let end = (seconds * RATE) as usize;
    Signal::from_fn(move |frame| {
        if frame >= end {
            return 0.0;
        }
        let mut x = (frame as u32).wrapping_mul(0x9E37_79B9) ^ seed;
        x ^= x >> 15;
        x = x.wrapping_mul(0x85EB_CA6B);
        x ^= x >> 13;
        ((x as f32 / u32::MAX as f32) * 2.0 - 1.0) * size
    })
}

/// The RMS of each whole second of `signal`.
fn rms_by_second(signal: &[f32]) -> Vec<f32> {
    signal
        .as_chunks::<{ RATE as usize }>()
        .0
        .iter()
        .map(|c| rms(c))
        .collect()
}

/// `signal` through a 4th-order Butterworth low-pass at 20 Hz: what lies
/// below 20 Hz.
fn below_20_hz(signal: &[f32]) -> Vec<f32> {
    let sections = kudelma_dsp::filter::butterworth_dampings::<2>().map(|d| svf::Coefficients::new(20.0, d, RATE));
    let mut filters = [svf::Svf::new(); 2];
    signal
        .iter()
        .map(|&x| {
            let low = filters[0].tick(x, sections[0]).low;
            filters[1].tick(low, sections[1]).low
        })
        .collect()
}

/// A rising sawtooth at 100 Hz comes out falling: each head reads backward
/// through the buffer, so between the saw's jumps nearly every step of the
/// echo is down, where Clean's are up. It holds from the first window of a
/// Delay created in Reverse. Until 1.5 windows in, a head still reads back
/// to before the input began, so from then on the echo has no gap: no 10 ms
/// stretch falls below half the median level (delay-effect.md, rule 22,
/// criterion 20).
#[test]
fn reverse_plays_a_rising_ramp_falling() {
    let saw = || Signal::from_fn(|frame| (frame % 480) as f32 / 480.0 - 0.5);
    let share_down = |mode: f32| {
        let render = both(plain(1.0), saw(), saw())
            .param(param!(DELAY, "mode"), mode)
            .param(param!(DELAY, "time"), 0.2)
            .render();
        let left = side(&render, 0)[(0.21 * RATE) as usize..].to_vec();
        let small: Vec<f32> = left
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|step| step.abs() < 0.01)
            .collect();
        let down = small.iter().filter(|&&step| step < 0.0).count() as f32 / small.len() as f32;
        (down, left)
    };
    let (forward, _) = share_down(0.0);
    assert!(forward < 0.05, "Clean: {forward} of its steps fall");
    let (backward, left) = share_down(REVERSE);
    assert!(backward > 0.95, "Reverse: {backward} of its steps fall");
    // A head reads back to before the input began until 1.5 windows in, so
    // the level is whole from 0.3 s.
    let mut levels: Vec<f32> = left[(0.09 * RATE) as usize..]
        .as_chunks::<480>()
        .0
        .iter()
        .map(|c| rms(c))
        .collect();
    levels.sort_by(f32::total_cmp);
    let (least, median) = (levels[0], levels[levels.len() / 2]);
    assert!(least > 0.5 * median, "a gap: {least} against {median}");
}

/// At 100% feedback Reverse nearly holds, as Clean does: its two heads read
/// one window apart, so whatever repeats every window passes whole, and only
/// what lies between those frequencies fades. After a 0.2 s noise burst at
/// Time 1 s, the tail is bounded, never grows past its first second, and is
/// at least 3 dB down 57 s later (5.0 dB measured). A longer burst fills
/// the loop with more of what repeats every window, so it fades less: 1.2 dB
/// after a 2 s burst. Its 20 Hz high-pass keeps DC and the lowest lows from
/// building up (delay-effect.md, rules 14 and 22).
#[test]
fn reverse_at_full_feedback_fades_very_slowly() {
    let render = both(plain(60.0), noise_burst(7, 0.2, 0.5), noise_burst(7, 0.2, 0.5))
        .param(param!(DELAY, "mode"), REVERSE)
        .param(param!(DELAY, "time"), 1.0)
        .param(param!(DELAY, "feedback"), 1.0)
        .render();
    check_slow_tail(side(&render, 0), 2.5, 3.0, Low::NeverRises, "Reverse");
}

/// How the energy below 20 Hz may move in a tail at 100% feedback.
#[derive(Clone, Copy)]
enum Low {
    /// Never above its own first value.
    NeverRises,
    /// In every second, at least this many dB under the first second's
    /// level: Octave down hands its energy down an octave each pass, so all
    /// of it passes below 20 Hz on its way out.
    Under(f32),
}

/// The checks of a tail at 100% feedback after a burst, from 2 s on: every
/// sample finite and within `wet`, no second louder than the first, within
/// 1%, the last second at least `fall_db` under it, DC below
/// 0.001 there, and what lies below 20 Hz at least 40 dB under the first
/// second's level in the last second, and moving as `low` says.
fn check_slow_tail(signal: &[f32], wet: f32, fall_db: f32, low_rule: Low, case: &str) {
    assert!(
        signal.iter().all(|y| y.is_finite() && y.abs() <= wet),
        "{case}: out of bounds"
    );
    let tail = &signal[(2.0 * RATE) as usize..];
    let levels = rms_by_second(tail);
    let first = levels[0];
    for (k, &level) in levels.iter().enumerate() {
        assert!(
            level <= first * 1.01,
            "{case}: second {} rose to {level} from {first}",
            k + 2
        );
    }
    let last = *levels.last().unwrap();
    let fall = 20.0 * (first / last).log10();
    assert!(fall >= fall_db, "{case}: fell {fall} dB");
    let end = &tail[tail.len() - RATE as usize..];
    let dc = end.iter().sum::<f32>() / end.len() as f32;
    assert!(dc.abs() < 0.001, "{case}: DC {dc}");
    let low = rms_by_second(&below_20_hz(tail));
    let low_db = 20.0 * (first / low.last().unwrap()).log10();
    assert!(low_db >= 40.0, "{case}: below 20 Hz only {low_db} dB under");
    for (k, &level) in low.iter().enumerate() {
        match low_rule {
            Low::NeverRises => {
                assert!(level <= low[0] * 1.001, "{case}: below 20 Hz rose in second {}", k + 2);
            }
            Low::Under(db) => {
                let under = 20.0 * (first / level).log10();
                assert!(
                    under >= db,
                    "{case}: below 20 Hz only {under} dB under in second {}",
                    k + 2
                );
            }
        }
    }
}

/// The largest output step for a slow loud sine with the mode changed at
/// 0.15 s, and again at `at` seconds if given: feedback 0, every echo heard.
fn mode_change_step(start: f32, first: f32, then: Option<(f64, f32)>) -> f32 {
    let x = |frame: usize| {
        if frame < 14_400 {
            let envelope = 0.5 - 0.5 * (frame as f32 * core::f32::consts::TAU / 14_400.0).cos();
            (frame as f32 * 0.005).sin() * 0.9 * envelope
        } else {
            0.0
        }
    };
    let mut harness = both(plain(0.6), Signal::from_fn(x), Signal::from_fn(x))
        .param(param!(DELAY, "mode"), start)
        .param(param!(DELAY, "time"), 0.1)
        .param_at(0.15, param!(DELAY, "mode"), first);
    if let Some((at, second)) = then {
        harness = harness.param_at(at, param!(DELAY, "mode"), second);
    }
    let render = harness.render();
    worst_step(side(&render, 0), 0.0)
}

/// The Fade bound for a change of read path with the slow sine of
/// [`mode_change_step`] in the buffer: its own step, 0.0045, plus the 30 ms
/// blend's steepest step across two reads up to 1.8 apart, plus Reverse's
/// splice at Time 0.1 s, and 0.005 for the colour stages (rules 11 and 28).
fn path_bound() -> f32 {
    let blend = (core::f32::consts::PI / (2.0 * 1440.0)).sin() * 1.8;
    let splice = (core::f32::consts::PI / (2.0 * 2400.0)).sin() * 1.8;
    0.0045 + blend + splice + 0.005
}

/// A change into or out of Reverse crossfades the two reads over 30 ms, so
/// with a loud sine playing it adds no step beyond the Fade bound. A change
/// back within 30 ms finds Reverse's heads where they were, so it does not
/// step either (rule 28).
#[test]
fn a_change_into_or_out_of_reverse_does_not_step() {
    let bound = path_bound();
    for (start, first, then) in [
        (0.0, REVERSE, None),
        (REVERSE, 0.0, None),
        (2.0, REVERSE, None),
        (REVERSE, 1.0, None),
        (REVERSE, 0.0, Some((0.16, REVERSE))),
        (0.0, REVERSE, Some((0.16, 0.0))),
    ] {
        let worst = mode_change_step(start, first, then);
        assert!(
            worst <= bound,
            "{start} to {first}, then {then:?}: step {worst}, bound {bound}"
        );
    }
}

/// The frequency of the strongest bin of `signal`, Hann-windowed.
fn strongest_hz(signal: &[f32]) -> f64 {
    use kudelma_dsp::fft::{Complex, Fft};
    let n = signal.len() as f64;
    let mut data: Vec<Complex> = signal
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let hann = 0.5 - 0.5 * (core::f64::consts::TAU * i as f64 / n).cos();
            Complex::new(f64::from(x) * hann, 0.0)
        })
        .collect();
    Fft::new(signal.len()).forward(&mut data);
    let (bin, _) = data[..signal.len() / 2]
        .iter()
        .enumerate()
        .map(|(k, c)| (k, c.re.hypot(c.im)))
        .fold((0, 0.0), |best, now| if now.1 > best.1 { now } else { best });
    bin as f64 * f64::from(RATE) / n
}

/// The shifters' window at 48 kHz, in samples: 60 ms of line less 2
/// (rule 25).
const WINDOW: f64 = 2878.0;

/// A steady 440 Hz sine comes back moved by the interval in the first
/// repeat. The shifter's two heads give lines `2 |1 - r| f_s / W` apart
/// around it, and the strongest is the one nearest r × 440 Hz: 873.7 Hz for
/// Octave up, 656.9 Hz for Fifth up, 223.2 Hz for Octave down. The FFT is
/// 0.68 s long, so the lines resolve. That each head reads at exactly r
/// times the speed is `kudelma-dsp`'s test (delay-effect.md, criterion 21).
#[test]
fn shimmer_moves_a_sine_by_the_interval() {
    let sine = || {
        Signal::from_fn(|frame| (core::f64::consts::TAU * 440.0 * frame as f64 / f64::from(RATE)).sin() as f32 * 0.5)
    };
    for (interval, ratio) in INTERVALS {
        let render = both(plain(1.8), sine(), sine())
            .param(param!(DELAY, "mode"), SHIMMER)
            .param(param!(DELAY, "interval"), interval)
            .param(param!(DELAY, "time"), 0.5)
            .render();
        let peak = strongest_hz(&side(&render, 0)[48_000..48_000 + 32_768]);
        let spacing = 2.0 * (1.0 - ratio).abs() * f64::from(RATE) / WINDOW;
        let line = 440.0 + ((440.0 * ratio - 440.0) / spacing).round() * spacing;
        assert!(
            (peak - line).abs() < spacing / 4.0,
            "interval {interval}: strongest at {peak} Hz, the line nearest {} Hz is {line} Hz",
            440.0 * ratio
        );
    }
}

/// The shifters are warm on their own sources, so a change of interval
/// meets no history another interval wrote. Octave down to Octave up, with
/// a sine at 0.4 f_s playing and feedback 0: after the 30 ms blend, Octave
/// up's low-pass has cut the sine before its shifter, so the fold at 0.2 f_s,
/// twice 0.4 f_s less the sample rate, is at least 45 dB under the sine
/// (delay-effect.md, rule 23).
#[test]
fn a_new_interval_folds_nothing_back() {
    let hz = 0.4 * RATE;
    let sine = move || Signal::from_fn(move |frame| (core::f32::consts::TAU * 0.4 * frame as f32).sin() * 0.5);
    let render = both(plain(1.2), sine(), sine())
        .param(param!(DELAY, "mode"), SHIMMER)
        .param(param!(DELAY, "interval"), 2.0)
        .param(param!(DELAY, "time"), 0.2)
        .param_at(0.6, param!(DELAY, "interval"), 0.0)
        .render();
    let after = &side(&render, 0)[(0.64 * RATE) as usize..(0.64 * RATE) as usize + 24_000];
    let fold = level_at(after, 0.5 * hz, RATE);
    let db = 20.0 * (0.5 / fold).log10();
    assert!(db >= 45.0, "the fold is {db} dB under the sine");
}

/// Shimmer's output stays within its rule 17 bound. After Tape, the main
/// head still reads between samples until its fade ends, and the warm
/// shifters keep 60 ms of those reads, so for about 90 ms Fifth up can reach
/// 2 × 1.25 × 2.16 × 1.25 = 6.75: the overall bound. With full-scale noise
/// at 100% feedback, Tape to Shimmer at Fifth up stays within it.
#[test]
fn leaving_tape_for_shimmer_stays_within_its_bound() {
    let render = both(plain(4.0), noise_burst(3, 4.0, 1.0), noise_burst(4, 4.0, 1.0))
        .param(param!(DELAY, "mode"), 1.0)
        .param(param!(DELAY, "interval"), 1.0)
        .param(param!(DELAY, "feedback"), 1.0)
        .param(param!(DELAY, "wobble"), 1.0)
        .param(param!(DELAY, "spread"), 0.5)
        .param_at(2.0, param!(DELAY, "mode"), SHIMMER)
        .render();
    for s in 0..2 {
        let worst = side(&render, s).iter().fold(0.0f32, |top, y| top.max(y.abs()));
        assert!(worst <= 6.75, "side {s}: {worst}");
    }
}

/// The largest output step for the slow loud sine of [`mode_change_step`],
/// played in Shimmer at `interval`, with the interval changed to `then` at
/// 0.15 s.
fn interval_change_step(interval: f32, then: f32) -> f32 {
    let x = |frame: usize| {
        if frame < 14_400 {
            let envelope = 0.5 - 0.5 * (frame as f32 * core::f32::consts::TAU / 14_400.0).cos();
            (frame as f32 * 0.005).sin() * 0.9 * envelope
        } else {
            0.0
        }
    };
    let render = both(plain(0.6), Signal::from_fn(x), Signal::from_fn(x))
        .param(param!(DELAY, "mode"), SHIMMER)
        .param(param!(DELAY, "interval"), interval)
        .param(param!(DELAY, "time"), 0.1)
        .param_at(0.15, param!(DELAY, "interval"), then)
        .render();
    worst_step(side(&render, 0), 0.0)
}

/// The Fade bound for Shimmer with the slow sine of [`mode_change_step`]:
/// the sine moved up an octave steps twice as far as the sine, 0.009, plus
/// the 30 ms blend's steepest step across two reads up to 1.8 apart, plus
/// the shifter's own splices, and 0.005 for the colour stages (rules 11, 23,
/// and 28). A splice moves a head's level by at most `π |1 - r| / W` a
/// frame, at most π / 2878 at Octave up, across two head reads up to 1.8
/// apart: about 0.002 (rule 25).
fn shimmer_bound() -> f32 {
    let blend = (core::f32::consts::PI / (2.0 * 1440.0)).sin() * 1.8;
    let splice = core::f32::consts::PI / 2878.0 * 1.8;
    0.009 + blend + splice + 0.005
}

/// Entering and leaving Shimmer crossfades the two reads, and a new interval
/// crossfades the warm shifters' outputs, each over 30 ms, so with a loud
/// sine playing nothing steps beyond the Fade bound. A change back within
/// 30 ms turns the blend round (rules 23 and 28).
#[test]
fn a_change_into_out_of_or_within_shimmer_does_not_step() {
    let bound = shimmer_bound();
    for (start, first, then) in [
        (0.0, SHIMMER, None),
        (SHIMMER, 0.0, None),
        (1.0, SHIMMER, None),
        (SHIMMER, REVERSE, None),
        (0.0, SHIMMER, Some((0.16, 0.0))),
    ] {
        let worst = mode_change_step(start, first, then);
        assert!(
            worst <= bound,
            "{start} to {first}, then {then:?}: step {worst}, bound {bound}"
        );
    }
    for (interval, then) in [(2.0, 0.0), (1.0, 0.0), (0.0, 2.0)] {
        let worst = interval_change_step(interval, then);
        assert!(
            worst <= bound,
            "interval {interval} to {then}: step {worst}, bound {bound}"
        );
    }
}

/// A third mode within 15 ms drops the read with the smaller share at once,
/// and the third mode takes its place at that share. Clean to Reverse at
/// 0.15 s, then Shimmer: the wet signal steps by at most the dropped share l
/// times the difference between the two reads, each at most the sine's 0.9
/// here, plus the Fade bound (rule 28).
///
/// - 8 ms in, at Time 30 ms, where the reads are loud: Reverse has l ≈ 0.17.
///   A blend that dropped Clean's larger share instead steps by 0.56
///   (measured), over the bound of 0.32.
/// - 15 ms in, at Time 0.1 s: the tie, l = 0.5.
#[test]
fn a_third_mode_within_15_ms_steps_by_at_most_half_the_reads() {
    let share = |frames: f32| 0.5 - 0.5 * (core::f32::consts::PI * frames / 1440.0).cos();
    let x = |frame: usize| {
        if frame < 14_400 {
            let envelope = 0.5 - 0.5 * (frame as f32 * core::f32::consts::TAU / 14_400.0).cos();
            (frame as f32 * 0.005).sin() * 0.9 * envelope
        } else {
            0.0
        }
    };
    let render = both(plain(0.6), Signal::from_fn(x), Signal::from_fn(x))
        .param(param!(DELAY, "time"), 0.03)
        .param_at(0.15, param!(DELAY, "mode"), REVERSE)
        .param_at(0.15 + 384.0 / f64::from(RATE), param!(DELAY, "mode"), SHIMMER)
        .render();
    let worst = worst_step(side(&render, 0), 0.0);
    let bound = share(384.0) * (0.9 + 0.9) + shimmer_bound();
    assert!(worst <= bound, "8 ms in: step {worst}, bound {bound}");
    let worst = mode_change_step(0.0, REVERSE, Some((0.165, SHIMMER)));
    let bound = share(720.0) * (0.9 + 0.9) + shimmer_bound();
    assert!(worst <= bound, "15 ms in: step {worst}, bound {bound}");
}

/// At 100% feedback, Octave down hands each repeat's energy down an octave,
/// and its 20 Hz high-pass takes out what falls below 20 Hz. After a 0.2 s
/// burst at Time 1 s the tail is bounded, never grows past its first second,
/// falls at least 3 dB in 57 s (to silence, measured), and holds no DC. What
/// falls below 20 Hz rises for a few seconds as the energy passes through
/// it, about 4 times its first value, but stays at least 15 dB under the
/// first second's level (18.8 dB measured) and is 40 dB under at the end
/// (delay-effect.md, rules 14 and 24). Each pass moves the energy down an
/// octave, so it must pass through the band below 20 Hz on its way out:
/// the check catches a build-up there, not that passage.
#[test]
fn octave_down_at_full_feedback_fades_and_holds_no_rumble() {
    let render = both(plain(60.0), noise_burst(7, 0.2, 0.5), noise_burst(7, 0.2, 0.5))
        .param(param!(DELAY, "mode"), SHIMMER)
        .param(param!(DELAY, "interval"), 2.0)
        .param(param!(DELAY, "time"), 1.0)
        .param(param!(DELAY, "feedback"), 1.0)
        .render();
    check_slow_tail(side(&render, 0), 2.5, 3.0, Low::Under(15.0), "Octave down");
}
