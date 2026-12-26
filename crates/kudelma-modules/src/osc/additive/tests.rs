use super::*;
use kudelma_core::testing::run_with_context;
use kudelma_core::{Lane, ParamKey, Pattern, SlotData, Step, param};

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

/// The slot at its default, as the engine lends it: a saw's levels.
fn default_drawing() -> SlotData {
    SlotData::played_default(&ADDITIVE.data[Additive::LEVELS])
}

/// A drawing with partial `k`, from 1, at `level(k)`.
fn drawing(level: impl Fn(usize) -> f32) -> SlotData {
    let steps = (1..=MOST_PARTIALS)
        .map(|k| Step {
            value: level(k),
            ..Step::DEFAULT
        })
        .collect();
    SlotData::Pattern(std::sync::Arc::new(
        Pattern::new(vec![Lane::Steps(steps)], Vec::new()).0,
    ))
}

/// Renders `frames` frames of the default drawing in blocks of `block`, with
/// `pitch` and `phase` on cables when given. Returns `out`.
fn render(
    m: &mut dyn Module,
    frames: usize,
    block: usize,
    pitch_in: Option<&[f32]>,
    phase: Option<&[f32]>,
) -> Vec<f32> {
    render_drawn(m, &default_drawing(), frames, block, pitch_in, phase)
}

/// [`render`] with `drawn` in the data slot.
fn render_drawn(
    m: &mut dyn Module,
    drawn: &SlotData,
    frames: usize,
    block: usize,
    pitch_in: Option<&[f32]>,
    phase: Option<&[f32]>,
) -> Vec<f32> {
    let data = [drawn.clone()];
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
        let ctx = ProcessContext::new(RATE, end - start, &[]).with_data(&data);
        run_with_context(
            m,
            &ctx,
            &[
                &ins[0][start..end],
                &ins[1][start..end],
                &ins[2][start..end],
                &ins[3][start..end],
            ],
            &[pitch_in.is_some(), phase.is_some(), false, false],
            &mut [&mut out[start..end]],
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

/// With nothing patched it plays at once, a saw that peaks near 1.2 while its
/// partials have hardly drifted.
#[test]
fn it_plays_with_nothing_patched() {
    let mut m = make(&[]);
    let out = render(m.as_mut(), 4_800, 64, None, None);
    assert!(peak(&out) > 0.2, "it plays: {}", peak(&out));
    assert!(peak(&out) < 1.25, "a saw's peak: {}", peak(&out));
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

/// A new Additive drifts a little, at 0.3, so it is not the still tone. Two
/// with the same seed play the same bits, and another seed sets them apart.
#[test]
fn a_new_additive_drifts() {
    let tone = |params: &[(ParamKey, f32)]| render(make(params).as_mut(), 48_000, 128, None, None);
    let new = tone(&[]);
    assert_eq!(new, tone(&[(param!(ADDITIVE, "drift"), 0.3)]));
    assert_ne!(new, tone(&[(param!(ADDITIVE, "drift"), 0.0)]));
    assert_eq!(new, tone(&[]), "the same seed");
    assert_ne!(new, tone(&[(param!(ADDITIVE, "seed"), 2.0)]), "another seed");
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

/// The drawing sets the levels. Drift is 0 on purpose, as a formula is the
/// measure: with only partial 3 drawn full, the tone is
/// that sine alone, upside down, at the Saw's first partial's level.
#[test]
fn the_drawing_is_the_tone() {
    let phase: Vec<f32> = (0..200).map(|i| i as f32 / 200.0).collect();
    let mut m = make(&[(param!(ADDITIVE, "drift"), 0.0)]);
    let third = drawing(|k| if k == 3 { 1.0 } else { 0.0 });
    let out = render_drawn(m.as_mut(), &third, 200, 64, None, Some(&phase));
    for (p, y) in phase.iter().zip(&out) {
        let sine = -core::f32::consts::FRAC_2_PI * (core::f32::consts::TAU * 3.0 * p).sin();
        assert!((y - sine).abs() < 1e-5, "at {p}: {y} and {sine}");
    }
}

/// With Drift at 0, set here on purpose, a new Additive is the Oscillator's Saw, which
/// proves that the sum of partials is right: the two at one pitch differ only by the Saw's
/// partials above the 64th, so they add as one tone and never cancel. At
/// 110 Hz those are 65 to 218, whose share of the power is
/// `(1/64.5 − 1/218.5) / (π²/6)`, so the difference is 0.081 of the Saw,
/// 22 dB down.
#[test]
fn with_no_drift_the_default_is_the_oscillators_saw() {
    let Some(create) = crate::osc::OSCILLATOR.role.factory() else {
        unreachable!("the Oscillator plays")
    };
    let mut saw = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    saw.set_param(param!(crate::osc::OSCILLATOR, "shape").index(), 2.0);
    saw.reset();
    let frames = 48_000;
    let pitch = vec![kudelma_core::signal::pitch::from_hz(110.0); frames];
    let additive = render(
        make(&[(param!(ADDITIVE, "drift"), 0.0)]).as_mut(),
        frames,
        512,
        Some(&pitch),
        None,
    );
    let zeros = vec![0.0; 512];
    let mut plain = vec![0.0; frames];
    for (pitch, out) in pitch.chunks(512).zip(plain.chunks_mut(512)) {
        let quiet = &zeros[..pitch.len()];
        let ctx = ProcessContext::new(RATE, pitch.len(), &[]);
        let cabled = [true, false, false, false];
        run_with_context(saw.as_mut(), &ctx, &[pitch, quiet, quiet, quiet], &cabled, &mut [out]);
    }
    let rms = |pairs: &dyn Fn(f32, f32) -> f32| {
        let sum: f64 = additive
            .iter()
            .zip(&plain)
            .map(|(&a, &s)| f64::from(pairs(a, s)).powi(2))
            .sum();
        (sum / frames as f64).sqrt()
    };
    let alone = rms(&|_, s| s);
    let left = rms(&|a, s| a - s) / alone;
    assert!((0.07..0.09).contains(&left), "their difference is {left} of the Saw");
    let both = rms(&|a, s| a + s) / alone;
    assert!(both > 1.98, "together they are {both} times the Saw");
}

/// Phase modulation that reads the wave at three times its pitch plays what a
/// phase cable at three times the pitch plays: the partials that would pass
/// the top of the band fade out at the speed they are read at (rule 2;
/// oscillators.md, rule 14). At 660 Hz the 33rd is the first silent one, and
/// at 220 Hz all 64 play. Drift is 0, as the two move the offsets differently.
#[test]
fn phase_mod_fades_the_partials_by_the_speed_of_the_read() {
    let frames = 4_800;
    let ramp = |hz: f64| -> Vec<f32> {
        (0..frames)
            .map(|n| (hz * n as f64 / f64::from(RATE)).fract() as f32)
            .collect()
    };
    let (zeros, twice, thrice) = (vec![0.0; frames], ramp(440.0), ramp(660.0));
    let once = ramp(220.0);
    let play = |phase: &[f32], moved_by: &[f32]| {
        let data = [default_drawing()];
        let mut out = vec![0.0; frames];
        let ctx = ProcessContext::new(RATE, frames, &[]).with_data(&data);
        let cabled = [false, true, true, false];
        run_with_context(
            make(&[(param!(ADDITIVE, "drift"), 0.0)]).as_mut(),
            &ctx,
            &[&zeros, phase, moved_by, &zeros],
            &cabled,
            &mut [&mut out],
        );
        out
    };
    let (modulated, plain) = (play(&once, &twice), play(&thrice, &zeros));
    // The first frame has no step yet, so nothing fades there.
    for (n, (a, b)) in modulated.iter().zip(&plain).enumerate().skip(1) {
        assert!((a - b).abs() < 1e-3, "frame {n}: {a} and {b}");
    }
}

/// Every bar at 0 is silence.
#[test]
fn an_empty_drawing_is_silent() {
    let mut m = make(&[(param!(ADDITIVE, "drift"), 1.0)]);
    let out = render_drawn(m.as_mut(), &drawing(|_| 0.0), 4_800, 64, None, None);
    assert!(out.iter().all(|y| *y == 0.0));
}

/// A drawing and a Slope that change between blocks give the same frames at
/// any block size, and glide: no step is far above the usual ones.
#[test]
fn a_changed_drawing_glides_the_same_at_any_block_size() {
    let hollow = drawing(|k| if k % 2 == 1 { 0.3 } else { 0.0 });
    let tone = |block: usize| {
        let mut m = make(&[(param!(ADDITIVE, "partials"), 8.0)]);
        let mut out = render(m.as_mut(), 1_000, block, None, None);
        out.extend(render_drawn(m.as_mut(), &hollow, 1_000, block, None, None));
        m.set_param(param!(ADDITIVE, "slope").index(), 1.0);
        out.extend(render_drawn(m.as_mut(), &hollow, 1_000, block, None, None));
        out
    };
    let one = tone(1);
    for block in [77, 512] {
        assert_eq!(tone(block), one, "block = {block}");
    }
    let step = |from: usize, to: usize| {
        one[from..to]
            .windows(2)
            .fold(0.0_f32, |m, w| m.max((w[1] - w[0]).abs()))
    };
    let usual = step(0, 1_000).max(step(2_200, 3_000));
    assert!(step(990, 2_200) < usual * 1.2, "{} against {usual}", step(990, 2_200));
}

/// Drift back at 0 brings the still tone back: 2 s later the frames are the
/// ones of a tone that never drifted, at any block size, and a state
/// handover in the middle of the way changes none (rule 5).
#[test]
fn drift_back_at_0_brings_the_still_tone_back() {
    let drift = param!(ADDITIVE, "drift").index();
    let tone = |block: usize, handover: bool| {
        let mut m = make(&[(param!(ADDITIVE, "drift"), 1.0)]);
        let mut out = render(m.as_mut(), 9_600, block, None, None);
        m.set_param(drift, 0.0);
        out.extend(render(m.as_mut(), 48_000, block, None, None));
        if handover {
            let mut next = make(&[]);
            assert!(next.copy_state_from(m.as_ref()), "the state goes over");
            m = next;
        }
        out.extend(render(m.as_mut(), 52_800, block, None, None));
        out
    };
    let one = tone(77, false);
    assert_eq!(tone(512, false), one);
    assert_eq!(tone(512, true), one);
    let still = render(
        make(&[(param!(ADDITIVE, "drift"), 0.0)]).as_mut(),
        one.len(),
        512,
        None,
        None,
    );
    assert_ne!(one[60_000..90_000], still[60_000..90_000], "on the way");
    let home = 9_600 + 96_000;
    assert_eq!(one[home..], still[home..], "back in line");
}
