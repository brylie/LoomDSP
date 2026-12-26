//! Tests for the partial bank, against the sum of sines it stands for.

use super::*;

const RATE: f64 = 48_000.0;

/// Every partial drawn full.
const ALL_FULL: [f64; MOST_PARTIALS] = [1.0; MOST_PARTIALS];

/// `settings` with a tilt of `slope` and a balance of `balance`.
fn tilted(slope: f64, balance: f64) -> Settings {
    Settings {
        slope,
        balance,
        ..Settings::DEFAULT
    }
}

/// The root of the summed squares of `gains`.
fn power(gains: &[f64]) -> f64 {
    gains.iter().map(|g| g * g).sum::<f64>().sqrt()
}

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

/// Over a saw's drawing, slope 1 is flat and −1 falls as `1/k²`, and balance
/// turns odd or even partials down.
#[test]
fn levels_follow_slope_and_balance() {
    for (k, drawn) in (1..).zip(SAW_DRAWING) {
        assert!((drawn * tilt(k, 1.0, 0.0) - 1.0).abs() < 1e-14);
        assert!((drawn * tilt(k, -1.0, 0.0) - 1.0 / (k * k) as f64).abs() < 1e-14);
        assert_eq!(tilt(k, 0.0, 0.0), 1.0);
    }
    assert_eq!(tilt(2, 0.0, -1.0), 0.0, "odd only");
    assert_eq!(tilt(3, 0.0, -1.0), 1.0, "odd only");
    assert_eq!(tilt(1, 0.0, 1.0), 0.0, "even only");
    assert_eq!(tilt(4, 0.0, 1.0), 1.0, "even only");
    assert_eq!(tilt(3, 0.0, 0.5), 0.5, "odd turned half down");
    assert_eq!(tilt(2, 0.0, 0.5), 1.0, "even stays");
}

/// The default is the Saw's Fourier series cut at 64, `−(2/π) / k`, at every
/// phase: within 4e-7, as each sine is within 6e-8 of `sin` and the levels
/// sum to about 3.
#[test]
fn the_default_is_the_saws_cut_fourier_series() {
    let mut bank = Bank::new(RATE, 1);
    for _ in 0..1_000 {
        bank.advance(110.0 / RATE);
    }
    for i in 0..200 {
        let t = i as f64 / 200.0;
        let series: f64 = -(1..=64).map(|k| (TAU * k as f64 * t).sin() / k as f64).sum::<f64>() * FRAC_2_PI;
        assert!((bank.partials().at(t) - series).abs() < 4e-7, "t = {t}");
    }
}

/// The ceiling is the root of `1 + 1/4 + 1/9 + …`, which is `π²/6`.
#[test]
fn the_ceiling_is_an_ideal_saws_power() {
    assert!((CEILING - (core::f64::consts::PI.powi(2) / 6.0).sqrt()).abs() < 1e-15);
}

/// Under the ceiling a drawn level moves its own partial alone, and every
/// level at half is the tone at half. Above it all are turned down together,
/// so the power is the ceiling's.
#[test]
fn the_power_has_a_ceiling_and_nothing_else_scales() {
    let saw = gains(&SAW_DRAWING, &Settings::DEFAULT);
    let mut one_down = SAW_DRAWING;
    one_down[4] = 0.0;
    let moved = gains(&one_down, &Settings::DEFAULT);
    for k in (0..MOST_PARTIALS).filter(|k| *k != 4) {
        assert_eq!(moved[k], saw[k], "partial {}", k + 1);
    }
    assert_eq!(moved[4], 0.0);
    let half = gains(&SAW_DRAWING.map(|x| x / 2.0), &Settings::DEFAULT);
    for (half, whole) in half.iter().zip(&saw) {
        assert_eq!(*half, whole / 2.0);
    }
    for slope in [-2.0, 0.0, 0.5, 2.0] {
        for balance in [-1.0, 0.0, 0.5, 1.0] {
            let full = gains(&ALL_FULL, &tilted(slope, balance));
            assert!(
                power(&full) <= FULL * CEILING * (1.0 + 1e-12),
                "slope {slope}, balance {balance}"
            );
        }
    }
    let full = gains(&ALL_FULL, &Settings::DEFAULT);
    assert!((power(&full) - FULL * CEILING).abs() < 1e-12);
}

/// With every partial silent, drawn so or turned down by the balance, the
/// tone is exactly 0.
#[test]
fn nothing_to_play_is_silence() {
    let mut bank = Bank::new(RATE, 1);
    bank.draw(|_| 0.0);
    bank.settle();
    assert!(render(&mut bank, 110.0, 200).iter().all(|y| *y == 0.0));
    let mut bank = Bank::new(RATE, 1);
    bank.set(Settings {
        partials: 1,
        balance: 1.0,
        ..Settings::DEFAULT
    });
    assert!(render(&mut bank, 110.0, 200).iter().all(|y| *y == 0.0));
}

/// A change of slope, balance, count, or drawing moves each gain on a line:
/// in one frame by no more than a 32nd of its whole way, with the power
/// under the ceiling all along, and then exactly at its place.
#[test]
fn every_level_moves_on_a_line() {
    /// One change to a bank.
    type Change = fn(&mut Bank);
    let changes: [(&str, Change); 4] = [
        ("slope", |b| b.set(tilted(2.0, 0.0))),
        ("balance", |b| b.set(tilted(0.0, 1.0))),
        ("count", |b| {
            b.set(Settings {
                partials: 3,
                ..Settings::DEFAULT
            });
        }),
        ("drawing", |b| b.draw(|_| 1.0)),
    ];
    for (name, change) in changes {
        let mut bank = Bank::new(RATE, 1);
        render(&mut bank, 100.0, 77);
        let start = bank.level;
        change(&mut bank);
        let end = gains(&bank.drawing.to, &bank.settings());
        let widest = start.iter().zip(&end).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        let mut last = bank.level;
        for _ in 0..500 {
            bank.advance(100.0 / RATE);
            for (now, last) in bank.level.iter().zip(&last) {
                let most = widest / f64::from(LEVELS_EVERY) + 1e-12;
                assert!((now - last).abs() <= most, "{name}");
            }
            assert!(power(&bank.level) <= FULL * CEILING * (1.0 + 1e-9), "{name}");
            last = bank.level;
        }
        assert_eq!(bank.level, end, "{name}: there in the end");
    }
}

/// A new drawing takes 5 ms, give or take the 32 frames between two levels,
/// and the first one is there at once.
#[test]
fn a_drawing_glides_over_5_ms() {
    let mut bank = Bank::new(RATE, 1);
    bank.draw(|_| 0.5);
    bank.advance(0.001);
    assert_eq!(bank.level, gains(&[0.5; MOST_PARTIALS], &Settings::DEFAULT));
    let end = gains(&SAW_DRAWING, &Settings::DEFAULT);
    bank.draw(|k| SAW_DRAWING[k]);
    let mut half = bank;
    // Its 8 lines start when the levels are next worked out, 31 frames on.
    for _ in 0..31 + 4 * LEVELS_EVERY {
        half.advance(0.001);
    }
    let middle = gains(&SAW_DRAWING.map(|to| 0.5 * (0.5 + to)), &Settings::DEFAULT);
    for (now, middle) in half.level.iter().zip(&middle) {
        assert!((now - middle).abs() < 1e-12, "half way after 4 of 8 lines");
    }
    let frames = (1..).find(|_| {
        bank.advance(0.001);
        bank.level == end
    });
    let every = LEVELS_EVERY as i32;
    assert!(
        (240..=240 + 2 * every + 32).contains(&frames.expect("it arrives")),
        "{frames:?}"
    );
}

/// Partials above the count keep their drawn levels, and come back.
#[test]
fn a_smaller_count_keeps_the_drawing() {
    let count = |partials| Settings {
        partials,
        ..Settings::DEFAULT
    };
    let mut bank = Bank::new(RATE, 1);
    bank.set(count(16));
    render(&mut bank, 100.0, 100);
    let before = bank.level;
    bank.set(count(8));
    render(&mut bank, 100.0, 100);
    assert_eq!(bank.partials().live(), 8);
    bank.set(count(16));
    render(&mut bank, 100.0, 100);
    assert_eq!(bank.level, before);
}

/// The tone never passes the sum of its gains, which is at most 6.5: every
/// partial drawn full, in line at one point.
#[test]
fn the_tone_never_passes_the_sum_of_its_gains() {
    for slope in [-2.0, 0.0, 1.0, 2.0] {
        for balance in [-1.0, 0.0, 0.7, 1.0] {
            for stretch in [0.0, 1.0] {
                let mut bank = Bank::new(RATE, 9);
                bank.draw(|_| 1.0);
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
                let sum: f64 = bank.level.iter().sum();
                assert!(sum <= 6.54, "slope {slope} balance {balance}: {sum}");
                assert!(peak <= sum, "slope {slope} balance {balance} stretch {stretch}: {peak}");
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
        slope: 1.0,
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
    bank.set(Settings {
        partials: 16,
        ..Settings::DEFAULT
    });
    bank.advance(4_800.0 / RATE);
    assert_eq!(bank.partials().live(), 4);
    bank.advance(10.0 / RATE);
    assert_eq!(bank.partials().live(), 16);
    bank.advance(30_000.0 / RATE);
    assert_eq!(bank.partials().live(), 0, "above the band, nothing plays");
}

/// Read faster than the fundamental runs, as phase modulation reads it, the
/// partials fade by the speed they are read at, and the offsets still move
/// by the fundamental's step.
#[test]
fn the_fade_follows_the_speed_of_the_read() {
    let mut bank = Bank::new(RATE, 1);
    bank.set(Settings {
        stretch: 0.5,
        ..Settings::DEFAULT
    });
    let mut plain = bank;
    let step = 100.0 / RATE;
    plain.advance(step);
    assert_eq!(plain.partials().live(), MOST_PARTIALS);
    bank.advance_read_at(step, -48.0 * step);
    // At 4,800 Hz, partial 4 is at 19.4 kHz and partial 5 at 24.7 kHz.
    assert_eq!(bank.partials().live(), 4);
    assert_eq!(bank.partials().offset, plain.partials().offset);
    bank.advance_read_at(step, f64::NAN);
    plain.advance(step);
    assert_eq!(bank.partials(), plain.partials(), "read at the fundamental's speed");
}

/// A step of Stretch moves every ratio on a line, so no partial jumps out at
/// the top of the band: with every bar full, no gain moves further in a frame
/// than its share of a line lets it.
#[test]
fn a_step_of_stretch_does_not_jump() {
    let hz = 261.6;
    let mut bank = Bank::new(RATE, 1);
    bank.draw(|_| 1.0);
    render(&mut bank, hz, 77);
    bank.set(Settings {
        stretch: 0.3,
        ..Settings::DEFAULT
    });
    let every = f64::from(LEVELS_EVERY);
    let mut last = bank.now;
    for _ in 0..3 * LEVELS_EVERY {
        bank.advance(hz / RATE);
        for k in 0..MOST_PARTIALS {
            let way = ratio(k + 1, 0.3) - (k + 1) as f64;
            let most = bank.level[k] * way * hz / RATE / (HIGHEST_SHARE - FADE_FROM) / every;
            let moved = (bank.now.gain[k] - last.gain[k]).abs();
            assert!(moved <= most + 1e-12, "partial {}: {moved} against {most}", k + 1);
        }
        last = bank.now;
    }
    assert_eq!(bank.ratio, ratios(0.3), "there in the end");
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

/// A bank whose partials drifted apart for 0.2 s, its drift now at 0.
fn drifted() -> Bank {
    let mut bank = Bank::new(RATE, 4);
    bank.set(Settings {
        drift: 1.0,
        ..Settings::DEFAULT
    });
    render(&mut bank, 220.0, 9_600);
    assert!(bank.is_apart());
    bank.set(Settings::DEFAULT);
    bank
}

/// How far apart two offsets are, the shorter way round.
fn between(a: f64, b: f64) -> f64 {
    let d = (a - b).abs();
    d.min(1.0 - d)
}

/// With Drift back at 0, every partial glides into line in 2 s and is then
/// exactly there: the wave is the one that never drifted. No frame moves an
/// offset by more than 1.5 times its even share of half a cycle.
#[test]
fn drift_back_to_0_brings_the_partials_into_line() {
    let mut bank = drifted();
    let frames = (IN_LINE_GLIDE * RATE) as usize;
    let most = 1.5 * 0.5 / frames as f64 + 1e-12;
    let mut last = bank.partials().offset;
    for i in 0..frames {
        assert!(bank.is_apart(), "frame {i}");
        bank.advance(220.0 / RATE);
        for (now, last) in bank.partials().offset.iter().zip(&last) {
            assert!(between(*now, *last) <= most, "frame {i}");
        }
        last = bank.partials().offset;
    }
    assert!(!bank.is_apart());
    let mut still = Bank::new(RATE, 9);
    still.advance(220.0 / RATE);
    assert_eq!(bank.partials(), still.partials());
}

/// Stretch back to 0 does the same, and while Stretch is up there is no line
/// to go back to.
#[test]
fn only_the_harmonic_partials_have_a_line_to_go_back_to() {
    let stretched = Settings {
        stretch: 0.5,
        ..Settings::DEFAULT
    };
    let mut bank = drifted();
    bank.set(stretched);
    render(&mut bank, 220.0, 100_000);
    assert!(bank.is_apart());
    bank.set(Settings::DEFAULT);
    // The ratios are first back on the harmonics, 33 to 64 frames on, and
    // the way back starts only then.
    render(&mut bank, 220.0, 96_000);
    assert!(bank.is_apart(), "it does not start before the ratios are there");
    render(&mut bank, 220.0, 2 * LEVELS_EVERY as usize);
    assert_eq!(bank.partials().offset, [0.0; MOST_PARTIALS]);
}

/// Drift turned up in the middle of the way back goes on from there, with no
/// jump, and a later way back is a whole one again.
#[test]
fn drift_up_again_ends_the_way_back_where_it_is() {
    let mut bank = drifted();
    render(&mut bank, 220.0, 48_000);
    let halfway = bank.partials().offset;
    bank.set(Settings {
        drift: 0.5,
        ..Settings::DEFAULT
    });
    bank.advance(220.0 / RATE);
    for (k, (now, before)) in bank.partials().offset.iter().zip(&halfway).enumerate() {
        // At most the drift's own share of a step: 0.5% of partial k's.
        let most = 0.005 * (k + 1) as f64 * 220.0 / RATE + 1e-12;
        assert!(between(*now, *before) <= most, "partial {}", k + 1);
    }
    bank.set(Settings::DEFAULT);
    render(&mut bank, 220.0, 95_999);
    assert!(bank.is_apart());
    bank.advance(220.0 / RATE);
    assert!(!bank.is_apart());
}

/// Exactly half a cycle away, where both ways are as long, a partial always
/// goes down to 0, and one just past it goes up.
#[test]
fn half_a_cycle_away_always_goes_down() {
    let mut bank = Bank::new(RATE, 1);
    bank.apart = true;
    bank.now.offset[2] = 0.5;
    bank.now.offset[3] = 0.500_001;
    bank.now.offset[4] = 0.4;
    render(&mut bank, 220.0, 24_000);
    // The way starts gently: a quarter of the time in, `3 u² − 2 u³` at
    // `u` = 3/4 leaves 27/32 of it, where an even pace leaves 3/4.
    assert!((bank.partials().offset[4] - 0.4 * 27.0 / 32.0).abs() < 1e-9);
    render(&mut bank, 220.0, 24_000);
    assert!((bank.partials().offset[2] - 0.25).abs() < 1e-3);
    assert!((bank.partials().offset[3] - 0.75).abs() < 1e-3);
}

/// A copy made on the way back arrives with the original, bit for bit.
#[test]
fn a_copy_keeps_the_way_back() {
    let mut bank = drifted();
    render(&mut bank, 220.0, 20_000);
    let mut copy = bank;
    assert_eq!(render(&mut bank, 220.0, 80_000), render(&mut copy, 220.0, 80_000));
    assert!(!copy.is_apart());
}

/// A new seed, or a reset, puts the partials in line at once.
#[test]
fn a_restart_is_in_line_at_once() {
    let mut bank = drifted();
    bank.restart(7);
    assert!(!bank.is_apart());
    assert_eq!(bank.partials().offset, [0.0; MOST_PARTIALS]);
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
