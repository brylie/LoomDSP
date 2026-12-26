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

/// A line of 64 samples filled with noise from `seed`, for reads with no
/// write.
fn noisy_line_from(seed: u32) -> DelayLine {
    let mut line = DelayLine::with_samples(64);
    let mut seed = seed;
    for _ in 0..80 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        line.write((seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0);
    }
    line
}

/// A line of 64 samples filled with seeded noise, for reads with no write.
fn noisy_line() -> DelayLine {
    noisy_line_from(0x1234_5678)
}

/// How sharply a High read bends at delay `d`: the change of its slope
/// across `d`, over a step of `h` samples on each side.
fn bend(line: &DelayLine, d: f64) -> f32 {
    let h = 1e-3;
    let read = |d: f64| line.read_with(d, Interpolation::Lagrange6);
    ((read(d + h) - read(d)) - (read(d) - read(d - h))).abs() / h as f32
}

/// A High read crosses its fallback to Catmull-Rom smoothly. Where the
/// blend starts, at 3 samples, the read does not bend: the slope is the
/// same on both sides, as Catmull-Rom's is at every sample. A plain switch
/// would bend there as sharply as the Lagrange read does at a whole sample.
/// Where the blend ends, at 4, the read bends no more than the Lagrange
/// read does at its own whole-sample points, well above the fallback.
#[test]
fn a_high_read_crosses_its_fallback_smoothly() {
    for seed in 0..5u32 {
        let line = noisy_line_from(0x1234_5678 ^ (seed * 7919));
        let above = (10..=20).map(|d| bend(&line, f64::from(d))).fold(0.0, f32::max);
        let start = bend(&line, LAGRANGE6_LOWEST);
        assert!(start < 0.05, "seed {seed}: bends {start} at the start of the blend");
        let end = bend(&line, LAGRANGE6_LOWEST + 1.0);
        assert!(end <= above, "seed {seed}: bends {end} at its end, over {above}");
    }
}

/// Below its fallback, a High read is the Catmull-Rom read, so Quality
/// changes the colour and never the shortest time: every level has the
/// same shortest delay.
#[test]
fn below_its_fallback_a_high_read_is_catmull_rom() {
    let line = noisy_line();
    for d in [2.0, 2.25, 2.5, 2.99] {
        assert_eq!(
            line.read_with(d, Interpolation::Lagrange6),
            line.read_with(d, Interpolation::CatmullRom),
            "at {d}"
        );
    }
    let mut high = DelayLine::with_samples(64);
    let mut standard = DelayLine::with_samples(64);
    for i in 0..40 {
        let x = (i as f32 * 0.9).sin();
        assert_eq!(
            high.tick_with(x, 1.5, Interpolation::Lagrange6),
            standard.tick(x, 1.5),
            "frame {i}"
        );
    }
}

/// Well above its fallback, a High read is the 6-point Lagrange read of the
/// six nearest samples, and a whole-number delay is exact.
#[test]
fn a_high_read_is_the_lagrange_read() {
    let line = noisy_line();
    let d = 20.3;
    // `read_with` reads before a write: age `k` is `k` samples behind the
    // write slot, and the stencil runs from age k - 2 to k + 3.
    let k = 20;
    let ages: [f32; 6] = core::array::from_fn(|i| line.read(f64::from(k - 2 + i as u32)));
    let want = crate::interpolate::lagrange6(&ages, 0.3);
    assert!((line.read_with(d, Interpolation::Lagrange6) - want).abs() < 1e-6);
    assert_eq!(line.read_with(20.0, Interpolation::Lagrange6), line.read(20.0));
}

/// A High read at the longest delay stays inside the buffer: an impulse
/// comes back exactly the longest delay later, and half a sample under it
/// the read is the Lagrange read of six ages in the buffer. This does not
/// pin the four guard samples: three would also hold these reads, and at
/// the longest delay the weight on its farthest age is 0. The byte count
/// (`a_line_sized_in_samples_reads_its_newest_and_counts_its_bytes`) pins
/// them.
#[test]
fn a_high_read_at_the_longest_delay_stays_inside_the_buffer() {
    let longest = 50;
    let mut line = DelayLine::with_samples(longest);
    let delay = longest as f64;
    for i in 0..=longest {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let y = line.tick_with(x, delay, Interpolation::Lagrange6);
        assert_eq!(y, if i == longest { 1.0 } else { 0.0 }, "frame {i}");
    }
    // Half a sample under the longest delay, the read is the Lagrange read
    // of the six ages from max - 3 to max + 2, all in the buffer and none
    // wrapped round to the newest samples.
    let line = noisy_line();
    let longest = line.max_samples();
    let k = longest - 1;
    let ages: [f32; 6] = core::array::from_fn(|i| line.at(k - 2 + i));
    let want = crate::interpolate::lagrange6(&ages, 0.5);
    assert_eq!(line.read_with(longest as f64 - 0.5, Interpolation::Lagrange6), want);
}

/// The fallback threshold and the blend are pinned by value on a noisy
/// line: a quarter of a sample above [`LAGRANGE6_LOWEST`], the read is a
/// quarter of the way from the Catmull-Rom read to the Lagrange read, and
/// three quarters of a sample above, three quarters of the way. At 4.5
/// samples, past the blend, it is the plain Lagrange read.
#[test]
fn the_fallback_threshold_and_blend_are_pinned() {
    let line = noisy_line();
    // `read_with` reads before a write: age `k` is `k` samples behind the
    // write slot, and the stencil runs from age k - 2 to k + 3.
    let lagrange = |d: f64| {
        let k = d.floor() as usize;
        let ages: [f32; 6] = core::array::from_fn(|i| line.at(k - 2 + i));
        crate::interpolate::lagrange6(&ages, (d - k as f64) as f32)
    };
    for part in [0.25, 0.75] {
        let d = LAGRANGE6_LOWEST + part;
        let cubic = line.read_with(d, Interpolation::CatmullRom);
        let want = cubic + part as f32 * (lagrange(d) - cubic);
        assert_eq!(line.read_with(d, Interpolation::Lagrange6), want, "at {d}");
    }
    assert_eq!(line.read_with(4.5, Interpolation::Lagrange6), lagrange(4.5));
}

/// A fine scan of the delay on frozen lines of unit noise finds no step
/// anywhere from 2 to 6 samples, across the whole fallback range: the
/// largest slope between neighbouring reads 1e-5 apart is at most 10 per
/// sample, so it sees any step above about 1e-4. A correct read's is about
/// 1.2; a blend that jumps to the Lagrange read at 3.9 samples gives about
/// 255. One line has blind spots where the Lagrange and Catmull-Rom reads
/// cross, and a step there is too small to see (seed 0: 3.063 to 3.072
/// samples), so the scan runs on the bend test's five lines, whose blind
/// spots do not overlap. The value pins see the blend's law at three
/// points; this sees a step at any point between them.
#[test]
fn a_high_read_has_no_step_from_2_to_6_samples() {
    let h = 1e-5_f64;
    let steps = ((6.0 - 2.0) / h).round() as usize;
    for seed in 0..5u32 {
        let line = noisy_line_from(0x1234_5678 ^ (seed * 7919));
        // Each read against the one before, so no point between them is
        // skipped, even where rounding puts two delays a hair apart.
        let mut last = (2.0, line.read_with(2.0, Interpolation::Lagrange6));
        let mut steepest = 0.0f32;
        for i in 1..=steps {
            let d = 2.0 + i as f64 * h;
            let read = line.read_with(d, Interpolation::Lagrange6);
            steepest = steepest.max((read - last.1).abs() / (d - last.0) as f32);
            last = (d, read);
        }
        assert!(steepest <= 10.0, "seed {seed}: a slope of {steepest} per sample");
    }
}

/// At gain 0 the all-pass is the delay line, from 2 samples up, at both
/// levels (delay.md, rule 9): the fallback is the same for both lines.
#[test]
fn allpass_with_no_gain_is_a_delay_at_both_levels() {
    for how in [Interpolation::CatmullRom, Interpolation::Lagrange6] {
        for d in [2.0, 2.5, 3.0, 3.4, 4.0, 4.6, 17.3] {
            let mut line = DelayLine::with_samples(64);
            let mut allpass = Allpass::with_samples(64);
            for i in 0..100 {
                let x = (i as f32 * 0.37).sin();
                assert_eq!(
                    allpass.tick_with(x, d, 0.0, how),
                    line.tick_with(x, d, how),
                    "{how:?} at {d}, frame {i}"
                );
            }
        }
    }
}

/// A crossfade between the two reads mixes them with linear gains: at mix
/// 0 it is the old read, at 1 the new, and between, the straight line
/// between the two. In the all-pass, the blended read feeds the loop.
#[test]
fn a_crossfade_mixes_the_two_reads() {
    for mix in [0.0, 0.25, 0.5, 1.0] {
        let mut old = DelayLine::with_samples(64);
        let mut new = DelayLine::with_samples(64);
        let mut both = DelayLine::with_samples(64);
        let mut ap_both = Allpass::with_samples(64);
        let mut ap_line = DelayLine::with_samples(64);
        for i in 0..60 {
            let x = (i as f32 * 0.61).sin();
            let a = old.tick_with(x, 7.4, Interpolation::CatmullRom);
            let b = new.tick_with(x, 7.4, Interpolation::Lagrange6);
            let y = both.tick_between(x, 7.4, Interpolation::CatmullRom, Interpolation::Lagrange6, mix);
            assert!((y - (a + mix * (b - a))).abs() < 1e-6, "mix {mix}, frame {i}");
            // At gain 0 the all-pass's blend is the line's.
            let z = ap_both.tick_between(x, 7.4, 0.0, Interpolation::CatmullRom, Interpolation::Lagrange6, mix);
            let w = ap_line.tick_between(x, 7.4, Interpolation::CatmullRom, Interpolation::Lagrange6, mix);
            assert_eq!(z, w, "all-pass, mix {mix}, frame {i}");
        }
    }
}

/// The plain `tick` and `read` are the Catmull-Rom reads, so every module
/// and effect that uses them sounds as before.
#[test]
fn the_plain_reads_are_catmull_rom() {
    let line = noisy_line();
    assert_eq!(line.read(9.7), line.read_with(9.7, Interpolation::CatmullRom));
    let mut plain = DelayLine::with_samples(64);
    let mut with = DelayLine::with_samples(64);
    for i in 0..50 {
        let x = (i as f32 * 0.5).cos();
        assert_eq!(plain.tick(x, 6.6), with.tick_with(x, 6.6, Interpolation::CatmullRom));
    }
}

/// A read from zero gives the input itself at no delay, a cubic's own value
/// below 1 sample, and from 1 sample up the read of `tick`, bit for bit. A
/// delay that is not a number is no delay.
#[test]
fn a_read_from_zero_reaches_the_input() {
    let input: Vec<f32> = (0..60).map(|i| (i as f32 * 0.7).sin()).collect();
    for delay in [0.0, -1.0, f64::NAN] {
        let mut line = DelayLine::new(0.01, RATE);
        for &x in &input {
            assert_eq!(line.tick_from_zero(x, delay), x);
        }
    }
    // Any cubic is read back exactly between its samples.
    let cubic = |t: f64| 0.3 - 0.2 * t + 0.05 * t * t - 0.004 * t * t * t;
    for delay in [0.1, 0.25, 0.5, 0.9] {
        let mut line = DelayLine::new(0.01, RATE);
        for n in 0..12 {
            let y = f64::from(line.tick_from_zero(cubic(f64::from(n)) as f32, delay));
            let want = cubic(f64::from(n) - delay);
            assert!(n < 3 || (y - want).abs() < 1e-5, "{y} and {want}, delay {delay}");
        }
    }
    for delay in [1.0, 1.4, 13.0, 1e9] {
        let (mut from_zero, mut plain) = (DelayLine::new(0.01, RATE), DelayLine::new(0.01, RATE));
        for &x in &input {
            assert_eq!(
                from_zero.tick_from_zero(x, delay),
                plain.tick(x, delay),
                "delay {delay}"
            );
        }
    }
}

/// Below 1 sample the read keeps the treble: within 1 dB up to 15 kHz at
/// 48 kHz, where a straight line would lose 5 dB halfway.
#[test]
fn a_read_from_zero_keeps_the_treble() {
    for hz in [5_000.0, 10_000.0, 15_000.0] {
        for delay in [0.1, 0.25, 0.5, 0.75, 0.9] {
            let mut line = DelayLine::new(0.01, 48_000.0);
            let mut power = 0.0;
            for n in 0..4_803 {
                let x = (core::f64::consts::TAU * hz * f64::from(n) / 48_000.0).sin();
                let y = f64::from(line.tick_from_zero(x as f32, delay));
                if n >= 3 {
                    power += y * y / 4_800.0;
                }
            }
            let level = 10.0 * (2.0 * power).log10();
            assert!(level.abs() < 1.0, "{level} dB at {hz} Hz, delay {delay}");
        }
    }
}

/// The two reads meet at 1 sample: just below and just above it, a read from
/// zero gives nearly the same value.
#[test]
fn a_read_from_zero_has_no_step_at_one_sample() {
    let read = |delay: f64| {
        let mut line = DelayLine::new(0.01, RATE);
        (0..60)
            .map(|i| line.tick_from_zero((i as f32 * 0.7).sin(), delay))
            .last()
            .unwrap()
    };
    let (below, at, above) = (read(1.0 - 1e-5), read(1.0), read(1.0 + 1e-5));
    assert!(
        (below - at).abs() < 2e-5 && (above - at).abs() < 2e-5,
        "{below} {at} {above}"
    );
}

/// Every whole-sample read of `line`, at each age it can read before a write.
fn all_reads(line: &DelayLine) -> Vec<f32> {
    (2..=line.max_samples()).map(|age| line.read(age as f64)).collect()
}

/// A line that has wrapped with noise in it reads 0 everywhere after a
/// reset, equals a new line, and plays on as a new line does, bit for bit,
/// though the reset clears no sample.
#[test]
fn a_reset_line_plays_as_a_new_one() {
    let mut used = noisy_line();
    let mut new = DelayLine::with_samples(used.max_samples());
    for i in 0..3 * used.max_samples() {
        used.write((i as f32 * 0.7).sin());
    }
    assert!(all_reads(&used).iter().all(|&x| x != 0.0), "full of sound");
    used.reset();
    assert!(all_reads(&used).iter().all(|&x| x == 0.0));
    assert_eq!(used, new);
    for i in 0..3 * new.max_samples() {
        let x = (i as f32 * 0.31).cos();
        let delay = 1.0 + (i as f64 * 1.37) % new.max_samples() as f64;
        for how in [Interpolation::CatmullRom, Interpolation::Lagrange6] {
            assert_eq!(
                used.read_with(delay, how).to_bits(),
                new.read_with(delay, how).to_bits()
            );
        }
        assert_eq!(used.tick(x, delay).to_bits(), new.tick(x, delay).to_bits(), "{i}");
        assert_eq!(all_reads(&used), all_reads(&new), "{i}");
    }
}

/// A copy over a line full of other sound reads as its source, whether the
/// source has just started, has written its last slot, or has wrapped, and
/// plays on as it does.
#[test]
fn a_copy_reads_as_its_source_at_every_fill() {
    let length = 32;
    for written in 0..3 * length {
        let mut source = DelayLine::with_samples(length);
        for i in 0..written {
            source.write((i + 1) as f32);
        }
        let mut copy = DelayLine::with_samples(length);
        for i in 0..2 * length {
            copy.write(-((i + 1) as f32));
        }
        assert!(copy.copy_from(&source));
        assert_eq!(copy, source, "{written} written");
        for i in 0..2 * length {
            assert_eq!(all_reads(&copy), all_reads(&source), "{written} written, then {i}");
            copy.write(i as f32);
            source.write(i as f32);
        }
    }
}
