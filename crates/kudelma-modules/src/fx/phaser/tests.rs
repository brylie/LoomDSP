use super::*;
use core::f64::consts::TAU;
use kudelma_core::testing::{run, run_with_transport};
use kudelma_core::{TimeSignature, TransportInfo, TransportSettings};
use kudelma_dsp::filter::phaser::notch_hz;

const RATE: f32 = 48_000.0;

/// A Phaser at `RATE` with `changes` set, after `reset`.
fn phaser(changes: &[(usize, f32)]) -> Phaser {
    let mut module = Phaser::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    for &(index, value) in changes {
        module.set_param(index, value);
    }
    module.reset();
    module
}

/// `frames` of a sine at `hz`, amplitude 0.5.
fn sine_wave(hz: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| (0.5 * (TAU * hz * n as f64 / f64::from(RATE)).sin()) as f32)
        .collect()
}

/// Runs `module` over `input`, with `phase` on a cable when it is `Some`.
fn render(module: &mut Phaser, input: &[f32], phase: Option<&[f32]>) -> Vec<f32> {
    let zeros = vec![0.0; input.len()];
    let mut out = vec![0.0; input.len()];
    run(
        module,
        RATE,
        &[input, phase.unwrap_or(&zeros)],
        &[true, phase.is_some()],
        &mut [&mut out],
        &[],
    );
    out
}

/// The peak of the last half of `x`.
fn settled_peak(x: &[f32]) -> f32 {
    x[x.len() / 2..].iter().fold(0.0, |peak, v| peak.max(v.abs()))
}

/// Mix 0 is the dry sound times Output, bit for bit.
#[test]
fn mix_zero_is_the_dry_sound() {
    let input = sine_wave(440.0, 4_800);
    let out = render(&mut phaser(&[(Phaser::MIX, 0.0)]), &input, None);
    assert_eq!(out, input);
}

/// With no sweep, half mix and no feedback, a tone at a notch the closed
/// form predicts is cancelled, and a tone between two notches is not
/// (rules 2 and 3).
#[test]
fn a_still_sweep_cuts_at_the_notches() {
    let still = [(Phaser::DEPTH, 0.0), (Phaser::FEEDBACK, 0.0), (Phaser::CENTRE, 1_000.0)];
    let notch = f64::from(notch_hz(0, 1_000.0, 4, RATE).expect("4 stages have a notch"));
    let out = render(&mut phaser(&still), &sine_wave(notch, 48_000), None);
    assert!(
        settled_peak(&out) < 0.01,
        "{} at the notch {notch} Hz",
        settled_peak(&out)
    );
    let between =
        f64::from((notch_hz(0, 1_000.0, 4, RATE).unwrap_or(1.0) * notch_hz(1, 1_000.0, 4, RATE).unwrap_or(1.0)).sqrt());
    let out = render(&mut phaser(&still), &sine_wave(between, 48_000), None);
    assert!(settled_peak(&out) > 0.45, "{} between notches", settled_peak(&out));
}

/// More stages make more notches: 12 stages cut at their sixth notch.
#[test]
fn twelve_stages_cut_at_the_sixth_notch() {
    let still = [(Phaser::DEPTH, 0.0), (Phaser::FEEDBACK, 0.0), (Phaser::STAGES, 5.0)];
    let notch = f64::from(notch_hz(5, 800.0, 12, RATE).expect("12 stages have six notches"));
    let out = render(&mut phaser(&still), &sine_wave(notch, 48_000), None);
    assert!(settled_peak(&out) < 0.01, "{}", settled_peak(&out));
}

/// A cable in `phase` replaces the own phase: a constant 0.25 puts the
/// sweep at its top, `centre × 2^depth`, the same as a still sweep there.
#[test]
fn a_phase_cable_sets_the_sweep() {
    let input = sine_wave(700.0, 9_600);
    let quarter = vec![0.25; input.len()];
    let cabled = render(&mut phaser(&[(Phaser::OFFSET, 0.0)]), &input, Some(&quarter));
    let still = render(
        &mut phaser(&[(Phaser::DEPTH, 0.0), (Phaser::CENTRE, 3_200.0)]),
        &input,
        None,
    );
    for (a, b) in cabled.iter().zip(&still) {
        assert!((a - b).abs() < 1e-3, "{a} against {b}");
    }
}

/// With no cable the own phase moves the sweep, so a moving sweep and a
/// still one differ.
#[test]
fn the_own_phase_moves_the_sweep() {
    let input = sine_wave(700.0, 48_000);
    let moving = render(&mut phaser(&[(Phaser::RATE, 2.0)]), &input, None);
    let still = render(&mut phaser(&[(Phaser::DEPTH, 0.0)]), &input, None);
    assert_ne!(moving, still);
}

/// In Notes the sweep reads the transport's position: a stopped transport
/// at bar 1 holds it at phase 0, the centre, the same as a still sweep.
#[test]
fn notes_on_a_stopped_transport_hold_the_sweep() {
    let input = sine_wave(700.0, 9_600);
    let settings = TransportSettings {
        tempo: 120.0,
        time_signature: TimeSignature::FOUR_FOUR,
        running: false,
    };
    let render_notes = |changes: &[(usize, f32)]| {
        let mut module = phaser(changes);
        let zeros = vec![0.0; input.len()];
        let mut out = vec![0.0; input.len()];
        run_with_transport(
            &mut module,
            RATE,
            TransportInfo::new(RATE, settings, 0.0),
            &[&input, &zeros],
            &[true, false],
            &mut [&mut out],
            &[],
        );
        out
    };
    let held = render_notes(&[(Phaser::RATE_MODE, 1.0)]);
    let still = render_notes(&[(Phaser::DEPTH, 0.0)]);
    assert_eq!(held, still);
}

/// A change of stage count fades: no frame steps further than the sine
/// itself can between two frames, plus a margin.
#[test]
fn a_new_stage_count_fades_in() {
    let input = sine_wave(300.0, 9_600);
    let mut module = phaser(&[(Phaser::DEPTH, 0.0)]);
    let mut out = render(&mut module, &input[..4_800], None);
    module.set_param(Phaser::STAGES, 5.0);
    out.extend(render(&mut module, &input[4_800..], None));
    let largest = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    let sine_step = (TAU * 300.0 / f64::from(RATE) * 0.5) as f32;
    assert!(largest < 2.0 * sine_step, "{largest} against {sine_step}");
}

/// The stage counts, and a value out of range or NaN held to them.
#[test]
fn stage_counts_are_even_from_two_to_twelve() {
    let counts: Vec<usize> = (0..6).map(|i| stage_count(i as f32)).collect();
    assert_eq!(counts, [2, 4, 6, 8, 10, 12]);
    assert_eq!(stage_count(f32::NAN), 2);
    assert_eq!(stage_count(-3.0), 2);
    assert_eq!(stage_count(99.0), 12);
}

/// The spoken line at the defaults, in Notes, and with a cable.
#[test]
fn the_spoken_line_says_the_sweep() {
    let line = |changes: &[(usize, f32)], cabled: bool| {
        let mut params: Vec<f32> = PHASER.params.iter().map(|spec| spec.default).collect();
        for &(index, value) in changes {
            params[index] = value;
        }
        spoken_line(&PanelRead {
            data: &[],
            displays: &[],
            params: &params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: if cabled { 1 << Phaser::PHASE_IN } else { 0 },
            link: None,
        })
    };
    assert_eq!(
        line(&[], false),
        "Phaser, 4 stages. Centre 800 Hz, depth 2 oct, rate 0.5 Hz. Feedback 50%."
    );
    assert!(line(&[(Phaser::RATE_MODE, 1.0)], false).contains("one sweep per 1 bar"));
    assert!(line(&[], true).contains("swept by a cable"));
}
