use super::*;
use crate::filter::svf;

const RATE: f32 = 48_000.0;

/// A test signal: two sines, one low and one near the top of the band.
fn input(n: usize) -> f32 {
    let t = n as f32 / RATE;
    0.5 * (core::f32::consts::TAU * 220.0 * t).sin() + 0.3 * (core::f32::consts::TAU * 17_000.0 * t).sin()
}

/// The level, in dB, that low-pass `k` (0 before the octave up, 1 before the
/// fifth up) passes a steady sine at `share` of the sample rate.
fn low_pass_db(k: usize, share: f64) -> f32 {
    let intervals = Intervals::new(RATE);
    let mut sections = intervals.sections[k];
    let coefficients = intervals.coefficients[k];
    let (mut power_in, mut power_out) = (0.0f64, 0.0f64);
    for n in 0..48_000 {
        let x = (core::f64::consts::TAU * share * n as f64).sin() as f32;
        let mut y = x;
        for (section, &c) in sections.iter_mut().zip(&coefficients) {
            y = section.tick(y, c).low;
        }
        if n >= 24_000 {
            power_in += f64::from(x) * f64::from(x);
            power_out += f64::from(y) * f64::from(y);
        }
    }
    (10.0 * (power_out / power_in).log10()) as f32
}

/// The low-passes are 8th-order Butterworths at `0.45 f_s / ratio`, four
/// SVF sections each, and pass each frequency as the sections' own
/// responses say, within 0.1 dB. Before the octave up, 0.3 f_s is at least
/// 30 dB down and 0.45 f_s at least 45 dB down; before the fifth up, 0.4 f_s
/// is at least 45 dB down (delay-effect.md, rule 24, criterion 21).
#[test]
fn the_low_passes_cut_what_would_fold() {
    for (k, cutoff) in [(0, 0.225_f32), (1, 0.3)] {
        for share in [0.05_f32, 0.1, 0.2, cutoff, 1.1 * cutoff] {
            let wanted: f32 = butterworth_dampings::<4>()
                .iter()
                .map(|&d| svf::magnitude_db(svf::Response::Low, cutoff * RATE, d, share * RATE, RATE))
                .sum();
            let measured = low_pass_db(k, f64::from(share));
            assert!(
                (measured - wanted).abs() < 0.1,
                "low-pass {k} at {share} f_s: {measured} dB, wanted {wanted} dB"
            );
        }
    }
    assert!(low_pass_db(0, 0.3) <= -30.0, "{}", low_pass_db(0, 0.3));
    assert!(low_pass_db(0, 0.45) <= -45.0, "{}", low_pass_db(0, 0.45));
    assert!(low_pass_db(1, 0.4) <= -45.0, "{}", low_pass_db(1, 0.4));
}

/// The low-passes delay a shifted copy a little at low frequencies: 3
/// samples before the octave up and about 2 before the fifth up, their
/// impulse responses' centres. The octave down has none (delay-effect.md,
/// rule 23).
#[test]
fn the_low_passes_delay_by_a_few_samples() {
    let intervals = Intervals::new(RATE);
    for (k, wanted) in [(0, 3.0), (1, 1.86)] {
        let mut sections = intervals.sections[k];
        let coefficients = intervals.coefficients[k];
        let (mut sum, mut moment) = (0.0f64, 0.0f64);
        for n in 0..4096 {
            let mut y = if n == 0 { 1.0 } else { 0.0 };
            for (section, &c) in sections.iter_mut().zip(&coefficients) {
                y = section.tick(y, c).low;
            }
            sum += f64::from(y);
            moment += n as f64 * f64::from(y);
        }
        let centre = moment / sum;
        assert!((centre - wanted).abs() < 0.01, "low-pass {k}: {centre} samples");
    }
}

/// The outputs come in the order of [`RATIOS`]: the octave down is its own
/// shifter on the input itself, bit for bit, and the two that shift up
/// differ from shifters on the plain input, since a low-pass comes first.
#[test]
fn the_outputs_follow_the_ratios() {
    let mut intervals = Intervals::new(RATE);
    let mut plain = RATIOS.map(|ratio| PitchShifter::new(ratio, WINDOW_SECONDS, RATE));
    let mut differs = [false; 2];
    for n in 0..9_600 {
        let x = input(n);
        let shifted = intervals.tick(x);
        let alone = plain.each_mut().map(|shifter| shifter.tick(x));
        assert_eq!(shifted[2].to_bits(), alone[2].to_bits(), "frame {n}");
        for k in 0..2 {
            differs[k] |= shifted[k] != alone[k];
        }
    }
    assert_eq!(differs, [true; 2]);
}

/// The mean is the shifters' own, 1441 samples at 48 kHz, and the heap
/// holds the three buffers.
#[test]
fn the_mean_and_the_heap_are_the_shifters() {
    let intervals = Intervals::new(RATE);
    assert_eq!(intervals.mean(), 1441.0);
    let one = PitchShifter::new(2.0, WINDOW_SECONDS, RATE).heap_bytes();
    assert!(one > 2878 * 4, "{one}");
    assert_eq!(intervals.heap_bytes(), 3 * one);
}

/// A copy taken mid-run plays on exactly as the original, and a reset
/// plays as a new one.
#[test]
fn a_copy_plays_on_and_a_reset_starts_again() {
    let mut first = Intervals::new(RATE);
    (0..6_000).for_each(|n| {
        first.tick(input(n));
    });
    let mut copy = Intervals::new(RATE);
    assert!(copy.copy_from(&first));
    for n in 6_000..12_000 {
        let (a, b) = (first.tick(input(n)), copy.tick(input(n)));
        assert!(a.iter().zip(&b).all(|(a, b)| a.to_bits() == b.to_bits()), "frame {n}");
    }
    first.reset();
    assert_eq!(first, Intervals::new(RATE));
}

/// A copy from parts made at another rate is refused and changes nothing.
#[test]
fn a_copy_from_another_rate_is_refused() {
    let mut mine = Intervals::new(RATE);
    let mut other = Intervals::new(44_100.0);
    (0..100).for_each(|n| {
        other.tick(input(n));
    });
    assert!(!mine.copy_from(&other));
    assert_eq!(mine, Intervals::new(RATE));
}
