use super::*;
use core::f64::consts::TAU;
use kudelma_core::testing::run;

const RATE: f32 = 48_000.0;

/// A Ring Modulator at `RATE` with `params` set, after `reset`.
fn ring(params: &[(usize, f32)]) -> Ring {
    let mut module = Ring::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module.reset();
    module
}

/// Runs `module` over `input` and `modulator` in blocks of `block` frames.
/// `cabled` says, for each block from the first, whether `modulator` has a cable;
/// past its end the last entry holds.
fn process(module: &mut Ring, input: &[f32], modulator: &[f32], block: usize, cabled: &[bool]) -> Vec<f32> {
    let mut out = vec![0.0; input.len()];
    for (n, ((input, modulator), out)) in input
        .chunks(block)
        .zip(modulator.chunks(block))
        .zip(out.chunks_mut(block))
        .enumerate()
    {
        let plugged = cabled.get(n).or(cabled.last()).copied().unwrap_or(false);
        run(module, RATE, &[input, modulator], &[true, plugged], &mut [out], &[]);
    }
    out
}

/// `frames` of a sine at `hz` with amplitude `amplitude`.
fn sine_wave(hz: f64, amplitude: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| (amplitude * (TAU * hz * n as f64 / f64::from(RATE)).sin()) as f32)
        .collect()
}

/// The magnitude of the DFT of `x` at every bin up to half the rate,
/// scaled so a sine of amplitude `a` on a bin reads `a`.
fn spectrum(x: &[f32]) -> Vec<f64> {
    let n = x.len();
    (0..=n / 2)
        .map(|k| {
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, &v) in x.iter().enumerate() {
                let angle = TAU * (k * i % n) as f64 / n as f64;
                re += f64::from(v) * angle.cos();
                im -= f64::from(v) * angle.sin();
            }
            2.0 * re.hypot(im) / n as f64
        })
        .collect()
}

/// A gain as dB.
fn db(gain: f64) -> f64 {
    20.0 * gain.log10()
}

/// The largest step between two neighbouring frames of `x`.
fn largest_step(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

/// The spoken line for `values`, each a parameter and its value over the
/// defaults, with a cable in `modulator` when `cabled`.
fn spoken(values: &[(usize, f32)], cabled: bool) -> String {
    let mut params: Vec<f32> = RING.params.iter().map(|spec| spec.default).collect();
    for &(index, value) in values {
        params[index] = value;
    }
    spoken_line(&PanelRead {
        data: &[],
        displays: &[],
        params: &params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: if cabled { 1 << Ring::MOD_IN } else { 0 },
        link: None,
    })
}

/// Each spoken line matches its sentence in shapers.md, rule 34, and the
/// frequency reads in the knob's steps.
#[test]
fn the_spoken_line_matches_the_spec() {
    assert_eq!(spoken(&[], false), "Ring Modulator, ring mix. Own sine 100 Hz.");
    assert_eq!(spoken(&[(Ring::MIX, 0.0)], false), "Ring Modulator, dry mix.");
    assert_eq!(spoken(&[(Ring::MIX, 0.0)], true), "Ring Modulator, dry mix.");
    assert_eq!(
        spoken(&[(Ring::MIX, 0.5)], true),
        "Ring Modulator, AM mix. Modulated by a cable. Frequency not used."
    );
    assert_eq!(
        spoken(&[(Ring::MIX, 0.7), (Ring::FREQUENCY, 1_520.0)], false),
        "Ring Modulator, 70% ring mix. Own sine 1.5 kHz."
    );
    assert_eq!(frequency_words(0.25), "0.25 Hz");
    assert_eq!(frequency_words(0.1), "0.1 Hz");
    assert_eq!(frequency_words(999.6), "1 kHz");
    assert_eq!(frequency_words(999.4), "999 Hz");
    assert_eq!(frequency_words(20_000.0), "20 kHz");
}

/// Mix reads "Dry", "AM", "Ring", and "70% ring", and the registry's
/// check passes every parameter (shapers.md, Ring Modulator parameters).
#[test]
fn mix_reads_in_its_words() {
    let mix = &RING.params[Ring::MIX];
    for (value, text) in [
        (0.0, "Dry"),
        (0.5, "AM"),
        (0.48, "AM"),
        (0.52, "AM"),
        (0.7, "70% ring"),
        (1.0, "Ring"),
    ] {
        assert_eq!(mix.value_text(value), text, "{value}");
    }
    assert!(RING.params.iter().all(|spec| spec.check_choices().is_ok()));
}

/// The panel is the spec's table: 13 by 10, the split face 13 by 7 at the
/// top, Frequency at (3, 7), 3 by 3, and Mix at (6, 7), 5 by 3.
#[test]
fn the_panel_matches_its_table() {
    let places: Vec<(&str, u8, u8)> = RING.panel.widgets.iter().map(|w| (w.bind(), w.x, w.y)).collect();
    assert_eq!(places, [("", 0, 0), ("frequency", 3, 7), ("mix", 6, 7)]);
    assert_eq!((RING.panel.width, RING.panel.height), (13, 10));
    let sizes: Vec<(u8, u8)> = RING.panel.widgets.iter().map(|w| RING.widget_size(w)).collect();
    assert_eq!(sizes, [(13, 7), (3, 3), (5, 3)]);
}

/// With sines at 300 Hz in and 1 kHz on `modulator`: Mix 1 gives 700 Hz and
/// 1.3 kHz, each at -6 dB, with every other component at least 80 dB
/// below them; Mix 0.5 gives 300 Hz at -6 dB and the sidebands at -12 dB
/// within 0.1 dB; Mix 0 gives the input exactly (shapers.md, rule 27).
/// 4800 frames make 10 Hz bins, so every tone lies on a bin.
#[test]
fn the_products_are_the_sum_and_difference() {
    let frames = 4_800;
    let input = sine_wave(300.0, 1.0, frames);
    let modulator = sine_wave(1_000.0, 1.0, frames);
    let bin = |hz: usize| hz / 10;

    let out = process(&mut ring(&[(Ring::MIX, 1.0)]), &input, &modulator, 512, &[true]);
    let bins = spectrum(&out);
    for hz in [700, 1_300] {
        assert!(
            (db(bins[bin(hz)]) + 6.0206).abs() < 0.1,
            "{hz} Hz: {} dB",
            db(bins[bin(hz)])
        );
    }
    let loudest_other = bins
        .iter()
        .enumerate()
        .filter(|&(k, _)| k != bin(700) && k != bin(1_300))
        .map(|(_, &m)| m)
        .fold(0.0, f64::max);
    // The margin is about 155 dB, the rounding of `f32`.
    let margin = db(bins[bin(700)]) - db(loudest_other);
    assert!(margin >= 80.0, "the rest is {margin} dB down");

    let out = process(&mut ring(&[(Ring::MIX, 0.5)]), &input, &modulator, 512, &[true]);
    let bins = spectrum(&out);
    for (hz, expected) in [(300, -6.0206), (700, -12.0412), (1_300, -12.0412)] {
        let level = db(bins[bin(hz)]);
        assert!((level - expected).abs() < 0.1, "{hz} Hz: {level} dB");
    }

    let out = process(&mut ring(&[(Ring::MIX, 0.0)]), &input, &modulator, 512, &[true]);
    assert_eq!(out, input);
}

/// With only `in` patched, the module makes sound: `m` is the own sine at
/// Frequency, from phase 0. A voice past a narrower `modulator` bundle reads
/// `modulator`'s default, so it plays the own sine too, whatever its buffer
/// holds (shapers.md, rules 28 and 29).
#[test]
fn an_unplugged_modulator_plays_the_own_sine() {
    let frames = 4_800;
    let input = sine_wave(300.0, 0.5, frames);
    let junk = sine_wave(1_000.0, 1.0, frames);
    let out = process(&mut ring(&[]), &input, &junk, 77, &[false]);
    for (n, (&o, &i)) in out.iter().zip(&input).enumerate() {
        let own = (TAU * 100.0 * n as f64 / f64::from(RATE)).sin() as f32;
        assert!((o - i * own).abs() < 1e-5, "frame {n}: {o} against {}", i * own);
    }
    assert!(out.iter().any(|v| v.abs() > 0.1), "it makes sound");
    let silent = process(&mut ring(&[]), &input, &vec![0.0; frames], 77, &[false]);
    assert_eq!(out, silent, "the buffer of an unplugged `modulator` is never read");
}

/// Plugging and pulling a cable on `modulator` while a tone plays, at 48 kHz,
/// gives no step larger than the larger of the two products' own largest
/// steps, plus 1/240 of the largest difference between the two products.
/// The switch takes 5 ms, 240 frames (shapers.md, rule 28).
#[test]
fn plugging_and_pulling_fades_between_the_sources() {
    let frames = 14_400;
    let input = sine_wave(300.0, 0.5, frames);
    let modulator = sine_wave(1_000.0, 0.8, frames);
    for mix in [1.0, 0.5, 0.3] {
        let own = process(&mut ring(&[(Ring::MIX, mix)]), &input, &modulator, 64, &[false]);
        let cable = process(&mut ring(&[(Ring::MIX, mix)]), &input, &modulator, 64, &[true]);
        // Plugged at frame 4800, pulled at 9600, and plugged again 64
        // frames later, inside the pull's fade, which turns around.
        let mut cabled = vec![false; 75];
        cabled.extend(vec![true; 75]);
        cabled.push(false);
        cabled.push(true);
        let out = process(&mut ring(&[(Ring::MIX, mix)]), &input, &modulator, 64, &cabled);
        let difference = own.iter().zip(&cable).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        let bound = largest_step(&own).max(largest_step(&cable)) + difference / 240.0 + 1e-6;
        assert!(
            largest_step(&out) <= bound,
            "mix {mix}: {} > {bound}",
            largest_step(&out)
        );
        assert_eq!(out[..4_800], own[..4_800], "mix {mix}: the own sine before the plug");
        assert_eq!(
            out[4_800 + 240..9_600],
            cable[4_800 + 240..9_600],
            "mix {mix}: the cable after its fade"
        );
        assert_ne!(out[4_800 + 100], own[4_800 + 100], "mix {mix}: the fade has begun");
    }
}

/// When a voice falls past a narrower `modulator` bundle, its buffer reads
/// the default 0 at once, with no engine fade. The fade to the own sine
/// starts from the last cable value, held, so the output does not step to
/// 0 (shapers.md, rule 28).
#[test]
fn a_narrowing_bundle_fades_from_the_last_cable_value() {
    let frames = 960;
    let input = vec![0.5; frames];
    let mut modulator = vec![0.52; 480];
    modulator.extend(vec![0.0; 480]);
    // 480 frames in blocks of 48: ten blocks with the cable, then the default.
    let mut cabled = vec![true; 10];
    cabled.push(false);
    let out = process(&mut ring(&[]), &input, &modulator, 48, &cabled);
    assert!((out[479] - 0.26).abs() < 1e-6, "{}", out[479]);
    let step = largest_step(&out[470..]);
    assert!(step < 0.01, "the largest step is {step}");
}

/// A module whose first call has a cable in `modulator`, as a patch that loads
/// with one does, plays the cable from its first frame with no fade, after
/// `new` and after `reset` (shapers.md, rule 28). Both signals start away
/// from 0, so a fade or an offset on the first frame would show.
#[test]
fn a_cable_at_the_first_call_starts_with_no_fade() {
    let frames = 960;
    let input = vec![0.5; frames];
    let modulator: Vec<f32> = (0..frames)
        .map(|n| (0.8 * (TAU * 1_000.0 * n as f64 / f64::from(RATE)).cos()) as f32)
        .collect();
    let expected: Vec<f32> = input.iter().zip(&modulator).map(|(i, m)| i * m).collect();
    let mut module = ring(&[]);
    assert_eq!(process(&mut module, &input, &modulator, 64, &[true]), expected);
    process(&mut module, &input, &modulator, 64, &[false]);
    module.reset();
    assert_eq!(
        process(&mut module, &input, &modulator, 64, &[true]),
        expected,
        "after reset"
    );
}

/// Zeros in give exact zeros out, with the own sine and with a cable, at
/// every mix, from the first frame after `reset` (shapers.md, criteria).
#[test]
fn silence_stays_silent() {
    let zeros = vec![0.0; 2_400];
    let modulator = sine_wave(1_000.0, 1.0, 2_400);
    for mix in [0.0, 0.3, 0.5, 1.0] {
        for cabled in [false, true] {
            let out = process(&mut ring(&[(Ring::MIX, mix)]), &zeros, &modulator, 77, &[cabled]);
            assert!(out.iter().all(|&v| v == 0.0), "mix {mix}, cabled {cabled}");
        }
    }
}

/// With the own sine the output is never louder than the input, at any
/// mix and frequency (shapers.md, rules 30 and 32).
#[test]
fn the_own_sine_never_makes_it_louder() {
    let frames = 4_800;
    let input: Vec<f32> = (0..frames)
        .map(|n| (n as f32 * 0.37).sin() * 0.9 + (n as f32 * 0.011).cos() * 0.1)
        .collect();
    for mix in [0.0, 0.2, 0.5, 0.8, 1.0] {
        for hz in [0.1, 100.0, 7_000.0, 20_000.0] {
            let out = process(
                &mut ring(&[(Ring::MIX, mix), (Ring::FREQUENCY, hz)]),
                &input,
                &vec![0.0; frames],
                77,
                &[false],
            );
            for (o, i) in out.iter().zip(&input) {
                assert!(o.abs() <= i.abs() * (1.0 + 1e-6), "mix {mix}, {hz} Hz: {o} from {i}");
            }
        }
    }
}

/// The output is the same at every block size: the source, the fade, and
/// the glides step once per frame (rule 2 of the hard rules).
#[test]
fn every_block_size_gives_the_same_output() {
    let frames = 4_800;
    let input = sine_wave(300.0, 0.5, frames);
    let modulator = sine_wave(1_000.0, 0.8, frames);
    // The cable comes and goes every 512 frames, as blocks of 512 see it.
    let pattern: Vec<bool> = (0..frames).map(|n| (n / 512) % 2 == 1).collect();
    let by_block = |block: usize| {
        let mut module = ring(&[(Ring::MIX, 0.6)]);
        module.set_param(Ring::FREQUENCY, 440.0);
        let cabled: Vec<bool> = pattern.chunks(block).map(|c| c[0]).collect();
        process(&mut module, &input, &modulator, block, &cabled)
    };
    let whole = by_block(512);
    for block in [1, 64, 128, 256] {
        assert_eq!(by_block(block), whole, "block {block}");
    }
}

/// `reset` starts the own sine again from phase 0, so two runs match.
#[test]
fn reset_starts_the_own_sine_again() {
    let frames = 2_400;
    let input = sine_wave(300.0, 0.5, frames);
    let zeros = vec![0.0; frames];
    let mut module = ring(&[(Ring::FREQUENCY, 37.0)]);
    let first = process(&mut module, &input, &zeros, 77, &[false]);
    module.reset();
    assert_eq!(process(&mut module, &input, &zeros, 77, &[false]), first);
}

/// A NaN or infinite sample on either input plays as 0 for its frame, and
/// the next frames are as before.
#[test]
fn a_bad_input_is_0_for_its_frame() {
    let frames = 480;
    let mut input = sine_wave(300.0, 0.5, frames);
    let mut modulator = sine_wave(1_000.0, 0.8, frames);
    let clean = process(&mut ring(&[]), &input, &modulator, 64, &[true]);
    input[100] = f32::NAN;
    modulator[200] = f32::INFINITY;
    let out = process(&mut ring(&[]), &input, &modulator, 64, &[true]);
    assert_eq!(out[100], 0.0);
    assert_eq!(out[200], 0.0);
    for n in (0..frames).filter(|&n| n != 100 && n != 200) {
        assert_eq!(out[n], clean[n], "frame {n}");
    }
}
