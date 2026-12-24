//! The built-in Endless glissando (MT-SRC-11; sound-source-built-ins.md):
//! a Shepard-Risset tone, eight sines an octave apart that glide under a
//! fixed window. The patch is the one in its example, which a test in
//! `kudelma-app` keeps equal to the built-in file.

use crate::common;

use common::{SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, SavedValue, create_engine};
use kudelma_modules::math;
use kudelma_patch::{Patch, PatchCable, PatchModule};

/// The id of the built-in's tile in the example.
const TILE: u32 = 5;

/// The id of a Constant added to hold the phase.
const HELD: u32 = 20;

/// The example patch with `params` set on the Endless glissando's tile.
fn patch(params: &[(&str, SavedValue)]) -> Patch {
    let mut patch = common::load_patch(&patch_path("endless-glissando.ron"));
    let tile = patch.modules.iter_mut().find(|m| m.id == TILE).expect("the tile");
    for (name, value) in params {
        tile.params.insert((*name).into(), value.clone());
    }
    patch
}

/// The left side of `patch` over `seconds`, output safety off.
fn play(patch: &Patch, seconds: f32) -> Vec<f32> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    let (left, _) = render(&mut parts, (seconds * SAMPLE_RATE) as usize, 512, &[]);
    assert!(left.iter().all(|x| x.is_finite()), "a sample is not finite");
    left
}

/// `x` from `from` to `to` seconds.
fn span(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[(from * SAMPLE_RATE) as usize..(to * SAMPLE_RATE) as usize]
}

/// The magnitude of `x` at `hz`, by one bin of a Fourier sum under a Hann
/// window, so a strong partial does not leak into its neighbours' bins.
fn magnitude(x: &[f32], hz: f64) -> f64 {
    let w = core::f64::consts::TAU * hz / f64::from(SAMPLE_RATE);
    let n = x.len() as f64;
    let (re, im) = x.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, v)| {
        let hann = 0.5 - 0.5 * (core::f64::consts::TAU * i as f64 / n).cos();
        let v = f64::from(*v) * hann;
        (re + v * (w * i as f64).cos(), im - v * (w * i as f64).sin())
    });
    (re * re + im * im).sqrt()
}

/// The frequency of the strongest partial of `x` from `low` to `high` Hz,
/// to 1 Hz.
fn peak(x: &[f32], low: f64, high: f64) -> f64 {
    (low as u32..=high as u32)
        .map(f64::from)
        .max_by(|a, b| magnitude(x, *a).total_cmp(&magnitude(x, *b)))
        .unwrap()
}

/// The root mean square of `x`.
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

/// How a partial moved from 0.2 s to 0.4 s at Rate 0.25 Hz: each partial
/// moves eight octaves a cycle, so 0.2 s is 0.4 of an octave, 2^0.4 = 1.32.
/// Gives the level of the strongest partial within 3% of 1.32 times the
/// first one's frequency, over the strongest within 3% of 1 / 1.32. The
/// partials are an octave apart, so a glide up puts one at 1.32 and leaves
/// 1 / 1.32 between partials at 0.66 and 1.32.
fn up_over_down(params: &[(&str, SavedValue)]) -> f64 {
    let mut all = vec![("Rate", SavedValue::Number(0.25))];
    all.extend_from_slice(params);
    let out = play(&patch(&all), 0.5);
    let start = peak(span(&out, 0.15, 0.25), 300.0, 600.0);
    let later = span(&out, 0.35, 0.45);
    let step = 2f64.powf(0.4);
    let up = peak(later, start * step * 0.97, start * step * 1.03);
    let down = peak(later, start / step * 0.97, start / step * 1.03);
    magnitude(later, up) / magnitude(later, down)
}

/// Every partial glides up: one strong partial moves up by 2^0.4 in 0.2 s
/// at Rate 0.25 Hz (Risset's continuous glide).
#[test]
fn the_partials_glide_up() {
    let ratio = up_over_down(&[]);
    assert!(ratio > 5.0, "{ratio}");
}

/// With Down on, they glide down by the same step.
#[test]
fn down_makes_them_glide_down() {
    let ratio = up_over_down(&[("Down", "On".into())]);
    assert!(ratio < 0.2, "{ratio}");
}

/// The level holds as the tone glides: each partial fades in at the bottom
/// and out at the top, and eight evenly spaced raised cosines sum to a
/// constant (Shepard), so over one octave of glide, quarter by quarter,
/// the loudness stays within 3 dB.
#[test]
fn the_level_holds_as_it_glides() {
    let out = play(&patch(&[("Rate", SavedValue::Number(0.25))]), 0.55);
    let levels: Vec<f32> = (0..4)
        .map(|q| rms(span(&out, 0.05 + 0.125 * q as f32, 0.175 + 0.125 * q as f32)))
        .collect();
    let (low, high) = levels
        .iter()
        .fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    assert!(low > 0.01, "{levels:?}");
    assert!(20.0 * (high / low).log10() < 3.0, "{levels:?}");
}

/// The partials are an octave apart: at one moment the strongest partial
/// from 300 to 600 Hz has its octave above as a partial too, and nothing
/// sounds halfway between.
#[test]
fn the_partials_are_an_octave_apart() {
    let out = play(&patch(&[]), 0.3);
    let x = span(&out, 0.1, 0.3);
    let f = peak(x, 300.0, 600.0);
    let between = magnitude(x, f * 1.5);
    assert!(magnitude(x, 2.0 * f) > 10.0 * between, "{f} Hz");
}

/// A cable into `phase` drives the glide in place of the inner LFO. A
/// Constant held at 0.3 stops the tone: its partials sit at one pitch.
/// Unpatched, the input normals to the LFO's own phase, as every test above
/// shows (ADR-0043).
#[test]
fn a_cable_into_phase_drives_the_glide() {
    let mut patch = patch(&[("Rate", SavedValue::Number(0.25))]);
    let mut held = PatchModule::new(HELD, math::CONSTANT.kind());
    held.params.insert("value".into(), 0.3_f32.into());
    patch.modules.push(held);
    patch.cables.push(PatchCable {
        from: (HELD, "out".to_string()),
        to: (TILE, "phase".to_string()),
    });
    let out = play(&patch, 0.5);
    let start = peak(span(&out, 0.15, 0.25), 300.0, 600.0);
    let later = peak(span(&out, 0.35, 0.45), 300.0, 600.0);
    assert!((later - start).abs() <= 2.0, "{start} Hz, then {later} Hz");
}
