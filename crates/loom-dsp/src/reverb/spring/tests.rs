use super::*;
use crate::fft::{Complex, Fft};
use crate::random::Rng;

/// The rates the spec's chirp criterion names.
const RATES: [f64; 3] = [44_100.0, 48_000.0, 96_000.0];

/// The group delay at every bin of `h`, in samples, as
/// `Re(FFT(n h) / FFT(h))`, with the frequency of each bin in Hz. Exact for an
/// impulse response that has died away within `h`.
fn group_delays(h: &[f32], sample_rate: f64) -> Vec<(f64, f64)> {
    let size = h.len().next_power_of_two();
    let fft = Fft::new(size);
    let mut plain = vec![Complex::default(); size];
    let mut ramped = vec![Complex::default(); size];
    for (n, &x) in h.iter().enumerate() {
        plain[n] = Complex::new(f64::from(x), 0.0);
        ramped[n] = Complex::new(n as f64 * f64::from(x), 0.0);
    }
    fft.forward(&mut plain);
    fft.forward(&mut ramped);
    (1..size / 2)
        .map(|bin| {
            let (b, a) = (plain[bin], ramped[bin]);
            let power = b.re * b.re + b.im * b.im;
            let delay = (a.re * b.re + a.im * b.im) / power;
            (bin as f64 * sample_rate / size as f64, delay)
        })
        .collect()
}

/// The damping low-pass at 8 kHz, as damping 0 sets it (rule 17).
fn open_damping(sample_rate: f64) -> Coefficients {
    Coefficients::new(8000.0, crate::reverb::BUTTERWORTH, sample_rate as f32)
}

/// The stretch puts f_C within 10% of 4.5 kHz at every usual rate, with the
/// spec's k (rule 17).
#[test]
fn the_stretch_puts_f_c_near_4_5_khz() {
    for (rate, k) in [
        (44_100.0, 5),
        (48_000.0, 5),
        (88_200.0, 10),
        (96_000.0, 11),
        (192_000.0, 21),
    ] {
        assert_eq!(stretch(rate), k, "{rate} Hz");
        let f_c = transition(rate);
        assert!((f_c / TRANSITION_HZ - 1.0).abs() < 0.1, "{rate} Hz: f_C {f_c}");
    }
    for (rate, k) in [
        (44_100.0, 1),
        (48_000.0, 1),
        (88_200.0, 2),
        (96_000.0, 2),
        (192_000.0, 4),
    ] {
        assert_eq!(high_stretch(rate), k, "{rate} Hz");
    }
}

/// The high loop's group delay in seconds over 0 to 24 kHz is the same at
/// 96 and 192 kHz as at 48 kHz, and at 88.2 kHz as at 44.1 kHz, so its
/// chirps keep their shape at every rate (rule 17).
#[test]
fn the_high_loop_keeps_its_shape_at_every_rate() {
    let seconds = |rate: f64, hz: f64| {
        let cascade = Cascade::new(HIGH_COEFFICIENT, high_stretch(rate), HIGH_STAGES);
        cascade.delay_at(core::f64::consts::TAU * hz / rate) / rate
    };
    for hz in (0..=24).map(|khz| f64::from(khz) * 1000.0) {
        for (base, rate) in [(48_000.0, 96_000.0), (48_000.0, 192_000.0), (44_100.0, 88_200.0)] {
            let (want, got) = (seconds(base, hz.min(base / 2.0)), seconds(rate, hz.min(base / 2.0)));
            assert!(
                (got / want - 1.0).abs() < 1e-6,
                "{hz} Hz at {rate} Hz: {got} s against {want} s"
            );
        }
    }
    assert!((seconds(48_000.0, 0.0) * 1000.0 - 3.333).abs() < 0.001, "3.33 ms at DC");
}

/// A cascade's group delay, measured from its impulse response, follows
/// Parker's eq. 4 for both loops' cascades, within a sample where the
/// response is not faint.
#[test]
fn the_cascade_follows_eq_4() {
    let rate = 48_000.0;
    for (coefficient, k, stages) in [(LOW_COEFFICIENT, 5, LOW_STAGES), (HIGH_COEFFICIENT, 1, 40)] {
        let mut cascade = Cascade::new(coefficient, k, stages);
        let h: Vec<f32> = (0..16_384)
            .map(|n| cascade.tick(if n == 0 { 1.0 } else { 0.0 }))
            .collect();
        for (hz, measured) in group_delays(&h, rate) {
            if hz > 0.95 * transition(rate) {
                break;
            }
            let expected = cascade.delay_at(core::f64::consts::TAU * hz / rate);
            assert!(
                (measured - expected).abs() < 1.0,
                "a {coefficient}, {hz} Hz: {measured} against {expected}"
            );
        }
    }
    let low = Cascade::new(LOW_COEFFICIENT, 5, LOW_STAGES);
    // About 2 ms at 0 Hz and 33 ms at f_C, at 48 kHz (rule 17).
    // The coefficients are f32, so 0.6 is not exact.
    assert!((low.delay_at(0.0) - 100.0).abs() < 1e-3);
    assert!((low.delay_at(core::f64::consts::PI / 5.0) - 1600.0).abs() < 1e-3);
    assert!((Cascade::new(HIGH_COEFFICIENT, 1, 40).delay_at(0.0) - 160.0).abs() < 1e-3);
}

/// One low loop and its low-pass, as a side of the spring runs them, at
/// `rate`, round trip `round_trip` samples and gain `gain`. Returns the
/// output for `frames` frames after a click, and T_loop in samples.
fn low_loop_click(rate: f64, round_trip: f64, gain: f32, frames: usize) -> (Vec<f32>, f64) {
    let k = stretch(rate);
    let mut chain = Loop::new(Cascade::new(LOW_COEFFICIENT, k, LOW_STAGES), round_trip as usize + 8);
    let low_pass = butterworth_dampings::<LOW_PASS_SECTIONS>()
        .map(|damping| Coefficients::new(transition(rate) as f32, damping, rate as f32));
    let mut sections = [Svf::new(); LOW_PASS_SECTIONS];
    let damping = open_damping(rate);
    let out = (0..frames)
        .map(|n| {
            let write = chain.tick(if n == 0 { INPUT_GAIN } else { 0.0 }, round_trip, gain, damping);
            OUTPUT_GAIN
                * sections
                    .iter_mut()
                    .zip(low_pass)
                    .fold(write, |y, (section, c)| section.tick(y, c).low)
        })
        .collect();
    let t_loop = round_trip + chain.cascade().delay_at(0.0);
    (out, t_loop)
}

/// A click gives chirps whose peak group delay is at f_C, within 10% of
/// 4.5 kHz, at 44.1, 48, and 96 kHz. The echoes repeat every T_loop, the
/// round trip plus the cascade's delay at 0 Hz, and alternate in sign, since
/// the feedback is subtracted (rule 17).
#[test]
fn a_click_chirps_at_f_c_and_repeats_every_loop_alternating() {
    for rate in RATES {
        let round_trip = (0.08 * rate).round();
        let (out, t_loop) = low_loop_click(rate, round_trip, 0.8, (4.5 * (0.08 * rate + 400.0)) as usize);
        // The first chirp, which a click gives at once.
        let first = &out[..t_loop as usize];
        let peak = group_delays(first, rate)
            .into_iter()
            .filter(|&(hz, _)| (500.0..1.5 * TRANSITION_HZ).contains(&hz))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!(
            (peak.0 / TRANSITION_HZ - 1.0).abs() < 0.1,
            "{rate} Hz: peak at {} Hz",
            peak.0
        );

        // Below 200 Hz each echo is a smooth bump: two one-poles at 200 Hz.
        let pole = (-core::f64::consts::TAU * 200.0 / rate).exp();
        let (mut one, mut two) = (0.0, 0.0);
        let smooth: Vec<f64> = out
            .iter()
            .map(|&x| {
                one = f64::from(x) + pole * (one - f64::from(x));
                two = one + pole * (two - one);
                two
            })
            .collect();
        let mut places = Vec::new();
        for echo in 0..4 {
            let centre = echo as f64 * t_loop;
            let from = (centre - t_loop / 2.0).max(0.0) as usize;
            let to = (centre + t_loop / 2.0) as usize;
            let (place, value) = (from..to)
                .map(|n| (n, smooth[n]))
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .unwrap();
            let sign = if echo % 2 == 0 { 1.0 } else { -1.0 };
            assert!(value * sign > 0.0, "{rate} Hz, echo {echo}: {value}");
            places.push(place as f64);
        }
        for pair in places.windows(2) {
            let spacing = pair[1] - pair[0];
            assert!(
                (spacing / t_loop - 1.0).abs() < 0.01,
                "{rate} Hz: spacing {spacing} against T_loop {t_loop}"
            );
        }
    }
}

/// The low-pass after the low loop: its impulse response sums to at most
/// 1.75 in size at every rate, as rule 17's bound takes it.
#[test]
fn the_low_pass_sums_to_at_most_1_75() {
    for rate in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        let low_pass = butterworth_dampings::<LOW_PASS_SECTIONS>()
            .map(|damping| Coefficients::new(transition(rate) as f32, damping, rate as f32));
        let mut sections = [Svf::new(); LOW_PASS_SECTIONS];
        let sum: f64 = (0..200_000)
            .map(|n| {
                let x = if n == 0 { 1.0 } else { 0.0 };
                let y = sections
                    .iter_mut()
                    .zip(low_pass)
                    .fold(x, |y, (section, c)| section.tick(y, c).low);
                f64::from(y.abs())
            })
            .sum();
        assert!(sum <= 1.75, "{rate} Hz: {sum}");
    }
}

/// The settings for a spring at `rate` with every round trip at full size,
/// the decay `decay` seconds, and the modulation's peak `depth` samples.
fn settings(spring: &Spring, rate: f64, decay: f64, depth: f64) -> SpringSettings {
    let low = 0.08 * rate;
    let mut round_trips = [[0.0; 2]; 2];
    let mut gains = [[0.0; 2]; 2];
    for side in 0..2 {
        let longer = if side == 0 { 1.0 } else { 1.07 };
        round_trips[side] = [low * longer, 0.71 * low * longer];
        for which in 0..2 {
            let t_loop = (round_trips[side][which] + spring.loop_at(side, which).cascade().delay_at(0.0)) / rate;
            gains[side][which] = 10f64.powf(-3.0 * t_loop / decay) as f32;
        }
    }
    SpringSettings {
        round_trips,
        gains,
        damping: open_damping(rate),
        depth,
    }
}

/// A spring at `rate` with room for full size and 0.5 ms of modulation.
fn spring(rate: f64) -> Spring {
    let longest = |seconds: f64| (seconds * rate).ceil() as usize + (0.0005 * rate).ceil() as usize + 8;
    let low = 0.08 * 1.07;
    Spring::new(rate, [[longest(low), longest(0.71 * low)]; 2], [[1, 2], [3, 4]])
}

/// Full-scale noise, then huge and non-finite input, at a 60 s decay with
/// full modulation: the wet signal stays within rule 17's 59.2, no loop
/// holds more than 2, and once the input stops the spring falls silent
/// (rules 16 and 17).
#[test]
fn the_wet_signal_stays_within_its_bound() {
    let rate = 48_000.0;
    let mut spring = spring(rate);
    let settings = settings(&spring, rate, 60.0, 0.0005 * rate);
    let mut noise = Rng::new(11);
    let mut most = 0.0f32;
    for n in 0..20 * 48_000 {
        let input = match n % 4000 {
            0 => [f32::MAX, -f32::MAX].map(crate::guard),
            1 => [f32::NAN, f32::INFINITY].map(crate::guard),
            _ => [noise.draw() * 2.0 - 1.0, noise.draw() * 2.0 - 1.0],
        };
        let wet = spring.tick(input, &settings);
        for x in wet {
            assert!(x.is_finite(), "frame {n}");
            most = most.max(x.abs());
        }
        for side in 0..2 {
            for which in [LOW, HIGH] {
                assert!(spring.loop_at(side, which).newest().abs() <= 2.0, "frame {n}");
            }
        }
    }
    assert!(most <= 59.2, "{most}");
    let mut quiet = settings;
    quiet.gains = [[0.5; 2]; 2];
    let mut last = 1.0f32;
    for _ in 0..4 * 48_000 {
        let wet = spring.tick([0.0; 2], &quiet);
        last = wet[0].abs().max(wet[1].abs());
    }
    assert!(last < 1e-6, "the spring falls silent: {last}");
}

/// A DC offset held at the input at a 60 s decay does not build up: the
/// subtracted feedback gives each loop `1 / (1 + g)` at 0 Hz, so the output's
/// DC is about half the input's, not tens of dB above it (rule 17, ruling R2).
#[test]
fn a_dc_offset_does_not_build_up() {
    let rate = 48_000.0;
    let mut spring = spring(rate);
    let settings = settings(&spring, rate, 60.0, 0.0);
    let offset = 0.5;
    let frames = 30 * 48_000;
    let mut sum = [0.0f64; 2];
    for n in 0..frames {
        let wet = spring.tick([offset; 2], &settings);
        if n >= frames - 48_000 {
            for (sum, x) in sum.iter_mut().zip(wet) {
                *sum += f64::from(x);
            }
        }
    }
    for dc in sum.map(|sum| sum / 48_000.0) {
        // About (1 + 0.1) / 2 of the input.
        assert!(dc > 0.0 && dc < 0.6 * f64::from(offset), "DC {dc}");
    }
}

/// A copy plays on bit for bit as the original, a reset is a new spring, and
/// a spring made with other lengths refuses a copy and is left as it was.
#[test]
fn copy_and_reset() {
    let rate = 48_000.0;
    let mut a = spring(rate);
    let settings = settings(&a, rate, 2.8, 0.0005 * rate);
    for n in 0..30_000 {
        a.tick([(n as f32 * 0.05).sin() * 0.3, 0.1], &settings);
    }
    let mut b = spring(rate);
    assert!(b.copy_from(&a));
    for _ in 0..30_000 {
        let (x, y) = (a.tick([0.0; 2], &settings), b.tick([0.0; 2], &settings));
        assert_eq!(x.map(f32::to_bits), y.map(f32::to_bits));
    }
    a.reset();
    assert_eq!(a, spring(rate));
    let other = Spring::new(rate, [[5000, 4000]; 2], [[1, 2], [3, 4]]);
    assert!(!b.copy_from(&other));
    assert!(!b.copy_from(&spring(96_000.0)));
    let lines: usize = (0..2)
        .flat_map(|side| [LOW, HIGH].map(|which| (side, which)))
        .map(|(side, which)| (a.loop_at(side, which).longest() + 4) * 4)
        .sum();
    let cascades = 2 * (stretch(rate) * LOW_STAGES + high_stretch(rate) * HIGH_STAGES) * 4;
    assert_eq!(a.heap_bytes(), lines + cascades);
}

/// A value past the range of an `f32` inside the cascade clears it when its
/// place is read again, and it plays on from silence.
#[test]
fn a_cascade_that_overflows_clears() {
    let mut cascade = Cascade::new(0.6, 1, 4);
    assert!(cascade.tick(f32::MAX).is_finite());
    cascade.tick(-f32::MAX);
    assert!(
        cascade.memory.iter().any(|v| !v.is_finite()),
        "a stored value overflowed"
    );
    // With a stretch of 1 the next frame reads it.
    assert_eq!(cascade.tick(0.0), 0.0);
    assert!(cascade.memory.iter().all(|&v| v == 0.0));
    assert_eq!(cascade.tick(0.0), 0.0);
    // Four stages with nothing stored each give a times their input.
    assert!((cascade.tick(1.0) - 0.6f32.powi(4)).abs() < 1e-6);
}

/// The four cascades run together give, bit for bit, what each gives on its
/// own, at 48, 96, and 192 kHz, with inputs within ±1, tiny inputs near the
/// flush level, and huge ones that overflow, so the flushes and the clearing
/// after an overflow run in step too.
#[test]
fn cascades_together_play_as_each_alone() {
    for rate in [48_000.0, 96_000.0, 192_000.0] {
        let mut together = Spring::new(rate, [[100; 2]; 2], [[1, 2], [3, 4]]).loops;
        let mut alone = together.clone();
        let mut rng = Rng::new(9);
        for _ in 0..2000 {
            let inputs: [[f32; 2]; 2] = core::array::from_fn(|_| {
                core::array::from_fn(|_| {
                    let x = 2.0 * rng.draw() - 1.0;
                    match (rng.draw() * 20.0) as u32 {
                        0 => x * 3e38,
                        1..=4 => x * 1e-19,
                        _ => x,
                    }
                })
            });
            let got = cascades_together(&mut together, inputs);
            for side in 0..2 {
                for which in [LOW, HIGH] {
                    let expected = alone[side][which].cascade.tick(inputs[side][which]);
                    assert_eq!(
                        got[side][which].to_bits(),
                        expected.to_bits(),
                        "{rate} Hz, {side} {which}"
                    );
                }
            }
        }
        assert_eq!(together, alone, "{rate} Hz");
    }
}

/// A steady input too small to matter enters an empty loop's cascade as 0,
/// and one just above the flush level, 1e-19, entering empty stages, is
/// flushed after 64 stages, where it is still a normal number, so the
/// 80-stage chain never passes a subnormal and gives exactly 0.
#[test]
fn a_tiny_input_never_shrinks_into_a_subnormal() {
    let damping = Coefficients::new(8000.0, core::f32::consts::SQRT_2, 48_000.0);
    let mut spring_loop = Loop::new(Cascade::new(LOW_COEFFICIENT, 5, LOW_STAGES), 100);
    for _ in 0..1000 {
        assert_eq!(spring_loop.feed(1e-30, 50.0, 0.9, damping).to_bits(), 0);
        let passed = spring_loop.cascade.tick(0.0);
        assert_eq!(spring_loop.store(passed).to_bits(), 0);
    }
    // 1e-19 times 0.6^64 is about 6e-34, normal, and below the flush level.
    assert!(1e-19 * 0.6f32.powi(64) > f32::MIN_POSITIVE);
    // Into empty stages each stage passes on 0.6 times what it takes; with no
    // flush, 80 stages would give about 1.8e-37.
    let mut cascade = Cascade::new(LOW_COEFFICIENT, 1, LOW_STAGES);
    assert_eq!(cascade.tick(1e-19).to_bits(), 0);
}
