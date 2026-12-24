use super::*;
use kudelma_core::testing::run;
use kudelma_core::{ParamKey, param};

const RATE: f32 = 48_000.0;

/// An Additive with these parameters set, and reset.
fn make(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let mut m: Box<dyn Module> = Box::new(Additive::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    }));
    for &(key, value) in params {
        m.set_param(key.index(), value);
    }
    m.reset();
    m
}

/// Renders `frames` frames in blocks of `block`, with `pitch` and `phase`
/// on cables when given. Returns `out`.
fn render(
    m: &mut dyn Module,
    frames: usize,
    block: usize,
    pitch_in: Option<&[f32]>,
    phase: Option<&[f32]>,
) -> Vec<f32> {
    let zeros = vec![0.0; frames];
    let ins = [
        pitch_in.unwrap_or(&zeros),
        phase.unwrap_or(&zeros),
        &zeros[..],
        &zeros[..],
    ];
    let mut out = vec![0.0; frames];
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        run(
            m,
            RATE,
            &[
                &ins[0][start..end],
                &ins[1][start..end],
                &ins[2][start..end],
                &ins[3][start..end],
            ],
            &[pitch_in.is_some(), phase.is_some(), false, false],
            &mut [&mut out[start..end]],
            &[],
        );
    }
    out
}

/// The largest absolute value in `samples`.
fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |m, v| m.max(v.abs()))
}

/// How many times `samples` crosses 0 going up.
fn rising_crossings(samples: &[f32]) -> usize {
    samples.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

/// With nothing patched it plays at once, within −1 to 1.
#[test]
fn it_plays_with_nothing_patched() {
    let mut m = make(&[]);
    let out = render(m.as_mut(), 4_800, 64, None, None);
    assert!(peak(&out) > 0.2, "it plays: {}", peak(&out));
    assert!(peak(&out) <= 1.0);
}

/// The same at any block size, with stretch and drift moving the offsets.
#[test]
fn block_size_does_not_matter() {
    let bend: Vec<f32> = (0..20_000).map(|i| (i as f32 / 20_000.0) * 0.1).collect();
    let render_at = |block| {
        let mut m = make(&[(param!(ADDITIVE, "stretch"), 0.7), (param!(ADDITIVE, "drift"), 1.0)]);
        render(m.as_mut(), 20_000, block, Some(&bend), None)
    };
    let one = render_at(1);
    assert_eq!(one, render_at(77));
    assert_eq!(one, render_at(512));
}

/// With one partial it is a sine at the pitch: middle C crosses 0 about
/// 262 times a second, and an octave up twice as often.
#[test]
fn pitch_and_octave_set_the_fundamental() {
    let one = [(param!(ADDITIVE, "partials"), 1.0), (param!(ADDITIVE, "drift"), 0.0)];
    let mut m = make(&one);
    let crossings = rising_crossings(&render(m.as_mut(), 48_000, 64, None, None));
    assert!((260..=263).contains(&crossings), "{crossings}");
    let mut m = make(&[one[0], one[1], (param!(ADDITIVE, "octave"), 1.0)]);
    let crossings = rising_crossings(&render(m.as_mut(), 48_000, 64, None, None));
    assert!((521..=525).contains(&crossings), "{crossings}");
}

/// Harmonic and still, a phase cable reads it as a table: the same phase
/// at the same speed gives the same sample, whatever came before. (The
/// speed matters, as it sets which partials fade at the top of the band.)
#[test]
fn a_phase_cable_reads_it_as_a_table() {
    let still = [(param!(ADDITIVE, "drift"), 0.0)];
    let ramp: Vec<f32> = (0..1_000).map(|i| (i as f32 * 0.013).fract()).collect();
    let mut m = make(&still);
    let out = render(m.as_mut(), 1_000, 64, None, Some(&ramp));
    for i in [10, 400, 999] {
        let mut fresh = make(&still);
        let again = render(fresh.as_mut(), 2, 1, None, Some(&ramp[i - 1..=i]));
        assert_eq!(again[1], out[i], "frame {i}");
    }
}

/// The seed picks the drift: the same seed drifts the same, another seed
/// otherwise, and with no drift the seed changes nothing.
#[test]
fn the_seed_picks_the_drift() {
    let tone = |seed: f32, drift: f32| {
        let mut m = make(&[(param!(ADDITIVE, "seed"), seed), (param!(ADDITIVE, "drift"), drift)]);
        render(m.as_mut(), 48_000, 128, None, None)
    };
    assert_eq!(tone(3.0, 1.0), tone(3.0, 1.0));
    assert_ne!(tone(3.0, 1.0), tone(4.0, 1.0));
    assert_eq!(tone(3.0, 0.0), tone(4.0, 0.0));
}

/// A seed is rounded and held to 1 to 65535 on every path, and a value
/// that is not a number keeps the last good seed.
#[test]
fn a_seed_out_of_range_is_held_and_nan_keeps_the_last() {
    assert_eq!(seed_from(70_000.0, 5), 65_535);
    assert_eq!(seed_from(2.4, 5), 2);
    assert_eq!(seed_from(-3.0, 5), 1);
    assert_eq!(seed_from(f32::NAN, 5), 5);
    assert_eq!(seed_from(f32::INFINITY, 5), 5);
    let tone = |seeds: &[f32]| {
        let mut m = make(&[(param!(ADDITIVE, "drift"), 1.0)]);
        for &seed in seeds {
            m.set_param(param!(ADDITIVE, "seed").index(), seed);
        }
        render(m.as_mut(), 4_800, 128, None, None)
    };
    assert_eq!(tone(&[70_000.0]), tone(&[65_535.0]));
    assert_eq!(tone(&[3.0, f32::NAN]), tone(&[3.0]));
}

/// Odd only, it has no energy at the second harmonic: half a cycle on, the
/// wave is its own negative.
#[test]
fn odd_only_is_half_wave_symmetric() {
    let mut m = make(&[(param!(ADDITIVE, "balance"), -1.0), (param!(ADDITIVE, "drift"), 0.0)]);
    let a: Vec<f32> = (0..100).map(|i| i as f32 / 200.0).collect();
    let b: Vec<f32> = a.iter().map(|p| p + 0.5).collect();
    let first = render(m.as_mut(), 100, 100, None, Some(&a));
    let second = render(m.as_mut(), 100, 100, None, Some(&b));
    for (x, y) in first.iter().zip(&second) {
        assert!((x + y).abs() < 1e-5, "{x} and {y}");
    }
}

/// A write of the seed the bank already runs leaves the drift and the
/// offsets alone, so the tone goes on without a jump (rule 3).
#[test]
fn writing_the_same_seed_keeps_the_tone_going() {
    let run = |rewrite: bool| {
        let mut m = make(&[(param!(ADDITIVE, "drift"), 1.0), (param!(ADDITIVE, "stretch"), 0.5)]);
        m.set_param(param!(ADDITIVE, "seed").index(), 3.0);
        let mut out = render(m.as_mut(), 2_400, 128, None, None);
        if rewrite {
            m.set_param(param!(ADDITIVE, "seed").index(), 3.0);
        }
        out.extend(render(m.as_mut(), 2_400, 128, None, None));
        out
    };
    assert_eq!(run(true), run(false));
}

/// While modulation holds the running seed, a knob write of that same seed
/// leaves the drift and the offsets alone: only `process` restarts, and
/// only when the seed it runs with changes.
#[test]
fn a_knob_write_of_the_modulated_seed_keeps_the_tone() {
    let mut a = Additive::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    a.set_param(Additive::DRIFT, 1.0);
    a.set_param(Additive::STRETCH, 0.5);
    // As if modulation had moved the running seed to 65,535.
    a.active = 65_535;
    a.restart(65_535);
    a.bank.set(Settings {
        drift: 1.0,
        stretch: 0.5,
        ..Settings::DEFAULT
    });
    for _ in 0..4_800 {
        a.bank.advance(220.0 / f64::from(RATE));
    }
    let before = *a.bank.partials();
    a.set_param(Additive::SEED, 65_535.0);
    assert_eq!(a.active, 65_535);
    assert_eq!(*a.bank.partials(), before);
}

/// A seed written between two blocks restarts the drift on the first frame
/// after it, whatever the block size (hard rule 2): the write is kept, and
/// `process` restarts on that frame.
#[test]
fn a_seed_write_restarts_on_the_same_frame_at_any_block_size() {
    let tone = |block: usize| {
        let mut m = make(&[(param!(ADDITIVE, "drift"), 1.0), (param!(ADDITIVE, "stretch"), 0.5)]);
        let mut out = render(m.as_mut(), 2_400, block, None, None);
        m.set_param(param!(ADDITIVE, "seed").index(), 7.0);
        out.extend(render(m.as_mut(), 2_400, block, None, None));
        out
    };
    let one = tone(1);
    for block in [7, 64, 512] {
        assert_eq!(tone(block), one, "block = {block}");
    }
    // The write is heard: the tone after it is not the one without it.
    let mut m = make(&[(param!(ADDITIVE, "drift"), 1.0), (param!(ADDITIVE, "stretch"), 0.5)]);
    let unwritten = render(m.as_mut(), 4_800, 64, None, None);
    assert_ne!(unwritten[2_400..], one[2_400..]);
}
