use super::*;
use core::f64::consts::TAU;
use loom_core::testing::run;
use loom_dsp::shaper::Order;

const RATE: f32 = 48_000.0;

/// A Shaper at `RATE` with `params` set, after `reset`.
fn shaper(params: &[(usize, f32)]) -> Shaper {
    let mut module = Shaper::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module.reset();
    module
}

/// Runs `module` over `input` in blocks of `block` frames.
fn process(module: &mut Shaper, input: &[f32], block: usize) -> Vec<f32> {
    let mut out = vec![0.0; input.len()];
    for (input, out) in input.chunks(block).zip(out.chunks_mut(block)) {
        run(module, RATE, &[input], &[true], &mut [out], &[]);
    }
    out
}

/// `seconds` of a sine at `hz` with amplitude `amplitude`.
fn sine(hz: f64, amplitude: f64, seconds: f64) -> Vec<f32> {
    let frames = (seconds * f64::from(RATE)).round() as usize;
    (0..frames)
        .map(|n| (amplitude * (TAU * hz * n as f64 / f64::from(RATE)).sin()) as f32)
        .collect()
}

/// The RMS level of `signal`.
fn rms(signal: &[f32]) -> f64 {
    (signal.iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>() / signal.len() as f64).sqrt()
}

/// Every curve as its `curve` and `harmonic` values: the six plain curves
/// and Harmonic at each order.
fn every_curve() -> Vec<(f32, f32)> {
    let mut curves: Vec<(f32, f32)> = (0..6).map(|c| (c as f32, 3.0)).collect();
    curves.extend((Order::LOWEST..=Order::HIGHEST).map(|n| (6.0, n as f32)));
    curves
}

/// The spoken line for `values`, each a parameter and its value over the
/// defaults.
fn spoken(values: &[(usize, f32)]) -> String {
    let mut params: Vec<f32> = SHAPER.params.iter().map(|spec| spec.default).collect();
    for &(index, value) in values {
        params[index] = value;
    }
    spoken_line(&PanelRead {
        displays: &[],
        params: &params,
        tempo: 120.0,
        beats_per_bar: 4.0,
    })
}

/// Each spoken line matches its sentence in shapers.md, Shaper panel.
#[test]
fn the_spoken_line_matches_the_spec() {
    assert_eq!(spoken(&[]), "Shaper, Saturate. Drive +9 dB, bias 0, mix 100%.");
    assert_eq!(
        spoken(&[(Shaper::CURVE, 6.0), (Shaper::DRIVE, 0.0)]),
        "Shaper, Harmonic 3. Drive 0 dB, bias 0, mix 100%."
    );
    assert_eq!(
        spoken(&[(Shaper::MATCH, 0.0)]),
        "Shaper, Saturate. Drive +9 dB, bias 0, mix 100%, match off."
    );
    assert_eq!(
        spoken(&[(Shaper::CURVE, 5.0), (Shaper::BIAS, -0.5), (Shaper::MIX, 0.25)]),
        "Shaper, Half rectify. Drive +9 dB, bias -0.5, mix 25%."
    );
}

/// Drive reads in whole dB, and Tone in the shared words.
#[test]
fn drive_and_tone_read_as_the_spec_says() {
    let spec = |index: usize| &SHAPER.params[index];
    assert_eq!(spec(Shaper::DRIVE).value_text(0.25), "+9 dB");
    assert_eq!(spec(Shaper::DRIVE).value_text(0.0), "0 dB");
    assert_eq!(spec(Shaper::DRIVE).value_text(1.0), "+36 dB");
    assert_eq!(spec(Shaper::TONE).value_text(-0.4), "Dark 40%");
    assert_eq!(spec(Shaper::TONE).value_text(0.0), "Flat");
    assert_eq!(spec(Shaper::TONE).value_text(0.4), "Thin 40%");
}

/// The panel holds the spec's widgets at their places, and Harmonic shows
/// only in Harmonic.
#[test]
fn the_panel_matches_its_table() {
    let places: Vec<(&str, u8, u8)> = SHAPER.panel.widgets.iter().map(|w| (w.bind(), w.x, w.y)).collect();
    assert_eq!(
        places,
        [
            ("out", 0, 0),
            ("curve", 1, 6),
            ("match", 9, 6),
            ("drive", 1, 8),
            ("bias", 5, 8),
            ("tone", 9, 8),
            ("harmonic", 1, 11),
            ("mix", 5, 11),
            ("output", 9, 11),
        ]
    );
    assert_eq!((SHAPER.panel.width, SHAPER.panel.height), (13, 14));
    let harmonic = SHAPER.panel.widgets.iter().find(|w| w.bind() == "harmonic").unwrap();
    let mut params: Vec<f32> = SHAPER.params.iter().map(|spec| spec.default).collect();
    assert!(!SHAPER.is_widget_shown(harmonic, &params));
    params[Shaper::CURVE] = 6.0;
    assert!(SHAPER.is_widget_shown(harmonic, &params));
}

/// The preview is the curve at the current drive and bias, centred, and
/// clipped at its edges.
#[test]
fn the_preview_is_the_curve() {
    let mut params: Vec<f32> = SHAPER.params.iter().map(|spec| spec.default).collect();
    params[Shaper::DRIVE] = 0.0;
    params[Shaper::CURVE] = 2.0;
    // Hard clip at 0 dB is the line y = x.
    for x in [0.0, 0.25, 0.5, 0.75, 1.0] {
        assert!((shape_preview(&params, x) - x).abs() < 1e-6, "{x}");
    }
    // An even Harmonic reaches 2 and runs off the top.
    params[Shaper::CURVE] = 6.0;
    params[Shaper::HARMONIC] = 2.0;
    assert_eq!(shape_preview(&params, 1.0), 1.0);
}

/// Zeros in give exact zeros out, for every curve, at every bias, while the
/// bias moves, and from the first frame after `reset` (rule 8).
#[test]
fn silence_stays_silent_at_every_bias() {
    let silence = vec![0.0; 4_800];
    for (curve, harmonic) in every_curve() {
        for drive in [0.0, 0.25, 1.0] {
            for bias in [-1.0, -0.6, -0.1, 0.0, 0.2, 0.7, 1.0] {
                let mut module = shaper(&[
                    (Shaper::CURVE, curve),
                    (Shaper::HARMONIC, harmonic),
                    (Shaper::DRIVE, drive),
                    (Shaper::BIAS, bias),
                ]);
                let out = process(&mut module, &silence, 77);
                assert!(out.iter().all(|&y| y == 0.0), "curve {curve} {harmonic}, bias {bias}");
                // The bias glides to a new value, every 10 ms.
                for step in 0..10 {
                    module.set_param(Shaper::BIAS, ((step * 7) % 11) as f32 / 5.0 - 1.0);
                    let out = process(&mut module, &silence[..480], 1);
                    assert!(out.iter().all(|&y| y == 0.0), "curve {curve} {harmonic}, swept");
                }
                module.reset();
                assert_eq!(process(&mut module, &silence[..1], 1), [0.0]);
            }
        }
    }
}

/// Match's weight moves by at most 1/90 of its change in any frame when
/// Match is turned on or off while a sine plays (rule 12).
#[test]
fn match_turns_on_and_off_gently() {
    let tone = sine(1_000.0, 0.5, 0.1);
    let mut module = shaper(&[(Shaper::DRIVE, 1.0)]);
    process(&mut module, &tone, 64);
    for target in [0.0_f32, 1.0, 0.0] {
        module.set_param(Shaper::MATCH, target);
        let mut last = module.match_weight.current();
        let mut biggest: f32 = 0.0;
        for x in &tone {
            process(&mut module, &[*x], 1);
            let now = module.match_weight.current();
            biggest = biggest.max((now - last).abs());
            last = now;
        }
        assert!(biggest <= 1.0 / 90.0, "{biggest}");
        assert!((last - target).abs() < 1e-3, "reached {last}");
    }
}

/// The defaults keep a -6 dBFS sine at 1 kHz at its level within 0.5 dB,
/// and add a third harmonic above -60 dB.
#[test]
fn the_defaults_keep_the_level_and_add_a_third_harmonic() {
    let tone = sine(1_000.0, 0.5, 1.2);
    let out = process(&mut shaper(&[]), &tone, 512);
    let tail = &out[48_000..];
    let level = 20.0 * (rms(tail) / rms(&tone[48_000..])).log10();
    assert!(level.abs() <= 0.5, "{level} dB");
    let third = {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, &y) in tail.iter().enumerate() {
            let angle = TAU * 3_000.0 * n as f64 / f64::from(RATE);
            re += f64::from(y) * angle.cos();
            im += f64::from(y) * angle.sin();
        }
        2.0 * (re * re + im * im).sqrt() / tail.len() as f64
    };
    assert!(
        20.0 * third.log10() > -60.0,
        "third harmonic {} dB",
        20.0 * third.log10()
    );
}

/// Match keeps a -6 dBFS sine at its level over the drive range through
/// the whole module, measured after 1 s: near 100 Hz within 0.5 dB, or 2.6 dB
/// for Harmonic, and near 1 kHz within 0.5 dB for the four curves rule 12
/// names. Each runs at a frequency whose period is not a whole number of
/// samples and at one whose period is. The closest case uses 0.96 of its
/// bound.
#[test]
fn match_keeps_a_minus_6_db_sine_at_its_level() {
    let low = [99.6, 100.0];
    let high = [999.0, 1_000.0];
    let mut worst: f64 = 0.0;
    for (curve, harmonic) in every_curve() {
        let bound = if curve == 6.0 { 2.6 } else { 0.5 };
        let high_too = [0.0, 1.0, 2.0, 5.0].contains(&curve);
        let frequencies = low.iter().chain(if high_too { &high[..] } else { &[] });
        for &hz in frequencies {
            let tone = sine(hz, 0.5, 1.2);
            let want = rms(&tone[48_000..]);
            for step in 0..=16 {
                let drive = step as f32 / 16.0;
                let mut module = shaper(&[
                    (Shaper::CURVE, curve),
                    (Shaper::HARMONIC, harmonic),
                    (Shaper::DRIVE, drive),
                ]);
                let out = process(&mut module, &tone, 512);
                let db = 20.0 * (rms(&out[48_000..]) / want).log10();
                worst = worst.max(db.abs() / bound);
                assert!(
                    db.abs() <= bound,
                    "curve {curve} {harmonic}, {hz} Hz, drive {drive}: {db} dB"
                );
            }
        }
    }
    // The margin: the closest case's share of its bound.
    assert!(worst < 1.0, "{worst}");
}

/// Full-scale noise at drive 1 and +24 dB out, and 1e15 held while the
/// drive sweeps, stay finite and within the bound of rule 15 for every
/// curve: `|wet| ≤ 160`, so `|out| ≤ 160` times the output gain.
#[test]
fn huge_inputs_stay_bounded() {
    let gain = db_to_gain(24.0);
    let mut rng = loom_dsp::random::Rng::new(5);
    let noise: Vec<f32> = (0..480_000).map(|_| 2.0 * rng.draw() - 1.0).collect();
    let huge = vec![1e15_f32; 4_800];
    for (curve, harmonic) in every_curve() {
        let mut module = shaper(&[
            (Shaper::CURVE, curve),
            (Shaper::HARMONIC, harmonic),
            (Shaper::DRIVE, 1.0),
            (Shaper::OUTPUT, 24.0),
        ]);
        let out = process(&mut module, &noise, 512);
        assert!(
            out.iter().all(|y| y.is_finite() && y.abs() <= 160.0 * gain),
            "noise, {curve} {harmonic}"
        );
        let mut module = shaper(&[
            (Shaper::CURVE, curve),
            (Shaper::HARMONIC, harmonic),
            (Shaper::DRIVE, 0.0),
        ]);
        for step in 0..=100 {
            module.set_param(Shaper::DRIVE, step as f32 / 100.0);
            let out = process(&mut module, &huge[..480], 77);
            assert!(
                out.iter().all(|y| y.is_finite() && y.abs() <= 160.0),
                "1e15, {curve} {harmonic}"
            );
        }
    }
}

/// The largest step from one output to the next.
fn largest_step(out: &[f32]) -> f64 {
    out.windows(2)
        .map(|pair| (f64::from(pair[1]) - f64::from(pair[0])).abs())
        .fold(0.0, f64::max)
}

/// The largest difference between two curves' `m × w` over `input`, at
/// `drive` and bias 0, from the `loom-dsp` curve and its table row.
fn largest_difference(a: Curve, b: Curve, drive: f32, input: &[f32]) -> f64 {
    let g = drive_gain(drive);
    let (mut sa, mut sb) = (Waveshaper::new(a), Waveshaper::new(b));
    let ma = f64::from(match_table::gain(match_table::shaper_row(a), drive));
    let mb = f64::from(match_table::gain(match_table::shaper_row(b), drive));
    input
        .iter()
        .map(|&x| {
            let u = g * x;
            (ma * sa.tick(u) - mb * sb.tick(u)).abs()
        })
        .fold(0.0, f64::max)
}

/// Curve changes fade (rule 11): under a 1 kHz sine at -6 dBFS with Match
/// on and Tone 0, no step at `out` is larger than the larger step of the
/// curves alone plus 1/480 of the largest difference between any two of
/// their `m × w`. Returns the closest case's share of its bound.
fn check_changes(changes: &[(usize, f32, f32)], drive: f32, every: usize) -> f64 {
    let tone = sine(1_000.0, 0.5, 0.5);
    let curves: Vec<(f32, f32)> = changes.iter().map(|&(_, c, h)| (c, h)).collect();
    let alone = curves
        .iter()
        .map(|&(curve, harmonic)| {
            let mut module = shaper(&[
                (Shaper::CURVE, curve),
                (Shaper::HARMONIC, harmonic),
                (Shaper::DRIVE, drive),
            ]);
            largest_step(&process(&mut module, &tone, 512))
        })
        .fold(0.0, f64::max);
    let mut difference: f64 = 0.0;
    for &(a, ha) in &curves {
        for &(b, hb) in &curves {
            difference = difference.max(largest_difference(curve_of(a, ha), curve_of(b, hb), drive, &tone));
        }
    }
    let (first_curve, first_harmonic) = curves[0];
    let mut module = shaper(&[
        (Shaper::CURVE, first_curve),
        (Shaper::HARMONIC, first_harmonic),
        (Shaper::DRIVE, drive),
    ]);
    let mut out = Vec::with_capacity(tone.len());
    for (k, chunk) in tone.chunks(every).enumerate() {
        let (_, curve, harmonic) = changes[k % changes.len()];
        module.set_param(Shaper::CURVE, curve);
        module.set_param(Shaper::HARMONIC, harmonic);
        out.extend(process(&mut module, chunk, 1));
    }
    let step = largest_step(&out);
    let bound = alone + difference / 480.0;
    assert!(step <= bound, "{changes:?} every {every}: step {step}, bound {bound}");
    step / bound
}

/// Curve changes stay within the bound: Saturate to Rectify, Harmonic 3 to
/// 4, Saturate to Hard clip, each at drive 1, and `harmonic` stepped every
/// 10 ms and every 64 frames. The margins, as shares of the bound: Saturate
/// to Hard clip 0.99995, the closest; Harmonic 3 to 4 0.997; `harmonic`
/// every 64 frames 0.996 and every 10 ms 0.987; Saturate to Rectify 0.16.
#[test]
fn curve_changes_fade_within_the_bound() {
    let mut closest: f64 = 0.0;
    for (a, b) in [
        ((0.0, 3.0), (4.0, 3.0)),
        ((6.0, 3.0), (6.0, 4.0)),
        ((0.0, 3.0), (2.0, 3.0)),
    ] {
        closest = closest.max(check_changes(&[(0, a.0, a.1), (1, b.0, b.1)], 1.0, 4_800));
    }
    let steps: Vec<(usize, f32, f32)> = (2..=8).map(|n| (0, 6.0, n as f32)).collect();
    closest = closest.max(check_changes(&steps, 0.25, 480));
    closest = closest.max(check_changes(&steps, 0.25, 64));
    assert!(closest <= 1.0, "{closest}");
}
