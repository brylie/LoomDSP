use super::*;
use crate::fft::{Complex, Fft};

const RATE: f32 = 48_000.0;
/// The window the Delay's Shimmer uses (delay-effect.md, rule 25).
const WINDOW: f32 = 0.06;
/// Shimmer's three ratios.
const RATIOS: [f64; 3] = [2.0, 1.5, 0.5];

/// The window is the line's longest delay less 2, and the mean is half of it
/// past 2: 2878 and 1441 samples at 48 kHz.
#[test]
fn the_window_and_mean_come_from_the_line() {
    let shifter = PitchShifter::new(2.0, WINDOW, RATE);
    assert_eq!(shifter.window(), 2878.0);
    assert_eq!(shifter.mean(), 1441.0);
    // At 22.05 kHz the window is odd, so the mean falls between samples.
    let odd = PitchShifter::new(2.0, WINDOW, 22_050.0);
    assert_eq!(odd.window(), 1321.0);
    assert_eq!(odd.mean(), 662.5);
}

/// Between wraps, each head's delay moves by exactly `1 - r` every frame, in
/// `f64`, and the heads stay exactly W/2 apart (Dattorro 1997, Part 2,
/// section 4.4.3): so each reads at exactly r times the speed.
#[test]
fn each_head_moves_by_exactly_1_minus_r() {
    for ratio in RATIOS {
        let mut shifter = PitchShifter::new(ratio, WINDOW, RATE);
        let half = shifter.window() / 2.0;
        let mut last = shifter.delays();
        for frame in 0..20_000 {
            shifter.tick(0.0);
            let now = shifter.delays();
            for head in 0..2 {
                let step = now[head] - last[head];
                let wrapped = (step - (1.0 - ratio)).abs() == shifter.window();
                assert!(
                    step == 1.0 - ratio || wrapped,
                    "ratio {ratio}, frame {frame}, head {head}: step {step}"
                );
            }
            let apart = (now[1] - now[0]).abs();
            assert!(apart == half, "ratio {ratio}, frame {frame}: {apart} apart");
            last = now;
        }
    }
}

/// The levels sum to 1, and a head's level on the frames either side of its
/// wrap is at most `sin²(π |1 - r| / W)` within f32 rounding, about
/// 1.2·10⁻⁶ at an octave up at 48 kHz: a wrap is never heard. The level is
/// an f32, whose step near 1 is far coarser than the bound's own error, so
/// the check allows one `f32::EPSILON`; it runs at 44.1 kHz too, where the
/// window is not a multiple of the step.
#[test]
fn a_head_is_silent_where_it_wraps() {
    for (ratio, rate) in RATIOS.into_iter().flat_map(|ratio| [(ratio, RATE), (ratio, 44_100.0)]) {
        let mut shifter = PitchShifter::new(ratio, WINDOW, rate);
        let bound = (core::f64::consts::PI * (1.0 - ratio).abs() / shifter.window())
            .sin()
            .powi(2) as f32;
        let mut wraps = 0;
        let (mut last_delays, mut last_levels) = (shifter.delays(), shifter.levels());
        for frame in 0..20_000 {
            shifter.tick(0.0);
            let (delays, levels) = (shifter.delays(), shifter.levels());
            assert_eq!(levels[0] + levels[1], 1.0, "ratio {ratio} at {rate} Hz, frame {frame}");
            for head in 0..2 {
                if (delays[head] - last_delays[head]).abs() > 1.0 {
                    wraps += 1;
                    assert!(
                        last_levels[head] <= bound + f32::EPSILON && levels[head] <= bound + f32::EPSILON,
                        "ratio {ratio} at {rate} Hz, frame {frame}, head {head}: levels {} and {}, bound {bound}",
                        last_levels[head],
                        levels[head]
                    );
                }
            }
            (last_delays, last_levels) = (delays, levels);
        }
        assert!(wraps > 4, "ratio {ratio} at {rate} Hz: {wraps} wraps");
        assert!(bound < 1.5e-6, "{bound}");
    }
}

/// The level-weighted mean of the two heads' delays, over one whole cycle of
/// the window, is exactly `2 + W / 2`, also on the frame grid.
#[test]
fn the_mean_delay_is_half_the_window_past_2() {
    for ratio in RATIOS {
        let mut shifter = PitchShifter::new(ratio, WINDOW, RATE);
        let frames = (shifter.window() / (1.0 - ratio).abs()).round() as usize;
        let mut sum = 0.0;
        for _ in 0..frames {
            let (delays, levels) = (shifter.delays(), shifter.levels());
            sum += f64::from(levels[0]) * delays[0] + f64::from(levels[1]) * delays[1];
            shifter.tick(0.0);
        }
        let mean = sum / frames as f64;
        assert!((mean - shifter.mean()).abs() < 1e-3, "ratio {ratio}: {mean}");
    }
}

/// The frequency of the strongest bin of `signal`, Hann-windowed.
fn strongest(signal: &[f32]) -> f64 {
    let fft = Fft::new(signal.len());
    let n = signal.len() as f64;
    let mut data: Vec<Complex> = signal
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let hann = 0.5 - 0.5 * (core::f64::consts::TAU * i as f64 / n).cos();
            Complex::new(f64::from(x) * hann, 0.0)
        })
        .collect();
    fft.forward(&mut data);
    let (bin, _) = data[..signal.len() / 2]
        .iter()
        .enumerate()
        .map(|(k, c)| (k, c.re.hypot(c.im)))
        .fold((0, 0.0), |best, now| if now.1 > best.1 { now } else { best });
    bin as f64 * f64::from(RATE) / n
}

/// A steady 440 Hz tone comes out as lines `2 |1 - r| f_s / W` apart, at
/// `440 + k` times that, and the strongest is the line nearest r × 440 Hz:
/// 873.7 Hz for an octave up, 656.9 Hz for a fifth up, and 223.2 Hz for an
/// octave down. The FFT is 0.68 s long, so the lines resolve.
#[test]
fn the_strongest_line_is_the_one_nearest_the_shifted_tone() {
    for ratio in RATIOS {
        let mut shifter = PitchShifter::new(ratio, WINDOW, RATE);
        let out: Vec<f32> = (0..48_000 + 32_768)
            .map(|n| shifter.tick((core::f64::consts::TAU * 440.0 * n as f64 / f64::from(RATE)).sin() as f32 * 0.5))
            .collect();
        let peak = strongest(&out[48_000..]);
        let spacing = 2.0 * (1.0 - ratio).abs() * f64::from(RATE) / shifter.window();
        let wanted = 440.0 * ratio;
        let k = ((wanted - 440.0) / spacing).round();
        let line = 440.0 + k * spacing;
        assert!(
            (peak - line).abs() < spacing / 4.0,
            "ratio {ratio}: strongest at {peak} Hz, the line nearest {wanted} Hz is {line} Hz"
        );
    }
}

/// `copy_from` takes the buffer and the heads, so the copy plays on exactly
/// as the original, and refuses a shifter with another ratio or window.
#[test]
fn a_copy_plays_on_as_the_original() {
    let mut first = PitchShifter::new(1.5, WINDOW, RATE);
    for n in 0..5_000 {
        first.tick((n as f32 * 0.03).sin());
    }
    let mut copy = PitchShifter::new(1.5, WINDOW, RATE);
    assert!(copy.copy_from(&first));
    for n in 0..5_000 {
        let x = (n as f32 * 0.07).sin();
        assert_eq!(first.tick(x).to_bits(), copy.tick(x).to_bits());
    }
    assert!(!PitchShifter::new(2.0, WINDOW, RATE).copy_from(&first));
    assert!(!PitchShifter::new(1.5, 0.05, RATE).copy_from(&first));
    // A reset clears the buffer and puts the heads back.
    copy.reset();
    assert_eq!(copy.delays()[0], copy.mean());
    assert_eq!(copy.tick(0.0), 0.0);
}

/// A sample that is not finite is written as 0, so it never comes out.
#[test]
fn a_bad_sample_is_written_as_0() {
    let mut shifter = PitchShifter::new(2.0, WINDOW, RATE);
    shifter.tick(f32::NAN);
    shifter.tick(f32::INFINITY);
    for _ in 0..10_000 {
        assert!(shifter.tick(0.0).is_finite());
    }
}

/// The window and mean worked out with no buffer are those of a shifter
/// built at that rate.
#[test]
fn the_mean_is_known_before_the_shifter() {
    for rate in [22_050.0, 44_100.0, 48_000.0, 96_000.0] {
        for seconds in [0.01, 0.06, 0.1] {
            let shifter = PitchShifter::new(2.0, seconds, rate);
            assert_eq!(PitchShifter::window_for(seconds, rate), shifter.window());
            assert_eq!(PitchShifter::mean_for(seconds, rate), shifter.mean());
        }
    }
}
