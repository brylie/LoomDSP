use super::*;
use crate::random::Rng;

/// Runs `steps` steps and returns the velocities.
fn velocities(seed: u32, settings: &Settings, steps: usize) -> Vec<f64> {
    let mut particle = Brownian::new(Rng::new(seed));
    (0..steps).map(|_| particle.tick(settings).1).collect()
}

/// The settled velocity spread is `speed` at both 44.1 and 48 kHz, and at a
/// step of half the glide (1 kHz, glide 2 ms). Gillespie's exact update keeps
/// it at any step; an Euler step would be sqrt(2 / (2 - 0.5)), about 15%,
/// too high there, so this case shows which update runs.
#[test]
fn the_settled_spread_is_the_speed() {
    for (rate, glide) in [(44_100.0, 0.01), (48_000.0, 0.01), (1_000.0, 0.002)] {
        let settings = Settings::new(0.3, glide, rate);
        let v = velocities(5, &settings, 2_000_000);
        let settled = &v[10_000..];
        let mean = settled.iter().sum::<f64>() / settled.len() as f64;
        let spread = (settled.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / settled.len() as f64).sqrt();
        assert!((spread - 0.3).abs() < 0.015, "{spread} at {rate}");
    }
}

/// A direction lasts about Glide: the velocity's correlation after Glide
/// seconds is about 1/e.
#[test]
fn a_direction_lasts_about_glide() {
    let rate = 48_000.0;
    let glide = 0.002;
    let settings = Settings::new(0.5, glide, rate);
    let v = velocities(9, &settings, 2_000_000);
    let lag = (glide * f64::from(rate)).round() as usize;
    let (mut product, mut square) = (0.0, 0.0);
    for i in 10_000..v.len() - lag {
        product += v[i] * v[i + lag];
        square += v[i] * v[i];
    }
    let correlation = product / square;
    assert!((correlation - (-1.0f64).exp()).abs() < 0.05, "{correlation}");
}

/// The walls hold it: the position never leaves -1 to 1, even at a wild
/// speed, and it visits both halves.
#[test]
fn the_walls_hold_it() {
    let settings = Settings::new(10.0, 1.0, 48_000.0);
    let mut particle = Brownian::new(Rng::new(3));
    let (mut low, mut high) = (false, false);
    for _ in 0..500_000 {
        let (position, velocity) = particle.tick(&settings);
        assert!((-1.0..=1.0).contains(&position), "{position}");
        assert!(velocity.is_finite());
        low |= position < -0.5;
        high |= position > 0.5;
    }
    assert!(low && high);
}

/// The pushes average out: the mean velocity is near 0.
#[test]
fn the_pushes_have_no_direction() {
    let settings = Settings::new(1.0, 0.001, 48_000.0);
    let v = velocities(21, &settings, 1_000_000);
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    assert!(mean.abs() < 0.05, "{mean}");
}

/// The same seed gives the same path; another seed another; a restart
/// starts again.
#[test]
fn the_same_seed_gives_the_same_path() {
    let settings = Settings::new(0.2, 0.5, 48_000.0);
    let a = velocities(4, &settings, 10_000);
    assert_eq!(a, velocities(4, &settings, 10_000));
    assert_ne!(a, velocities(5, &settings, 10_000));
    let mut particle = Brownian::new(Rng::new(4));
    particle.tick(&settings);
    particle.restart(Rng::new(4));
    assert_eq!(particle, Brownian::new(Rng::new(4)));
}

/// It starts at rest in the middle.
#[test]
fn it_starts_still_in_the_middle() {
    let settings = Settings::new(0.2, 0.5, 48_000.0);
    assert_eq!(Brownian::new(Rng::new(1)).tick(&settings), (0.0, 0.0));
}

/// Settings that are not numbers give a still particle, never a non-finite
/// one.
#[test]
fn bad_settings_stay_finite() {
    let settings = Settings::new(f64::NAN, f64::INFINITY, 48_000.0);
    let mut particle = Brownian::new(Rng::new(1));
    for _ in 0..1_000 {
        let (position, velocity) = particle.tick(&settings);
        assert!(position.is_finite() && velocity.is_finite());
    }
}
