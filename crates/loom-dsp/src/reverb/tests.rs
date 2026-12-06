use super::*;
use core::f64::consts::{FRAC_1_SQRT_2, TAU};

/// The matrix with its 1/√2, as the network applies it: column j is the mix
/// of a unit read on line j.
fn matrix() -> [[f64; LINES]; LINES] {
    let mut q = [[0.0; LINES]; LINES];
    for j in 0..LINES {
        let mut unit = [0.0; LINES];
        unit[j] = 1.0;
        for (i, x) in mix(unit).into_iter().enumerate() {
            q[i][j] = f64::from(x) * FRAC_1_SQRT_2;
        }
    }
    q
}

/// `QᵀQ = I` within 1e-6, with the folded 1/√2: the matrix keeps energy
/// (rule 5).
#[test]
fn the_matrix_is_orthogonal() {
    let q = matrix();
    for a in 0..LINES {
        for b in 0..LINES {
            let dot: f64 = (0..LINES).map(|i| q[i][a] * q[i][b]).sum();
            let want = if a == b { 1.0 } else { 0.0 };
            assert!((dot - want).abs() < 1e-6, "column {a} · column {b} = {dot}");
        }
    }
}

/// Every entry has the same size, 1/(2√2), so every line feeds every other at
/// equal strength (rule 5).
#[test]
fn every_entry_has_the_same_size() {
    let size = 1.0 / (2.0 * core::f64::consts::SQRT_2);
    for row in matrix() {
        for x in row {
            assert!((x.abs() - size).abs() < 1e-7, "entry {x}");
        }
    }
}

/// The output rows are rows 1 and 2 of the 8 × 8 Hadamard matrix, and they
/// are orthogonal, so the two sides are uncorrelated (rule 5).
#[test]
fn the_output_rows_are_orthogonal() {
    assert_eq!(LEFT_SIGNS, [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0]);
    assert_eq!(RIGHT_SIGNS, [1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0]);
    let dot: f32 = LEFT_SIGNS.iter().zip(RIGHT_SIGNS).map(|(a, b)| a * b).sum();
    assert_eq!(dot, 0.0);
    assert!((OUTPUT_GAIN - 16.0 / 8f32.sqrt()).abs() < 1e-6);
}

/// Geometric steps from the shortest to the longest.
#[test]
fn lengths_step_geometrically() {
    let lengths = geometric(10.0, 1280.0);
    assert!((lengths[0] - 10.0).abs() < 1e-9);
    assert!((lengths[7] - 1280.0).abs() < 1e-9);
    for pair in lengths.windows(2) {
        assert!((pair[1] / pair[0] - 2.0).abs() < 1e-9, "{pair:?}");
    }
}

/// The low-pass's response at `hz`, computed exactly from the `f32`
/// coefficients the SVF runs with: its state-space form, `C (zI - A)⁻¹ B + D`.
/// So "below 1" is checked on the filter that plays, not on its design.
fn svf_response(g: f32, hz: f64, sample_rate: f64) -> (f64, f64) {
    let k = BUTTERWORTH;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    let (a1, a2, a3) = (f64::from(a1), f64::from(a2), f64::from(a3));
    // ic' = A ic + B x, y = C ic + D x.
    let a = [[2.0 * a1 - 1.0, -2.0 * a2], [2.0 * a2, 1.0 - 2.0 * a3]];
    let b = [2.0 * a2, 2.0 * a3];
    let c = [a2, 1.0 - a3];
    let d = a3;
    let w = TAU * hz / sample_rate;
    let z = (w.cos(), w.sin());
    // M = zI - A, complex.
    let m = [
        [(z.0 - a[0][0], z.1), (-a[0][1], 0.0)],
        [(-a[1][0], 0.0), (z.0 - a[1][1], z.1)],
    ];
    let mul = |p: (f64, f64), q: (f64, f64)| (p.0 * q.0 - p.1 * q.1, p.0 * q.1 + p.1 * q.0);
    let det = {
        let (p, q) = (mul(m[0][0], m[1][1]), mul(m[0][1], m[1][0]));
        (p.0 - q.0, p.1 - q.1)
    };
    let inv_det = {
        let size = det.0 * det.0 + det.1 * det.1;
        (det.0 / size, -det.1 / size)
    };
    // (zI - A)⁻¹ B = adj(M) B / det.
    let x0 = {
        let (p, q) = (mul(m[1][1], (b[0], 0.0)), mul(m[0][1], (b[1], 0.0)));
        mul((p.0 - q.0, p.1 - q.1), inv_det)
    };
    let x1 = {
        let (p, q) = (mul(m[0][0], (b[1], 0.0)), mul(m[1][0], (b[0], 0.0)));
        mul((p.0 - q.0, p.1 - q.1), inv_det)
    };
    let h = (c[0] * x0.0 + c[1] * x1.0 + d, c[0] * x0.1 + c[1] * x1.1);
    let magnitude = h.0.hypot(h.1);
    // Phase delay in samples. The low-pass lags, so its phase is negative.
    let delay = if w > 0.0 { -h.1.atan2(h.0) / w } else { 0.0 };
    (magnitude, delay)
}

/// The decay, in seconds, of a pass of `length` samples plus the filter's
/// delay at `hz`, given the pass's gain there.
fn decay_at(absorption: &Absorption, length: f64, hz: f64, sample_rate: f64) -> f64 {
    let (magnitude, delay) = match absorption.integrator_gain {
        Some(g) => svf_response(g as f32, hz, sample_rate),
        None => (1.0, 0.0),
    };
    let gain = f64::from((absorption.gain * FRAC_1_SQRT_2) as f32) / FRAC_1_SQRT_2 * magnitude;
    -3.0 * (length + delay) / (sample_rate * gain.log10())
}

/// The absorption over the grid of rule 11, on passes from 1.7 ms, below the
/// shortest any mode has (Plate's 7 ms at size 0, 1.75 ms, which a prime may
/// round down a little), to Cloud's longest: the gain is below 1 at every
/// frequency through the `f32` SVF, the 250 Hz decay is within 1% of `decay`, the 5 kHz decay within
/// 5% of its target where the cutoff is not held, and the cutoff is never
/// below 1 kHz.
#[test]
fn absorption_meets_its_targets_over_the_grid() {
    let frequencies: Vec<f64> = (0..=60).map(|i| 10.0 * 2f64.powf(f64::from(i) / 5.0)).collect();
    for sample_rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let absorber = Absorber::new(sample_rate);
        let lowest = (core::f64::consts::PI * LOWEST_CUTOFF_HZ / sample_rate).tan();
        for milliseconds in [1.7, 1.75, 2.0, 2.25, 3.0, 5.0, 20.0, 60.0, 120.0, 195.0] {
            let length = milliseconds * 1e-3 * sample_rate;
            for decay in [0.1, 0.3, 1.0, 2.8, 10.0, 60.0] {
                for damping in [0.0, 0.01, 0.1, 0.25, 0.5, 0.75, 1.0] {
                    let case = format!("{sample_rate} Hz, {milliseconds} ms, {decay} s, damping {damping}");
                    let absorption = absorber.absorption(length, decay, damping);
                    for &hz in frequencies.iter().filter(|&&hz| hz < sample_rate / 2.0) {
                        let magnitude = absorption
                            .integrator_gain
                            .map_or(1.0, |g| svf_response(g as f32, hz, sample_rate).0);
                        let gain = f64::from((absorption.gain * FRAC_1_SQRT_2) as f32) / FRAC_1_SQRT_2;
                        assert!(gain * magnitude < 1.0, "{case}: gain {} at {hz} Hz", gain * magnitude);
                    }
                    let low = decay_at(&absorption, length, 250.0, sample_rate);
                    assert!((low / decay - 1.0).abs() < 0.01, "{case}: 250 Hz decay {low}");
                    let Some(g) = absorption.integrator_gain else {
                        continue;
                    };
                    assert!(g >= lowest * (1.0 - 1e-12), "{case}: cutoff held below 1 kHz");
                    let held = g <= lowest * (1.0 + 1e-9);
                    if !held && g < MOST_INTEGRATOR_GAIN {
                        let target = decay * (1.0 - 0.9 * damping);
                        let high = decay_at(&absorption, length, DAMPING_HZ, sample_rate);
                        assert!(
                            (high / target - 1.0).abs() < 0.05,
                            "{case}: 5 kHz decay {high}, target {target}"
                        );
                    }
                }
            }
        }
    }
}

/// Damping 0 is the gain alone, and damping a hair above 0 is a low-pass so
/// close to a plain pass that the loop hardly changes: no step (rule 11).
#[test]
fn damping_leaving_0_is_continuous() {
    let absorber = Absorber::new(48_000.0);
    let off = absorber.absorption(4000.0, 2.8, 0.0);
    assert_eq!(off.integrator_gain, None);
    let on = absorber.absorption(4000.0, 2.8, 1e-9);
    let g = on.integrator_gain.expect("a low-pass above damping 0");
    assert!(g > 50.0, "the cutoff is near half the sample rate: {g}");
    assert!(
        (on.gain / off.gain - 1.0).abs() < 1e-4,
        "{} against {}",
        on.gain,
        off.gain
    );
    for hz in [100.0, 1000.0, 5000.0, 10_000.0, 20_000.0] {
        let (magnitude, _) = svf_response(g as f32, hz, 48_000.0);
        assert!((magnitude - 1.0).abs() < 1e-4, "{hz} Hz: {magnitude}");
    }
}

/// More damping never makes the 5 kHz decay longer.
#[test]
fn more_damping_darkens() {
    let absorber = Absorber::new(48_000.0);
    let mut last = f64::INFINITY;
    for step in 0..=10 {
        let damping = f64::from(step) / 10.0;
        let absorption = absorber.absorption(2400.0, 2.8, damping);
        let high = decay_at(&absorption, 2400.0, DAMPING_HZ, 48_000.0);
        assert!(high <= last * (1.0 + 1e-9), "damping {damping}: {high} after {last}");
        last = high;
    }
}
