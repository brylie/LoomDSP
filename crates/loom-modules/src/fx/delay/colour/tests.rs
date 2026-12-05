use super::*;

/// The Butterworth dampings are `2 sin θ` at θ = π/8 and 3π/8.
#[test]
fn the_chain_sections_are_butterworth() {
    for (k, damping) in CHAIN_DAMPINGS.iter().enumerate() {
        let theta = (2 * k + 1) as f64 * core::f64::consts::PI / 8.0;
        assert!((f64::from(*damping) - 2.0 * theta.sin()).abs() < 1e-6, "{damping}");
    }
}

/// The cutoff is a third of the clock, held between 1.5 kHz and the lower of
/// 16 kHz and 0.45 f_s (rule 21).
#[test]
fn the_cutoff_follows_the_clock_inside_its_holds() {
    assert!((chain_cutoff(0.1, 48_000.0) - 4096.0 / 0.6).abs() < 0.01);
    assert_eq!(chain_cutoff(1.0, 48_000.0), 1_500.0);
    assert_eq!(chain_cutoff(0.01, 48_000.0), 16_000.0);
    assert_eq!(chain_cutoff(0.01, 44_100.0), 16_000.0);
    assert_eq!(chain_cutoff(0.01, 32_000.0), 14_400.0);
    assert_eq!(chain_cutoff(0.001, 8_000.0), 3_600.0);
}

/// The roughness rises over every input the stage can get, up to the
/// write's ceiling of 2, so the loop never folds back (rule 21).
#[test]
fn the_roughness_rises_everywhere() {
    let mut last = roughness(-2.0);
    for i in -20_000..=20_000 {
        let y = roughness(i as f32 * 1e-4);
        assert!(y >= last, "at {}: {y} below {last}", i as f32 * 1e-4);
        last = y;
    }
}

/// A full-scale sine through the roughness alone gets 4% distortion, within
/// 0.2%, split evenly between the second and third harmonics.
#[test]
fn the_roughness_gives_4_percent_on_a_full_scale_sine() {
    const N: usize = 4096;
    let y: Vec<f64> = (0..N)
        .map(|n| f64::from(roughness((core::f64::consts::TAU * n as f64 / N as f64).sin() as f32)))
        .collect();
    let harmonic = |k: usize| {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, &v) in y.iter().enumerate() {
            let phase = core::f64::consts::TAU * (k * n) as f64 / N as f64;
            re += v * phase.cos();
            im += v * phase.sin();
        }
        2.0 * (re * re + im * im).sqrt() / N as f64
    };
    let fundamental = harmonic(1);
    let (second, third) = (harmonic(2) / fundamental, harmonic(3) / fundamental);
    let thd = (2..10).map(|k| (harmonic(k) / fundamental).powi(2)).sum::<f64>().sqrt();
    assert!((thd - 0.04).abs() < 0.002, "THD {thd}");
    assert!((second - third).abs() < 0.001, "second {second}, third {third}");
}
