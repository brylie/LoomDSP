use super::*;

/// Each of the four samples gets the weight the Catmull-Rom formula gives it,
/// at several fractions.
#[test]
fn each_sample_gets_its_catmull_rom_weight() {
    for t in [0.0_f32, 0.125, 0.375, 0.5, 0.875] {
        let weights = [
            -0.5 * t + t * t - 0.5 * t * t * t,
            1.0 - 2.5 * t * t + 1.5 * t * t * t,
            0.5 * t + 2.0 * t * t - 1.5 * t * t * t,
            -0.5 * t * t + 0.5 * t * t * t,
        ];
        for (i, weight) in weights.iter().enumerate() {
            let mut y = [0.0; 4];
            y[i] = 1.0;
            let got = catmull_rom(y[0], y[1], y[2], y[3], t);
            assert!((got - weight).abs() < 1e-6, "sample {i} at {t}: {got}, not {weight}");
        }
    }
}

/// The two readers' weights for the samples at positions -2 to 3, read at
/// `t`. Catmull-Rom gives the outer two samples no weight.
fn weights(lagrange: bool, t: f32) -> [f64; 6] {
    let mut w = [0.0; 6];
    for (i, slot) in w.iter_mut().enumerate() {
        let mut y = [0.0f32; 6];
        y[i] = 1.0;
        *slot = f64::from(if lagrange {
            lagrange6(&y, t)
        } else {
            catmull_rom(y[1], y[2], y[3], y[4], t)
        });
    }
    w
}

/// Each reader is exact on a polynomial up to its degree: Catmull-Rom up
/// to 2, the 6-point Lagrange up to 5. One degree more breaks each, so the
/// test would see a reader built to a lower degree.
#[test]
fn each_reader_is_exact_up_to_its_degree() {
    for (lagrange, degree) in [(false, 2), (true, 5)] {
        for t in [0.125_f32, 0.3, 0.5, 0.75] {
            let w = weights(lagrange, t);
            let at = |power: i32| -> f64 { (-2..=3).zip(w).map(|(x, w)| w * f64::from(x).powi(power)).sum() };
            for power in 0..=degree {
                let want = f64::from(t).powi(power);
                assert!((at(power) - want).abs() < 1e-5, "degree {power} at {t}");
            }
            // Halfway, Catmull-Rom is also exact one degree up: its error
            // term for t^3 is zero at t = 1/2. The 6-point Lagrange read is
            // not, so only Catmull-Rom skips the check there.
            if !lagrange && t == 0.5 {
                continue;
            }
            let past = degree + 1;
            assert!(
                (at(past) - f64::from(t).powi(past)).abs() > 1e-3,
                "degree {past} at {t}"
            );
        }
    }
}

/// On a sample, each reader is that sample: a whole-number delay is exact.
#[test]
fn each_reader_is_exact_on_a_sample() {
    let y = [0.3, -0.7, 0.11, 0.9, -0.25, 0.6];
    assert_eq!(lagrange6(&y, 0.0), y[2]);
    assert_eq!(catmull_rom(y[1], y[2], y[3], y[4], 0.0), y[2]);
}

/// The size of a reader's response at `hz` of `rate`, read at `t`.
fn gain(lagrange: bool, t: f32, hz: f64, rate: f64) -> f64 {
    let w = weights(lagrange, t);
    let omega = std::f64::consts::TAU * hz / rate;
    let (re, im) = (-2..=3).zip(w).fold((0.0, 0.0), |(re, im), (x, w)| {
        let phase = -omega * f64::from(x);
        (re + w * phase.cos(), im + w * phase.sin())
    });
    re.hypot(im)
}

/// Halfway between samples, where a reader loses the most treble, each
/// keeps the level theory gives, in dB: Catmull-Rom -1.07 at a quarter of
/// the rate and -6.96 at 0.4 of it, the 6-point Lagrange -0.44 and -5.29.
#[test]
fn each_reader_keeps_its_treble_halfway_between_samples() {
    let db = |lagrange, f| 20.0 * gain(lagrange, 0.5, f, 1.0).log10();
    for (lagrange, quarter, four_tenths) in [(false, -1.07, -6.96), (true, -0.44, -5.29)] {
        assert!(
            (db(lagrange, 0.25) - quarter).abs() < 0.01,
            "{lagrange}: {}",
            db(lagrange, 0.25)
        );
        assert!(
            (db(lagrange, 0.4) - four_tenths).abs() < 0.01,
            "{lagrange}: {}",
            db(lagrange, 0.4)
        );
    }
}

/// Neither reader ever amplifies: the size of its response is at most 1 at
/// every fraction and every frequency up to half the rate, so an all-pass
/// built on it never gains (delay.md).
#[test]
fn neither_reader_amplifies() {
    for lagrange in [false, true] {
        for step in 0..=40 {
            let t = step as f32 / 40.0;
            for f in 0..=100 {
                let g = gain(lagrange, t, f64::from(f) / 200.0, 1.0);
                assert!(g <= 1.0 + 1e-6, "{lagrange} at t {t}, f {f}: {g}");
            }
        }
    }
}
