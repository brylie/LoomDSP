//! The built-in FM operator (MT-SRC-07; sound-source-built-ins.md, FM
//! operator), tested against the theory of Chowning, "The Synthesis of
//! Complex Audio Spectra by Means of Frequency Modulation", JAES 21(7),
//! 1973. The operators are the ones in `patch-library/patches/fm-operator.ron`
//! (a modulator, id 2, into a carrier, id 3), which a test in `kudelma-app`
//! keeps equal to the built-in file.

use crate::common;

use common::{Note, SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, create_engine};
use kudelma_patch::Patch;

/// One second: long enough for the attack to settle and a window of many
/// periods after it.
const FRAMES: usize = 48_000;
/// Where the measuring window starts, after the 30 ms attack and 50 ms
/// decay of the example's envelopes.
const SETTLED: usize = 9_600;
/// Middle C, held for the whole render.
const NOTE: Note = Note {
    note: 60,
    on: 0,
    off: FRAMES,
};
/// Middle C in Hz, the note's frequency at the default tuning (A4 = 440 Hz).
const MIDDLE_C: f32 = 261.625_58;

/// The example patch, with each instance's exposed values set from
/// `modulator` and `carrier`. With `modulated` false the cable into the
/// carrier's phase mod is pulled, so it plays alone.
fn example(modulated: bool, modulator: &[(&str, f32)], carrier: &[(&str, f32)]) -> Patch {
    let mut patch = common::load_patch(&patch_path("fm-operator.ron"));
    if !modulated {
        patch.cables.retain(|c| c.to != (3, "phase mod".to_string()));
    }
    for (id, values) in [(2, modulator), (3, carrier)] {
        let tile = patch
            .modules
            .iter_mut()
            .find(|m| m.id == id)
            .expect("the operator is in the example");
        for (name, value) in values {
            tile.params.insert((*name).to_string(), (*value).into());
        }
    }
    patch
}

/// The left channel of `patch` for one held middle C, output safety off.
fn play(patch: &Patch) -> Vec<f32> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    render(&mut parts, FRAMES, 512, &[NOTE]).0
}

/// The amplitude of the sine at `hz` in `samples[SETTLED..]`, through a
/// Hann window, so that the other partials, hundreds of bins away, leak
/// nothing that matters.
fn amplitude(samples: &[f32], hz: f32) -> f32 {
    let window = &samples[SETTLED..];
    let n = window.len() as f64;
    let (mut re, mut im, mut weight) = (0.0f64, 0.0f64, 0.0f64);
    for (i, &x) in window.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
        let angle = std::f64::consts::TAU * f64::from(hz) * i as f64 / f64::from(SAMPLE_RATE);
        re += f64::from(x) * w * angle.cos();
        im += f64::from(x) * w * angle.sin();
        weight += w;
    }
    (2.0 * re.hypot(im) / weight) as f32
}

/// The Bessel function of the first kind J_n(x), from its power series,
/// which converges fast for the small orders and indices used here.
fn bessel(n: u32, x: f64) -> f64 {
    let half = x / 2.0;
    let mut term = half.powi(n as i32) / (1..=n).map(f64::from).product::<f64>();
    let mut sum = term;
    for k in 1..40 {
        term *= -half * half / (f64::from(k) * f64::from(k + n));
        sum += term;
    }
    sum
}

/// Unmodulated, at full sustain and level, an operator is a plain sine at
/// the note: all of its energy is at middle C, none at the octave.
#[test]
fn with_phase_mod_unpatched_it_is_a_sine_at_the_note() {
    let out = play(&example(false, &[], &[("sustain", 1.0), ("level", 1.0)]));
    let fundamental = amplitude(&out, MIDDLE_C);
    assert!((fundamental - 1.0).abs() < 0.01, "the sine has amplitude {fundamental}");
    assert!(amplitude(&out, 2.0 * MIDDLE_C) < 0.001, "a plain sine has no octave");
}

/// Ratio over divide sets the frequency: 2/1 an octave up, and 3/2 a fifth.
#[test]
fn ratio_over_divide_sets_the_frequency() {
    for (ratio, divide) in [(2.0, 1.0), (3.0, 2.0)] {
        let carrier = [("sustain", 1.0), ("level", 1.0), ("ratio", ratio), ("divide", divide)];
        let out = play(&example(false, &[], &carrier));
        let hz = MIDDLE_C * ratio / divide;
        assert!(
            (amplitude(&out, hz) - 1.0).abs() < 0.01,
            "{ratio}/{divide} puts the sine at {hz} Hz"
        );
        assert!(
            amplitude(&out, MIDDLE_C) < 0.001,
            "{ratio}/{divide} leaves nothing at the note"
        );
    }
}

/// Chowning's spectrum: a modulator at level L into a carrier gives the
/// index I = 2πL, and the carrier and the side frequencies n steps away on
/// either side have amplitude |J_n(I)| (Chowning 1973, eq. 1 and Fig. 2).
/// The carrier is at 8 times the note and the modulator at the note, so no
/// lower side frequency reflects through 0 Hz onto a measured one, as it
/// would at c:m = 1/1.
#[test]
fn side_frequencies_follow_the_bessel_functions() {
    for index in [1.0f32, 2.0] {
        let modulator = [("sustain", 1.0), ("level", index / std::f32::consts::TAU)];
        let carrier = [("sustain", 1.0), ("level", 1.0), ("ratio", 8.0)];
        let out = play(&example(true, &modulator, &carrier));
        for n in 0..=3u32 {
            let expected = bessel(n, f64::from(index)).abs() as f32;
            for side in [8 + n, 8 - n] {
                let measured = amplitude(&out, MIDDLE_C * side as f32);
                assert!(
                    (measured - expected).abs() < 0.01,
                    "at index {index}, partial {side} reads {measured}, J_{n} gives {expected}"
                );
            }
        }
    }
}

/// The example's modulator at level 0.8 peaks at an index of about 5,
/// Chowning's brass value (I2 = 5, Chowning 1973, p. 532), and the
/// carrier, at level 0.5, plays finite samples no louder than that level.
#[test]
fn the_example_is_chownings_brass_index() {
    let index = std::f32::consts::TAU * 0.8;
    assert!((index - 5.0).abs() < 0.1, "level 0.8 is an index of {index}");
    let out = play(&example(true, &[], &[]));
    assert!(out.iter().all(|x| x.is_finite()), "a sample is not finite");
    let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(
        peak > 0.3 && peak <= 0.5 + 1e-4,
        "the carrier at level 0.5 peaks at {peak}"
    );
}
