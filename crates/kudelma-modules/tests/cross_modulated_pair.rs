//! The built-in Cross-modulated pair (MT-SRC-12; sound-source-built-ins.md):
//! two sines with frequency modulation each way, ring modulation, and hard
//! sync. The patch is the one in its example, which a test in `kudelma-app`
//! keeps equal to the built-in file.

use crate::common;

use common::{Note, SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, SavedValue, create_engine};
use kudelma_patch::Patch;

/// The id of the built-in's tile in the example.
const TILE: u32 = 5;

/// The example patch with `params` set on the Cross-modulated pair's tile.
fn patch(params: &[(&str, SavedValue)]) -> Patch {
    let mut patch = common::load_patch(&patch_path("cross-modulated-pair.ron"));
    let tile = patch.modules.iter_mut().find(|m| m.id == TILE).expect("the tile");
    for (name, value) in params {
        tile.params.insert((*name).into(), value.clone());
    }
    patch
}

/// The left side of `patch` over `seconds`, with `note` held from frame
/// 480 for as long as `held` frames, output safety off.
fn play(patch: &Patch, note: u8, held: usize, seconds: f32) -> Vec<f32> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    let frames = (seconds * SAMPLE_RATE) as usize;
    let notes = [Note {
        note,
        on: 480,
        off: 480 + held,
    }];
    let (left, _) = render(&mut parts, frames, 512, &notes);
    assert!(left.iter().all(|x| x.is_finite()), "a sample is not finite");
    left
}

/// The magnitude of `x` at `hz`, by one bin of a Fourier sum.
fn magnitude(x: &[f32], hz: f64) -> f64 {
    let w = core::f64::consts::TAU * hz / f64::from(SAMPLE_RATE);
    let (re, im) = x.iter().enumerate().fold((0.0, 0.0), |(re, im), (n, v)| {
        let v = f64::from(*v);
        (re + v * (w * n as f64).cos(), im - v * (w * n as f64).sin())
    });
    (re * re + im * im).sqrt()
}

/// A4, the note every test plays, and its frequency.
const NOTE: u8 = 69;
/// A4 in Hz.
const A4: f64 = 440.0;

/// A held A4 through the pair with `params` over a plain setting (B an
/// octave up, no FM, no ring, no sync), from 0.2 to 0.7 s, where the
/// envelope holds still.
fn steady(params: &[(&str, SavedValue)]) -> Vec<f32> {
    let mut all = vec![
        ("Ratio", SavedValue::Number(12.0)),
        ("FM A to B", SavedValue::Number(0.0)),
        ("FM B to A", SavedValue::Number(0.0)),
        ("Ring", SavedValue::Number(0.0)),
        ("Sync", "Off".into()),
    ];
    all.extend_from_slice(params);
    let out = play(&patch(&all), NOTE, 48_000, 0.8);
    out[(0.2 * SAMPLE_RATE) as usize..(0.7 * SAMPLE_RATE) as usize].to_vec()
}

/// The level at `hz` against the level at `reference`, in dB.
fn db(x: &[f32], hz: f64, reference: f64) -> f64 {
    20.0 * (magnitude(x, hz) / magnitude(x, reference)).log10()
}

/// With everything off, the pair is B alone: a sine at the note plus
/// Ratio, so an octave up there is nothing at the note itself.
#[test]
fn plain_it_is_b_at_the_ratio() {
    let x = steady(&[]);
    assert!(db(&x, A4, 2.0 * A4) < -60.0, "{}", db(&x, A4, 2.0 * A4));
}

/// Full Ring multiplies B (880 Hz) by A (440 Hz): only the difference
/// and the sum sound, 440 and 1320 Hz, and B itself is gone.
#[test]
fn ring_leaves_the_sum_and_difference() {
    let x = steady(&[("Ring", SavedValue::Number(1.0))]);
    assert!(db(&x, 2.0 * A4, A4) < -40.0, "B kept: {}", db(&x, 2.0 * A4, A4));
    assert!(db(&x, 3.0 * A4, A4).abs() < 1.0, "sum: {}", db(&x, 3.0 * A4, A4));
}

/// FM A to B puts sidebands on B at B ± A: with none, 1320 Hz is silent;
/// at 30%, it is within 20 dB of B (Chowning: the first sidebands grow
/// with the index).
#[test]
fn fm_a_to_b_adds_sidebands() {
    let plain = steady(&[]);
    assert!(db(&plain, 3.0 * A4, 2.0 * A4) < -60.0);
    let fm = steady(&[("FM A to B", SavedValue::Number(0.3))]);
    assert!(db(&fm, 3.0 * A4, 2.0 * A4) > -20.0, "{}", db(&fm, 3.0 * A4, 2.0 * A4));
}

/// FM B to A bends A, which Ring makes heard: the loop from B back to A
/// runs one sample at a time and stays finite, and it changes the sound.
#[test]
fn fm_b_to_a_feeds_back() {
    let without = steady(&[("Ring", SavedValue::Number(1.0))]);
    let with = steady(&[
        ("Ring", SavedValue::Number(1.0)),
        ("FM B to A", SavedValue::Number(0.5)),
        ("FM A to B", SavedValue::Number(0.5)),
    ]);
    assert!(with.iter().all(|v| v.is_finite()));
    assert!(without.iter().zip(&with).any(|(a, b)| (a - b).abs() > 0.01));
}

/// The correlation of `x` with itself `lag` frames later, from -1 to 1.
fn correlation(x: &[f32], lag: usize) -> f64 {
    let (a, b) = (&x[..x.len() - lag], &x[lag..]);
    let dot = |p: &[f32], q: &[f32]| p.iter().zip(q).map(|(u, v)| f64::from(*u) * f64::from(*v)).sum::<f64>();
    dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
}

/// Sync makes B repeat with A: at a Ratio of 7 semitones, B's wave does
/// not repeat each cycle of A, but with Sync on it does, so the sound is
/// at A's pitch. Measured by the correlation 11 cycles of A on, 1200
/// frames, where free B has run 16.48 cycles and is near opposite.
#[test]
fn sync_locks_b_to_a() {
    let free = steady(&[("Ratio", SavedValue::Number(7.0))]);
    let synced = steady(&[("Ratio", SavedValue::Number(7.0)), ("Sync", "On".into())]);
    assert!(correlation(&synced, 1_200) > 0.95, "{}", correlation(&synced, 1_200));
    assert!(correlation(&free, 1_200) < 0.5, "{}", correlation(&free, 1_200));
}
