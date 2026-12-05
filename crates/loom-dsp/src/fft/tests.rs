use super::*;
use crate::random::Rng;

/// `len` samples from -1 to 1, the same for each `seed`.
fn noise(len: usize, seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    (0..len).map(|_| 2.0 * rng.draw() - 1.0).collect()
}

/// `samples` as complex points with no imaginary part.
fn complex(samples: &[f32]) -> Vec<Complex> {
    samples.iter().map(|&x| Complex::new(f64::from(x), 0.0)).collect()
}

/// The largest distance between two lists of bins.
fn largest_difference(a: &[Complex], b: &[Complex]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x.re - y.re).hypot(x.im - y.im))
        .fold(0.0, f64::max)
}

/// The transform of complex `input` from its definition, with each angle
/// reduced to `k·n mod N` before it is taken. `sign` is -1 for the forward
/// transform and 1 for the inverse.
fn definition(input: &[Complex], sign: f64) -> Vec<Complex> {
    let n = input.len();
    (0..n)
        .map(|k| {
            input.iter().enumerate().fold(Complex::default(), |sum, (i, x)| {
                let (sin, cos) = (sign * TAU * ((k * i) % n) as f64 / n as f64).sin_cos();
                let product = x.times(Complex::new(cos, sin));
                Complex::new(sum.re + product.re, sum.im + product.im)
            })
        })
        .collect()
}

/// Criterion "The FFT": at every power of two from 2 to 65,536, the FFT of a
/// real frame equals its direct DFT within 1e-9. Every bin is compared up to
/// 4,096 points, and the first 1,024 above, the bins the wavetable levels use.
#[test]
fn the_fft_equals_a_direct_dft_at_every_power_of_two() {
    for power in 1..=16 {
        let n = 1usize << power;
        let samples = noise(n, power);
        let fft = Fft::new(n);
        assert_eq!(fft.len(), n);
        assert!(!fft.is_empty());
        let mut fast = complex(&samples);
        fft.forward(&mut fast);
        let dft = Dft::new(n);
        assert_eq!(dft.len(), n);
        assert!(!dft.is_empty());
        let mut direct = vec![Complex::default(); if n <= 4_096 { n } else { 1_024 }];
        dft.kept_bins(&samples, &mut direct);
        let difference = largest_difference(&fast[..direct.len()], &direct);
        assert!(difference < 1e-9, "{n} points: differs by {difference:e}");
    }
}

/// The forward and the inverse FFT of complex points equal the definition,
/// with its sign, and no `1/N` on the inverse.
#[test]
fn both_directions_follow_the_definition() {
    for n in [1, 2, 4, 8, 64, 512] {
        let input: Vec<Complex> = noise(n, 1)
            .into_iter()
            .zip(noise(n, 2))
            .map(|(re, im)| Complex::new(f64::from(re), f64::from(im)))
            .collect();
        let fft = Fft::new(n);
        let mut forward = input.clone();
        fft.forward(&mut forward);
        assert!(largest_difference(&forward, &definition(&input, -1.0)) < 1e-11);
        let mut inverse = input.clone();
        fft.inverse(&mut inverse);
        assert!(largest_difference(&inverse, &definition(&input, 1.0)) < 1e-11);
    }
}

/// The inverse of the forward transform gives the input back, times `N`.
#[test]
fn the_inverse_undoes_the_forward_transform() {
    let n = 4_096;
    let samples = noise(n, 9);
    let fft = Fft::new(n);
    let mut data = complex(&samples);
    fft.forward(&mut data);
    fft.inverse(&mut data);
    for (point, &sample) in data.iter().zip(&samples) {
        assert!((point.re / n as f64 - f64::from(sample)).abs() < 1e-14);
        assert!((point.im / n as f64).abs() < 1e-14);
    }
}

/// Criterion "The FFT": two runs give the same bits, for both transforms.
#[test]
fn two_runs_give_the_same_bits() {
    let samples = noise(2_048, 3);
    let run = || {
        let mut fast = complex(&samples);
        Fft::new(2_048).forward(&mut fast);
        let mut direct = vec![Complex::default(); 1_024];
        Dft::new(2_048).kept_bins(&samples, &mut direct);
        let bits = |bins: &[Complex]| -> Vec<(u64, u64)> {
            bins.iter().map(|bin| (bin.re.to_bits(), bin.im.to_bits())).collect()
        };
        (bits(&fast), bits(&direct))
    };
    assert_eq!(run(), run());
}

/// A wave with harmonics 0 to 1,023, each with its own amplitude and phase,
/// sampled at `n` points.
fn band_limited(n: usize) -> Vec<f32> {
    let mut rng = Rng::new(11);
    let harmonics: Vec<(f64, f64)> = (0..1_024)
        .map(|_| (f64::from(rng.draw()) / 32.0, TAU * f64::from(rng.draw())))
        .collect();
    (0..n)
        .map(|i| {
            let sum: f64 = harmonics
                .iter()
                .enumerate()
                .map(|(h, &(amplitude, phase))| amplitude * (TAU * ((h * i) % n) as f64 / n as f64 + phase).cos())
                .sum();
            sum as f32
        })
        .collect()
}

/// Criterion "The FFT": the direct DFT of a band-limited wave at 65,535
/// points matches the FFT of the same wave at 65,536 points within 1e-6, for
/// harmonics 0 to 1,023, each bin divided by its length. The odd length has no
/// FFT, and the reduced twiddle index keeps it as exact as the power of two.
#[test]
fn the_direct_dft_of_an_odd_length_matches_the_fft() {
    let (odd, even) = (65_535, 65_536);
    let mut direct = vec![Complex::default(); 1_024];
    Dft::new(odd).kept_bins(&band_limited(odd), &mut direct);
    let mut fast = complex(&band_limited(even));
    Fft::new(even).forward(&mut fast);
    for (h, (a, b)) in direct.iter().zip(&fast).enumerate() {
        let (a_re, a_im) = (a.re / odd as f64, a.im / odd as f64);
        let (b_re, b_im) = (b.re / even as f64, b.im / even as f64);
        let difference = (a_re - b_re).hypot(a_im - b_im);
        assert!(difference < 1e-6, "harmonic {h}: differs by {difference:e}");
    }
}

/// The direct DFT of short frames of any length, and more bins than samples,
/// which repeat with the period of the frame.
#[test]
fn the_direct_dft_takes_any_length() {
    for n in [1, 2, 3, 600] {
        let samples = noise(n, 5);
        let expected = definition(&complex(&samples), -1.0);
        let mut bins = vec![Complex::default(); 2 * n];
        Dft::new(n).kept_bins(&samples, &mut bins);
        assert!(largest_difference(&bins[..n], &expected) < 1e-11, "{n} samples");
        assert!(
            largest_difference(&bins[n..], &expected) < 1e-11,
            "{n} samples, second period"
        );
    }
}
