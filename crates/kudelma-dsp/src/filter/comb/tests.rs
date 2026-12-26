use super::*;
use crate::testing::{RATE, tone_response};

/// The measured gain of a fresh comb at `hz`.
fn measure(form: Form, f: f32, amount: f32, damping: f32, hz: f64) -> f64 {
    let settings = Settings::new(form, f, amount, damping, RATE);
    let mut comb = Comb::new(20.0, RATE);
    tone_response(hz, crate::testing::RATE, |x| comb.tick(x, settings)).0
}

/// The frequency near `guess` where the measured gain is highest, or lowest
/// when `lowest`, by a golden-section search over ±3%.
fn extreme(guess: f64, lowest: bool, gain: impl FnMut(f64) -> f64) -> f64 {
    extreme_within(guess, guess * 0.03, lowest, gain)
}

/// As [`extreme`], over `guess ± span` hertz.
fn extreme_within(guess: f64, span: f64, lowest: bool, mut gain: impl FnMut(f64) -> f64) -> f64 {
    let ratio = (5.0_f64.sqrt() - 1.0) / 2.0;
    let sign = if lowest { -1.0 } else { 1.0 };
    let (mut a, mut b) = (guess - span, guess + span);
    let mut c = b - ratio * (b - a);
    let mut d = a + ratio * (b - a);
    let (mut gc, mut gd) = (sign * gain(c), sign * gain(d));
    for _ in 0..30 {
        if gc > gd {
            b = d;
            d = c;
            gd = gc;
            c = b - ratio * (b - a);
            gc = sign * gain(c);
        } else {
            a = c;
            c = d;
            gc = gd;
            d = a + ratio * (b - a);
            gd = sign * gain(d);
        }
    }
    (a + b) / 2.0
}

/// Cents from `wanted` to `got`.
fn cents(got: f64, wanted: f64) -> f64 {
    1200.0 * (got / wanted).log2()
}

/// In Peaks with positive Feedback, the lowest peak is at `f` within 1 cent,
/// with Damping 0 and 0.5, from 55 Hz to 2 kHz, because the damping
/// filter's phase delay is taken off the line (rule 18).
#[test]
fn peaks_are_in_tune_with_and_without_damping() {
    for damping in [0.0, 0.5] {
        for f in [55.0, 220.0, 2_000.0] {
            let peak = extreme(f64::from(f), false, |hz| measure(Form::Peaks, f, 0.95, damping, hz));
            let off = cents(peak, f64::from(f));
            assert!(
                off.abs() < 1.0,
                "{f} Hz, damping {damping}: peak at {peak}, {off} cents"
            );
        }
    }
}

/// With Damping 0 the harmonics are in tune too: in Peaks with positive
/// Feedback, harmonics up to a quarter of the sample rate peak within 1 cent
/// of `h f`, from 55 Hz to 2 kHz. With damping they drift a little sharp, as
/// rule 18 says, so only the lowest peak is held to 1 cent there.
#[test]
fn harmonics_are_in_tune_without_damping() {
    for f in [55.0_f32, 220.0, 2_000.0] {
        let top = (0.25 * RATE / f).floor() as u32;
        let mut harmonics = vec![2, 3, 5, 8, top];
        harmonics.retain(|&h| h <= top);
        harmonics.dedup();
        for h in harmonics {
            let wanted = f64::from(f) * f64::from(h);
            let peak = extreme_within(wanted, 0.3 * f64::from(f), false, |hz| {
                measure(Form::Peaks, f, 0.95, 0.0, hz)
            });
            let off = cents(peak, wanted);
            assert!(off.abs() < 1.0, "{f} Hz, harmonic {h}: peak at {peak}, {off} cents");
        }
    }
}

/// With negative Feedback the peaks are at the odd harmonics of `f / 2`:
/// the first at `f / 2`, in tune.
#[test]
fn negative_feedback_peaks_an_octave_down() {
    let peak = extreme(110.0, false, |hz| measure(Form::Peaks, 220.0, -0.95, 0.3, hz));
    assert!(cents(peak, 110.0).abs() < 1.0, "peak at {peak}");
}

/// The highest peak is at 0 dB within 0.1 dB with no damping, for several
/// feedbacks, as `c = 1 - |g|` gives (rule 16).
#[test]
fn the_highest_peak_is_at_zero_db() {
    for g in [0.5, 0.9, 0.99] {
        let gain = measure(Form::Peaks, 220.0, g, 0.0, 220.0);
        let db = 20.0 * gain.log10();
        assert!(db.abs() < 0.1, "feedback {g}: {db} dB");
    }
}

/// In Notches at Depth 1 the notches are at the odd harmonics of `f / 2`,
/// in tune, and reach -60 dB or less; the harmonics of `f` pass at 0 dB.
#[test]
fn notches_sit_between_the_harmonics() {
    for damping in [0.0, 0.5] {
        let notch = extreme(110.0, true, |hz| measure(Form::Notches, 220.0, 1.0, damping, hz));
        assert!(cents(notch, 110.0).abs() < 1.0, "damping {damping}: notch at {notch}");
    }
    let depth = 20.0 * measure(Form::Notches, 220.0, 1.0, 0.0, 330.0).log10();
    assert!(depth < -60.0, "notch at 330 Hz: {depth} dB");
    let pass = 20.0 * measure(Form::Notches, 220.0, 1.0, 0.0, 440.0).log10();
    assert!(pass.abs() < 0.1, "harmonic at 440 Hz: {pass} dB");
}

/// [`magnitude_db`] gives what a sine measures, within 0.1 dB, up to 2 kHz,
/// for both forms with and without damping.
#[test]
fn magnitude_db_is_what_the_comb_measures() {
    for (form, amount) in [(Form::Peaks, 0.8), (Form::Peaks, -0.6), (Form::Notches, 0.7)] {
        for damping in [0.0, 0.6] {
            for hz in [70.0, 150.0, 300.0, 333.0, 900.0, 1_900.0] {
                let measured = 20.0 * measure(form, 220.0, amount, damping, hz).log10();
                let computed = f64::from(magnitude_db(form, 220.0, amount, damping, hz as f32, RATE));
                assert!(
                    (measured - computed).abs() < 0.1,
                    "{form:?} {amount}, damping {damping}, {hz} Hz: {measured} against {computed}"
                );
            }
        }
    }
}

/// Feedback is held to ±0.99, so even at 1 the loop decays: after an
/// impulse, the comb falls to exact zeros.
#[test]
fn full_feedback_still_decays_to_exact_zeros() {
    let settings = Settings::new(Form::Peaks, 1_000.0, 1.0, 0.0, RATE);
    let mut comb = Comb::new(20.0, RATE);
    comb.tick(1.0, settings);
    let mut last = 1.0;
    for _ in 0..(RATE as usize * 60) {
        last = comb.tick(0.0, settings);
    }
    assert_eq!(last, 0.0);
}

/// Silence gives exact zeros, a reset comb equals a new one, and
/// `copy_from` takes the whole state.
#[test]
fn silence_reset_and_copy() {
    let settings = Settings::new(Form::Peaks, 300.0, 0.9, 0.4, RATE);
    let mut comb = Comb::new(20.0, RATE);
    for _ in 0..1_000 {
        assert_eq!(comb.tick(0.0, settings), 0.0);
    }
    for i in 0..500 {
        comb.tick((i as f32 * 0.1).sin(), settings);
    }
    let mut copy = Comb::new(20.0, RATE);
    assert!(copy.copy_from(&comb));
    assert_eq!(copy, comb);
    assert!(!Comb::new(40.0, RATE).copy_from(&comb));
    comb.reset();
    assert_eq!(comb, Comb::new(20.0, RATE));
}

/// A huge input is held by the Peaks loop's soft limit: what circulates
/// never passes the ceiling, so a period after the input stops the output is
/// at most the ceiling times the feedback.
#[test]
fn the_peaks_loop_holds_a_huge_input() {
    let mut comb = Comb::new(20.0, RATE);
    let settings = Settings::new(Form::Peaks, 220.0, 0.99, 0.0, RATE);
    let mut later = 0.0f32;
    for n in 0..48_000 {
        let x = if n < 100 { 1e15 } else { 0.0 };
        let y = comb.tick(x, settings);
        if n >= 1_000 {
            later = later.max(y.abs());
        }
    }
    assert!(later <= LOOP_CEILING, "{later}");
    assert_eq!(bend(LOOP_KNEE, LOOP_KNEE, LOOP_CEILING), LOOP_KNEE);
}

/// The output is not limited, only what goes back into the loop: an impulse
/// of 100 at Feedback 0.5 comes out as exactly 50 on its first frame, far
/// above the ceiling (rule 19).
#[test]
fn the_output_is_not_limited() {
    let mut comb = Comb::new(20.0, RATE);
    let settings = Settings::new(Form::Peaks, 220.0, 0.5, 0.0, RATE);
    assert_eq!(comb.tick(100.0, settings), 50.0);
}

/// Below the knee the comb is linear: at Feedback 0.99, twice the input
/// gives exactly twice the output, bit for bit, over 10,000 frames.
#[test]
fn peaks_are_linear_below_the_knee() {
    let settings = Settings::new(Form::Peaks, 220.0, 0.99, 0.5, RATE);
    let (mut a, mut b) = (Comb::new(20.0, RATE), Comb::new(20.0, RATE));
    let mut seed = 1u32;
    for _ in 0..10_000 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let x = (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
        assert_eq!(b.tick(2.0 * x, settings), 2.0 * a.tick(x, settings));
    }
}

/// The places where the magnitude turns come by turns, a peak then a floor,
/// each at the highest or lowest level between its neighbours, and stop at
/// the highest frequency asked for. Without damping they are the multiples
/// of half the comb's frequency.
#[test]
fn the_turns_are_the_peaks_and_the_floors() {
    for (form, f, amount) in [
        (Form::Peaks, 220.0, 0.9),
        (Form::Peaks, 220.0, -0.9),
        (Form::Notches, 700.0, 1.0),
        (Form::Peaks, 5_000.0, 0.5),
    ] {
        let plain: Vec<f32> = turns(form, f, amount, 0.0, RATE, 20_000.0).collect();
        assert_eq!(plain.len(), (2.0 * 20_000.0 / f) as usize, "{form:?} at {f}");
        for (i, hz) in plain.iter().enumerate() {
            let expected = 0.5 * f * (i + 1) as f32;
            assert!((hz - expected).abs() < 1e-4 * expected, "{hz}, not {expected}");
        }
        // The first turn is half a cycle on: a floor where the sum is
        // positive, and a peak where it is negative.
        let floor_first = !(form == Form::Peaks && amount < 0.0);
        for damping in [0.0, 0.3, 0.9] {
            let level = |hz: f32| magnitude_db(form, f, amount, damping, hz, RATE);
            let places: Vec<f32> = turns(form, f, amount, damping, RATE, 20_000.0).collect();
            assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "low to high");
            // Damping moves a wide turn a little, so a level near it may
            // pass the turn's own by a little.
            let slack = if damping == 0.0 { 1e-3 } else { 0.5 };
            for (i, near) in places.windows(3).enumerate() {
                let is_floor = (i + 1) % 2 == usize::from(!floor_first);
                for step in 0..=40 {
                    let hz = near[0] + (near[2] - near[0]) * step as f32 / 40.0;
                    let over = if is_floor {
                        level(near[1]) - level(hz)
                    } else {
                        level(hz) - level(near[1])
                    };
                    assert!(
                        over <= slack,
                        "{form:?} {f} Hz, {amount}, damping {damping}: {hz} Hz passes the turn at {} by {over} dB",
                        near[1]
                    );
                }
            }
        }
    }
}
