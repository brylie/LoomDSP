use super::*;
use crate::fx;
use core::f64::consts::TAU;
use kudelma_core::testing::run;

const RATE: f32 = 48_000.0;

/// A Drive at `rate` with `params` set, after `reset`.
fn drive_at(rate: f32, params: &[(usize, f32)]) -> Drive {
    let mut module = Drive::new(&ModuleConfig {
        sample_rate: rate,
        max_block: 512,
    });
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module.reset();
    module
}

/// A Drive at `RATE` with `params` set, after `reset`.
fn drive(params: &[(usize, f32)]) -> Drive {
    drive_at(RATE, params)
}

/// Runs `module` at `rate` over `input` in blocks of `block` frames.
fn process_at(rate: f32, module: &mut Drive, input: &[f32], block: usize) -> Vec<f32> {
    let mut out = vec![0.0; input.len()];
    for (input, out) in input.chunks(block).zip(out.chunks_mut(block)) {
        run(module, rate, &[input], &[true], &mut [out], &[]);
    }
    out
}

/// Runs `module` at `RATE` over `input` in blocks of `block` frames.
fn process(module: &mut Drive, input: &[f32], block: usize) -> Vec<f32> {
    process_at(RATE, module, input, block)
}

/// `seconds` of a sine at `hz` with amplitude `amplitude`, at `rate`.
fn sine_at(rate: f32, hz: f64, amplitude: f64, seconds: f64) -> Vec<f32> {
    let frames = (seconds * f64::from(rate)).round() as usize;
    (0..frames)
        .map(|n| (amplitude * (TAU * hz * n as f64 / f64::from(rate)).sin()) as f32)
        .collect()
}

/// `seconds` of a sine at `hz` with amplitude `amplitude`, at `RATE`.
fn sine(hz: f64, amplitude: f64, seconds: f64) -> Vec<f32> {
    sine_at(RATE, hz, amplitude, seconds)
}

/// The RMS level of `signal`.
fn rms(signal: &[f32]) -> f64 {
    (signal.iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>() / signal.len() as f64).sqrt()
}

/// Every mode, by its `mode` value.
fn every_mode() -> impl Iterator<Item = f32> {
    (0..DRIVE_MODES.len()).map(|mode| mode as f32)
}

/// The spoken line for `values`, each a parameter and its value over the
/// defaults.
fn spoken(values: &[(usize, f32)]) -> String {
    let mut params: Vec<f32> = DRIVE.params.iter().map(|spec| spec.default).collect();
    for &(index, value) in values {
        params[index] = value;
    }
    spoken_line(&PanelRead {
        data: &[],
        displays: &[],
        params: &params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    })
}

/// The spoken line matches rule 40, and reads Drive in the mode's span.
#[test]
fn the_spoken_line_matches_the_spec() {
    assert_eq!(spoken(&[]), "Drive, Overdrive. Drive +12 dB, low cut 30 Hz, mix 100%.");
    assert_eq!(
        spoken(&[(Drive::MATCH, 0.0)]),
        "Drive, Overdrive. Drive +12 dB, low cut 30 Hz, mix 100%, match off."
    );
    assert_eq!(
        spoken(&[(Drive::MODE, 5.0), (Drive::MIX, 0.5)]),
        "Drive, Fuzz. Drive +19 dB, low cut 30 Hz, mix 50%."
    );
}

/// Drive reads in dB in each mode's span, the mode names come from the
/// modes' settings, and Tone has its words.
#[test]
fn drive_reads_in_each_mode_s_span() {
    let texts: Vec<String> = every_mode()
        .map(|mode| {
            let spec = DRIVE.spec_at(Drive::DRIVE, &[mode]).unwrap();
            spec.value_text(0.4)
        })
        .collect();
    assert_eq!(texts, ["+5 dB", "+10 dB", "+12 dB", "+12 dB", "+16 dB", "+19 dB"]);
    let tops: Vec<String> = every_mode()
        .map(|mode| DRIVE.spec_at(Drive::DRIVE, &[mode]).unwrap().value_text(1.0))
        .collect();
    assert_eq!(tops, ["+12 dB", "+24 dB", "+30 dB", "+30 dB", "+40 dB", "+48 dB"]);
    assert_eq!(
        DRIVE.spec_at(Drive::DRIVE, &[]).unwrap().range_text(),
        "0 to 1 (shown as 0 dB to +30 dB)"
    );
    assert_eq!(
        DRIVE.params[Drive::MODE].options.choices,
        ["Warm", "Tape", "Tube", "Overdrive", "Distortion", "Fuzz"]
    );
    let tone = &DRIVE.params[Drive::TONE];
    assert_eq!(tone.value_text(-0.4), "Dark 40%");
    assert_eq!(tone.value_text(0.0), "Flat");
}

/// The panel holds the spec's widgets at their places and sizes.
#[test]
fn the_panel_matches_its_table() {
    let places: Vec<(&str, u8, u8)> = DRIVE.panel.widgets.iter().map(|w| (w.bind(), w.x, w.y)).collect();
    assert_eq!(
        places,
        [
            ("out", 0, 0),
            ("mode", 0, 6),
            ("match", 12, 6),
            ("drive", 0, 9),
            ("low_cut", 3, 9),
            ("tone", 6, 9),
            ("mix", 9, 9),
            ("output", 12, 9),
        ]
    );
    assert_eq!((DRIVE.panel.width, DRIVE.panel.height), (15, 12));
    let sizes: Vec<(u8, u8)> = DRIVE.panel.widgets.iter().map(|w| DRIVE.widget_size(w)).collect();
    assert_eq!(sizes, [(15, 6), (7, 3), (3, 3), (3, 3), (3, 3), (3, 3), (3, 3), (3, 3)]);
}

/// The preview is the mode's curve at its drive and bias, centred at 0,
/// and it follows the mode.
#[test]
fn the_preview_is_the_mode_s_curve() {
    let mut params: Vec<f32> = DRIVE.params.iter().map(|spec| spec.default).collect();
    for mode in every_mode() {
        params[Drive::MODE] = mode;
        assert!(
            (shape_preview(&params, 0.5) - 0.5).abs() < 1e-6,
            "mode {mode}: 0 maps to 0"
        );
    }
    params[Drive::MODE] = 3.0;
    params[Drive::DRIVE] = 1.0;
    let soft = shape_preview(&params, 0.75);
    params[Drive::MODE] = 4.0;
    let hard = shape_preview(&params, 0.75);
    assert!(
        (hard - 1.0).abs() < 1e-6,
        "Hard clip at +40 dB is flat at the top: {hard}"
    );
    assert!(soft > 0.5 && soft <= 1.0, "{soft}");
}

/// Silence in gives exact zeros out in every mode, the first frame after
/// `reset` included, at every drive (rule 35).
#[test]
fn silence_stays_silent_in_every_mode() {
    let silence = vec![0.0_f32; 4_800];
    for mode in every_mode() {
        for drive in [0.0, 0.4, 1.0] {
            let mut module = drive_at(RATE, &[(Drive::MODE, mode), (Drive::DRIVE, drive)]);
            let out = process(&mut module, &silence, 77);
            assert!(out.iter().all(|&y| y == 0.0), "mode {mode}, drive {drive}");
        }
    }
}

/// Rule 39's bound on `wet`: `|w| ≤ 1.3`, the rows' largest `m` 1.1, the
/// DC blocker 2, the filters after 2.1 at any rate, and Tone 2.5.
const WET_BOUND: f32 = 1.3 * 1.1 * 2.0 * 2.1 * 2.5;

/// Every match gain in Drive's rows is at most 1.1, as rule 39 counts it.
#[test]
fn every_match_gain_is_at_most_1_1() {
    for mode in 0..DRIVE_MODES.len() {
        let most = match_table::drive_row(mode).iter().fold(f64::MIN, |a, &b| a.max(b));
        assert!(10_f64.powf(most / 20.0) <= 1.1, "mode {mode}: {most} dB");
    }
}

/// Full-scale noise at drive 1 and +24 dB out, at 48 kHz and at 8 kHz, and
/// 1e15 held while the drive sweeps, stay finite and within the bound of
/// rule 39 in every mode: `|wet| ≤` [`WET_BOUND`], so `|out|` is at most
/// that times the output gain.
#[test]
fn huge_inputs_stay_bounded() {
    let gain = fx::OUTPUT_TOP;
    let mut rng = kudelma_dsp::random::Rng::new(5);
    let noise: Vec<f32> = (0..480_000).map(|_| 2.0 * rng.draw() - 1.0).collect();
    let huge = vec![1e15_f32; 480];
    for mode in every_mode() {
        for rate in [RATE, 8_000.0] {
            let mut module = drive_at(
                rate,
                &[
                    (Drive::MODE, mode),
                    (Drive::DRIVE, 1.0),
                    (Drive::OUTPUT, fx::OUTPUT_TOP),
                ],
            );
            let out = process_at(rate, &mut module, &noise, 512);
            assert!(
                out.iter().all(|y| y.is_finite() && y.abs() <= WET_BOUND * gain),
                "noise, mode {mode}, {rate} Hz"
            );
        }
        let mut module = drive(&[(Drive::MODE, mode), (Drive::DRIVE, 0.0)]);
        for step in 0..=100 {
            module.set_param(Drive::DRIVE, step as f32 / 100.0);
            let out = process(&mut module, &huge, 77);
            assert!(
                out.iter().all(|y| y.is_finite() && y.abs() <= WET_BOUND),
                "1e15, mode {mode}"
            );
        }
    }
}

/// The DC blocker removes the DC that an off-centre curve makes (rule
/// 35): a 100 Hz sine at drive 1 in Warm, Tube, and Fuzz, the modes with a
/// bias, has a mean at `out` below 1e-4 over whole cycles after 0.5 s.
#[test]
fn a_bias_leaves_no_dc_at_out() {
    let tone = sine(100.0, 0.5, 1.0);
    for mode in [0.0, 2.0, 5.0] {
        let out = process(&mut drive(&[(Drive::MODE, mode), (Drive::DRIVE, 1.0)]), &tone, 512);
        let tail = &out[24_000..];
        let mean = tail.iter().map(|&y| f64::from(y)).sum::<f64>() / tail.len() as f64;
        assert!(mean.abs() < 1e-4, "mode {mode}: {mean}");
    }
}

/// The largest step from one output to the next.
fn largest_step(out: &[f32]) -> f64 {
    out.windows(2)
        .map(|pair| (f64::from(pair[1]) - f64::from(pair[0])).abs())
        .fold(0.0, f64::max)
}

/// Each mode's `m × w` over `input`, before the DC blocker, at `drive`:
/// Low cut at its default, the mode's filters before, the curve with its
/// bias, and the mode's row, from `kudelma-dsp`.
fn matched_curve(mode: usize, drive: f32, input: &[f32]) -> Vec<f64> {
    let settings = &DRIVE_MODES[mode];
    let (mut low, low_c) = (Section::new(), low_cut(30.0, RATE));
    let mut before = Filters::<MOST_BEFORE>::new(settings.before, RATE);
    let (mut shaped, mut centre) = (Waveshaper::new(settings.curve), Waveshaper::new(settings.curve));
    let m = f64::from(match_table::gain(match_table::drive_row(mode), drive));
    let g = drive_gain(settings, drive);
    input
        .iter()
        .map(|&x| {
            let v = before.tick(low.tick(x, low_c));
            let u = kudelma_dsp::guard(g * v + settings.bias);
            m * (shaped.tick(u) - centre.tick(settings.bias))
        })
        .collect()
}

/// A mode change fades (rule 37): under a 1 kHz sine at -6 dBFS with Match
/// on and Tone 0, no step at `out` is larger than the larger step of the
/// two modes alone plus 1/480 of the largest difference between their
/// `m × w`. Returns the step's share of its bound.
fn check_change(from: f32, to: f32, drive: f32) -> f64 {
    let tone = sine(1_000.0, 0.5, 0.5);
    let alone = [from, to]
        .iter()
        .map(|&mode| {
            largest_step(&process(
                &mut self::drive(&[(Drive::MODE, mode), (Drive::DRIVE, drive)]),
                &tone,
                512,
            ))
        })
        .fold(0.0, f64::max);
    let (a, b) = (
        matched_curve(from as usize, drive, &tone),
        matched_curve(to as usize, drive, &tone),
    );
    let difference = a.iter().zip(&b).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    let bound = alone + difference / 480.0;
    let mut module = self::drive(&[(Drive::MODE, from), (Drive::DRIVE, drive)]);
    let mut out = Vec::with_capacity(tone.len());
    for (k, chunk) in tone.chunks(4_800).enumerate() {
        module.set_param(Drive::MODE, if k % 2 == 0 { from } else { to });
        out.extend(process(&mut module, chunk, 1));
    }
    let step = largest_step(&out);
    assert!(
        step <= bound,
        "mode {from} to {to}, drive {drive}: step {step}, bound {bound}"
    );
    step / bound
}

/// Mode changes stay within the bound: Overdrive to Fuzz, the case the
/// spec names, at the default drive and at 1, and Warm to Tape and Tube to
/// Distortion at drive 1. The margins, as shares of the bound, when this
/// test was written: Tube to Distortion 0.996, the closest; Overdrive to
/// Fuzz 0.994 at drive 1 and 0.990 at 0.4; Warm to Tape 0.94.
#[test]
fn mode_changes_fade_within_the_bound() {
    let mut closest: f64 = 0.0;
    for (from, to, drive) in [(3.0, 5.0, 0.4), (3.0, 5.0, 1.0), (0.0, 1.0, 1.0), (2.0, 4.0, 1.0)] {
        closest = closest.max(check_change(from, to, drive));
    }
    assert!(closest <= 1.0, "{closest}");
}

/// A change back during a mode fade turns it around, and a third mode
/// waits until the fade ends (rule 37).
#[test]
fn a_mode_fade_turns_around_and_a_third_waits() {
    let tone = sine(1_000.0, 0.5, 0.1);
    let mut module = drive(&[]);
    let overdrive = module.fade.member();
    process(&mut module, &tone[..100], 1);
    module.set_param(Drive::MODE, 5.0);
    process(&mut module, &tone[100..200], 1);
    assert!(module.fade.is_fading());
    module.set_param(Drive::MODE, 3.0);
    process(&mut module, &tone[200..300], 1);
    assert!(
        !module.fade.is_fading(),
        "the turned fade ends 100 frames after the turn"
    );
    assert_eq!(module.fade.member(), overdrive);

    module.set_param(Drive::MODE, 5.0);
    process(&mut module, &tone[300..400], 1);
    module.set_param(Drive::MODE, 0.0);
    process(&mut module, &tone[400..780], 1);
    assert_eq!(
        module.fade.side(module.fade.member()).mode,
        5,
        "Warm waits for Fuzz's fade"
    );
    process(&mut module, &tone[780..900], 1);
    assert_eq!(module.fade.side(module.fade.member()).mode, 0, "then fades to Warm");
}

/// The incoming chain starts from rest, whatever the chain playing has
/// heard: after its first frame it is a fresh chain that heard that frame
/// alone.
#[test]
fn the_incoming_chain_starts_from_rest() {
    let tone = sine(1_000.0, 0.5, 0.05);
    let mut module = drive(&[]);
    process(&mut module, &tone, 64);
    module.set_param(Drive::MODE, 1.0);
    let x = tone[7];
    let mut low = module.low_cut;
    let v = low.tick(x, module.low_cut_coefficients);
    let mut fresh = Chain::new(1, RATE);
    fresh.tick(v, module.drive.current(), module.match_weight.current());
    process(&mut module, &[x], 1);
    assert_eq!(*module.fade.side(module.fade.member()), fresh);
}

/// Match at the defaults (Low cut 30 Hz, Tone 0) keeps a 1 kHz sine at
/// -6 dBFS within 1 dB in every mode, measured after 1 s (rule 38). This
/// checks Drive's rows against a filtered signal.
#[test]
fn match_keeps_the_defaults_within_1_db() {
    let tone = sine(1_000.0, 0.5, 1.2);
    let want = rms(&tone[48_000..]);
    for mode in every_mode() {
        let out = process(&mut drive(&[(Drive::MODE, mode)]), &tone, 512);
        let db = 20.0 * (rms(&out[48_000..]) / want).log10();
        assert!(db.abs() <= 1.0, "mode {mode}: {db} dB");
    }
}

/// Match's weight moves by at most 1/90 of its change in any frame when
/// Match is turned on or off while a sine plays (rule 12).
#[test]
fn match_turns_on_and_off_gently() {
    let tone = sine(1_000.0, 0.5, 0.1);
    let mut module = drive(&[(Drive::DRIVE, 1.0)]);
    process(&mut module, &tone, 64);
    for target in [0.0_f32, 1.0, 0.0] {
        module.set_param(Drive::MATCH, target);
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

/// Match off leaves out the row's gain: at drive 1 in Fuzz, Match on is far
/// quieter than Match off.
#[test]
fn match_off_leaves_out_the_row_s_gain() {
    let tone = sine(1_000.0, 0.5, 0.5);
    let on = process(&mut drive(&[(Drive::MODE, 5.0), (Drive::DRIVE, 1.0)]), &tone, 512);
    let off = process(
        &mut drive(&[(Drive::MODE, 5.0), (Drive::DRIVE, 1.0), (Drive::MATCH, 0.0)]),
        &tone,
        512,
    );
    let (on, off) = (rms(&on[12_000..]), rms(&off[12_000..]));
    assert!(on < 0.75 * off, "on {on}, off {off}");
}

/// Tape's shelves alone, boost then cut, give a quiet sine back within
/// 1e-5 (rule 36): at 48 kHz and 8 kHz, where the 3 kHz shelves are below
/// the hold at 0.45 of the rate, and at 6 kHz and 4 kHz, where both are
/// held at one frequency, 2.7 kHz and 1.8 kHz.
#[test]
fn tape_s_shelves_are_each_other_s_inverse() {
    let tape = &DRIVE_MODES[1];
    for (rate, hz) in [(RATE, 1_000.0), (8_000.0, 1_000.0), (6_000.0, 500.0), (4_000.0, 500.0)] {
        let tone = sine_at(rate, hz, 0.5, 0.5);
        let mut boost = Filters::<MOST_BEFORE>::new(tape.before, rate);
        let mut cut = Filters::<1>::new(&tape.after[..1], rate);
        let worst = tone
            .iter()
            .map(|&x| (cut.tick(boost.tick(x)) - x).abs())
            .fold(0.0_f32, f32::max);
        assert!(worst <= 1e-5, "{rate} Hz: {worst}");
    }
}

/// At 8 kHz every filter is held at 0.45 of the sample rate, so every mode
/// runs, stays finite, and is silent for silence.
#[test]
fn every_mode_runs_at_8_khz() {
    let rate = 8_000.0;
    let tone = sine_at(rate, 440.0, 0.5, 0.5);
    for mode in every_mode() {
        let mut module = drive_at(rate, &[(Drive::MODE, mode), (Drive::LOWCUT, 1_000.0)]);
        let out = process_at(rate, &mut module, &tone, 77);
        assert!(out.iter().all(|y| y.is_finite()), "mode {mode}");
        assert!(rms(&out[2_000..]) > 0.01, "mode {mode} plays");
        let silent = process_at(rate, &mut drive_at(rate, &[(Drive::MODE, mode)]), &[0.0; 800], 77);
        assert!(silent.iter().all(|&y| y == 0.0), "mode {mode} silence");
    }
}

/// A bad input leaves every output finite, and the frames after it play
/// on.
#[test]
fn a_bad_input_leaves_the_output_finite() {
    let mut tone = sine(1_000.0, 0.5, 0.05);
    tone[100] = f32::NAN;
    tone[200] = f32::INFINITY;
    let out = process(&mut drive(&[]), &tone, 64);
    assert!(out.iter().all(|y| y.is_finite()));
    assert!(rms(&out[1_200..]) > 0.05, "{}", rms(&out[1_200..]));
}

/// The match rows' built-in filter gains are each mode's Low cut at its
/// default and filters before, at 1 kHz, as rule 38 counts them.
#[test]
fn each_mode_s_filter_gain_is_counted_in_its_row() {
    for settings in &DRIVE_MODES {
        let low = Shape::LowCut {
            hz: DRIVE.params[Drive::LOWCUT].default,
            q: BUTTERWORTH_Q,
        }
        .analogue_gain_db(match_table::FILTERS_AT_HZ);
        let before: f32 = settings
            .before
            .iter()
            .map(|shape| shape.analogue_gain_db(match_table::FILTERS_AT_HZ))
            .sum();
        let counted = f64::from(low + before);
        assert!((counted - settings.pre_gain_db).abs() < 1e-5, "{}", settings.name);
    }
}

/// The help page's Modes list gives each mode's most drive as `MOST_DB`
/// holds it: "- **Fuzz,** up to +48 dB.".
#[test]
fn the_help_page_lists_each_mode_s_most_drive() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/modules/core.distort.drive.md");
    let page = std::fs::read_to_string(path).expect("Drive's help page");
    for (name, most) in MODES.iter().zip(MOST_DB) {
        let line = format!("- **{name},** up to +{most} dB.");
        assert!(page.contains(&line), "{line}");
    }
}
