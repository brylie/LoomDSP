use super::*;
use kudelma_core::testing::run;
use kudelma_core::{ParamKey, param};

const RATE: f32 = 48_000.0;

/// A Modal Resonator with these parameters set, and reset.
fn make(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let mut m: Box<dyn Module> = Box::new(Modal::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 64,
    }));
    for &(key, value) in params {
        m.set_param(key.index(), value);
    }
    m.reset();
    m
}

/// Renders `frames` frames in blocks of `block`, with `input`, `strike`,
/// and `pitch` on cables when given. Returns `out`.
fn render(
    m: &mut dyn Module,
    frames: usize,
    block: usize,
    input: Option<&[f32]>,
    strike: Option<&[f32]>,
    pitch_in: Option<&[f32]>,
) -> Vec<f32> {
    let zeros = vec![0.0; frames];
    let ins = [
        input.unwrap_or(&zeros),
        strike.unwrap_or(&zeros),
        pitch_in.unwrap_or(&zeros),
    ];
    let mut out = vec![0.0; frames];
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        run(
            m,
            RATE,
            &[&ins[0][start..end], &ins[1][start..end], &ins[2][start..end]],
            &[input.is_some(), strike.is_some(), pitch_in.is_some()],
            &mut [&mut out[start..end]],
            &[],
        );
    }
    out
}

/// A strike on frame 0 and nothing after.
fn one_strike(frames: usize) -> Vec<f32> {
    let mut gate = vec![0.0; frames];
    gate[0] = 1.0;
    gate[1] = 1.0;
    gate
}

/// The largest absolute value in `samples`.
fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |m, v| m.max(v.abs()))
}

/// With nothing patched it is silent; a strike alone makes it ring, and the
/// ring dies away.
#[test]
fn a_strike_alone_rings() {
    let mut m = make(&[]);
    assert_eq!(
        peak(&render(m.as_mut(), 4_800, 64, None, None, None)),
        0.0,
        "silent until struck"
    );
    let strike = one_strike(96_000);
    let out = render(m.as_mut(), 96_000, 64, None, Some(&strike), None);
    assert!(peak(&out[..4_800]) > 0.2, "it rings: {}", peak(&out[..4_800]));
    assert!(peak(&out[..4_800]) <= 1.0);
    assert!(peak(&out[90_000..]) < peak(&out[..4_800]) * 0.01, "and dies away");
}

/// The same at any block size.
#[test]
fn block_size_does_not_matter() {
    let strike = one_strike(9_000);
    let bend: Vec<f32> = (0..9_000).map(|i| (i as f32 / 9_000.0) * 0.05).collect();
    let render_at = |block| {
        let mut m = make(&[(param!(MODAL, "body"), 3.0)]);
        render(m.as_mut(), 9_000, block, None, Some(&strike), Some(&bend))
    };
    let one = render_at(1);
    assert_eq!(one, render_at(77));
    assert_eq!(one, render_at(512));
}

/// The pitch input and Tune move the first mode, as on the oscillators.
#[test]
fn pitch_and_tune_set_the_first_mode() {
    let cycles = |params: &[(ParamKey, f32)], p: f32| {
        let mut m = make(&[&[(param!(MODAL, "modes"), 1.0)], params].concat());
        let strike = one_strike(48_000);
        let pitch_in = vec![p; 48_000];
        let out = render(m.as_mut(), 48_000, 64, None, Some(&strike), Some(&pitch_in));
        out.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    };
    let c = cycles(&[], 0.0);
    assert!((260..=263).contains(&c), "middle C: {c}");
    let up = cycles(&[], 0.1);
    assert!((521..=525).contains(&up), "an octave up: {up}");
    let tuned = cycles(&[(param!(MODAL, "tune"), 12.0)], 0.0);
    assert!((521..=525).contains(&tuned), "12 semitones up: {tuned}");
}

/// A mode at or above 0.45 of the sample rate is silent: a first mode
/// there leaves nothing to ring.
#[test]
fn modes_above_the_limit_are_silent() {
    let mut m = make(&[(param!(MODAL, "octave"), 7.0)]);
    let strike = one_strike(4_800);
    let high = vec![0.0; 4_800];
    let out = render(m.as_mut(), 4_800, 64, None, Some(&strike), Some(&high));
    assert_eq!(peak(&out), 0.0, "33 kHz cannot ring at 48 kHz");
}

/// A sound into In excites the modes.
#[test]
fn a_sound_in_excites_the_modes() {
    let mut m = make(&[(param!(MODAL, "modes"), 1.0)]);
    let sine: Vec<f32> = (0..48_000)
        .map(|i| (core::f32::consts::TAU * 261.625_57 * i as f32 / RATE).sin())
        .collect();
    let out = render(m.as_mut(), 48_000, 64, Some(&sine), None, None);
    let db = 20.0 * peak(&out[43_200..]).log10();
    assert!(db.abs() < 1.0, "a sine at the mode comes out at its level: {db} dB");
}
