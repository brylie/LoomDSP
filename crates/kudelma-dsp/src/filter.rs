//! Filters. Each cutoff uses [`prewarp`], so it lands in the right place at any
//! sample rate.
//!
//! ```
//! use kudelma_dsp::filter::prewarp;
//!
//! // A quarter of the sample rate warps to exactly 1.
//! assert!((prewarp(12_000.0, 48_000.0) - 1.0).abs() < 1e-6);
//! ```

pub mod biquad;
pub mod butterworth;
pub mod comb;
pub mod crossover;
pub mod dc_blocker;
pub mod eq;
pub mod hilbert;
pub mod ladder;
pub mod one_pole;
pub mod phaser;
pub mod svf;
pub mod tone;

use std::f32::consts::PI;

/// The integrator gain for a cutoff under the bilinear transform. Warping the
/// cutoff with `tan` puts it exactly where it should be at any sample rate.
///
/// `cutoff_hz` must be above 0 and below half of `sample_rate`.
#[inline]
pub fn prewarp(cutoff_hz: f32, sample_rate: f32) -> f32 {
    debug_assert!(
        cutoff_hz > 0.0 && cutoff_hz < sample_rate / 2.0,
        "cutoff {cutoff_hz} Hz at {sample_rate} Hz"
    );
    (PI * cutoff_hz / sample_rate).tan()
}

/// Where `at_hz` lands on an analogue prototype's normalised frequency axis,
/// for a filter whose integrator gain is `g` ([`prewarp`]). The digital
/// filter's magnitude at `at_hz` is the prototype's at this value, exactly,
/// because the bilinear transform maps one axis onto the other. Frequencies
/// at or above half of `sample_rate` are taken just below it, where the warp
/// has its pole. Source: V. Zavalishin, "The Art of VA Filter Design",
/// revision 2.1.2, 2020, sections 3.7 and 3.8.
#[inline]
pub fn warped(at_hz: f32, g: f32, sample_rate: f32) -> f32 {
    let at = at_hz.clamp(f32::MIN_POSITIVE, sample_rate * 0.499);
    (PI * at / sample_rate).tan() / g
}

/// A magnitude as decibels, with silence taken as -240 dB, so a response
/// with a zero (a notch at its centre) gives a number, not minus infinity.
#[inline]
pub fn to_db(magnitude: f32) -> f32 {
    20.0 * magnitude.max(1e-12).log10()
}

/// The dampings, `1 / Q`, of the `S` second-order sections of a Butterworth
/// low-pass or high-pass of order `2S`, from the highest Q to the lowest. Two
/// sections in series at one cutoff with these dampings are a 4th-order
/// Butterworth, four an 8th-order one, and so on: flat in the pass band and
/// 3 dB down at the cutoff.
///
/// The poles of an order-N Butterworth sit on the unit circle at angles
/// `θ_k = (2k + 1) π / (2N)` from the imaginary axis (J. O. Smith III,
/// *Introduction to Digital Filters with Audio Applications*, "Butterworth
/// Lowpass Poles and Zeros"). The pair `-sin θ ± j cos θ` gives the section
/// `s² + 2 sin θ s + 1`, so its damping is `2 sin θ`.
///
/// ```
/// use kudelma_dsp::filter::butterworth_dampings;
///
/// // A 4th-order Butterworth: Q 1.3066, then Q 0.5412.
/// let [first, second] = butterworth_dampings::<2>();
/// assert!((1.0 / first - 1.306_563).abs() < 1e-5);
/// assert!((1.0 / second - 0.541_196).abs() < 1e-5);
/// ```
#[inline]
pub fn butterworth_dampings<const S: usize>() -> [f32; S] {
    let order = (2 * S) as f64;
    core::array::from_fn(|k| {
        let theta = (2 * k + 1) as f64 * core::f64::consts::PI / (2.0 * order);
        (2.0 * theta.sin()) as f32
    })
}

/// A filter state smaller than this is set to 0 by the sections' `flush`, so
/// a filter reaches exact silence and never runs on subnormal numbers
/// (filters.md, rule 6).
pub const FLUSH: f32 = 1e-20;

/// `x`, or 0 when it is smaller than [`FLUSH`].
#[inline]
pub fn flushed(x: f32) -> f32 {
    if x.abs() < FLUSH { 0.0 } else { x }
}

#[cfg(test)]
mod tests;
