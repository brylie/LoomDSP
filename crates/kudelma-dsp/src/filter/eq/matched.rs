//! The matched bell: a bell that keeps its analogue shape up to half the
//! sample rate, run on the same state variable filter as the other sections.
//!
//! A boost is Vicanek's matched bell. Its poles come from impulse invariance,
//! which does not cramp near half the sample rate, and its numerator is fitted
//! so the gain is 1 at DC and `G` at the centre, with its peak there. A cut is
//! the exact inverse of the boost of the same size: the analogue bell at `1 / G`
//! is the inverse of the bell at `G`, and the boost's zeros are minimum phase,
//! so the inverse is stable too.
//!
//! Any stable second-order filter runs on the trapezoidal state variable
//! filter. Its outputs have the numerators `(1 - z⁻¹)²` (high), `1 - z⁻²`
//! (band) and `(1 + z⁻¹)²` (low), which span every second-order numerator. Its
//! denominator with integrator gain `g` and damping `k` is
//! `(1 + g k + g²) + 2 (g² - 1) z⁻¹ + (1 - g k + g²) z⁻²`, so a stable pair of
//! poles `1 + a1 z⁻¹ + a2 z⁻²` gives
//! `g = sqrt((1 + a1 + a2) / (1 - a1 + a2))` and
//! `k = 2 (1 - a2) / ((1 - a1 + a2) g)`, and the stability triangle is
//! exactly `g > 0` and `k > 0`. That positive `g` and `k` is the condition
//! under which the filter stays stable while its settings move on every
//! sample (Werner and McClellan). Their proof is written for another
//! arrangement of the filter's state, so for this code it is strong evidence,
//! and the tests sweep every setting at audio rate.
//!
//! Everything is worked out in `f64`: the fit divides by `sin⁴(ω0 / 2)`, which
//! is about 3e-12 for a bell at 40 Hz at 96 kHz.
//!
//! Sources: M. Vicanek, "Matched Second Order Digital Filters", 2016, eqs. 11,
//! 12, 25 to 29, and 42 to 45. K. J. Werner and R. McClellan, "Time-Varying
//! Filter Stability and State Matrix Products", Proc. DAFx20in22, 2022,
//! section 6.3. A.
//! Simper, "Solving the continuous SVF equations using trapezoidal integration
//! and equivalent currents", Cytomic, 2013. The mapping onto the filter is our
//! own derivation, checked by the tests.

use std::f64::consts::TAU;

/// A second-order filter, `(b0 + b1 z⁻¹ + b2 z⁻²) / (1 + a1 z⁻¹ + a2 z⁻²)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Biquad {
    /// The numerator, `b0`, `b1`, `b2`.
    zeros: [f64; 3],
    /// The denominator after its leading 1, `a1`, `a2`.
    poles: [f64; 2],
}

/// The state variable filter's settings and the output mix that run a
/// [`Biquad`]: `y = dry·x + band·v1 + low·v2`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Mixed {
    /// The integrator gain.
    pub(super) g: f64,
    /// The damping.
    pub(super) k: f64,
    /// How much of the input passes as it is.
    pub(super) dry: f64,
    /// How much of the band-pass output is added.
    pub(super) band: f64,
    /// How much of the low-pass output is added.
    pub(super) low: f64,
}

/// The squared magnitudes of a filter's two polynomials as functions of
/// `φ1 = sin²(ω / 2)`: `|P|² = p0 φ0 + p1 φ1 + p2 φ2`, with `φ0 = 1 - φ1` and
/// `φ2 = 4 φ0 φ1` (Vicanek, eqs. 25 to 27). This form stays exact at low
/// frequencies, where adding up the polynomial on the unit circle cancels.
#[inline]
fn squared([c0, c1, c2]: [f64; 3]) -> [f64; 3] {
    [(c0 + c1 + c2).powi(2), (c0 - c1 + c2).powi(2), -4.0 * c0 * c2]
}

/// `|P|²` at `φ1` for the terms that [`squared`] gives.
#[inline]
fn at([p0, p1, p2]: [f64; 3], phi_1: f64) -> f64 {
    let phi_0 = 1.0 - phi_1;
    p0 * phi_0 + p1 * phi_1 + p2 * 4.0 * phi_0 * phi_1
}

/// Vicanek's matched bell for a boost of `gain_db` at or above 0. `None` where
/// the fit has no real, finite solution, which no setting from 1 Hz to 0.49
/// of the rate, 8 to 192 kHz, ±48 dB and Q 0.1 to 10 reaches; the caller
/// then falls back to the bilinear bell.
#[inline]
fn boost(hz: f64, gain_db: f64, q: f64, rate: f64) -> Option<Biquad> {
    let big_g = 10f64.powf(gain_db / 20.0);
    let w0 = TAU * hz / rate;
    // The analogue bell's poles have a Q of q·√G (eqs. 11 and 12).
    let zeta = 1.0 / (2.0 * big_g.sqrt() * q);
    let decay = (-zeta * w0).exp();
    let a1 = if zeta <= 1.0 {
        -2.0 * decay * ((1.0 - zeta * zeta).sqrt() * w0).cos()
    } else {
        // Two real poles, e^(-(ζ - s)ω0) and e^(-(ζ + s)ω0) with s = √(ζ² - 1),
        // summed rather than as decay · cosh, which is 0 · ∞ at a tiny Q. The
        // slow pole's ζ - s is written 1 / (ζ + s), so it keeps its digits.
        let s = (zeta * zeta - 1.0).sqrt();
        -((-w0 / (zeta + s)).exp() + (-(zeta + s) * w0).exp())
    };
    let a2 = decay * decay;
    let [pole_0, pole_1, pole_2] = squared([1.0, a1, a2]);
    let phi_1 = (w0 / 2.0).sin().powi(2);
    let phi_0 = 1.0 - phi_1;
    // Eqs. 43 to 45: 1 at DC, G at the centre, and a peak there.
    let gain_2 = big_g * big_g;
    let zero_0 = pole_0;
    let r1 = at([pole_0, pole_1, pole_2], phi_1) * gain_2;
    let r2 = (-pole_0 + pole_1 + 4.0 * (phi_0 - phi_1) * pole_2) * gain_2;
    let zero_2 = (r1 - r2 * phi_1 - zero_0) / (4.0 * phi_1 * phi_1);
    let zero_1 = r2 + zero_0 + 4.0 * (phi_1 - phi_0) * zero_2;
    if zero_1 < 0.0 {
        return None;
    }
    // Eq. 29: the minimum-phase numerator.
    let w = 0.5 * (zero_0.sqrt() + zero_1.sqrt());
    let inner = w * w + zero_2;
    if inner < 0.0 {
        return None;
    }
    let b0 = 0.5 * (w + inner.sqrt());
    let b1 = 0.5 * (zero_0.sqrt() - zero_1.sqrt());
    let b2 = -zero_2 / (4.0 * b0);
    if ![b0, b1, b2, a1, a2].iter().all(|c| c.is_finite()) {
        return None;
    }
    Some(Biquad {
        zeros: [b0, b1, b2],
        poles: [a1, a2],
    })
}

/// The bell for any gain: a boost as it is, and a cut as the exact inverse of
/// the boost of the same size.
#[inline]
pub(super) fn bell(hz: f32, gain_db: f32, q: f32, rate: f32) -> Option<Biquad> {
    let raised = boost(f64::from(hz), f64::from(gain_db.abs()), f64::from(q), f64::from(rate))?;
    if gain_db >= 0.0 {
        return Some(raised);
    }
    let [b0, b1, b2] = raised.zeros;
    let [a1, a2] = raised.poles;
    Some(Biquad {
        zeros: [1.0 / b0, a1 / b0, a2 / b0],
        poles: [b1 / b0, b2 / b0],
    })
}

/// The settings and mix that run `biquad` on the state variable filter: `g`
/// and `k` from the poles, then the mix from the numerator at DC, at half the
/// rate, and in its odd part. The high-pass output is `x - k·band - low`, which
/// turns the three outputs into the form the sections use.
#[inline]
pub(super) fn to_svf(biquad: Biquad) -> Mixed {
    let [b0, b1, b2] = biquad.zeros;
    let [a1, a2] = biquad.poles;
    let low_sum = 1.0 + a1 + a2;
    let high_sum = 1.0 - a1 + a2;
    let g = (low_sum / high_sum).sqrt();
    let k = 2.0 * (1.0 - a2) / (high_sum * g);
    let c_low = (b0 + b1 + b2) / low_sum;
    let c_high = (b0 - b1 + b2) / high_sum;
    let c_band = 2.0 * (b0 - b2) / (g * high_sum);
    Mixed {
        g,
        k,
        dry: c_high,
        band: c_band - c_high * k,
        low: c_low - c_high,
    }
}

/// The gain of `biquad` at `at_hz`, in dB.
#[inline]
pub(super) fn gain_db(biquad: Biquad, at_hz: f32, rate: f32) -> f32 {
    let [a1, a2] = biquad.poles;
    let phi_1 = (TAU * f64::from(at_hz) / f64::from(rate) / 2.0).sin().powi(2);
    let ratio = at(squared(biquad.zeros), phi_1) / at(squared([1.0, a1, a2]), phi_1);
    (10.0 * ratio.max(1e-12).log10()) as f32
}

#[cfg(test)]
mod tests;
