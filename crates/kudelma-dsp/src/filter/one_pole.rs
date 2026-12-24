//! First-order filter with trapezoidal integration.
//!
//! Source: V. Zavalishin, "The Art of VA Filter Design", revision 2.1.2, 2020,
//! sections 3.8 to 3.10.
//!
//! ```
//! use kudelma_dsp::filter::one_pole::{Coefficients, OnePole};
//!
//! let coefficients = Coefficients::new(1_000.0, 48_000.0);
//! let mut filter = OnePole::new();
//! let outputs = filter.tick(0.5, coefficients);
//! assert_eq!(outputs.low + outputs.high, 0.5);
//! ```

use super::{prewarp, to_db, warped};

/// The filter's setting for one sample. Computing it costs a tangent, so a
/// caller with a fixed cutoff computes it once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    g: f32,
}

impl Coefficients {
    /// Computes the setting for a cutoff, which must be above 0 and below half
    /// of `sample_rate`.
    #[inline]
    pub fn new(cutoff_hz: f32, sample_rate: f32) -> Self {
        Self {
            g: prewarp(cutoff_hz, sample_rate),
        }
    }

    /// The setting from an integrator gain, as [`prewarp`] gives, so a chain
    /// of sections at one cutoff pays for one tangent.
    #[inline]
    pub fn from_gain(g: f32) -> Self {
        Self { g }
    }
}

/// Both responses for one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outputs {
    /// Low-pass.
    pub low: f32,
    /// High-pass: the input minus the low-pass.
    pub high: f32,
}

impl Outputs {
    /// The first-order all-pass: the low-pass minus the high-pass. Its
    /// magnitude is 1 at every frequency, and its phase is `-2 atan(w)` of
    /// the warped frequency `w`, so -90 degrees at the cutoff: the bilinear
    /// transform of `(1 - s) / (1 + s)`.
    #[inline]
    pub fn all_pass(self) -> f32 {
        self.low - self.high
    }
}

/// The running state of one filter.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OnePole {
    state: f32,
}

impl OnePole {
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

    /// Sets the state to 0 when it is below [`super::FLUSH`], so a filter
    /// that is ringing down reaches exact zeros. A module calls it once per
    /// sample after [`OnePole::tick`]; one that does not keeps its exact
    /// output bits.
    #[inline]
    pub fn flush(&mut self) {
        self.state = super::flushed(self.state);
    }

    /// Processes one sample. `input` must be finite: NaN or infinity would
    /// stay in the state until [`OnePole::reset`].
    #[inline]
    pub fn tick(&mut self, input: f32, coefficients: Coefficients) -> Outputs {
        debug_assert!(input.is_finite(), "input {input}");
        // Not `g / (1 + g)` stored ahead: this order of operations is part of
        // the output's exact bits.
        let Coefficients { g } = coefficients;
        let v = (input - self.state) * g / (1.0 + g);
        let low = v + self.state;
        self.state = low + v;
        Outputs { low, high: input - low }
    }
}

/// The phase of [`Outputs::all_pass`] at `at_hz`, in radians: `-2 atan(w)`
/// of the warped frequency, from 0 at DC to -π at half the sample rate.
#[inline]
pub fn all_pass_phase(cutoff_hz: f32, at_hz: f32, sample_rate: f32) -> f32 {
    -2.0 * warped(at_hz, prewarp(cutoff_hz, sample_rate), sample_rate).atan()
}

/// One of the filter's two responses, for [`magnitude_db`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Response {
    /// [`Outputs::low`].
    Low,
    /// [`Outputs::high`].
    High,
}

/// The magnitude of one response at `at_hz`, in dB: the analogue
/// prototype's `1 / (s + 1)` or `s / (s + 1)` at the warped frequency, which
/// is exactly the digital filter's (see [`warped`]). Source: V. Zavalishin,
/// "The Art of VA Filter Design", revision 2.1.2, 2020, sections 2.3 and 2.8.
#[inline]
pub fn magnitude_db(response: Response, cutoff_hz: f32, at_hz: f32, sample_rate: f32) -> f32 {
    let w = warped(at_hz, prewarp(cutoff_hz, sample_rate), sample_rate);
    let numerator = match response {
        Response::Low => 1.0,
        Response::High => w,
    };
    to_db(numerator / f32::hypot(1.0, w))
}

#[cfg(test)]
mod tests;
