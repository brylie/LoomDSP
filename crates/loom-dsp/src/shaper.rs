//! Waveshapers with less aliasing.
//!
//! A curve applied to each sample makes harmonics above half the sample rate,
//! and they fold back as tones that are not in the music. [`Tanh`] applies
//! `tanh` to a straight line between each sample and the one before, and takes
//! that line's average: the first-order antiderivative method. It needs only
//! the antiderivative of the curve, and adds half a sample of delay.
//!
//! Source: J. D. Parker, V. Zavalishin, and E. Le Bivic, "Reducing the
//! Aliasing of Nonlinear Waveshaping Using Continuous-Time Convolution",
//! DAFx-16, 2016. Equation 9 is the method, section 2.3 the case where two
//! samples are nearly equal (equation 10), section 4 the half-sample delay,
//! and section 5.1 `tanh`, whose antiderivative is `ln cosh` (equation 20).
//!
//! ```
//! use loom_dsp::shaper::Tanh;
//!
//! let mut shaper = Tanh::new();
//! // A held value comes out as its tanh.
//! shaper.tick(0.5);
//! assert!((shaper.tick(0.5) - 0.5_f32.tanh()).abs() < 1e-6);
//! ```

use core::f64::consts::LN_2;

/// Below this difference between two samples, [`Tanh`] uses the curve at
/// their midpoint, which differs from the method by the square of the
/// difference (equation 10).
const NEAR: f64 = 1e-5;

/// `ln cosh(x)`, with 0 at 0, written so it does not overflow for a large
/// `x`: `|x| + ln(1 + e^(-2|x|)) - ln 2`.
#[inline]
fn ln_cosh(x: f64) -> f64 {
    let size = x.abs();
    size + (-2.0 * size).exp().ln_1p() - LN_2
}

/// `tanh` with less aliasing: the average of `tanh` over the straight line
/// from the last input to this one. At low levels it is a half-sample delay,
/// `(x[n] + x[n-1]) / 2`. Inputs must be finite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tanh {
    /// The last input.
    last: f64,
    /// `ln cosh` of the last input.
    last_integral: f64,
}

impl Default for Tanh {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl Tanh {
    /// A shaper whose last input was 0.
    #[inline]
    pub fn new() -> Self {
        Self {
            last: 0.0,
            last_integral: 0.0,
        }
    }

    /// Clears the memory, as if the last input was 0.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Shapes one sample.
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        debug_assert!(x.is_finite(), "input {x}");
        let x = f64::from(x);
        let integral = ln_cosh(x);
        let step = x - self.last;
        let y = if step.abs() < NEAR {
            (0.5 * (x + self.last)).tanh()
        } else {
            (integral - self.last_integral) / step
        };
        self.last = x;
        self.last_integral = integral;
        y as f32
    }
}

#[cfg(test)]
mod tests;
