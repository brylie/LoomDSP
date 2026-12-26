use super::*;
use kudelma_core::testing::run;
use kudelma_core::{ParamKey, param};

const RATE: f32 = 48_000.0;

/// A Resonant Body with these parameters set, and reset.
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

/// What the module publishes now.
fn picture(m: &dyn Module) -> StemsState {
    let mut words = [0; StemsState::WORDS];
    m.readout(&mut words);
    StemsState::read(&words)
}

/// The read-out gives the pitch at the input and each mode's level, which
/// starts at the strike and falls, the high modes first.
#[test]
fn the_readout_shows_what_rings_now() {
    let mut m = make(&[(param!(MODAL, "octave"), 1.0), (param!(MODAL, "damping"), 0.5)]);
    let high = [0.1; 64];
    render(&mut *m, 64, 64, None, None, Some(&high));
    let rest = picture(&*m);
    assert_eq!(rest.pitch, 0.1, "the input's pitch, without Octave");
    assert!(rest.levels.iter().all(|&level| level == 0.0), "at rest");
    let strike = [1.0; 64];
    render(&mut *m, 64, 64, None, Some(&strike), None);
    let struck = picture(&*m);
    let loudest = struck.levels.iter().fold(0.0_f32, |a, &b| a.max(b));
    assert!((0.9..=1.0).contains(&loudest), "just struck: {loudest}");
    render(&mut *m, 4_800, 64, None, None, None);
    let later = picture(&*m);
    let left = |k: usize| later.levels[k] / struck.levels[k];
    assert!(left(0) < 1.0 && left(3) < left(0), "{} and {}", left(0), left(3));
}

/// The parameters' defaults, with `changes` made.
fn values(changes: &[(ParamKey, f32)]) -> Vec<f32> {
    let mut values: Vec<f32> = MODAL.params.iter().map(|spec| spec.default).collect();
    for &(key, value) in changes {
        values[key.index()] = value;
    }
    values
}

/// The face's stems are the modes that sound: a strike starts each at its
/// stem's level, and the first tone stands at the module's pitch and rings
/// for Decay.
#[test]
fn the_stems_are_the_modes_that_ring() {
    for body in 0..Body::ALL.len() {
        let changes = [(param!(MODAL, "body"), body as f32), (param!(MODAL, "octave"), 1.0)];
        let tones = face::tones(&values(&changes), 0.0, RATE);
        assert!((tones[0].hz - 523.25).abs() < 0.1, "C5: {}", tones[0].hz);
        assert!((tones[0].seconds - 1.5).abs() < 1e-4, "Decay: {}", tones[0].seconds);
        assert!(tones.windows(2).all(|two| two[1].seconds < two[0].seconds), "Damping");
        let mut m = make(&changes);
        render(&mut *m, 1, 64, None, Some(&[1.0]), None);
        let struck = picture(&*m).levels;
        for (mode, (tone, level)) in tones.iter().zip(struck).enumerate() {
            assert!(
                (tone.level - level).abs() < 1e-4,
                "body {body}, mode {mode}: {} {level}",
                tone.level
            );
        }
    }
}

/// With no Damping every tone rings as long, and a mode at or above 0.45 of
/// the sample rate has no stem, as it has no sound.
#[test]
fn only_modes_that_can_ring_have_a_stem() {
    let even = face::tones(&values(&[(param!(MODAL, "damping"), 0.0)]), 0.0, RATE);
    assert_eq!(even.len(), 16);
    assert!(even.iter().all(|tone| (tone.seconds - 1.5).abs() < 1e-4));
    let high = face::tones(&values(&[(param!(MODAL, "octave"), 5.0)]), 0.0, RATE);
    assert_eq!(high.len(), 2, "8.4 and 16.7 kHz are under 21.6 kHz, 25.1 is not");
    assert!(face::tones(&values(&[(param!(MODAL, "octave"), 7.0)]), 0.0, RATE).is_empty());
}

/// The picture moves while a mode rings, and rests in silence, so the app
/// draws no frame for a body at rest.
#[test]
fn the_picture_moves_while_a_mode_rings() {
    let mut m = make(&[(param!(MODAL, "decay"), 0.2)]);
    let moves = |m: &dyn Module| {
        let mut now = [0.0; 2];
        m.displays(&mut now);
        now[1]
    };
    render(&mut *m, 4_800, 64, None, None, None);
    assert_eq!(moves(&*m), 0.0, "at rest");
    render(&mut *m, 4_800, 64, None, Some(&one_strike(4_800)), None);
    assert_eq!(moves(&*m), 1.0, "struck");
    render(&mut *m, 48_000, 64, None, None, None);
    assert_eq!(moves(&*m), 0.0, "silent again");
}

/// The version moves while a mode rings and holds still in silence, so the
/// engine copies nothing for a body at rest, and it is the same at any
/// block size.
#[test]
fn the_readout_is_published_only_while_it_moves() {
    let mut strike = vec![0.0; 48_000];
    strike[..64].fill(1.0);
    let versions = [1, 64].map(|block| {
        let mut m = make(&[(param!(MODAL, "decay"), 0.2)]);
        render(&mut *m, 4_800, block, None, None, None);
        let still = m.readout_version();
        render(&mut *m, 4_800, block, None, None, None);
        assert_eq!(m.readout_version(), still, "at rest");
        render(&mut *m, 48_000, block, None, Some(&strike), None);
        let rung = m.readout_version();
        assert!(rung > still + 5, "{still} to {rung}");
        render(&mut *m, 4_800, block, None, None, None);
        assert_eq!(m.readout_version(), rung, "silent again");
        rung
    });
    assert_eq!(versions[0], versions[1], "at any block size");
}
