//! The Delay's taps: how they split the time, keep the feedback, and
//! crossfade when their number changes (delay-effect.md, Taps).

use super::*;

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
        let render = seconds_delay()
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
