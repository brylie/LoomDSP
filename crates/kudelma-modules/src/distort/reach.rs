//! How far a sound reaches along a distortion's curve now, for the white
//! part of its face (module-faces.md, The signal form): the input's peak,
//! which jumps up at once and falls slowly enough to see.

use kudelma_core::{DisplayFormat, DisplayKind, DisplayRange, DisplaySpec};

/// The display value's name.
pub(super) const REACH: &str = "reach";

/// How long the peak takes to fall to 37% of itself, in seconds.
const FALL_SECONDS: f32 = 0.3;

/// Under this the peak is 0, so a fall ends and never reaches numbers too
/// small to be fast.
const SILENT: f32 = 1e-5;

/// The display value both modules publish.
pub(super) const DISPLAY: DisplaySpec = DisplaySpec {
    name: REACH,
    label: "Reach",
    description: "How far from 0 the signal reaches along the curve now.",
    kind: DisplayKind::Level,
    range: DisplayRange {
        min: 0.0,
        max: 1.0,
        unit: "",
        format: DisplayFormat::Number { decimals: 2 },
    },
    text: None,
};

/// The running peak.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Reach {
    peak: f32,
    fall: f32,
}

impl Reach {
    /// A peak at 0.
    pub(super) fn new(sample_rate: f32) -> Self {
        Self {
            peak: 0.0,
            fall: (-1.0 / (FALL_SECONDS * sample_rate)).exp(),
        }
    }

    /// One frame of the signal that enters the curve, before Drive.
    #[inline]
    pub(super) fn tick(&mut self, input: f32) {
        let fallen = self.peak * self.fall;
        let fallen = if fallen < SILENT { 0.0 } else { fallen };
        // `max` passes over an input that is not a number.
        self.peak = fallen.max(input.abs());
    }

    /// The peak now, held to the face's axis.
    #[inline]
    pub(super) fn value(&self) -> f32 {
        self.peak.min(1.0)
    }

    /// Back to 0.
    pub(super) fn reset(&mut self) {
        self.peak = 0.0;
    }
}

#[cfg(test)]
mod tests;
