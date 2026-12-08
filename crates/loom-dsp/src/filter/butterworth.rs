//! A Butterworth filter of order 1 to 8: low-pass, high-pass, or all-pass,
//! as a chain of state variable sections and one first-order section, all at
//! one pre-warped cutoff. Spec: `docs/design/filters.md`, rules 11 and 12.
//!
//! The analogue Butterworth of order `N` has its poles on the unit circle at
//! the angles `θ_k = (2k + 1) π / (2N)` from the imaginary axis. Each pair
//! gives the section `s² + 2 sin θ_k s + 1`, and an odd order adds the real
//! pole `s + 1`. Under the bilinear transform with the cutoff pre-warped, the
//! digital chain has the analogue magnitude `1 / sqrt(1 + w^2N)` at the warped
//! frequency `w`, so it is 3 dB down at the cutoff for every order.
//!
//! Sources: J. O. Smith III, *Introduction to Digital Filters with Audio
//! Applications*, 2007, "Butterworth Lowpass Design" and "Butterworth Lowpass
//! Poles and Zeros". The sections are [`super::svf`] and [`super::one_pole`].
//!
//! ```
//! use loom_dsp::filter::butterworth::{Butterworth, Coefficients, Response};
//!
//! let coefficients = Coefficients::new(Response::Low, 4, 1_000.0, 48_000.0);
//! let mut filter = Butterworth::new();
//! let y = filter.tick(0.5, coefficients);
//! assert!(y.is_finite());
//! ```

use super::{one_pole, prewarp, svf, to_db, warped};

/// The highest order: four second-order sections.
pub const MAX_ORDER: u8 = 8;

/// Which response the chain gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Response {
    /// Passes what is below the cutoff.
    Low,
    /// Passes what is above the cutoff.
    High,
    /// Passes everything at the same level, with the phase turned by 90
    /// degrees per order at the cutoff.
    All,
}

/// The chain's settings for one sample. Computing them costs one tangent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    response: Response,
    order: u8,
    first: one_pole::Coefficients,
    sections: [svf::Coefficients; 4],
}

/// The damping, `1 / Q`, of second-order section `k` of an order-`order`
/// Butterworth: `2 sin θ_k`.
#[inline]
fn damping(order: u8, k: u8) -> f32 {
    let theta = f64::from(2 * k + 1) * core::f64::consts::PI / (2.0 * f64::from(order));
    (2.0 * theta.sin()) as f32
}

impl Coefficients {
    /// The settings for `response` at `order`, 1 to [`MAX_ORDER`], and
    /// `cutoff_hz`, which must be above 0 and below half of `sample_rate`.
    #[inline]
    pub fn new(response: Response, order: u8, cutoff_hz: f32, sample_rate: f32) -> Self {
        debug_assert!((1..=MAX_ORDER).contains(&order), "order {order}");
        let g = prewarp(cutoff_hz, sample_rate);
        // Highest damping first, so the section with a peak comes last
        // (rule 11). `k` counts down from the pole nearest the real axis.
        let pairs = order / 2;
        let sections = core::array::from_fn(|i| {
            let i = i as u8;
            let k = if i < pairs { pairs - 1 - i } else { 0 };
            svf::Coefficients::from_gain(g, damping(order, k))
        });
        Self {
            response,
            order,
            first: one_pole::Coefficients::from_gain(g),
            sections,
        }
    }

    /// The order, 1 to [`MAX_ORDER`].
    #[inline]
    pub fn order(self) -> u8 {
        self.order
    }

    /// The response.
    #[inline]
    pub fn response(self) -> Response {
        self.response
    }
}

/// The running state of one chain.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Butterworth {
    first: one_pole::OnePole,
    sections: [svf::Svf; 4],
}

impl Butterworth {
    /// Creates a chain with cleared state.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears the chain's memory.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Processes one sample. `input` must be finite: NaN or infinity would
    /// stay in the state until [`Butterworth::reset`].
    #[inline]
    pub fn tick(&mut self, input: f32, coefficients: Coefficients) -> f32 {
        debug_assert!(input.is_finite(), "input {input}");
        let Coefficients {
            response,
            order,
            first,
            sections,
        } = coefficients;
        let mut x = input;
        if order % 2 == 1 {
            let o = self.first.tick(x, first);
            x = match response {
                Response::Low => o.low,
                Response::High => o.high,
                Response::All => o.all_pass(),
            };
        }
        for (section, c) in self.sections.iter_mut().zip(sections).take(usize::from(order / 2)) {
            let o = section.tick(x, c);
            x = match response {
                Response::Low => o.low,
                Response::High => o.high,
                Response::All => o.all_pass(c),
            };
        }
        x
    }
}

/// The chain's magnitude at `at_hz`, in dB: the analogue Butterworth's
/// `1 / sqrt(1 + w^2N)` for the low-pass and `w^N / sqrt(1 + w^2N)` for the
/// high-pass, at the warped frequency `w`, which is exactly the digital
/// chain's. The all-pass is 0 dB everywhere.
#[inline]
pub fn magnitude_db(response: Response, order: u8, cutoff_hz: f32, at_hz: f32, sample_rate: f32) -> f32 {
    let w = f64::from(warped(at_hz, prewarp(cutoff_hz, sample_rate), sample_rate));
    let power = w.powi(2 * i32::from(order));
    let magnitude = match response {
        Response::Low => 1.0 / (1.0 + power).sqrt(),
        Response::High => (power / (1.0 + power)).sqrt(),
        Response::All => 1.0,
    };
    to_db(magnitude as f32)
}

/// The all-pass chain's phase at `at_hz`, in radians, unwrapped: the sum of
/// its sections' phases, from 0 at DC through `-N π / 2` at the cutoff to
/// `-N π` at half the sample rate.
#[inline]
pub fn all_pass_phase(order: u8, cutoff_hz: f32, at_hz: f32, sample_rate: f32) -> f32 {
    let mut phase = 0.0;
    if order % 2 == 1 {
        phase += one_pole::all_pass_phase(cutoff_hz, at_hz, sample_rate);
    }
    for k in 0..order / 2 {
        phase += svf::all_pass_phase(cutoff_hz, damping(order, k), at_hz, sample_rate);
    }
    phase
}

#[cfg(test)]
mod tests;
