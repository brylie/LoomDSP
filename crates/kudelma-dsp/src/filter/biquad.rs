//! A general biquad: two poles and two zeros set by five plain
//! coefficients, in transposed direct form II with `f64` state.
//!
//! `y[n] = b0 x[n] + b1 x[n-1] + b2 x[n-2] - a1 y[n-1] - a2 y[n-2]`, with
//! `a0 = 1`. The back terms are subtracted, so a recipe's `a1` and `a2` from
//! the Audio EQ Cookbook (R. Bristow-Johnson, W3C Note, 2021) go in as they
//! are, after dividing by its `a0`.
//!
//! Sources: J. O. Smith, *Introduction to Digital Filters with Audio
//! Applications*, 2007, "Transposed Direct-Forms" and "Stability
//! Revisited".
//!
//! ```
//! use kudelma_dsp::filter::biquad::{Biquad, Coefficients};
//!
//! // The defaults pass the input unchanged.
//! let coefficients = Coefficients::new([1.0, 0.0, 0.0], [0.0, 0.0]);
//! let mut filter = Biquad::new();
//! assert_eq!(filter.tick(0.25, coefficients), 0.25);
//! ```

use super::FLUSH;
use std::f64::consts::PI;

/// The largest radius a pole may have (rule 47). A pole at this radius
/// decays by `1 / e` in about 10,000 samples.
pub const POLE_LIMIT: f64 = 0.9999;

/// The largest either sum of the filter may hold (rule 47). Coefficients
/// that change every frame can grow the sums even when each set is stable
/// alone, so the sums are held here. With the coefficients held, a sum stays
/// under `(|b0| + |b1| + |b2|) / (1 - R)^2` times the input's peak: at most
/// 12 / 1e-8 times the guard's 1e15, about 1.2e24. So this limit never
/// touches a filter whose coefficients hold still, and it keeps the output
/// finite, even as an `f32`.
pub const STATE_LIMIT: f64 = 1e30;

/// The filter's coefficients for one sample, held stable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    held: bool,
}

impl Coefficients {
    /// The coefficients `[b0, b1, b2]` and `[a1, a2]`, with the poles held
    /// inside the unit circle by [`stable`]. A value that is not finite
    /// reads 0.
    #[inline]
    pub fn new(forward: [f32; 3], back: [f32; 2]) -> Self {
        let finite = |v: f32| if v.is_finite() { f64::from(v) } else { 0.0 };
        let (a1, a2, held) = stable(finite(back[0]), finite(back[1]));
        Self {
            b0: finite(forward[0]),
            b1: finite(forward[1]),
            b2: finite(forward[2]),
            a1,
            a2,
            held,
        }
    }

    /// Whether [`stable`] moved the back coefficients.
    #[inline]
    pub fn is_held(self) -> bool {
        self.held
    }

    /// The back coefficients `[a1, a2]` the filter uses, after the clamp.
    #[inline]
    pub fn back(self) -> [f64; 2] {
        [self.a1, self.a2]
    }

    /// The response `H(e^{jw})` at `at_hz`, as real and imaginary parts.
    fn response(self, at_hz: f64, sample_rate: f64) -> (f64, f64) {
        let w = 2.0 * PI * at_hz / sample_rate;
        // z^-1 = cos w - j sin w, z^-2 = cos 2w - j sin 2w.
        let (c1, s1) = (w.cos(), -w.sin());
        let (c2, s2) = ((2.0 * w).cos(), -(2.0 * w).sin());
        let (nr, ni) = (self.b0 + self.b1 * c1 + self.b2 * c2, self.b1 * s1 + self.b2 * s2);
        let (dr, di) = (1.0 + self.a1 * c1 + self.a2 * c2, self.a1 * s1 + self.a2 * s2);
        let d = dr * dr + di * di;
        ((nr * dr + ni * di) / d, (ni * dr - nr * di) / d)
    }

    /// The largest distance of a pole from the origin: `sqrt(a2)` for a
    /// complex pair, else the larger root of `z² + a1 z + a2`.
    #[inline]
    pub fn pole_radius(self) -> f64 {
        let disc = self.a1 * self.a1 - 4.0 * self.a2;
        if disc < 0.0 {
            self.a2.sqrt()
        } else {
            (self.a1.abs() + disc.sqrt()) / 2.0
        }
    }

    /// The rough shape of the response, read from its magnitude at 0,
    /// `f_s / 4`, and `f_s / 2` (rule 50). Those three points do not depend
    /// on the sample rate.
    #[inline]
    pub fn shape(self) -> Shape {
        let db = |fraction: f64| super::to_db(self.magnitude_at(fraction) as f32);
        let (low, middle, high) = (db(0.0), db(0.25), db(0.5));
        let (top, bottom) = (low.max(middle).max(high), low.min(middle).min(high));
        if top - bottom <= FLAT_DB {
            Shape::AllPass
        } else if middle - low.max(high) >= APART_DB {
            Shape::BandPass
        } else if low.min(high) - middle >= APART_DB {
            Shape::Notch
        } else if low - high >= APART_DB {
            Shape::LowPass
        } else if high - low >= APART_DB {
            Shape::HighPass
        } else {
            Shape::Other
        }
    }

    /// The magnitude at a fraction of the sample rate.
    fn magnitude_at(self, fraction: f64) -> f64 {
        let (re, im) = self.response(fraction, 1.0);
        re.hypot(im)
    }
}

/// How close in dB the three points of [`Coefficients::shape`] must be for a
/// flat response, and how far apart for a side to count as cut.
const FLAT_DB: f32 = 0.5;
const APART_DB: f32 = 6.0;

/// The rough shape of a biquad's response (rule 50).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Passes the lows and cuts the highs.
    LowPass,
    /// Passes the highs and cuts the lows.
    HighPass,
    /// Passes the middle and cuts both ends.
    BandPass,
    /// Cuts the middle and passes both ends.
    Notch,
    /// The same level at every point read.
    AllPass,
    /// None of the others, such as a shelf or a peak.
    Other,
}

impl Shape {
    /// The shape's words, as the spoken line says them.
    #[inline]
    pub fn words(self) -> &'static str {
        match self {
            Self::LowPass => "low-pass",
            Self::HighPass => "high-pass",
            Self::BandPass => "band-pass",
            Self::Notch => "notch",
            Self::AllPass => "all-pass",
            Self::Other => "other",
        }
    }
}

/// Back coefficients held so both poles lie within radius [`POLE_LIMIT`],
/// and whether they were moved (rule 47). The poles of `z² + a1 z + a2` are
/// inside the unit circle exactly when `|a2| < 1` and `|a1| < 1 + a2`, the
/// stability triangle, found from the two roots (Smith, "Stability
/// Revisited", states the criterion: every pole inside the circle). Writing `z = R w`
/// scales the triangle to radius `R`: `|a2| ≤ R²` and `|a1| ≤ R + a2 / R`.
/// `a2` is clamped first, then `a1`. A pair already within `R` is left
/// alone, however close to 1 a low cutoff puts it.
#[inline]
pub fn stable(a1: f64, a2: f64) -> (f64, f64, bool) {
    let held_a2 = a2.clamp(-POLE_LIMIT * POLE_LIMIT, POLE_LIMIT * POLE_LIMIT);
    let limit = POLE_LIMIT + held_a2 / POLE_LIMIT;
    let held_a1 = a1.clamp(-limit, limit);
    (held_a1, held_a2, held_a1 != a1 || held_a2 != a2)
}

/// The magnitude in dB of the filter `coefficients` at `at_hz`, for a
/// response curve. The coefficients do not follow the sample rate, so the
/// same five numbers draw a different curve at another rate (rule 48).
#[inline]
pub fn magnitude_db(coefficients: Coefficients, at_hz: f32, sample_rate: f32) -> f32 {
    let (re, im) = coefficients.response(f64::from(at_hz), f64::from(sample_rate));
    super::to_db(re.hypot(im) as f32)
}

/// The running state of one filter: the two sums of transposed direct form
/// II.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Biquad {
    s1: f64,
    s2: f64,
}

impl Biquad {
    /// Creates a filter with cleared state.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears the filter's memory.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Processes one sample. `input` must be finite.
    #[inline]
    pub fn tick(&mut self, input: f32, c: Coefficients) -> f32 {
        let x = f64::from(input);
        let y = c.b0 * x + self.s1;
        self.s1 = (c.b1 * x - c.a1 * y + self.s2).clamp(-STATE_LIMIT, STATE_LIMIT);
        self.s2 = (c.b2 * x - c.a2 * y).clamp(-STATE_LIMIT, STATE_LIMIT);
        self.flush();
        y as f32
    }

    /// Clears both sums together once both are below [`FLUSH`], so silence
    /// in settles to exact zeros out. Clearing one alone would leave the
    /// other to stall the decay.
    #[inline]
    fn flush(&mut self) {
        if self.s1.abs() < f64::from(FLUSH) && self.s2.abs() < f64::from(FLUSH) {
            self.s1 = 0.0;
            self.s2 = 0.0;
        }
    }
}

#[cfg(test)]
mod tests;
