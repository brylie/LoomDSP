use super::*;
use crate::testing::{RATE, tone_gain};
use std::f64::consts::TAU;

/// A whole-number delay returns the input exactly that many samples later.
#[test]
fn whole_number_delay_is_exact() {
    let mut line = DelayLine::new(0.01, RATE);
    let input: Vec<f32> = (0..200).map(|i| (i as f32 * 0.7).sin()).collect();
    for (i, &x) in input.iter().enumerate() {
        let y = line.tick(x, 13.0);
        let expected = if i >= 13 { input[i - 13] } else { 0.0 };
        assert_eq!(y, expected, "frame {i}");
    }
}

/// A fractional read of a slow sine is close to the true delayed value.
#[test]
fn fractional_read_matches_a_slow_sine() {
    let hz = 440.0;
    let delay = 37.4;
    let step = TAU * hz / f64::from(RATE);
    let mut line = DelayLine::new(0.01, RATE);
    for i in 0..2_000 {
        let y = line.tick((step * f64::from(i)).sin() as f32, delay);
        if i > 100 {
            let expected = (step * (f64::from(i) - delay)).sin();
            assert!((f64::from(y) - expected).abs() < 1e-4, "frame {i}");
        }
    }
}

/// A fractional read gives each of its four samples the weight the
/// Catmull-Rom formula gives it. Another cubic would pass the slow
/// sine.
#[test]
fn fractional_read_weighs_its_samples_by_the_catmull_rom_formula() {
    let t = 0.375_f32;
    let weights = [
        -0.5 * t + t * t - 0.5 * t * t * t,
        1.0 - 2.5 * t * t + 1.5 * t * t * t,
        0.5 * t + 2.0 * t * t - 1.5 * t * t * t,
        -0.5 * t * t + 0.5 * t * t * t,
    ];
    let mut line = DelayLine::new(0.01, RATE);
    // An impulse comes out once for each age the read looks at: 4 to 7.
    for frame in 0..12 {
        let y = line.tick(if frame == 0 { 1.0 } else { 0.0 }, 5.0 + f64::from(t));
        let expected = match frame {
            4..=7 => weights[frame - 4],
            _ => 0.0,
        };
        assert!((y - expected).abs() < 1e-6, "frame {frame}: {y}, expected {expected}");
    }
}

/// A Schroeder all-pass passes every frequency at unity gain, at any feedback.
#[test]
fn allpass_has_unity_gain() {
    for gain in [-0.7, 0.3, 0.7] {
        for hz in [100.0, 1_000.0, 5_000.0, 15_000.0] {
            let mut line = Allpass::new(0.01, RATE);
            let measured = tone_gain(hz, 1.0, |x| line.tick(x, 37.0, gain));
            assert!((measured - 1.0).abs() < 2e-3, "gain {gain}, {hz} Hz: {measured}");
        }
    }
}

/// With no feedback, the all-pass is the same as a plain delay.
#[test]
fn allpass_with_no_gain_is_a_delay() {
    let mut plain = DelayLine::new(0.01, RATE);
    let mut allpass = Allpass::new(0.01, RATE);
    for i in 0..500 {
        let x = (i as f32 * 0.1).sin();
        assert_eq!(plain.tick(x, 20.5), allpass.tick(x, 20.5, 0.0));
    }
}

/// A delay out of range, or NaN, is clamped, so it never reads outside the
/// buffer.
#[test]
fn bad_delays_are_clamped() {
    let mut line = DelayLine::new(0.001, RATE);
    let mut allpass = Allpass::new(0.001, RATE);
    for raw in [f64::NAN, -5.0, 0.0, 1e12, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(line.tick(0.5, raw).is_finite(), "{raw}");
        assert!(allpass.tick(0.5, raw, 0.5).is_finite(), "{raw}");
    }
}

/// A bad input cannot circulate in the all-pass.
#[test]
fn a_bad_input_does_not_stay_in_the_allpass() {
    let mut line = Allpass::new(0.001, RATE);
    line.tick(f32::NAN, 10.0, 0.5);
    for _ in 0..100 {
        assert!(line.tick(0.0, 10.0, 0.5).is_finite());
    }
}

/// `reset` empties the line, and `copy_from` takes another line's state unless
/// the lengths differ.
#[test]
fn reset_and_copy() {
    let mut line = DelayLine::new(0.01, RATE);
    for i in 0..100 {
        line.tick(i as f32, 5.0);
    }
    let mut copy = DelayLine::new(0.01, RATE);
    assert!(copy.copy_from(&line));
    assert_eq!(copy, line);
    assert!(!DelayLine::new(0.02, RATE).copy_from(&line));
    line.reset();
    assert_eq!(line, DelayLine::new(0.01, RATE));
}

/// The shortest delay is one sample: the output is the input before this one.
#[test]
fn a_delay_of_one_sample_gives_the_previous_input() {
    let mut line = DelayLine::new(0.01, RATE);
    let mut previous = 0.0;
    for i in 1..50 {
        let x = i as f32;
        assert_eq!(line.tick(x, 1.0), previous, "frame {i}");
        previous = x;
    }
}

/// A read before the write, at a whole number of samples, gives back the
/// sample written that many frames ago, exactly.
#[test]
fn a_read_before_the_write_is_exact_at_whole_samples() {
    let mut line = DelayLine::new(0.01, 48_000.0);
    let mut out = Vec::new();
    for n in 0..20 {
        out.push(line.read(5.0));
        line.write(if n == 0 { 0.75 } else { 0.0 });
    }
    assert_eq!(out[5], 0.75);
    assert!(out.iter().enumerate().all(|(n, &x)| n == 5 || x == 0.0));
}

/// A read never comes closer than 2 samples, so it never touches the slot
/// about to be written.
#[test]
fn a_read_before_the_write_is_at_least_two_samples_old() {
    let mut line = DelayLine::new(0.01, 48_000.0);
    line.write(1.0);
    line.write(2.0);
    // 2 samples back is the first write, whatever shorter delay is asked.
    assert_eq!(line.read(0.0), 1.0);
    assert_eq!(line.read(f64::NAN), 1.0);
    assert_eq!(line.max_samples(), 480);
}

/// A line sized in samples reads up to exactly that many, `newest` gives the
/// last write, and the heap holds the samples and the four guard samples.
#[test]
fn a_line_sized_in_samples_reads_its_newest_and_counts_its_bytes() {
    let mut line = DelayLine::with_samples(31);
    assert_eq!(line.max_samples(), 31);
    assert_eq!(line.heap_bytes(), (31 + 4) * 4);
    line.write(0.5);
    assert_eq!(line.newest(), 0.5);
    for _ in 0..30 {
        line.write(0.0);
    }
    assert_eq!(line.newest(), 0.0);
    // The first write is now 31 samples behind the next one.
    assert_eq!(line.read(31.0), 0.5);
    assert_eq!(Allpass::with_samples(31).heap_bytes(), (31 + 4) * 4);
}

/// The size a line would have is the size `new` gives, at every rate and
/// length, so a caller can know it before it builds one.
#[test]
fn samples_for_is_the_size_new_gives() {
    for rate in [22_050.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        for seconds in [0.0, 0.000_01, 0.01, 0.06, 1.0, 8.004] {
            assert_eq!(
                DelayLine::samples_for(seconds, rate),
                DelayLine::new(seconds, rate).max_samples(),
                "{seconds} s at {rate} Hz"
            );
        }
    }
}

/// The delay a line and an all-pass say they read at is clamped as their
/// reads are: 1 and 2 samples at the shortest, the line's length at the
/// longest, and the floor for NaN.
#[test]
fn each_line_says_the_delay_it_reads_at() {
    let line = DelayLine::new(0.01, RATE);
    let most = line.max_samples() as f64;
    assert_eq!(line.tick_samples(0.25), 1.0);
    assert_eq!(line.tick_samples(37.5), 37.5);
    assert_eq!(line.tick_samples(1e9), most);
    assert_eq!(line.tick_samples(f64::NAN), 1.0);
    let allpass = Allpass::new(0.01, RATE);
    assert_eq!(allpass.tick_samples(1.0), 2.0);
    assert_eq!(allpass.tick_samples(37.5), 37.5);
    assert_eq!(allpass.tick_samples(1e9), most);
    assert_eq!(allpass.tick_samples(f64::NAN), 2.0);
}

/// The clamp worked out with no buffer is the one a line reads at, for
/// every delay, so a face's time is the time the line plays.
#[test]
fn the_clamp_with_no_buffer_is_the_lines_own() {
    let line = DelayLine::new(0.01, RATE);
    let allpass = Allpass::new(0.01, RATE);
    let most = DelayLine::samples_for(0.01, RATE);
    for raw in [f64::NAN, -3.0, 0.25, 1.0, 1.5, 2.0, 37.5, most as f64, 1e9] {
        let same = |a: f64, b: f64| a == b || (a.is_nan() && b.is_nan());
        assert!(
            same(line.tick_samples(raw), DelayLine::tick_samples_for(raw, most)),
            "{raw}"
        );
        assert!(
            same(allpass.tick_samples(raw), Allpass::tick_samples_for(raw, most)),
            "{raw}"
        );
    }
}

/// A size under 2 is read as 2, the shortest line [`DelayLine::with_samples`]
/// builds, so the helpers give a line's own clamp and never cross their
/// bounds.
#[test]
fn the_clamp_with_no_buffer_takes_the_shortest_line_for_a_size_under_2() {
    for small in [0, 1] {
        let line = DelayLine::with_samples(small);
        let allpass = Allpass::with_samples(small);
        for raw in [0.5, 1.5, 3.0] {
            assert_eq!(
                DelayLine::tick_samples_for(raw, small),
                line.tick_samples(raw),
                "{small}, {raw}"
            );
            assert_eq!(
                Allpass::tick_samples_for(raw, small),
                allpass.tick_samples(raw),
                "{small}, {raw}"
            );
        }
    }
}
