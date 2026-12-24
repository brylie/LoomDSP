//! Tests for the partial bank, against the sum of sines it stands for.

use super::*;

const RATE: f64 = 48_000.0;

/// `frames` frames of `bank` at `hz`, read at the fundamental's own phase.
fn render(bank: &mut Bank, hz: f64, frames: usize) -> Vec<f64> {
    let step = hz / RATE;
    let mut phase = 0.0_f64;
    (0..frames)
        .map(|_| {
            bank.advance(step);
            let y = bank.partials().at(phase);
            phase += step;
            phase -= phase.floor();
            y
        })
        .collect()
}

/// The size of the sine at `hz` in `signal`: a single DFT bin, as `2/N`
/// times its magnitude, with a Hann window's gain undone.
fn amplitude_at(signal: &[f64], hz: f64) -> f64 {
    let n = signal.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &y) in signal.iter().enumerate() {
        let w = 0.5 - 0.5 * (TAU * i as f64 / n).cos();
        let a = TAU * hz * i as f64 / RATE;
        re += w * y * a.cos();
        im -= w * y * a.sin();
    }
    4.0 * (re * re + im * im).sqrt() / n
}

/// With no stretch, partial `k` is the `k`th harmonic; full stretch puts the
/// 10th at `10 √2`, from `k √(1 + B k²)` with `B` = 0.01.
#[test]
fn ratios_follow_the_stiff_string() {
    for k in 1..=MOST_PARTIALS {
        assert_eq!(ratio(k, 0.0), k as f64);
    }
    assert!((ratio(10, 1.0) - 10.0 * 2.0_f64.sqrt()).abs() < 1e-12);
    assert!((ratio(1, 1.0) - 1.01_f64.sqrt()).abs() < 1e-15);
    assert!((ratio(10, 0.5) - 10.0 * 1.25_f64.sqrt()).abs() < 1e-12);
}

/// Slope 1 gives a saw's levels, 1/k, and balance turns odd or even down.
#[test]
fn levels_follow_slope_and_balance() {
    for k in 1..=8 {
        assert!((level(k, 1.0, 0.0) - 1.0 / k as f64).abs() < 1e-15);
        assert!((level(k, 2.0, 0.0) - 1.0 / (k * k) as f64).abs() < 1e-15);
        assert_eq!(level(k, 0.0, 0.0), 1.0);
    }
    assert_eq!(level(2, 0.0, -1.0), 0.0, "odd only");
    assert_eq!(level(3, 0.0, -1.0), 1.0, "odd only");
    assert_eq!(level(1, 0.0, 1.0), 0.0, "even only");
    assert_eq!(level(4, 0.0, 1.0), 1.0, "even only");
    assert_eq!(level(3, 0.0, 0.5), 0.5, "odd turned half down");
    assert_eq!(level(2, 0.0, 0.5), 1.0, "even stays");
}

/// The harmonic default is the saw's Fourier series cut at 16, scaled by
/// the sum of its levels, at every phase: within 1e-7, as the levels sum to
/// 1 and each sine is within 6e-8 of `sin`.
#[test]
fn the_default_is_a_cut_fourier_series() {
    let mut bank = Bank::new(RATE, 1);
    for _ in 0..1_000 {
        bank.advance(110.0 / RATE);
    }
    let sum: f64 = (1..=16).map(|k| 1.0 / k as f64).sum();
    for i in 0..200 {
        let t = i as f64 / 200.0;
        let series: f64 = (1..=16).map(|k| (TAU * k as f64 * t).sin() / k as f64).sum::<f64>() / sum;
        assert!((bank.partials().at(t) - series).abs() < 1e-7, "t = {t}");
    }
}

/// The tone stays within −1 to 1 for every setting, as its levels sum to 1.
#[test]
fn the_tone_never_passes_1() {
    for slope in [0.0, 0.5, 1.0, 3.0] {
        for balance in [-1.0, 0.0, 0.7, 1.0] {
            for stretch in [0.0, 1.0] {
                let mut bank = Bank::new(RATE, 9);
                bank.set(Settings {
                    partials: MOST_PARTIALS,
                    slope,
                    balance,
                    stretch,
                    drift: 1.0,
                });
                let peak = render(&mut bank, 55.0, 4_800)
                    .iter()
                    .fold(0.0_f64, |m, y| m.max(y.abs()));
                assert!(peak <= 1.0, "slope {slope} balance {balance} stretch {stretch}: {peak}");
            }
        }
    }
}

/// A stretched partial sounds at its stretched frequency, not at the
/// harmonic.
#[test]
fn a_stretched_partial_moves_off_the_harmonic() {
    let mut bank = Bank::new(RATE, 1);
    bank.set(Settings {
        partials: 4,
        slope: 0.0,
        stretch: 1.0,
        ..Settings::DEFAULT
    });
    let hz = 200.0;
    let tone = render(&mut bank, hz, 48_000);
    let stretched = ratio(4, 1.0) * hz;
    assert!(
        amplitude_at(&tone, stretched) > 0.2,
        "the 4th partial plays at {stretched} Hz"
    );
    assert!(amplitude_at(&tone, 4.0 * hz) < 0.01, "and not at the harmonic");
}

/// Odd only gives no energy at the even harmonics.
#[test]
fn odd_only_leaves_the_even_harmonics_out() {
    let mut bank = Bank::new(RATE, 1);
    bank.set(Settings {
        balance: -1.0,
        ..Settings::DEFAULT
    });
    let tone = render(&mut bank, 250.0, 48_000);
    assert!(amplitude_at(&tone, 750.0) > 0.05);
    assert!(amplitude_at(&tone, 500.0) < 1e-6);
    assert!(amplitude_at(&tone, 1_000.0) < 1e-6);
}

/// Partials fade out from 0.4 of the rate and are silent from 0.45: at
/// 4800 Hz, the 4th (19.2 kHz) plays in full and the 5th (24 kHz) is out.
#[test]
fn partials_near_the_top_fade_out() {
    assert_eq!(band_fade(0.3), 1.0);
    assert_eq!(band_fade(0.40), 1.0);
    assert!((band_fade(0.425) - 0.5).abs() < 1e-12);
    assert_eq!(band_fade(0.45), 0.0);
    let mut bank = Bank::new(RATE, 1);
    bank.advance(4_800.0 / RATE);
    assert_eq!(bank.partials().live(), 4);
    bank.advance(10.0 / RATE);
    assert_eq!(bank.partials().live(), 16);
    bank.advance(30_000.0 / RATE);
    assert_eq!(bank.partials().live(), 0, "above the band, nothing plays");
}

/// Drift moves each partial by at most 1%, slowly, the same for the same
/// seed and differently for another. With no drift, the offsets stay 0.
#[test]
fn drift_is_seeded_small_and_slow() {
    let drifting = Settings {
        drift: 1.0,
        ..Settings::DEFAULT
    };
    let mut a = Bank::new(RATE, 5);
    let mut b = Bank::new(RATE, 5);
    let mut c = Bank::new(RATE, 6);
    for bank in [&mut a, &mut b, &mut c] {
        bank.set(drifting);
    }
    let (ta, tb, tc) = (
        render(&mut a, 220.0, 96_000),
        render(&mut b, 220.0, 96_000),
        render(&mut c, 220.0, 96_000),
    );
    assert_eq!(ta, tb, "the same seed drifts the same");
    assert_ne!(ta, tc, "another seed drifts otherwise");
    assert!(a.drift.iter().all(|d| d.abs() <= MOST_DRIFT));
    assert!(a.drift.iter().take(16).any(|d| d.abs() > MOST_DRIFT / 20.0), "it moves");
    // Slow: over one update, no partial's drift moves more than a hair.
    let before = a.drift;
    for _ in 0..DRIFT_EVERY {
        a.advance(220.0 / RATE);
    }
    for (x, y) in before.iter().zip(&a.drift) {
        assert!((x - y).abs() < MOST_DRIFT / 100.0);
    }
    let mut still = Bank::new(RATE, 5);
    render(&mut still, 220.0, 9_600);
    assert!(still.partials().offset.iter().all(|&o| o == 0.0));
}

/// Settings out of range or not finite are refused.
#[test]
fn wild_settings_are_refused() {
    let mut bank = Bank::new(RATE, 1);
    for wild in [
        Settings {
            partials: 0,
            ..Settings::DEFAULT
        },
        Settings {
            partials: MOST_PARTIALS + 1,
            ..Settings::DEFAULT
        },
        Settings {
            slope: f64::NAN,
            ..Settings::DEFAULT
        },
        Settings {
            balance: 2.0,
            ..Settings::DEFAULT
        },
        Settings {
            stretch: f64::INFINITY,
            ..Settings::DEFAULT
        },
        Settings {
            drift: -0.1,
            ..Settings::DEFAULT
        },
    ] {
        bank.set(wild);
        assert_eq!(bank.settings(), Settings::DEFAULT);
    }
    bank.advance(f64::NAN);
    assert!(bank.partials().at(0.25).is_finite());
}

/// A step so huge that a stretched partial's share overflows leaves no NaN
/// behind: after it, an ordinary step plays a finite tone again.
#[test]
fn an_overflowing_step_leaves_the_offsets_finite() {
    let mut bank = Bank::new(RATE, 1);
    bank.set(Settings {
        partials: MOST_PARTIALS,
        stretch: 1.0,
        drift: 0.0,
        ..Settings::DEFAULT
    });
    bank.advance(f64::MAX);
    bank.advance(100.0 / RATE);
    assert!(bank.partials().offset.iter().all(|x| x.is_finite()));
    assert!(bank.partials().at(0.25).is_finite());
}

/// A copy of the bank plays on exactly as the original.
#[test]
fn a_copy_carries_on() {
    let mut bank = Bank::new(RATE, 2);
    bank.set(Settings {
        stretch: 0.3,
        drift: 0.5,
        ..Settings::DEFAULT
    });
    render(&mut bank, 100.0, 1_234);
    let mut copy = bank;
    assert_eq!(render(&mut bank, 100.0, 500), render(&mut copy, 100.0, 500));
}

/// Running backward moves the offsets back, so a stretched tone played
/// forward and then back returns to where it was.
#[test]
fn a_backward_step_undoes_a_forward_one() {
    let mut bank = Bank::new(RATE, 1);
    bank.set(Settings {
        stretch: 1.0,
        ..Settings::DEFAULT
    });
    let start = *bank.partials();
    for _ in 0..100 {
        bank.advance(0.001);
    }
    for _ in 0..100 {
        bank.advance(-0.001);
    }
    for (a, b) in start.offset.iter().zip(&bank.partials().offset) {
        let d = (a - b).abs();
        assert!(d.min(1.0 - d) < 1e-9);
    }
}

/// The polynomial sine is within 1e-7 of `sin(2π x)` over several cycles,
/// both ways, and exact where the sine is 0 or ±1.
#[test]
fn the_sine_is_within_1e_7() {
    for i in 0..=200_000 {
        let x = -5.0 + 10.0 * f64::from(i) / 200_000.0;
        let error = (sine(x) - (TAU * x).sin()).abs();
        assert!(error < 1e-7, "x = {x}: {error}");
    }
    assert_eq!(sine(0.0), 0.0);
    assert_eq!(sine(0.5), 0.0);
    assert!((sine(0.25) - 1.0).abs() < 1e-7);
    assert!((sine(-0.25) + 1.0).abs() < 1e-7);
}

/// Turning Drift back to 0 puts every partial back on its ratio: the
/// offsets stop moving, where drift left them.
#[test]
fn drift_back_to_0_stops_the_wandering() {
    let mut bank = Bank::new(RATE, 4);
    bank.set(Settings {
        drift: 1.0,
        ..Settings::DEFAULT
    });
    render(&mut bank, 220.0, 9_600);
    assert!(bank.drift.iter().take(16).any(|&d| d != 0.0));
    bank.set(Settings::DEFAULT);
    assert!(bank.drift.iter().all(|&d| d == 0.0));
    let left = bank.partials().offset;
    render(&mut bank, 220.0, 9_600);
    assert_eq!(bank.partials().offset, left, "harmonic and still, the offsets hold");
}

/// The partials do not reach 0 drift together: at no update are all of
/// them within a hair of 0.
#[test]
fn the_partials_drift_out_of_step() {
    let mut bank = Bank::new(RATE, 8);
    bank.set(Settings {
        drift: 1.0,
        ..Settings::DEFAULT
    });
    for _ in 0..(10 * 48_000 / DRIFT_EVERY as usize) {
        for _ in 0..DRIFT_EVERY {
            bank.advance(220.0 / RATE);
        }
        assert!(bank.drift.iter().take(16).any(|d| d.abs() > MOST_DRIFT / 50.0));
    }
}

/// The sine gives these exact bits on every machine: it uses only `+`,
/// `−`, `×`, `abs`, `copysign`, and `floor`, which IEEE 754 rounds the same
/// way everywhere. A separate Python calculation of the same steps gives
/// the same bits. A platform `sin` swapped in would fail here.
#[test]
fn the_sine_gives_the_same_bits_everywhere() {
    let golden: [(f64, u64); 5] = [
        (0.1, 4_603_469_518_431_669_491),
        (0.3, 4_606_741_575_062_091_139),
        (0.7, 13_830_113_611_916_866_947),
        (-2.45, 13_822_610_412_055_554_364),
        (12.3456, 4_605_605_759_888_547_324),
    ];
    for (x, bits) in golden {
        assert_eq!(sine(x).to_bits(), bits, "x = {x}");
    }
}

/// At a rate so low that one drift step crosses several lattice points, the
/// point moves by every one crossed and the place along it stays a fraction,
/// so the noise is read where it is defined.
#[test]
fn a_very_low_rate_moves_the_drift_by_every_point_crossed() {
    let mut bank = Bank::new(1.0, 8);
    bank.set(Settings {
        drift: 1.0,
        ..Settings::DEFAULT
    });
    // A step of 0.3 × 32 = 9.6 points; ten passes cross 95 or 96.
    for _ in 0..10 * DRIFT_EVERY {
        bank.advance(0.01);
        assert!((0.0..1.0).contains(&bank.along), "along = {}", bank.along);
        assert!(bank.drift.iter().all(|d| d.is_finite()));
    }
    assert!((95..=96).contains(&bank.point), "point = {}", bank.point);
}

/// A rate below the lowest the drift works at, so low its step would
/// overflow, or not a number at all, drifts as at that lowest rate.
#[test]
fn a_rate_below_the_lowest_drifts_as_the_lowest() {
    let run = |rate: f64| {
        let mut bank = Bank::new(rate, 8);
        bank.set(Settings {
            drift: 1.0,
            ..Settings::DEFAULT
        });
        for _ in 0..10 * DRIFT_EVERY {
            bank.advance(0.01);
        }
        (bank.point, bank.along, bank.drift)
    };
    let lowest = run(LOWEST_DRIFT_RATE);
    for rate in [1e-9, 1e-309, 0.0, -5.0, f64::NAN] {
        assert_eq!(run(rate), lowest, "rate = {rate}");
    }
}
