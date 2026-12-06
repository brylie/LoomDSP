//! Tone: one knob that darkens a signal below its middle and thins it above
//! (`docs/design/delay-effect.md`, rule 18, and `docs/design/shapers.md`,
//! rule 6).
//!
//! Below 0 it is a low-pass that moves from 20 kHz down to 1 kHz, and above 0
//! a high-pass that moves from 20 Hz up to 1 kHz, each 12 dB per octave at
//! Q 0.707, even in octaves. At 0 it is exactly the input, and the filter
//! blends in over the first 5% of the knob, so a knob near 0 never steps. It
//! never boosts treble: a positive Tone thins the bass. Built from first
//! principles on the state variable filter.
//!
//! ```
//! use loom_dsp::filter::tone::{Tone, ToneCoefficients};
//!
//! let flat = ToneCoefficients::new(0.0, 48_000.0);
//! let mut tone = Tone::new();
//! assert_eq!(tone.tick(0.25, flat), 0.25);
//! ```

use super::svf::{self, Svf};

/// The low-pass at -1 and 0, and the high-pass at 0 and 1, in Hz.
const TOP_HZ: f32 = 20_000.0;
/// The high-pass at 0.
const BOTTOM_HZ: f32 = 20.0;
/// The filter blends in fully from this size of Tone.
const BLEND: f32 = 0.05;
/// Q 0.707.
const DAMPING: f32 = core::f32::consts::SQRT_2;
/// The corner is held below this part of the sample rate.
const MOST_OF_RATE: f32 = 0.45;

/// Tone's settings for one value. Computing them costs two powers and a
/// tangent, so a caller computes them only when Tone moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToneCoefficients {
    /// The Tone value, from -1 to 1.
    tone: f32,
    /// The filter's settings.
    filter: svf::Coefficients,
}

impl ToneCoefficients {
    /// The settings for `tone`, from -1 to 1, at `sample_rate`.
    #[inline]
    pub fn new(tone: f32, sample_rate: f32) -> Self {
        let hz = if tone < 0.0 {
            TOP_HZ * 0.05_f32.powf(-tone)
        } else {
            BOTTOM_HZ * 50.0_f32.powf(tone)
        };
        Self {
            tone,
            filter: svf::Coefficients::new(hz.min(MOST_OF_RATE * sample_rate), DAMPING, sample_rate),
        }
    }
}

/// The running state of one Tone.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tone {
    filter: Svf,
}

impl Tone {
    /// A Tone at rest.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns to rest.
    #[inline]
    pub fn reset(&mut self) {
        self.filter.reset();
    }

    /// Filters one sample. The filter runs at every setting, so a Tone that
    /// moves away from 0 finds it settled.
    #[inline]
    pub fn tick(&mut self, input: f32, coefficients: ToneCoefficients) -> f32 {
        let filtered = self.filter.tick(input, coefficients.filter);
        let toned = if coefficients.tone < 0.0 {
            filtered.low
        } else {
            filtered.high
        };
        let blend = (coefficients.tone.abs() / BLEND).min(1.0);
        input + blend * (toned - input)
    }
}

#[cfg(test)]
mod tests;
