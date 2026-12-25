//! Research for #560: Vicanek's matched bell against the bilinear bell the EQ
//! ran before it. Findings: `docs/research/2026-12-12-spike-recovery-and-bell.md`.
//! The EQ now runs the matched bell from `kudelma_dsp::filter::eq`, whose own
//! tests check its accuracy, stability, and curve. This file keeps a copy of
//! the design whose steps can be rounded, to reproduce the snapshot's tables.
//!
//! The matched design takes its poles from impulse invariance and fits its
//! numerator so that the gain is 1 at DC and `G` at the centre, with a peak
//! there (M. Vicanek, "Matched Second Order Digital Filters", 2016, eqs. 11,
//! 12, 25 to 27, 29, and 42 to 45). A trapezoidal state variable filter has
//! outputs whose numerators are `(1 - z⁻¹)²`, `1 - z⁻²` and `(1 + z⁻¹)²`, which
//! span every second-order numerator, and the bilinear map takes any stable
//! pair of poles to a positive `g` and damping `k`. So the same filter runs the
//! matched bell, with other `g`, `k`, and output mix (our own derivation,
//! checked here by measurement).
//!
//! The ignored tests print the tables of the snapshot:
//! `cargo test --release -p kudelma-modules --test integration matched_bell -- --ignored --nocapture --test-threads 1`.

use kudelma_dsp::filter::eq::{Coefficients, Shape};
use kudelma_dsp::filter::svf::{self, Svf};
use std::f64::consts::{PI, TAU};

/// The Multimode Filter settings and output mix that run one bell: `y = dry·x + band·v1 +
/// low·v2`, in the form the EQ's `Section` uses.
#[derive(Debug, Clone, Copy)]
struct Mixed {
    filter: svf::Coefficients,
    dry: f32,
    band: f32,
    low: f32,
}

/// The bilinear bell the EQ ran before the matched one: centre prewarped, damping
/// `1 / (q a)`, and `band = (a² - 1)·damping`.
fn bilinear(hz: f64, gain_db: f64, q: f64, rate: f64) -> Mixed {
    let a = 10f64.powf(gain_db / 40.0);
    let k = 1.0 / (q * a);
    let g = (PI * hz / rate).tan();
    Mixed {
        filter: svf::Coefficients::from_gain(g as f32, k as f32),
        dry: 1.0,
        band: ((a * a - 1.0) * k) as f32,
        low: 0.0,
    }
}

/// A second-order filter, `(b0 + b1 z⁻¹ + b2 z⁻²) / (1 + a1 z⁻¹ + a2 z⁻²)`.
type Biquad = ([f64; 3], [f64; 2]);

/// Vicanek's matched bell, with each named step rounded by `round`. Some sums
/// of products inside a step still run in `f64`, so rounding with [`single`]
/// is mixed precision, not a pure `f32` design. `None` where the fit has no real solution.
fn matched_biquad(hz: f64, gain_db: f64, q: f64, rate: f64, round: &impl Fn(f64) -> f64) -> Option<Biquad> {
    let r = round;
    let big_g = r(10f64.powf(gain_db / 20.0));
    let w0 = r(TAU * hz / rate);
    // The pole pair of the analogue bell, whose Q is q·√G (eqs. 11 and 12).
    let zeta = r(1.0 / (2.0 * r(big_g.sqrt()) * q));
    let decay = r((-zeta * w0).exp());
    let a1 = if zeta <= 1.0 {
        r(-2.0 * decay * r(r(r(1.0 - zeta * zeta).sqrt() * w0).cos()))
    } else {
        r(-2.0 * decay * r(r(r(zeta * zeta - 1.0).sqrt() * w0).cosh()))
    };
    let a2 = r(decay * decay);
    // Eqs. 26 and 27.
    let pole_0 = r(r(1.0 + a1 + a2).powi(2));
    let pole_1 = r(r(1.0 - a1 + a2).powi(2));
    let pole_2 = r(-4.0 * a2);
    let phi_1 = r(r((w0 / 2.0).sin()).powi(2));
    let phi_0 = r(1.0 - phi_1);
    let phi_2 = r(4.0 * phi_0 * phi_1);
    let gain_2 = r(big_g * big_g);
    // Eqs. 43 to 45: unity at DC, G at the centre, and a peak there.
    let zero_0 = pole_0;
    let r1 = r(r(pole_0 * phi_0 + pole_1 * phi_1 + pole_2 * phi_2) * gain_2);
    let r2 = r(r(-pole_0 + pole_1 + r(4.0 * r(phi_0 - phi_1) * pole_2)) * gain_2);
    let zero_2 = r(r(r1 - r2 * phi_1 - zero_0) / r(4.0 * phi_1 * phi_1));
    let zero_1 = r(r2 + zero_0 + r(4.0 * r(phi_1 - phi_0) * zero_2));
    if zero_1 < 0.0 {
        return None;
    }
    // Eq. 29: the minimum-phase numerator.
    let w = r(0.5 * r(r(zero_0.sqrt()) + r(zero_1.sqrt())));
    let inner = r(w * w + zero_2);
    if inner < 0.0 {
        return None;
    }
    let b0 = r(0.5 * r(w + r(inner.sqrt())));
    let b1 = r(0.5 * r(r(zero_0.sqrt()) - r(zero_1.sqrt())));
    let b2 = r(-zero_2 / r(4.0 * b0));
    Some(([b0, b1, b2], [a1, a2]))
}

/// The Multimode Filter settings and mix that run `biquad`, with every step rounded by
/// `round`: `g` and `k` from the poles, then the mix from the numerator at DC,
/// at half the rate, and in its odd part. `HP = x - k·BP - LP` turns the three
/// outputs into the form `Section` uses.
fn to_svf(([b0, b1, b2], [a1, a2]): Biquad, round: &impl Fn(f64) -> f64) -> Mixed {
    let r = round;
    let low_sum = r(1.0 + a1 + a2);
    let high_sum = r(1.0 - a1 + a2);
    let g = r(r(low_sum / high_sum).sqrt());
    let k = r(r(2.0 * r(1.0 - a2)) / r(high_sum * g));
    let c_low = r(r(b0 + b1 + b2) / low_sum);
    let c_high = r(r(b0 - b1 + b2) / high_sum);
    let c_band = r(r(2.0 * r(b0 - b2)) / r(g * high_sum));
    Mixed {
        filter: svf::Coefficients::from_gain(g as f32, k as f32),
        dry: c_high as f32,
        band: r(c_band - c_high * k) as f32,
        low: r(c_low - c_high) as f32,
    }
}

/// The matched bell on the Multimode Filter.
fn matched(hz: f64, gain_db: f64, q: f64, rate: f64, round: impl Fn(f64) -> f64) -> Option<Mixed> {
    matched_biquad(hz, gain_db, q, rate, &round).map(|biquad| to_svf(biquad, &round))
}

/// A cut as the exact inverse of the matched boost of the same size: the
/// analogue bell at `1 / G` is the inverse of the bell at `G`, and the boost's
/// zeros are minimum phase (Vicanek, eq. 28), so its inverse is stable.
fn matched_inverse(hz: f64, gain_db: f64, q: f64, rate: f64) -> Option<Mixed> {
    let identity = |x: f64| x;
    let ([b0, b1, b2], [a1, a2]) = matched_biquad(hz, gain_db.abs(), q, rate, &identity)?;
    let inverse = ([1.0 / b0, a1 / b0, a2 / b0], [b1 / b0, b2 / b0]);
    Some(to_svf(inverse, &identity))
}

/// Rounds to `f32`. Each named step of the design is rounded, but some sums
/// of products inside one step run in `f64` first, so this is mixed precision:
/// it shows how far `f32` rounding of the steps moves the result, not the
/// exact error of a pure `f32` implementation.
fn single(x: f64) -> f64 {
    f64::from(x as f32)
}

/// The analogue bell's gain in dB at `at`.
fn analogue_db(hz: f64, gain_db: f64, q: f64, at: f64) -> f64 {
    let a = 10f64.powf(gain_db / 40.0);
    let w = at / hz;
    let (real, num, den) = (1.0 - w * w, w * a / q, w / (a * q));
    20.0 * (f64::hypot(real, num) / f64::hypot(real, den)).log10()
}

/// The measured gain in dB of one bell at `at`, on the real Multimode Filter in `f32`. The
/// output is fitted by least squares to a sine and a cosine at `at`, so a
/// window that holds no whole number of cycles reads no extra gain.
fn measured_db(mixed: Mixed, at: f64, rate: f64) -> f64 {
    let mut filter = Svf::new();
    let step = TAU * at / rate;
    let (settle, length) = (20_000, 40_000);
    let (mut ss, mut cc, mut sc, mut ys, mut yc) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..settle + length {
        let phase = step * i as f64;
        let x = (0.1 * phase.sin()) as f32;
        let o = filter.tick(x, mixed.filter);
        let y = f64::from(mixed.dry * x + mixed.band * o.band + mixed.low * o.low);
        if i >= settle {
            let (sin, cos) = phase.sin_cos();
            ss += sin * sin;
            cc += cos * cos;
            sc += sin * cos;
            ys += y * sin;
            yc += y * cos;
        }
    }
    // The normal equations of y ≈ a·sin + b·cos.
    let det = ss * cc - sc * sc;
    let a = (ys * cc - yc * sc) / det;
    let b = (yc * ss - ys * sc) / det;
    20.0 * (f64::hypot(a, b) / 0.1).log10()
}

/// The largest error against the analogue bell from 20 Hz to 20 kHz (below
/// 0.49 of the rate), measured every third of an octave and at 20 kHz.
fn worst_error(mixed: Mixed, hz: f64, gain_db: f64, q: f64, rate: f64) -> f64 {
    (0..=30)
        .map(|i| 20.0 * 2f64.powf(f64::from(i) / 3.0))
        .chain([20_000.0])
        .filter(|at| *at <= 20_000.0 && *at < 0.49 * rate)
        .map(|at| (measured_db(mixed, at, rate) - analogue_db(hz, gain_db, q, at)).abs())
        .fold(0.0, f64::max)
}

/// Prints the accuracy table: the worst error against the analogue bell, for
/// the bilinear bell, the bilinear bell at twice the rate, and the matched bell worked out in
/// `f64` and with its steps rounded to `f32` (see [`single`]), all run on the
/// real `f32` Multimode Filter.
#[test]
#[ignore = "measurement for the research snapshot"]
fn print_accuracy_table() {
    println!(
        "| Bell | Rate | Bilinear | Bilinear at 2× | Matched, `f64` | Matched, steps in `f32` | Cut as inverse boost |"
    );
    println!("|---|---|---|---|---|---|---|");
    let cases = [
        (16_000.0, 12.0, 1.0, 44_100.0),
        (16_000.0, 12.0, 1.0, 48_000.0),
        (16_000.0, 12.0, 1.0, 96_000.0),
        (8_000.0, 12.0, 1.0, 48_000.0),
        (8_000.0, -12.0, 1.0, 48_000.0),
        (16_000.0, -12.0, 1.0, 44_100.0),
        (16_000.0, -24.0, 1.0, 44_100.0),
        (16_000.0, -24.0, 0.3, 44_100.0),
        (16_000.0, 24.0, 10.0, 44_100.0),
        (16_000.0, 12.0, 0.1, 44_100.0),
        (1_000.0, 12.0, 1.0, 48_000.0),
        (40.0, 12.0, 1.0, 96_000.0),
        (40.0, -24.0, 10.0, 192_000.0),
    ];
    for (hz, gain_db, q, rate) in cases {
        let show = |m: Option<Mixed>, rate: f64| {
            m.map_or("no solution".to_string(), |m| {
                format!("{:.2} dB", worst_error(m, hz, gain_db, q, rate))
            })
        };
        println!(
            "| {hz} Hz, {gain_db:+} dB, Q {q} | {} kHz | {} | {} | {} | {} | {} |",
            rate / 1000.0,
            show(Some(bilinear(hz, gain_db, q, rate)), rate),
            show(Some(bilinear(hz, gain_db, q, 2.0 * rate)), 2.0 * rate),
            show(matched(hz, gain_db, q, rate, |x| x), rate),
            show(matched(hz, gain_db, q, rate, single), rate),
            if gain_db < 0.0 {
                show(matched_inverse(hz, gain_db, q, rate), rate)
            } else {
                "".to_string()
            },
        );
    }
}

/// Prints how long one set of coefficients takes to work out, the bilinear
/// bell's, the matched bell's, and the shipped bell's, as a ratio. Only the ratio means anything.
#[test]
#[ignore = "timing for the research snapshot; run in release"]
fn print_coefficient_cost() {
    use std::hint::black_box;
    use std::time::Instant;
    let n = 2_000_000;
    let time = |f: &dyn Fn(f64) -> f32| {
        let start = Instant::now();
        let mut sum = 0.0f32;
        for i in 0..n {
            sum += f(black_box(1_000.0 + f64::from(i % 1000)));
        }
        black_box(sum);
        start.elapsed().as_secs_f64() / f64::from(n) * 1e9
    };
    let today = time(&|hz| {
        // As the bilinear bell's coefficients: a tangent and powers.
        let m = bilinear(hz, 6.0, 1.0, 48_000.0);
        black_box(m);
        0.0
    });
    let shipped = time(&|hz| {
        let shape = Shape::Bell {
            hz: hz as f32,
            gain_db: 6.0,
            q: 1.0,
        };
        black_box(Coefficients::new(shape, 48_000.0));
        0.0
    });
    // The whole result goes through `black_box`, so no field's work is dropped.
    let matched_f64 = time(&|hz| black_box(matched(hz, 6.0, 1.0, 48_000.0, |x| x)).map_or(0.0, |m| m.dry));
    println!(
        "Bilinear: {today:.1} ns. Matched, f64: {matched_f64:.1} ns. Shipped: {shipped:.1} ns. Ratio {:.1}.",
        matched_f64 / today
    );
}
