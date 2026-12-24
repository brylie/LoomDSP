//! Waveshapers with less aliasing (`docs/design/shapers.md`, rules 7 to 10;
//! explainer `docs/learn/distortion-and-aliasing.md`).
//!
//! A curve applied to each sample makes harmonics above half the sample rate,
//! and they fold back as tones that are not in the music. A [`Waveshaper`]
//! applies its [`Curve`] to a straight line between each sample and the one
//! before, and takes that line's average: the first-order antiderivative
//! method. It needs only the curve's antiderivative, and adds half a sample of
//! delay.
//!
//! Each curve has slope 1 at 0, except Harmonic, so a quiet signal passes at
//! its own level, and each has `f(0) = 0`, so silence stays silence.
//!
//! Sources: J. D. Parker, V. Zavalishin, and E. Le Bivic, "Reducing the
//! Aliasing of Nonlinear Waveshaping Using Continuous-Time Convolution",
//! DAFx-16, 2016. Equation 9 is the method, section 2.3 the case where two
//! samples are nearly equal (equation 10), section 4 the half-sample delay,
//! and section 5.1 `tanh`, whose antiderivative is `ln cosh` (equation 20).
//! The other curves' antiderivatives, Fold's periodic one, and the Chebyshev
//! integral are from first principles (`docs/design/shapers.md`, rules 9 and
//! 10).
//!
//! ```
//! use kudelma_dsp::shaper::{Curve, Waveshaper};
//!
//! let mut shaper = Waveshaper::new(Curve::Saturate);
//! // A held value comes out as its tanh.
//! shaper.tick(0.5);
//! assert!((shaper.tick(0.5) - 0.5_f64.tanh()).abs() < 1e-12);
//! ```

pub mod match_table;

use core::f64::consts::LN_2;

/// Below this difference between two inputs, the method uses the curve at
/// their midpoint, which differs from the method by the square of the
/// difference (equation 10).
pub const NEAR: f64 = 1e-5;

/// The order of a Harmonic curve: the Chebyshev polynomial's degree, from
/// [`Self::LOWEST`] to [`Self::HIGHEST`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order(u8);

impl Order {
    /// The lowest order, the second harmonic.
    pub const LOWEST: u32 = 2;
    /// The highest order. A higher one puts the harmonic above half the
    /// sample rate for ordinary notes (rule 10).
    pub const HIGHEST: u32 = 8;

    /// The order `n`, held to [`Self::LOWEST`] to [`Self::HIGHEST`].
    #[inline]
    pub const fn new(n: u32) -> Self {
        let n = if n < Self::LOWEST {
            Self::LOWEST
        } else if n > Self::HIGHEST {
            Self::HIGHEST
        } else {
            n
        };
        Self(n as u8)
    }

    /// The degree `n`.
    #[inline]
    pub const fn n(self) -> u32 {
        self.0 as u32
    }
}

/// A curve and its antiderivative, in the order the Shaper lists them
/// (`docs/design/shapers.md`, Curves). Saved choices are numbers, so a new
/// curve goes last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    /// `tanh(x)`: smooth, with odd harmonics that fall away fast.
    Saturate,
    /// `x - (4/27) x³` up to ±1.5, and ±1 beyond: a rounded top.
    SoftClip,
    /// `x` up to ±1, and ±1 beyond: a flat top.
    HardClip,
    /// `x` reflected at ±1, again and again (rule 9).
    Fold,
    /// The absolute value of the Hard clip: an octave up on a sine.
    Rectify,
    /// The positive half of the Hard clip.
    HalfRectify,
    /// `T_n(c(x)) - T_n(0)`, the Chebyshev polynomial of the Hard clip
    /// (rule 10): a full-scale sine becomes its `n`th harmonic.
    Harmonic(Order),
}

impl Curve {
    /// The number of curves the Shaper lists, counting Harmonic once.
    pub const COUNT: u32 = 7;

    /// The curve for the Shaper's `curve` choice, with `harmonic` used only by
    /// Harmonic. A choice past the end is the last curve.
    #[inline]
    pub const fn from_choice(choice: u32, harmonic: u32) -> Self {
        match choice {
            0 => Self::Saturate,
            1 => Self::SoftClip,
            2 => Self::HardClip,
            3 => Self::Fold,
            4 => Self::Rectify,
            5 => Self::HalfRectify,
            _ => Self::Harmonic(Order::new(harmonic)),
        }
    }

    /// The curve `f` at `x`.
    #[inline]
    pub fn f(self, x: f64) -> f64 {
        match self {
            Self::Saturate => x.tanh(),
            Self::SoftClip => {
                let c = x.clamp(-1.5, 1.5);
                c - SOFT * c * c * c
            }
            Self::HardClip => x.clamp(-1.0, 1.0),
            Self::Fold => {
                let v = (x + 1.0).rem_euclid(4.0);
                if v < 2.0 { v - 1.0 } else { 3.0 - v }
            }
            Self::Rectify => x.clamp(-1.0, 1.0).abs(),
            Self::HalfRectify => x.clamp(0.0, 1.0),
            Self::Harmonic(order) => {
                let n = order.n();
                chebyshev(n, x.clamp(-1.0, 1.0)).1 - chebyshev_at_zero(n)
            }
        }
    }

    /// The antiderivative `F` at `x`, with `F' = f` and `F(0) = 0`. It stays
    /// finite for any finite `x`, and Fold's does not grow with `x` (rule 9).
    #[inline]
    pub fn antiderivative(self, x: f64) -> f64 {
        match self {
            Self::Saturate => ln_cosh(x),
            Self::SoftClip => {
                if x.abs() <= 1.5 {
                    let x2 = x * x;
                    0.5 * x2 - x2 * x2 / 27.0
                } else {
                    x.abs() - 0.5625
                }
            }
            Self::HardClip => {
                if x.abs() <= 1.0 {
                    0.5 * x * x
                } else {
                    x.abs() - 0.5
                }
            }
            Self::Fold => {
                // G(v) of rule 9, plus 0.5, its value at x = 0 (v = 1).
                let v = (x + 1.0).rem_euclid(4.0);
                let g = if v < 2.0 {
                    0.5 * v * v - v
                } else {
                    3.0 * (v - 2.0) - 0.5 * (v * v - 4.0)
                };
                g + 0.5
            }
            Self::Rectify => {
                let c = x.clamp(-1.0, 1.0);
                0.5 * c * c.abs() + c.abs() * (x - c)
            }
            Self::HalfRectify => {
                let d = x.clamp(0.0, 1.0);
                0.5 * d * d + (x - 1.0).max(0.0)
            }
            Self::Harmonic(order) => {
                // Within the clip: ∫T_n - T_n(0) x, from 0 (rule 10), with
                // ∫T_n = (T_(n+1) / (n + 1) - T_(n-1) / (n - 1)) / 2.
                let n = order.n();
                let at_zero = chebyshev_at_zero(n);
                let integral = |below: f64, above: f64| 0.5 * (above / f64::from(n + 1) - below / f64::from(n - 1));
                let c = x.clamp(-1.0, 1.0);
                let (below, _, above) = chebyshev(n, c);
                let inside =
                    integral(below, above) - integral(chebyshev_at_zero(n - 1), chebyshev_at_zero(n + 1)) - at_zero * c;
                // Beyond the clip, f is the constant T_n(±1) - T_n(0), so F
                // is F(±1) plus that slope times (x ∓ 1).
                let edge = if n % 2 == 0 || x >= 0.0 { 1.0 } else { -1.0 };
                inside + (edge - at_zero) * (x - c)
            }
        }
    }

    /// The least and the most `f` reaches, for any input. The method's result
    /// is held to it (rule 7).
    #[inline]
    pub fn range(self) -> (f64, f64) {
        match self {
            Self::Rectify | Self::HalfRectify => (0.0, 1.0),
            // T_n spans -1 to 1, less T_n(0), which is 1, -1, or 0.
            Self::Harmonic(order) => match order.n() % 4 {
                0 => (-2.0, 0.0),
                2 => (0.0, 2.0),
                _ => (-1.0, 1.0),
            },
            _ => (-1.0, 1.0),
        }
    }

    /// Where `f` has a kink, at most 8 of them, for tests and for callers
    /// that must keep away from a corner. Fold has one at every odd whole
    /// number: this lists those from -7 to 7.
    #[inline]
    pub fn corners(self) -> &'static [f64] {
        match self {
            Self::Saturate => &[],
            Self::SoftClip => &[-1.5, 1.5],
            Self::HardClip | Self::Harmonic(_) => &[-1.0, 1.0],
            Self::Fold => &[-7.0, -5.0, -3.0, -1.0, 1.0, 3.0, 5.0, 7.0],
            Self::Rectify => &[-1.0, 0.0, 1.0],
            Self::HalfRectify => &[0.0, 1.0],
        }
    }
}

/// The soft clip's cubic term, 4/27, so that the curve reaches 1 with slope 0
/// at 1.5.
const SOFT: f64 = 4.0 / 27.0;

/// `ln cosh(x)`, with 0 at 0, written so it does not overflow for a large
/// `x`: `|x| + ln(1 + e^(-2|x|)) - ln 2`.
#[inline]
fn ln_cosh(x: f64) -> f64 {
    let size = x.abs();
    size + (-2.0 * size).exp().ln_1p() - LN_2
}

/// `T_(n-1)(x)`, `T_n(x)`, and `T_(n+1)(x)`, by the recurrence
/// `T_(k+1) = 2x T_k - T_(k-1)` from `T_0 = 1` and `T_1 = x`. `n` is at
/// least 1.
#[inline]
fn chebyshev(n: u32, x: f64) -> (f64, f64, f64) {
    let (mut below, mut at) = (1.0, x);
    for _ in 1..n {
        let next = 2.0 * x * at - below;
        below = at;
        at = next;
    }
    (below, at, 2.0 * x * at - below)
}

/// `T_n(0)`: 0 for an odd `n`, and 1 or -1 for an even one.
#[inline]
fn chebyshev_at_zero(n: u32) -> f64 {
    match n % 4 {
        0 => 1.0,
        2 => -1.0,
        _ => 0.0,
    }
}

/// A curve run by the first-order antiderivative method (rule 7): the average
/// of the curve over the straight line from the last input to this one. At
/// low levels it is a half-sample delay, `(x[n] + x[n-1]) / 2`. It runs in
/// `f64`. Inputs must be finite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Waveshaper {
    /// The curve.
    curve: Curve,
    /// The last input.
    last: f64,
    /// `F` of the last input.
    last_integral: f64,
    /// False until the memory holds an input: the first input then fills it.
    started: bool,
}

impl Waveshaper {
    /// A shaper with an empty memory: the first input fills it, so the first
    /// output is `f` of that input.
    #[inline]
    pub fn new(curve: Curve) -> Self {
        Self {
            curve,
            last: 0.0,
            last_integral: 0.0,
            started: false,
        }
    }

    /// Empties the memory, as [`Self::new`] does, and keeps the curve.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new(self.curve);
    }

    /// Starts the memory from `x`, as if `x` was the last input: the Delay's
    /// Tape stage starts from 0. `x` must be finite.
    #[inline]
    pub fn reset_to(&mut self, x: f32) {
        let x = f64::from(x);
        self.last = x;
        self.last_integral = self.curve.antiderivative(x);
        self.started = true;
    }

    /// The curve.
    #[inline]
    pub fn curve(&self) -> Curve {
        self.curve
    }

    /// Changes the curve, keeping the last input and computing its `F` again
    /// with the new curve (rule 11). A cached `F` from the old curve, divided
    /// by a small step, would make a spike.
    #[inline]
    pub fn set_curve(&mut self, curve: Curve) {
        self.curve = curve;
        if self.started {
            self.last_integral = curve.antiderivative(self.last);
        }
    }

    /// Shapes one sample, in `f64`. The caller forms the curve's input in
    /// `f32`, such as `u = g × in + bias`, and it is widened only here, so two
    /// different inputs are at least one `f32` step apart. The result is held
    /// to the curve's range.
    #[inline]
    pub fn tick(&mut self, x: f32) -> f64 {
        debug_assert!(x.is_finite(), "input {x}");
        let x = f64::from(x);
        let integral = self.curve.antiderivative(x);
        if !self.started {
            self.last = x;
            self.last_integral = integral;
            self.started = true;
        }
        let step = x - self.last;
        let y = if step.abs() < NEAR {
            self.curve.f(0.5 * (x + self.last))
        } else {
            (integral - self.last_integral) / step
        };
        self.last = x;
        self.last_integral = integral;
        // In exact maths the quotient is the mean of f over the step, so it
        // lies in the curve's range. Rounding can carry it a little past.
        // Two different f32 inputs are at least one f32 step apart at any
        // size, so the f64 quotient passes a bound by at most about 2^-29
        // times the curve's slope, below the f32 rounding step: for a caller
        // that rounds to f32, as the Delay does, the clamp never changes an
        // output. It makes the range hold by construction.
        let (lo, hi) = self.curve.range();
        y.clamp(lo, hi)
    }
}

#[cfg(test)]
mod tests;
