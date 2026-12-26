//! State variable filter with trapezoidal integration.
//!
//! Each integrator uses the trapezoidal rule, so the loop between them has no
//! unit delay and is solved for its input each sample. The response is the
//! bilinear transform of the analogue filter, and the filter stays stable when
//! its cutoff moves at audio rate.
//!
//! Sources:
//!
//! - A. Simper, "Solving the continuous SVF equations using trapezoidal
//!   integration and equivalent currents", Cytomic, 2013: the steps of one
//!   sample, in the form with bounded terms, and the four outputs.
//! - V. Zavalishin, "The Art of VA Filter Design", revision 2.1.2, 2020,
//!   section 4.4: the same filter in another arrangement.
//!
//! ```
//! use kudelma_dsp::filter::svf::{Coefficients, Svf};
//!
//! let coefficients = Coefficients::new(1_000.0, 1.0, 48_000.0);
//! let mut filter = Svf::new();
//! let outputs = filter.tick(0.5, coefficients);
//! assert!(outputs.low.is_finite());
//! ```

use super::{prewarp, to_db, warped};

/// The filter's settings for one sample. Computing them costs a tangent, so a
/// caller with a fixed cutoff computes them once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    damping: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl Coefficients {
    /// Computes the settings for a cutoff and a damping.
    ///
    /// `cutoff_hz` must be above 0 and below half of `sample_rate`. `damping`
    /// must be above 0. It is `1 / Q`: 2 is a Q of 0.5, and small values ring.
    #[inline]
    pub fn new(cutoff_hz: f32, damping: f32, sample_rate: f32) -> Self {
        Self::from_gain(prewarp(cutoff_hz, sample_rate), damping)
    }

    /// Computes the settings from an integrator gain, as [`prewarp`] gives. A
    /// shelf needs this: it scales the gain after the warp, and scaling the
    /// cutoff first would warp to a different place.
    #[inline]
    pub fn from_gain(g: f32, damping: f32) -> Self {
        debug_assert!(damping > 0.0, "damping {damping}");
        let a1 = 1.0 / (1.0 + g * (g + damping));
        let a2 = g * a1;
        let a3 = g * a2;
        Self { damping, a1, a2, a3 }
    }
}

/// All four responses for one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outputs {
    /// Low-pass.
    pub low: f32,
    /// Band-pass, with a gain of `1 / damping` at the cutoff.
    pub band: f32,
    /// High-pass.
    pub high: f32,
    /// Notch: the low-pass plus the high-pass.
    pub notch: f32,
}

impl Coefficients {
    /// The damping, `1 / Q`, these settings were made with.
    #[inline]
    pub fn damping(self) -> f32 {
        self.damping
    }
}

impl Outputs {
    /// The second-order all-pass, for the `coefficients` that made these
    /// outputs: the notch minus `damping` times the band-pass, which is the
    /// input minus twice the damped band-pass. Its magnitude is 1 at every
    /// frequency, and its phase is `-2 atan2(k w, 1 - w²)` of the warped
    /// frequency `w`, so -180 degrees at the cutoff: the bilinear transform
    /// of `(s² - k s + 1) / (s² + k s + 1)`.
    #[inline]
    pub fn all_pass(self, coefficients: Coefficients) -> f32 {
        self.notch - coefficients.damping * self.band
    }
}

/// The running state of one filter.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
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

    /// Clears the state once both of its values are below
    /// [`super::FLUSH`], so a filter that is ringing down reaches exact
    /// zeros. Both at once: the two decay together, and clearing one alone
    /// would leave the other to fall far more slowly. A module calls it once
    /// per sample after [`Svf::tick`]; one that does not keeps its exact
    /// output bits.
    #[inline]
    pub fn flush(&mut self) {
        if self.ic1.abs() < super::FLUSH && self.ic2.abs() < super::FLUSH {
            *self = Self::default();
        }
    }

    /// Processes one sample. `input` must be finite: NaN or infinity would
    /// stay in the state until [`Svf::reset`].
    #[inline]
    pub fn tick(&mut self, input: f32, coefficients: Coefficients) -> Outputs {
        debug_assert!(input.is_finite(), "input {input}");
        let Coefficients { damping, a1, a2, a3 } = coefficients;
        let v3 = input - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;

        let high = input - damping * v1 - v2;
        Outputs {
            low: v2,
            band: v1,
            high,
            // The band-pass terms cancel and `input - damping * v1` is left.
            // One addition, always in step.
            notch: v2 + high,
        }
    }
}

/// The phase of [`Outputs::all_pass`] at `at_hz`, in radians: from 0 at DC
/// through -π at the cutoff to -2π at half the sample rate.
#[inline]
pub fn all_pass_phase(cutoff_hz: f32, damping: f32, at_hz: f32, sample_rate: f32) -> f32 {
    let w = warped(at_hz, prewarp(cutoff_hz, sample_rate), sample_rate);
    -2.0 * f32::atan2(damping * w, 1.0 - w * w)
}

/// One of the filter's four responses, for [`magnitude_db`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Response {
    /// [`Outputs::low`].
    Low,
    /// [`Outputs::band`].
    Band,
    /// [`Outputs::high`].
    High,
    /// [`Outputs::notch`].
    Notch,
}

/// The magnitude of one response at `at_hz`, in dB, for the cutoff and
/// damping [`Coefficients::new`] takes: the analogue prototype's
/// `1 / (s² + k s + 1)` times `1`, `s`, `s²`, or `s² + 1`, at the warped
/// frequency, which is exactly the digital filter's (see [`warped`]).
/// Source: V. Zavalishin, "The Art of VA Filter Design", revision 2.1.2, 2020,
/// sections 4.1 and 4.4.
#[inline]
pub fn magnitude_db(response: Response, cutoff_hz: f32, damping: f32, at_hz: f32, sample_rate: f32) -> f32 {
    let w = warped(at_hz, prewarp(cutoff_hz, sample_rate), sample_rate);
    let denominator = f32::hypot(1.0 - w * w, damping * w);
    let numerator = match response {
        Response::Low => 1.0,
        Response::Band => w,
        Response::High => w * w,
        Response::Notch => (1.0 - w * w).abs(),
    };
    to_db(numerator / denominator)
}

/// The magnitude of a sum of band-pass outputs at `at_hz`, in dB: each at
/// one of `gains`, the integrator gains [`prewarp`] gives for the bands'
/// cutoffs, all with one `damping` and each times that damping, so a band
/// alone peaks at 0 dB. Where bands overlap they add with their phases, so
/// their levels alone do not give the sum: between two equal bands one turns
/// ahead and the other behind, and they partly cancel.
///
/// Each band is `j k w / (1 - w² + j k w)` at its own warped frequency `w`,
/// exactly as [`magnitude_db`] takes it, and the parts are summed as complex
/// numbers. No band at all is silence. Source: V. Zavalishin, "The Art of VA
/// Filter Design", revision 2.1.2, 2020, section 4.4; the sum is first
/// principles, since a sum of linear filters is linear.
#[inline]
pub fn band_sum_db(gains: &[f32], damping: f32, at_hz: f32, sample_rate: f32) -> f32 {
    // The warp's tangent once for all bands: `w` is it over the band's gain.
    let at = warped(at_hz, 1.0, sample_rate);
    let (mut real, mut imaginary) = (0.0, 0.0);
    for &g in gains {
        let w = at / g;
        let (still, turned) = (1.0 - w * w, damping * w);
        let share = turned / (still * still + turned * turned);
        real += turned * share;
        imaginary += still * share;
    }
    to_db(f32::hypot(real, imaginary))
}

#[cfg(test)]
mod tests;
