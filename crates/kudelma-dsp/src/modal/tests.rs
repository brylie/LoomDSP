use super::*;

const RATE: f64 = 48_000.0;

/// A bank with these settings, struck once, then left to ring for `frames`.
fn struck(settings: Settings, frames: usize) -> Vec<f64> {
    let mut bank = Bank::new();
    bank.set(settings, RATE);
    (0..frames).map(|i| bank.tick(0.0, i == 0)).collect()
}

/// One string mode at 440 Hz with a 1 s decay.
fn one_mode() -> Settings {
    Settings {
        body: Body::String,
        modes: 1,
        hz: 440.0,
        decay: 1.0,
        damping: 0.0,
        position: 0.5,
    }
}

/// The largest absolute value in `samples`.
fn peak(samples: &[f64]) -> f64 {
    samples.iter().fold(0.0, |m, v| m.max(v.abs()))
}

/// Each bar root meets `cos β cosh β = 1`, to the rounding of `cosh β`.
#[test]
fn the_bar_table_meets_its_equation() {
    for beta in BAR_BETA {
        let error = (beta.cos() * beta.cosh() - 1.0).abs() / beta.cosh();
        assert!(error < 1e-14, "β {beta}: error {error}");
    }
    assert!(
        (Body::Bar.ratio(1) - 2.756).abs() < 1e-3,
        "Fletcher and Rossing's 2.756"
    );
}

/// Each membrane zero is a zero of its Bessel function, and the zeros rise.
#[test]
fn the_membrane_table_meets_its_equation() {
    for (zero, m) in MEMBRANE {
        assert!(bessel(m, zero).abs() < 1e-9, "J_{m}({zero}) = {}", bessel(m, zero));
    }
    assert!(MEMBRANE.windows(2).all(|w| w[0].0 < w[1].0));
    assert!((Body::Membrane.ratio(1) - 1.593).abs() < 1e-3, "the membrane's 1.593");
}

/// The plate's sums are every value of `m² + n²` up to the last, once each.
#[test]
fn the_plate_table_is_every_sum_of_two_squares() {
    let last = PLATE_SUM[MOST_MODES - 1];
    let mut sums: Vec<u32> = (1..10)
        .flat_map(|m| (1..10).map(move |n| m * m + n * n))
        .filter(|&s| s <= last)
        .collect();
    sums.sort_unstable();
    sums.dedup();
    assert_eq!(sums, PLATE_SUM.to_vec());
}

/// Every body's ratios start at 1 and rise.
#[test]
fn ratios_rise_from_1() {
    for body in Body::ALL {
        assert_eq!(body.ratio(0), 1.0);
        for k in 1..MOST_MODES {
            assert!(body.ratio(k) > body.ratio(k - 1), "{body:?} mode {k}");
        }
    }
}

/// The free-free beam is 2 at its ends, and the stable form agrees with the
/// plain one where the plain one is still exact.
#[test]
fn the_beam_shape_is_right() {
    for beta in BAR_BETA {
        assert!((beam(beta, 0.0) - 2.0).abs() < 1e-9);
    }
    let beta = BAR_BETA[1];
    let sigma = (beta.cosh() - beta.cos()) / (beta.sinh() - beta.sin());
    for x in [0.1, 0.3, 0.5] {
        let plain = (beta * x).cos() + (beta * x).cosh() - sigma * ((beta * x).sin() + (beta * x).sinh());
        assert!((beam(beta, x) - plain).abs() < 1e-9);
    }
}

/// A struck mode rings at its frequency, starts near height 1, and falls
/// 60 dB in its decay time.
#[test]
fn a_struck_mode_rings_and_decays() {
    let out = struck(one_mode(), 49_000);
    let crossings = out[..4_800].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    assert!((43..=45).contains(&crossings), "{crossings} cycles in 0.1 s");
    assert!((peak(&out[..200]) - 1.0).abs() < 0.02);
    let late = peak(&out[47_900..48_100]);
    let db = 20.0 * late.log10();
    assert!((db + 60.0).abs() < 1.0, "{db} dB after the decay time");
}

/// With damping, higher modes die faster.
#[test]
fn damping_kills_the_high_modes_first() {
    assert_eq!(decay_rate(1.0, 0.0, 3.0), decay_rate(1.0, 0.0, 1.0));
    assert!((decay_rate(1.0, 1.0, 3.0) / decay_rate(1.0, 1.0, 1.0) - 9.0).abs() < 1e-12);
    let late = |damping| {
        let out = struck(
            Settings {
                modes: 8,
                position: 0.3,
                damping,
                ..one_mode()
            },
            24_000,
        );
        peak(&out[20_000..])
    };
    assert!(late(1.0) < late(0.0) * 0.5);
}

/// With one mode, a sine at its frequency comes out within 1 dB of its own
/// level, at a short and a long decay.
#[test]
fn a_sine_at_the_mode_comes_out_at_its_level() {
    for decay in [0.05, 5.0] {
        let mut bank = Bank::new();
        bank.set(Settings { decay, ..one_mode() }, RATE);
        let frames = 48_000 * 10;
        let mut tail = 0.0f64;
        for i in 0..frames {
            let x = (2.0 * PI * 440.0 * i as f64 / RATE).sin();
            let y = bank.tick(x, false);
            if i > frames - 4_800 {
                tail = tail.max(y.abs());
            }
        }
        let db = 20.0 * tail.log10();
        assert!(db.abs() < 1.0, "decay {decay}: {db} dB");
    }
}

/// A low mode with a short decay, where `2(1 − r)` alone would leave the
/// gain 9 dB short, still passes a sine at its frequency at its level.
#[test]
fn a_sine_at_a_low_mode_comes_out_at_its_level() {
    for decay in [0.01, 5.0] {
        let mut bank = Bank::new();
        bank.set(
            Settings {
                hz: 20.0,
                decay,
                ..one_mode()
            },
            RATE,
        );
        let frames = 48_000 * 30;
        let mut tail = 0.0f64;
        for i in 0..frames {
            let x = (2.0 * PI * 20.0 * i as f64 / RATE).sin();
            let y = bank.tick(x, false);
            if i > frames - 9_600 {
                tail = tail.max(y.abs());
            }
        }
        let db = 20.0 * tail.log10();
        assert!(db.abs() < 0.1, "decay {decay}: {db} dB");
    }
}

/// A Position outside 0 to 0.5 is refused with the rest of the settings.
#[test]
fn a_position_out_of_range_is_refused() {
    let mut bank = Bank::new();
    bank.set(one_mode(), RATE);
    let before = struck(one_mode(), 64);
    bank.set(
        Settings {
            hz: 880.0,
            position: 0.75,
            ..one_mode()
        },
        RATE,
    );
    let after: Vec<f64> = {
        bank.clear();
        (0..64).map(|i| bank.tick(0.0, i == 0)).collect()
    };
    assert_eq!(before, after, "neither Position nor the new pitch came in");
}

/// A mode at or above 0.45 of the rate is silent.
#[test]
fn modes_above_the_limit_are_silent() {
    let mut bank = Bank::new();
    bank.set(
        Settings {
            modes: 32,
            hz: 5_000.0,
            ..one_mode()
        },
        RATE,
    );
    assert_eq!(bank.live(), 4, "5, 10, 15, and 20 kHz ring; 25 kHz does not");
}

/// A change of body stops the ring, and a smaller Modes stops what it drops.
#[test]
fn a_new_body_stops_the_ring() {
    let mut bank = Bank::new();
    bank.set(one_mode(), RATE);
    bank.tick(0.0, true);
    bank.set(
        Settings {
            body: Body::Bar,
            ..one_mode()
        },
        RATE,
    );
    assert_eq!(bank.tick(0.0, false), 0.0);
}

/// A state that leaves the finite numbers stops the bank, and settings that
/// are not finite are refused.
#[test]
fn wild_values_are_contained() {
    let mut bank = Bank::new();
    bank.set(one_mode(), RATE);
    assert_eq!(bank.tick(f64::INFINITY, false), 0.0);
    assert!(bank.tick(0.0, true).is_finite());
    bank.set(
        Settings {
            hz: f64::NAN,
            ..one_mode()
        },
        RATE,
    );
    assert_eq!(bank.live(), 1);
}

/// A ring ends in exact silence.
#[test]
fn a_ring_ends_in_silence() {
    let out = struck(
        Settings {
            decay: 0.01,
            ..one_mode()
        },
        48_000,
    );
    assert_eq!(out[47_999], 0.0);
}

/// `input` divides by `sin θ`, which `live` keeps away from 0 at the top:
/// a mode rings only below 0.45 of the rate, so `θ < 0.9π` and
/// `sin θ > 0.3`. The highest mode that rings at 44.1 kHz, fed a
/// full-scale sine at its own frequency, stays finite and no louder than
/// a strike, within 1 dB.
#[test]
fn the_highest_live_mode_stays_bounded() {
    const RATE_44K: f64 = 44_100.0;
    let hz = 0.45 * RATE_44K - 1.0;
    let settings = Settings {
        hz,
        decay: 5.0,
        ..one_mode()
    };
    let mut bank = Bank::new();
    bank.set(settings, RATE_44K);
    assert_eq!(bank.live(), 1, "the mode rings");
    let mut fed = 0.0f64;
    for i in 0..44_100 * 10 {
        let y = bank.tick((2.0 * PI * hz * i as f64 / RATE_44K).sin(), false);
        assert!(y.is_finite());
        fed = fed.max(y.abs());
    }
    let mut bank = Bank::new();
    bank.set(settings, RATE_44K);
    let struck = (0..4_410).fold(0.0f64, |m, i| m.max(bank.tick(0.0, i == 0).abs()));
    let db = 20.0 * (fed / struck).log10();
    assert!(db < 1.0, "a sine {db} dB over a strike");
}

/// At the bottom, `θ` only nears 0: a mode at a millionth of a hertz still
/// gives a finite `input`, because `sin θ` and `θ` stay far above the
/// smallest double, and the input path's `sin θ · input` stays small.
#[test]
fn a_very_low_mode_stays_bounded() {
    let mut bank = Bank::new();
    bank.set(
        Settings {
            hz: 1e-6,
            decay: 0.01,
            ..one_mode()
        },
        RATE,
    );
    assert_eq!(bank.live(), 1);
    for i in 0..48_000 {
        let y = bank.tick(if i % 2 == 0 { 1.0 } else { -1.0 }, false);
        assert!(y.is_finite() && y.abs() <= 1.0, "frame {i}: {y}");
    }
}

/// Each mode's level falls smoothly at its own rate after a strike, and
/// never swings with the wave: a mode is 60 dB down after its own time.
#[test]
fn each_mode_falls_at_its_own_rate() {
    let settings = Settings {
        modes: 5,
        damping: 0.3,
        position: 0.2,
        ..one_mode()
    };
    let shapes: Vec<f64> = (0..5).map(|k| Body::String.shape(k, 0.2).abs()).collect();
    let loudest = shapes.iter().fold(0.0_f64, |m, v| m.max(*v));
    let mut bank = Bank::new();
    bank.set(settings, RATE);
    let mut levels = [0.0; MOST_MODES];
    for i in 0..12_000 {
        bank.tick(0.0, i == 0);
        bank.levels(&mut levels);
        for (k, shape) in shapes.iter().enumerate() {
            let rate = decay_rate(settings.decay, settings.damping, Body::String.ratio(k));
            let expected = shape / loudest * (-rate * f64::from(i) / RATE).exp();
            assert!(
                (f64::from(levels[k]) - expected).abs() < 1e-6,
                "mode {k}, frame {i}: {} for {expected}",
                levels[k]
            );
        }
    }
    assert!(levels[5..].iter().all(|&level| level == 0.0), "no other mode rings");
}

/// A bank at rest, one with no settings yet, and one cleared show no level,
/// and a list shorter than the modes takes the first ones.
#[test]
fn a_silent_bank_has_no_levels() {
    let mut levels = [1.0; MOST_MODES];
    let mut bank = Bank::new();
    bank.levels(&mut levels);
    assert_eq!(levels, [0.0; MOST_MODES], "no settings yet");
    bank.set(Settings { modes: 8, ..one_mode() }, RATE);
    bank.levels(&mut levels);
    assert_eq!(levels, [0.0; MOST_MODES], "at rest");
    bank.tick(0.0, true);
    let mut few = [0.0; 1];
    bank.levels(&mut few);
    assert!((few[0] - 1.0).abs() < 1e-6, "struck: {}", few[0]);
    bank.clear();
    bank.levels(&mut levels);
    assert_eq!(levels, [0.0; MOST_MODES], "cleared");
}

/// A strike starts every mode at its strike level, and a mode's ring time is
/// Decay for the first, the same for all with no Damping, and shorter for a
/// higher mode with some.
#[test]
fn a_strike_starts_each_mode_at_its_strike_level() {
    let mut bank = Bank::new();
    let (mut strike, mut now) = ([0.0; MOST_MODES], [0.0; MOST_MODES]);
    bank.strike_levels(&mut strike);
    assert_eq!(strike, [0.0; MOST_MODES], "no settings yet");
    bank.set(
        Settings {
            modes: 12,
            ..one_mode()
        },
        RATE,
    );
    bank.strike_levels(&mut strike);
    bank.tick(0.0, true);
    bank.levels(&mut now);
    for (k, (strike, now)) in strike.iter().zip(&now).enumerate() {
        assert!((strike - now).abs() < 1e-5, "mode {k}: {strike} and {now}");
    }
    assert_eq!(strike.iter().fold(0.0_f32, |most, &level| most.max(level)), 1.0);
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(close(ring_seconds(1.5, 0.5, 1.0), 1.5));
    assert!(close(ring_seconds(1.5, 0.0, 9.0), 1.5));
    assert!(close(ring_seconds(1.5, 0.5, 2.0), 0.6), "1.5 / (0.5 + 0.5 * 4)");
}
