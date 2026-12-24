use super::*;
use std::f64::consts::TAU;

/// One second of a sine at `hz`.
fn sine(hz: f64, rate: f64) -> Vec<f32> {
    (0..rate as usize)
        .map(|n| (TAU * hz * n as f64 / rate).sin() as f32)
        .collect()
}

/// `input` at the new rate.
fn convert(input: &[f32], from: f64, to: f64) -> Vec<f32> {
    let resampler = Resampler::new(from, to);
    let mut output = vec![0.0; resampler.output_frames(input.len())];
    resampler.process(input, 0, &mut output);
    output
}

/// The middle of a signal, away from the silence around it.
fn middle(samples: &[f32]) -> &[f32] {
    &samples[samples.len() / 4..samples.len() * 3 / 4]
}

/// The RMS of `samples` in decibels.
fn level(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    10.0 * (sum / samples.len() as f64).log10()
}

/// A tone in the pass band comes out as the same tone at the new rate, in
/// place: the same phase, so no delay, and the same level.
#[test]
fn the_pass_band_is_unchanged_and_not_delayed() {
    for (from, to) in [
        (48_000.0, 44_100.0),
        (44_100.0, 48_000.0),
        (44_100.0, 96_000.0),
        (96_000.0, 44_100.0),
        (8_000.0, 48_000.0),
        (384_000.0, 44_100.0),
    ] {
        let nyquist = f64::min(from, to) / 2.0;
        for share in [0.01, 0.3, 0.6, 0.9] {
            let hz = nyquist * share;
            let converted = convert(&sine(hz, from), from, to);
            let wanted = sine(hz, to);
            assert_eq!(converted.len(), wanted.len());
            let error: Vec<f32> = middle(&converted)
                .iter()
                .zip(middle(&wanted))
                .map(|(a, b)| a - b)
                .collect();
            let error = level(&error);
            assert!(error < -90.0, "{from} to {to} at {hz}: error {error} dB");
        }
    }
}

/// What the new rate cannot hold is gone, instead of folding back.
#[test]
fn the_stop_band_is_gone() {
    for (from, to) in [(48_000.0, 44_100.0), (96_000.0, 44_100.0), (384_000.0, 44_100.0)] {
        for share in [1.0, 1.02, 1.08] {
            let converted = convert(&sine(to / 2.0 * share, from), from, to);
            let level = level(middle(&converted));
            assert!(level < -98.0, "{from} to {to} at {share} of Nyquist: {level} dB");
        }
    }
}

/// A low tone at a higher rate has no images above the old Nyquist frequency.
#[test]
fn going_up_leaves_no_images() {
    let hz = 20_000.0;
    let converted = convert(&sine(hz, 44_100.0), 44_100.0, 96_000.0);
    let image = 44_100.0 - hz;
    let wave = |phase: f64| {
        let part: f64 = middle(&converted)
            .iter()
            .enumerate()
            .map(|(n, &x)| f64::from(x) * (TAU * image * n as f64 / 96_000.0 + phase).sin())
            .sum();
        2.0 * part / middle(&converted).len() as f64
    };
    let size = wave(0.0).hypot(wave(TAU / 4.0));
    assert!(20.0 * size.log10() < -85.0, "{size}");
}

/// The length in seconds is kept to the nearest frame, and a constant stays
/// where it is, at every fraction of a frame.
#[test]
fn length_and_level_are_kept() {
    let resampler = Resampler::new(48_000.0, 44_100.0);
    assert_eq!(resampler.output_frames(0), 0);
    assert_eq!(resampler.output_frames(48_000), 44_100);
    assert_eq!(resampler.output_frames(1), 1);
    assert_eq!(resampler.output_frames(100), 92);
    let converted = convert(&vec![0.5; 4_800], 48_000.0, 44_100.0);
    assert!(middle(&converted).iter().all(|x| (x - 0.5).abs() < 2e-5));
}

/// Equal rates copy the samples bit for bit.
#[test]
fn equal_rates_copy() {
    let input = sine(440.0, 8_000.0);
    assert_eq!(convert(&input, 48_000.0, 48_000.0), input);
}

/// Splitting the output into calls changes nothing, and neither does running
/// it again.
#[test]
fn any_split_gives_the_same_samples() {
    let input = sine(440.0, 8_000.0);
    let whole = convert(&input, 8_000.0, 44_100.0);
    let resampler = Resampler::new(8_000.0, 44_100.0);
    for block in [1, 77, 512] {
        let mut parts = vec![0.0; whole.len()];
        for (index, part) in parts.chunks_mut(block).enumerate() {
            resampler.process(&input, index * block, part);
        }
        assert_eq!(parts, whole, "block {block}");
    }
}

/// The length that is known without a resampler is the length a resampler has.
#[test]
fn the_length_is_known_without_a_resampler() {
    let rates = [8_000.0, 11_025.0, 44_100.0, 48_000.0, 48_001.0, 192_000.0, 384_000.0];
    for from in rates {
        for to in rates {
            let resampler = Resampler::new(from, to);
            for frames in [0, 1, 2, 7, 44_101, 86_400_000] {
                let known = Resampler::output_frames_at(from, to, frames);
                assert_eq!(
                    known,
                    resampler.output_frames(frames),
                    "{frames} frames, {from} to {to}"
                );
            }
        }
    }
}

/// Empty input, one sample, and reading past the end are safe.
#[test]
fn short_input_is_safe() {
    let resampler = Resampler::new(8_000.0, 48_000.0);
    let mut output = [1.0; 8];
    resampler.process(&[], 0, &mut output);
    assert_eq!(output, [0.0; 8]);
    resampler.process(&[1.0], 0, &mut output);
    assert!((output[0] - CUTOFF as f32).abs() < 1e-6, "the filter's own centre");
    resampler.process(&[1.0], 1_000_000, &mut output);
    assert_eq!(output, [0.0; 8]);
}

/// The window's Bessel function against its known values.
#[test]
fn the_bessel_function_matches_its_table() {
    for (x, wanted) in [(0.0, 1.0), (1.0, 1.266_065_878), (5.0, 27.239_871_82)] {
        assert!((bessel_i0(x) / wanted - 1.0).abs() < 1e-8, "{x}");
    }
}
