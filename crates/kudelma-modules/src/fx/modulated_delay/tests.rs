use super::*;
use core::f64::consts::TAU;
use kudelma_core::testing::run;

const RATE: f32 = 48_000.0;

/// A Modulated delay at `RATE` with `changes` set, after `reset`.
fn module(changes: &[(usize, f32)]) -> ModulatedDelay {
    let mut module = ModulatedDelay::new(&ModuleConfig {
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

/// An impulse of 1 at frame 0, then `frames - 1` zeros.
fn impulse(frames: usize) -> Vec<f32> {
    let mut x = vec![0.0; frames];
    x[0] = 1.0;
    x
}

/// Runs `module` over `input`, with nothing in `phase`.
fn render(module: &mut ModulatedDelay, input: &[f32]) -> Vec<f32> {
    let zeros = vec![0.0; input.len()];
    let mut out = vec![0.0; input.len()];
    run(module, RATE, &[input, &zeros], &[true, false], &mut [&mut out], &[]);
    out
}

/// Runs `module` over `input` in blocks of `block` frames.
fn render_in_blocks(module: &mut ModulatedDelay, input: &[f32], block: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(input.len());
    for chunk in input.chunks(block) {
        out.extend(render(module, chunk));
    }
    out
}

/// The frame of the largest sample of `x`.
fn loudest(x: &[f32]) -> usize {
    (0..x.len()).max_by(|&a, &b| x[a].abs().total_cmp(&x[b].abs())).unwrap()
}

/// Mix 0 is the dry sound times Output, bit for bit, in Chorus.
#[test]
fn mix_zero_is_the_dry_sound() {
    let input = sine_wave(440.0, 4_800);
    let out = render(&mut module(&[(ModulatedDelay::MIX, 0.0)]), &input);
    assert_eq!(out, input);
}

/// The level in dB of a still Flanger at 2 ms and half Mix, for a tone at
/// `hz` with `feedback`. The tone is quiet, so the loop stays under its
/// soft limit.
fn still_flanger_db(feedback: f32, hz: f64) -> f64 {
    let changes = [
        (ModulatedDelay::MODE, 2.0),
        (ModulatedDelay::DELAY, 0.002),
        (ModulatedDelay::DEPTH, 0.0),
        (ModulatedDelay::FEEDBACK, feedback),
    ];
    let input: Vec<f32> = sine_wave(hz, 48_000).iter().map(|x| x * 0.02).collect();
    let out = render(&mut module(&changes), &input);
    let peak = out[24_000..].iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
    20.0 * f64::from(peak / 0.01).max(1e-6).log10()
}

/// What the words for Feedback say (rule 5): it adds sharp peaks between
/// the notches and makes the notches shallower, and far below 0 the peaks
/// are where the notches were. At half Mix a notch is silent only at 0.
#[test]
fn feedback_adds_peaks_and_makes_the_notches_shallower() {
    // At 2 ms the first notch is at 250 Hz, and the copy is in step at 500.
    let (notch, between) = (250.0, 500.0);
    let (none, half, most) = (
        still_flanger_db(0.0, notch),
        still_flanger_db(0.5, notch),
        still_flanger_db(0.9, notch),
    );
    assert!(none < -34.0, "{none} dB with no feedback");
    assert!(
        none + 10.0 < half && half + 1.0 < most,
        "{none}, {half}, {most} dB at the notch"
    );
    let (flat, peak) = (still_flanger_db(0.0, between), still_flanger_db(0.9, between));
    assert!(flat < 0.1 && peak > 12.0, "{flat}, {peak} dB between the notches");
    let (at_notch, between) = (still_flanger_db(-0.9, notch), still_flanger_db(-0.9, between));
    assert!(
        at_notch > 10.0 && between < 0.0,
        "{at_notch} dB at the old notch, {between} dB between"
    );
}

/// Vibrato is the copy alone. With the sweep still at its start, where the
/// sine is 0, an impulse comes out Delay late (rules 1 and 2).
#[test]
fn vibrato_at_a_still_sweep_is_delay_late() {
    let changes = [
        (ModulatedDelay::MODE, 4.0),
        (ModulatedDelay::RATE, 0.01),
        (ModulatedDelay::DELAY, 0.005),
    ];
    let out = render(&mut module(&changes), &impulse(960));
    assert_eq!(loudest(&out), 240);
    assert!(out[..230].iter().all(|v| *v == 0.0), "nothing before the copy");
}

/// At depth 1 and the shortest delay the copy reads no nearer than the
/// line's floor, so nothing comes out before the impulse goes in, and every
/// sample stays finite (rule 1).
#[test]
fn the_read_never_passes_the_write() {
    let changes = [
        (ModulatedDelay::MODE, 4.0),
        (ModulatedDelay::RATE, 10.0),
        (ModulatedDelay::DELAY, SHORTEST),
        (ModulatedDelay::DEPTH, 1.0),
    ];
    let mut input = vec![0.0; 4_800];
    input[1_000] = 1.0;
    let out = render(&mut module(&changes), &input);
    assert!(out[..1_001].iter().all(|v| *v == 0.0));
    assert!(out.iter().all(|v| v.is_finite()));
}

/// Through-zero delays the dry sound by Delay too: at mix 0 an impulse
/// comes out exactly Delay late (rule 2).
#[test]
fn through_zero_delays_the_dry_sound() {
    let changes = [
        (ModulatedDelay::MODE, 3.0),
        (ModulatedDelay::MIX, 0.0),
        (ModulatedDelay::DELAY, 0.002),
    ];
    let out = render(&mut module(&changes), &impulse(480));
    assert_eq!(loudest(&out), 96);
    assert!((out[96] - 1.0).abs() < 1e-6, "{}", out[96]);
}

/// In Ensemble each side sums its copies at `1/√copies`: a steady 0.5 at
/// mix 1 settles at `0.5 × √copies` (rule 3).
#[test]
fn ensemble_sums_its_copies_at_one_over_root_n() {
    for copies in [2.0_f32, 4.0, 6.0] {
        let changes = [
            (ModulatedDelay::MODE, 1.0),
            (ModulatedDelay::MIX, 1.0),
            (ModulatedDelay::COPIES, copies),
        ];
        let out = render(&mut module(&changes), &vec![0.5; 9_600]);
        let settled = out[9_599];
        assert!((settled - 0.5 * copies.sqrt()).abs() < 1e-4, "{copies}: {settled}");
    }
}

/// The Doubler's drift comes from its seed: the same seed gives the same
/// bits at block sizes 1 and 512, and another seed another sound (rule 4).
#[test]
fn the_doubler_follows_its_seed_at_any_block_size() {
    let input = sine_wave(330.0, 24_000);
    let doubler = |seed: f32| module(&[(ModulatedDelay::MODE, 5.0), (ModulatedDelay::SEED, seed)]);
    let one = render_in_blocks(&mut doubler(7.0), &input, 1);
    let whole = render_in_blocks(&mut doubler(7.0), &input, 512);
    assert_eq!(one, whole);
    let other = render_in_blocks(&mut doubler(8.0), &input, 512);
    assert_ne!(whole, other);
}

/// Flanger feedback at its most, either sign, on a full-scale square stays
/// bounded: the soft limit on the write holds the loop (rule 5).
#[test]
fn feedback_at_its_most_stays_bounded() {
    let square: Vec<f32> = (0..48_000)
        .map(|n| if (n / 120) % 2 == 0 { 1.0 } else { -1.0 })
        .collect();
    for feedback in [MOST_FEEDBACK, -MOST_FEEDBACK] {
        let changes = [
            (ModulatedDelay::MODE, 2.0),
            (ModulatedDelay::DELAY, 0.001),
            (ModulatedDelay::FEEDBACK, feedback),
        ];
        let out = render(&mut module(&changes), &square);
        let peak = out.iter().fold(0.0_f32, |peak, v| peak.max(v.abs()));
        assert!(peak.is_finite() && peak < 2.5, "{feedback}: {peak}");
    }
}

/// Feedback does nothing in Chorus: it is shown only in Flanger and
/// Through-zero, and only they feed the copy back (rule 5).
#[test]
fn feedback_does_nothing_in_chorus() {
    let input = sine_wave(440.0, 4_800);
    let plain = render(&mut module(&[]), &input);
    let fed = render(&mut module(&[(ModulatedDelay::FEEDBACK, 0.9)]), &input);
    assert_eq!(plain, fed);
}

/// A change of mode fades over 30 ms: no step between two samples is much
/// larger than the tone's own (rule 7).
#[test]
fn a_mode_change_fades() {
    let input = sine_wave(220.0, 9_600);
    let mut m = module(&[]);
    let mut out = render(&mut m, &input[..4_800]);
    m.set_param(ModulatedDelay::MODE, 4.0);
    out.extend(render(&mut m, &input[4_800..]));
    let own = (TAU * 220.0 / f64::from(RATE) * 0.5) as f32;
    let step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0_f32, f32::max);
    assert!(step < 3.0 * own, "largest step {step}, a tone's own {own}");
}

/// A Mode value past the ends is held to the nearest mode, and NaN is
/// Chorus.
#[test]
fn mode_values_are_held() {
    assert_eq!(mode_index(-3.0), 0);
    assert_eq!(mode_index(99.0), 5);
    assert_eq!(mode_index(f32::NAN), 0);
    assert_eq!(copy_count(f32::NAN), 3);
    assert_eq!(copy_count(9.0), MOST_COPIES);
}

/// The display values after `frames` of silence in blocks of `block`.
fn shown(changes: &[(usize, f32)], frames: usize, block: usize) -> [f32; 7] {
    let mut module = module(changes);
    let _ = render_in_blocks(&mut module, &vec![0.0; frames], block);
    let mut values = [f32::NAN; 7];
    module.displays(&mut values);
    values
}

/// The display values say Delay and where each left copy reads: a quarter
/// of a cycle in, a sine's copy is at Delay times one plus Depth, a copy the
/// mode does not make is 0, and the block size changes nothing.
#[test]
fn the_displays_say_where_each_copy_reads() {
    let set = [
        (ModulatedDelay::RATE, 1.0),
        (ModulatedDelay::DELAY, 0.02),
        (ModulatedDelay::DEPTH, 0.5),
    ];
    let quarter = RATE as usize / 4;
    let values = shown(&set, quarter, 480);
    assert!((values[0] - 0.02).abs() < 1e-6);
    assert!((values[1] - face::place(0.03)).abs() < 1e-3, "{values:?}");
    assert_eq!(values[2..], [0.0; 5], "Chorus has one copy a side");
    assert_eq!(values, shown(&set, quarter, 1));

    let four = [(ModulatedDelay::MODE, 1.0), (ModulatedDelay::COPIES, 4.0)];
    let values = shown(&four, quarter, 480);
    assert!(values[1..5].iter().all(|at| *at > 0.0), "{values:?}");
    assert_eq!(values[5..], [0.0; 2]);
}

/// In Through-zero the copy and the late dry sound add where they meet: at
/// Mix 50% a steady tone is there at its full level, and it is quiet only
/// beside the meeting, where the copy is half a cycle off (rule 3).
#[test]
fn through_zero_is_loud_where_the_copy_meets_the_dry_sound() {
    let delay = 0.002;
    let mut module = module(&[
        (ModulatedDelay::MODE, 3.0),
        (ModulatedDelay::DELAY, delay),
        (ModulatedDelay::DEPTH, 1.0),
        (ModulatedDelay::RATE, 0.5),
        (ModulatedDelay::MIX, 0.5),
        (ModulatedDelay::OUTPUT, 1.0),
    ]);
    // 1 kHz, a whole cycle every 48 frames: the copy is half a cycle off
    // at 0.5 ms from the meeting.
    let input = sine_wave(1_000.0, 96_000);
    let full = 0.5 / 2.0_f64.sqrt();
    let mut seen = Vec::new();
    for block in input.chunks(48) {
        let out = render(&mut module, block);
        let mut shown = [0.0; 7];
        module.displays(&mut shown);
        let level = (out.iter().map(|&y| f64::from(y).powi(2)).sum::<f64>() / 48.0).sqrt();
        let away = (shown[1] - face::place(delay)).abs();
        seen.push((away, 20.0 * (level / full).max(1e-6).log10()));
    }
    let settled = &seen[100..];
    let meeting = settled.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    let quietest = settled.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    assert!(meeting.1.abs() < 0.1, "at the meeting: {} dB", meeting.1);
    assert!(quietest.1 < -30.0, "half a cycle off: {} dB", quietest.1);
}
