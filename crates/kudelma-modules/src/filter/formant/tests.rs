use super::*;
use crate::filter::test_support::{CONFIG, RATE, amplitude_at, params_with, process, sine, spoken, with_params};

/// A Formant with `params` set over the defaults.
fn formant(params: &[(usize, f32)]) -> Formant {
    with_params(Formant::new(&CONFIG), params)
}

/// The parameter values for `params` over the defaults.
fn values(params: &[(usize, f32)]) -> Vec<f32> {
    params_with(FORMANT.params, params)
}

/// The gain in dB of a sine at `hz` through a Formant with `params`, after
/// settling.
fn gain_db(params: &[(usize, f32)], hz: f64) -> f64 {
    gain_db_with_center(params, hz, 0.0)
}

/// [`gain_db`] with `center` on the center input.
fn gain_db_with_center(params: &[(usize, f32)], hz: f64, center: f32) -> f64 {
    let input = sine(hz, 0.25, 1.0);
    let out = process(&mut formant(params), &[&input, &vec![center; input.len()]], 1, 512);
    20.0 * (amplitude_at(&out[0], hz) / 0.25).log10()
}

/// The face's curve on a fine log grid from 20 Hz to 20 kHz: (Hz, dB).
fn curve(params: &[f32]) -> Vec<(f32, f32)> {
    (0..=4_000)
        .map(|i| {
            let hz = 20.0 * 1_000f32.powf(i as f32 / 4_000.0);
            (hz, magnitude(params, 0, hz, RATE))
        })
        .collect()
}

/// The frequencies where the face's curve has a local highest point.
fn maxima(params: &[f32]) -> Vec<f32> {
    let points = curve(params);
    points
        .windows(3)
        .filter(|w| w[1].1 > w[0].1 && w[1].1 >= w[2].1)
        .map(|w| w[1].0)
        .collect()
}

/// Three peaks an octave apart around 1 kHz.
fn octave_apart() -> Vec<(usize, f32)> {
    vec![
        (Formant::CENTER, 1_000.0),
        (Formant::SPACING, 1.0),
        (Formant::PEAKS, 3.0),
    ]
}

/// The distance from `a` to `b` in semitones.
fn semitones(a: f32, b: f32) -> f32 {
    12.0 * (a / b).log2().abs()
}

/// Rule 51: three peaks an octave apart at 1 kHz sit at 500 Hz, 1 kHz, and
/// 2 kHz, within 2%.
#[test]
fn the_peaks_sit_where_rule_51_says() {
    let found = maxima(&values(&octave_apart()));
    assert_eq!(found.len(), 3, "{found:?}");
    for (hz, wanted) in found.iter().zip([500.0, 1_000.0, 2_000.0]) {
        assert!((hz / wanted - 1.0).abs() < 0.02, "{hz} Hz for {wanted} Hz");
    }
}

/// Rule 52: the sound matches the face's curve within 0.5 dB, at the peaks,
/// between them, and far from them, at the defaults and at an octave apart.
#[test]
fn the_sound_matches_the_face() {
    for params in [Vec::new(), octave_apart()] {
        let v = values(&params);
        for hz in [
            100.0,
            350.0,
            500.0,
            707.0,
            779.0,
            1_000.0,
            1_400.0,
            2_000.0,
            2_520.0,
            6_000.0,
        ] {
            let heard = gain_db(&params, hz);
            let drawn = f64::from(magnitude(&v, 0, hz as f32, RATE));
            assert!(
                (heard - drawn).abs() < 0.5,
                "{params:?} at {hz} Hz: heard {heard}, drawn {drawn}"
            );
        }
    }
}

/// Rule 52: at Depth 0 the input passes exactly.
#[test]
fn depth_0_passes_the_input_exactly() {
    let input = sine(440.0, 0.5, 0.1);
    let out = process(
        &mut formant(&[(Formant::DEPTH, 0.0)]),
        &[&input, &vec![0.0; input.len()]],
        1,
        64,
    );
    assert_eq!(out[0], input);
}

/// Rule 53: the trim keeps the response's highest point at 0 dB, within
/// 0.5 dB, at every count, spacing, depth, and resonance on a grid, and at
/// the worst case without a trim: 5 peaks at 24 dB, a quarter octave
/// apart, at Q 1, which sums to +92 dB.
#[test]
fn the_trim_keeps_the_top_at_0_db() {
    for peaks in 1..=MOST {
        for spacing in [0.25, 0.4, 0.6, 0.85, 1.0, 1.5, 2.0] {
            for depth in [3.0, 12.0, 24.0] {
                for resonance in [0.0, 0.2, 0.4, 0.7, 1.0] {
                    let v = values(&[
                        (Formant::CENTER, 900.0),
                        (Formant::SPACING, spacing),
                        (Formant::PEAKS, peaks as f32),
                        (Formant::DEPTH, depth),
                        (Formant::RESONANCE, resonance),
                    ]);
                    let top = curve(&v).iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
                    assert!(
                        (-0.5..=0.5).contains(&top),
                        "{peaks} peaks, {spacing} oct, {depth} dB, {resonance}: top {top} dB"
                    );
                }
            }
        }
    }
    let worst = [
        (Formant::CENTER, 1_000.0),
        (Formant::SPACING, 0.25),
        (Formant::PEAKS, 5.0),
        (Formant::DEPTH, 24.0),
        (Formant::RESONANCE, 0.0),
    ];
    let heard = gain_db(&worst, 1_000.0);
    assert!(heard.abs() < 0.5, "a sine at the middle peak: {heard} dB");
}

/// Revision 2: the defaults form the vowel "hod": each maximum is within
/// 1.5 semitones of the men's mean F1 to F3 in Hillenbrand et al. (1995),
/// 756, 1309, and 2535 Hz.
#[test]
fn the_defaults_are_the_vowel_hod() {
    let found = maxima(&values(&[]));
    assert_eq!(found.len(), 3, "{found:?}");
    for (hz, formant) in found.iter().zip([756.0, 1_309.0, 2_535.0]) {
        assert!(semitones(*hz, formant) < 1.5, "{hz} Hz for {formant} Hz");
    }
}

/// At the default Resonance, three peaks an octave apart stay apart: the
/// dip between neighbours is more than 6 dB below them.
#[test]
fn the_default_resonance_keeps_the_peaks_apart() {
    let v = values(&octave_apart());
    let at = |hz: f32| magnitude(&v, 0, hz, RATE);
    for (low, high) in [(500.0_f32, 1_000.0_f32), (1_000.0, 2_000.0)] {
        let dip = at((low * high).sqrt());
        assert!(
            at(low).min(at(high)) - dip > 6.0,
            "between {low} and {high}: dip {dip} dB"
        );
    }
}

/// Checks `out`, a sine at `hz` through a moving Formant, has no click: no
/// sample moves more than 1.2 times as far as a sine of the local amplitude
/// can, the largest value within a period each side. A level and a phase
/// that glide let a sine step a little past its steady slope; a click, a
/// jump of the filter's state or gain, steps many times further. It also bounds the swell: a
/// narrow peak widened fast lets out what it stored, so the level may rise
/// for a few milliseconds, but by less than 3 dB over `amplitude`.
fn assert_smooth(out: &[f32], hz: f64, amplitude: f32, what: &str) {
    let omega = (core::f64::consts::TAU * hz / f64::from(RATE)) as f32;
    let period = (f64::from(RATE) / hz).ceil() as usize;
    for n in 1..out.len() {
        let window = &out[n.saturating_sub(period)..(n + period).min(out.len())];
        let local = window.iter().fold(0.0f32, |a, y| a.max(y.abs()));
        let step = (out[n] - out[n - 1]).abs();
        assert!(
            step <= local * omega * 1.2 + 1e-4,
            "{what}: sample {n} steps {step}, local level {local}"
        );
    }
    let top = out.iter().fold(0.0f32, |a, y| a.max(y.abs()));
    assert!(top < amplitude * 1.42, "{what}: swells to {top}");
    assert!(out.iter().all(|y| y.is_finite()), "{what}");
}

/// Rule 57 and the trim's smoothness: Spacing, and then Resonance, swept
/// from end to end and back in 50 ms on a sine at the middle peak. The trim
/// moves with the gliding values, so the output never clicks
/// ([`assert_smooth`]).
#[test]
fn a_fast_sweep_does_not_click() {
    for (param, low, high) in [(Formant::SPACING, 0.25, 2.0), (Formant::RESONANCE, 0.0, 1.0)] {
        let mut module = formant(&[]);
        let input = sine(1_400.0, 0.5, 0.2);
        let block = 48;
        let mut out = Vec::new();
        for (n, chunk) in input.chunks(block).enumerate() {
            // 25 blocks up, 25 down: 50 ms in all, then held.
            let t = (n as f32 / 25.0).min(2.0);
            let share = if t <= 1.0 { t } else { 2.0 - t };
            module.set_param(param, low + (high - low) * share);
            out.extend(process(&mut module, &[chunk, &vec![0.0; chunk.len()]], 1, block).remove(0));
        }
        assert_smooth(&out, 1_400.0, 0.5, &format!("param {param}"));
    }
}

/// Rule 55: a change of count slides the peaks that stay and fades the
/// ones that come or go, so it does not click either.
#[test]
fn a_change_of_count_does_not_click() {
    let mut module = formant(&[(Formant::PEAKS, 1.0)]);
    let input = sine(1_400.0, 0.5, 0.2);
    let mut out = Vec::new();
    for (n, chunk) in input.chunks(480).enumerate() {
        module.set_param(Formant::PEAKS, (n % MOST + 1) as f32);
        out.extend(process(&mut module, &[chunk, &vec![0.0; chunk.len()]], 1, 480).remove(0));
    }
    assert_smooth(&out, 1_400.0, 0.5, "peaks");
}

/// Rule 55: a peak that comes in reaches its full level in 10 ms.
#[test]
fn a_new_peak_fades_in_over_10_ms() {
    let mut module = formant(&[(Formant::PEAKS, 2.0)]);
    let silent = vec![0.0; 1];
    module.set_param(Formant::PEAKS, 3.0);
    let ten_ms = (GLIDE_SECONDS * RATE) as usize;
    for _ in 0..ten_ms - 1 {
        process(&mut module, &[&silent, &silent], 1, 1);
    }
    assert!(module.levels[2] > 0.9 && module.levels[2] < 1.0, "{:?}", module.levels);
    process(&mut module, &[&silent, &silent], 1, 1);
    assert_eq!(module.levels[2], 1.0);
}

/// Rule 56: a peak whose place is at or above `0.45 f_s` fades to 0 dB in
/// 10 ms, and the face leaves it out.
#[test]
fn a_peak_above_the_top_fades_out() {
    let params = [
        (Formant::CENTER, 5_000.0),
        (Formant::SPACING, 2.0),
        (Formant::PEAKS, 3.0),
    ];
    // The top peak's place is 20 kHz, below 21.6 kHz: it sounds.
    let module = formant(&params);
    assert_eq!(module.levels[2], 1.0);
    // Center up an octave by its input: 40 kHz, above the top.
    let mut module = formant(&params);
    let lift = vec![0.1; (GLIDE_SECONDS * RATE) as usize + 1];
    process(&mut module, &[&vec![0.0; lift.len()], &lift], 1, 7);
    assert_eq!(module.levels[2], 0.0, "{:?}", module.levels);
    let (shapes, _) = settled(
        &values(&[
            (Formant::CENTER, 5_000.0),
            (Formant::SPACING, 2.0),
            (Formant::PEAKS, 5.0),
        ]),
        RATE,
    );
    let Shape::Bell { gain_db, .. } = shapes[4] else {
        unreachable!()
    };
    assert_eq!(gain_db, 0.0, "the face's top peak, at 80 kHz");
}

/// The center input at +0.1 moves every peak up one octave: the gain at
/// twice a frequency with it equals the gain at that frequency without.
#[test]
fn the_center_input_moves_every_peak_an_octave() {
    let params = octave_apart();
    for hz in [500.0, 707.0, 1_000.0, 2_000.0] {
        let moved = gain_db_with_center(&params, hz * 2.0, 0.1);
        let still = gain_db(&params, hz);
        assert!(
            (moved - still).abs() < 0.2,
            "{hz} Hz: {still} dB, at {}: {moved} dB",
            hz * 2.0
        );
    }
}

/// Rule 59: the spoken line lists the peaks, then Depth and Resonance.
#[test]
fn the_spoken_line_lists_the_peaks() {
    assert_eq!(
        spoken(spoken_line, &values(&[])),
        "Formant. 3 peaks: 780 Hz, 1.4 kHz, 2.5 kHz. Depth 12 dB, resonance 0.40."
    );
    assert_eq!(
        spoken(spoken_line, &values(&[(Formant::PEAKS, 1.0)])),
        "Formant. 1 peak: 1.4 kHz. Depth 12 dB, resonance 0.40."
    );
    assert_eq!(
        spoken(spoken_line, &values(&[(Formant::DEPTH, 0.0)])),
        "Formant. Depth 0 dB: the sound passes unchanged. Resonance 0.40."
    );
    // The fifth peak would be at 80 kHz, so four of the five sound.
    let most = [
        (Formant::CENTER, 5_000.0),
        (Formant::SPACING, 2.0),
        (Formant::PEAKS, 5.0),
    ];
    assert_eq!(
        spoken(spoken_line, &values(&most)),
        "Formant. 4 of 5 peaks: 310 Hz, 1.3 kHz, 5 kHz, 20 kHz. Depth 12 dB, resonance 0.40."
    );
}

/// The trim is exactly 0 dB with no gain, and never above 0.
#[test]
fn the_trim_is_0_with_no_gain_and_never_above() {
    let none = [Shape::Bell {
        hz: 1_000.0,
        gain_db: 0.0,
        q: 3.0,
    }; MOST];
    assert_eq!(trim_db(&none).to_bits(), 0f32.to_bits());
    let (_, trim) = settled(&values(&[]), RATE);
    assert!(trim < 0.0, "{trim}");
}

/// Two figures for a peak in hertz, in the knob's words.
#[test]
fn peak_frequencies_read_in_two_figures() {
    assert_eq!(hz_words(779.4), "780 Hz");
    assert_eq!(hz_words(1_400.0), "1.4 kHz");
    assert_eq!(hz_words(2_519.0), "2.5 kHz");
    assert_eq!(hz_words(98.7), "99 Hz");
    assert_eq!(hz_words(12_340.0), "12 kHz");
}

/// The module reports the glide of every smoothed knob (ADR-0022).
#[test]
fn the_knobs_report_their_glide() {
    let mut module = formant(&[]);
    for (index, value) in [
        (Formant::CENTER, 2_000.0),
        (Formant::SPACING, 1.5),
        (Formant::DEPTH, 6.0),
        (Formant::RESONANCE, 0.9),
    ] {
        module.set_param(index, value);
        assert!(module.param_glide(index).is_some(), "{index}");
    }
    assert!(module.param_glide(Formant::PEAKS).is_none());
}

/// Rule 54: a silent peak held at the limit does not wake the trim. With 3
/// peaks and Center moving from 4 to 5 kHz, the fifth peak's place stays
/// past the top, so it is held, at gain 0. The trim's key stays the first
/// frame's on every frame, so the trim is computed once.
#[test]
fn a_silent_peak_held_at_the_limit_does_not_wake_the_trim() {
    let params = [(Formant::CENTER, 4_000.0), (Formant::PEAKS, 3.0)];
    let mut module = formant(&params);
    let rise = 1.25f32.log2() * 0.1;
    let mut first = None;
    for frame in 0..=100 {
        let center = rise * frame as f32 / 100.0;
        process(&mut module, &[&[0.1], &[center]], 1, 1);
        let settings = Settings {
            center_hz: module.used_center,
            ..Settings::from_params(&values(&params)).0
        };
        let placed = place(&settings, &module.levels, RATE);
        assert!(placed.held[4] && module.levels[4] == 0.0, "frame {frame}");
        let first = *first.get_or_insert(TrimKey::of(&placed, &settings));
        module
            .trim
            .get(first, |_| panic!("frame {frame}: the trim was computed again"));
    }
    assert!((module.used_center - 5_000.0).abs() < 1.0, "{}", module.used_center);
}

/// Rule 53: the trim built from the key is the trim of the placed peaks, so
/// leaving a silent peak's place out of the key changes nothing.
#[test]
fn the_key_gives_the_trim_of_the_placed_peaks() {
    for center in [100.0, 1_400.0, 5_000.0] {
        for spacing in [0.25, 0.85, 2.0] {
            for count in 1..=MOST {
                let params = values(&[
                    (Formant::CENTER, center),
                    (Formant::SPACING, spacing),
                    (Formant::PEAKS, count as f32),
                ]);
                let (settings, _) = Settings::from_params(&params);
                let levels = std::array::from_fn(|i| f32::from(i < count));
                let placed = place(&settings, &levels, RATE);
                let (key, wanted) = (TrimKey::of(&placed, &settings).trim(), trim_db(&placed.shapes));
                assert!((key - wanted).abs() < 0.01, "{params:?}: {key} dB, not {wanted} dB");
            }
        }
    }
}

/// Rule 51: an extreme center input keeps the centre finite and above 0, the
/// output finite, and the trim holding the level (rule 53). Far down, every
/// peak is held at 5 Hz, so a sine there comes out at its own level, not up
/// to 36 dB louder. Far up, every peak fades out, and a sine near the top
/// does not swell while they do.
#[test]
fn an_extreme_center_keeps_the_trim() {
    for far in [2.0, 1e6, 1e30, f32::MAX, f32::INFINITY] {
        for center in [-far, far] {
            let mut module = formant(&[]);
            let input = sine(21_000.0, 0.25, 0.1);
            let out = process(&mut module, &[&input, &vec![center; input.len()]], 1, 64);
            let top = out[0].iter().fold(0.0f32, |top, y| top.max(y.abs()));
            assert!(out[0].iter().all(|y| y.is_finite()), "center {center}");
            assert!(top < 0.3, "center {center}: {top} from a sine of 0.25");
            let used = module.used_center;
            assert!(used.is_finite() && used > 0.0, "center {center}: {used} Hz");
        }
        // Three narrow peaks at 5 Hz take over a second to settle.
        let input = sine(5.0, 0.25, 4.0);
        let out = process(&mut formant(&[]), &[&input, &vec![-far; input.len()]], 1, 512);
        let low = 20.0 * (amplitude_at(&out[0], 5.0) / 0.25).log10();
        assert!(low.abs() < 0.5, "center -{far}: {low} dB at 5 Hz");
    }
}

/// Rule 51: the centre's own limits move no peak. At each limit every place
/// a peak can have is already held at 5 Hz or above the top.
#[test]
fn the_center_limits_move_no_peak() {
    let range = &FORMANT.params[Formant::SPACING];
    for spacing in [range.min, range.max] {
        for middle in [0.0, middle_of(MOST)] {
            let at = |center_hz: f32| {
                let settings = Settings {
                    center_hz: held_center(center_hz, RATE),
                    spacing,
                    middle,
                    depth_db: 12.0,
                    q: 3.0,
                };
                place(&settings, &[1.0; MOST], RATE)
            };
            for shape in at(0.0).shapes {
                assert!(matches!(shape, Shape::Bell { hz, .. } if hz == LOWEST_HZ), "{shape:?}");
            }
            assert_eq!(at(f32::INFINITY).above, [true; MOST]);
        }
    }
}

/// The levels of a whole curve are the magnitude's at each place, bit for
/// bit, and a response that is not there has none.
#[test]
fn a_whole_curve_is_the_magnitude_at_each_place() {
    let hz: Vec<f32> = (0..60).map(|i| 20.0 * 1.12_f32.powi(i)).collect();
    for count in [1.0, 3.0, 5.0] {
        let v = values(&[(Formant::PEAKS, count), (Formant::RESONANCE, 0.8)]);
        let whole = levels(&v, 0, &hz, &RATE.into());
        for (&hz, level) in hz.iter().zip(whole) {
            assert_eq!(level.to_bits(), magnitude(&v, 0, hz, RATE).to_bits(), "{hz} Hz");
        }
    }
    assert!(
        levels(&values(&[]), 1, &hz, &RATE.into())
            .iter()
            .all(|level| level.is_nan())
    );
}
