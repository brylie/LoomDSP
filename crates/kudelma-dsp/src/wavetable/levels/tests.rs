use super::*;
use crate::random::Rng;
use crate::testing::{harmonic_db, harmonics, rms};
use std::f64::consts::TAU;

/// `len` samples from -1 to 1, the same for each `seed`.
fn noise(len: usize, seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    (0..len).map(|_| 2.0 * rng.draw() - 1.0).collect()
}

/// The levels of `frame`.
fn levels_of(frame: &[f32]) -> Vec<f32> {
    let mut builder = LevelBuilder::new(frame.len());
    assert_eq!(builder.frame_length(), frame.len());
    let mut out = vec![0.0; builder.samples()];
    builder.build(frame, &mut out);
    out
}

/// Level `index` within the levels of a frame of `frame_length` samples.
fn level(levels: &[f32], frame_length: usize, index: usize) -> &[f32] {
    let start = offset(index, frame_length != FRAME);
    &levels[start..start + LEVELS[index].length]
}

/// The layout: lengths, offsets, and what a frame holds.
#[test]
fn the_layout_adds_up() {
    assert_eq!(offset(0, true), 0);
    assert_eq!(offset(1, true), 2_048);
    assert_eq!(offset(1, false), 0);
    assert_eq!(offset(18, true), ALL_SAMPLES - 128);
    assert_eq!(offset(18, false), UPPER_SAMPLES - 128);
    assert_eq!(frame_samples(2_048), UPPER_SAMPLES);
    assert_eq!(frame_samples(600), ALL_SAMPLES);
    assert_eq!(frame_samples(4_096), ALL_SAMPLES);
    for (length, kept) in [(2, 0), (3, 1), (256, 127), (600, 299), (2_048, 1_023), (65_535, 1_023)] {
        assert_eq!(kept_harmonics(length), kept, "{length} samples");
    }
    for level in LEVELS {
        assert!(level.length.is_power_of_two() && (128..=4_096).contains(&level.length));
        assert!(level.top.min(HIGHEST) < level.length / 2, "{level:?} holds its top");
    }
}

/// The const functions behind the layout give at run time what the constants
/// hold, so a change to one of them is checked by a test as well as by the
/// build.
#[test]
fn the_layout_functions_match_the_constants() {
    assert_eq!(total(0), ALL_SAMPLES);
    assert_eq!(total(1), UPPER_SAMPLES);
    assert_eq!(total(LEVELS.len()), 0);
    assert_eq!(shortest(), SHORTEST);
    assert_eq!(longest(), SHORTEST << (LENGTHS - 1));
    assert_eq!(super::level(8, 128), LEVELS[14]);
    let rebuilt: Vec<Level> = LEVELS.iter().map(|l| super::level(l.top, l.length)).collect();
    assert_eq!(rebuilt, LEVELS);
}

/// Rule 5's table, written out by hand, so a wrong top or length in [`LEVELS`]
/// fails here.
#[test]
fn the_levels_are_those_of_rule_5() {
    let tops = [
        1_024,
        724,
        512,
        362,
        256,
        181,
        128,
        90,
        64,
        45,
        32,
        22,
        16,
        11,
        8,
        5,
        4,
        2,
        1,
    ];
    let lengths = [
        2_048,
        2_048,
        2_048,
        2_048,
        4_096,
        4_096,
        2_048,
        2_048,
        1_024,
        1_024,
        512,
        512,
        256,
        256,
        128,
        128,
        128,
        128,
        128,
    ];
    assert_eq!(LEVELS.map(|level| level.top), tops);
    assert_eq!(LEVELS.map(|level| level.length), lengths);
}

/// Criterion "Levels": each level of a random frame holds exactly its
/// harmonics. Those above its top are more than 140 dB below the frame's RMS,
/// those below it are within 1e-6 of the frame's, and its mean equals the
/// frame's, as `f32` rounding allows.
#[test]
fn each_level_holds_exactly_its_harmonics() {
    let frame = noise(FRAME, 1);
    let levels = levels_of(&frame);
    let wanted = harmonics(&frame);
    let loudness = rms(&frame);
    for (index, spec) in LEVELS.iter().enumerate().skip(1) {
        let got = harmonics(level(&levels, FRAME, index));
        let top = spec.top.min(HIGHEST);
        for (h, (a, b)) in got.iter().zip(&wanted).enumerate().take(top + 1) {
            let difference = (a.re - b.re).hypot(a.im - b.im);
            assert!(difference < 1e-6, "level {index}, harmonic {h}: off by {difference:e}");
        }
        for (h, c) in got.iter().enumerate().skip(top + 1) {
            let db = harmonic_db(*c, loudness);
            assert!(db < -140.0, "level {index}, harmonic {h} above its top: {db:.1} dB");
        }
        let mean = got[0].re - wanted[0].re;
        assert!(mean.abs() < 1e-7, "level {index}: its mean is off by {mean:e}");
    }
}

/// A frame of 2,048 samples is its own level 0, so its levels start at level 1.
#[test]
fn a_frame_of_2048_is_its_own_level_0() {
    let builder = LevelBuilder::new(FRAME);
    assert_eq!(builder.samples(), UPPER_SAMPLES);
    assert_eq!(LevelBuilder::new(1_024).samples(), ALL_SAMPLES);
}

/// A wave of `n` samples with every harmonic it can hold below its Nyquist bin
/// (at most 1,023), each with its own amplitude and phase, and its
/// harmonics as [`harmonics`] gives them.
fn band_limited(n: usize, seed: u32) -> (Vec<f32>, Vec<(f64, f64)>) {
    let mut rng = Rng::new(seed);
    let mut wanted = vec![(f64::from(rng.draw()) - 0.5, 0.0)];
    for _ in 1..=kept_harmonics(n) {
        let (amplitude, phase) = (f64::from(rng.draw()) / 8.0, TAU * f64::from(rng.draw()));
        wanted.push((amplitude / 2.0 * phase.cos(), amplitude / 2.0 * phase.sin()));
    }
    let frame = (0..n)
        .map(|i| {
            let sum: f64 = wanted
                .iter()
                .enumerate()
                .map(|(h, &(re, im))| {
                    let angle = TAU * ((h * i) % n) as f64 / n as f64;
                    let weight = if h == 0 { 1.0 } else { 2.0 };
                    weight * (re * angle.cos() - im * angle.sin())
                })
                .sum();
            sum as f32
        })
        .collect();
    (frame, wanted)
}

/// Criterion "Resizing": a band-limited frame of 256, 512, 1,024, and 4,096
/// samples, and one of 600, brought to 2,048, holds the same harmonics within
/// 1e-6.
#[test]
fn resizing_keeps_every_harmonic() {
    for (n, seed) in [(256, 1), (512, 2), (1_024, 3), (4_096, 4), (600, 5)] {
        let (frame, wanted) = band_limited(n, seed);
        let levels = levels_of(&frame);
        let got = harmonics(level(&levels, n, 0));
        for (h, (a, &(re, im))) in got.iter().zip(&wanted).enumerate() {
            let difference = (a.re - re).hypot(a.im - im);
            assert!(difference < 1e-6, "{n} samples, harmonic {h}: off by {difference:e}");
        }
        let loudness = rms(&frame);
        for (h, c) in got.iter().enumerate().skip(wanted.len()) {
            assert!(harmonic_db(*c, loudness) < -140.0, "{n} samples: harmonic {h} is new");
        }
    }
}

/// Criterion "Resizing": a frame of 256 with energy at harmonic 128, its
/// Nyquist bin, has none there once resized.
#[test]
fn resizing_leaves_out_the_nyquist_bin() {
    let (mut frame, _) = band_limited(256, 6);
    for (i, sample) in frame.iter_mut().enumerate() {
        *sample += if i % 2 == 0 { 0.5 } else { -0.5 };
    }
    let loudness = rms(&frame);
    assert!(
        harmonic_db(harmonics(&frame)[128], loudness) > -10.0,
        "the frame holds it"
    );
    let levels = levels_of(&frame);
    let db = harmonic_db(harmonics(level(&levels, 256, 0))[128], loudness);
    assert!(db < -140.0, "harmonic 128 is at {db:.1} dB");
}

/// Criterion "Resizing": `[1, -1]` becomes silence, and `[1, 0]` its mean, 0.5,
/// at every level.
#[test]
fn a_frame_of_two_samples_keeps_only_its_mean() {
    assert!(levels_of(&[1.0, -1.0]).iter().all(|&x| x == 0.0));
    assert!(levels_of(&[1.0, 0.0]).iter().all(|&x| (x - 0.5).abs() < 1e-7));
}

/// The same frame gives the same bits twice, by both ways of finding its
/// harmonics.
#[test]
fn two_builds_give_the_same_bits() {
    for n in [FRAME, 600] {
        let frame = noise(n, 8);
        let bits = |levels: Vec<f32>| -> Vec<u32> { levels.iter().map(|x| x.to_bits()).collect() };
        assert_eq!(bits(levels_of(&frame)), bits(levels_of(&frame)), "{n} samples");
    }
}
