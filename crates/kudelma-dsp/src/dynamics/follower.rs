//! An envelope follower: a level detector whose output is the level itself,
//! as a linear amplitude, for use as a control signal
//! (docs/design/modulation-sources.md, Envelope follower; explainer
//! docs/learn/dynamics-detection.md, Following a level).
//!
//! The detected value is smoothed with two shares: the attack's while the
//! detected value is above the output, the release's while it is below. The
//! shares are [`pole`](super::pole), so a time means what it means on
//! [`Dynamics`](super::Dynamics): a step covers 63% of its height in one time
//! constant. Built from first principles; Giannoulis, Massberg, and Reiss
//! (JAES 60(6), 2012) discuss the same branching smoother as background.
//!
//! ```
//! use kudelma_dsp::dynamics::Detection;
//! use kudelma_dsp::dynamics::follower::{Coefficients, Follower};
//!
//! let coefficients = Coefficients::new(0.01, 0.15, 48_000.0);
//! let mut follower = Follower::new();
//! let mut level = 0.0;
//! for _ in 0..48_000 {
//!     level = follower.tick(0.5, Detection::Peak, coefficients);
//! }
//! assert!((level - 0.5).abs() < 1e-4);
//! ```

use super::Detection;

/// The smoothed value that reads as silence. A falling value would otherwise
/// become a denormal.
const FLOOR: f64 = 1e-30;

/// The attack and release shares, worked out once from the times.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    attack: f64,
    release: f64,
}

impl Coefficients {
    /// The shares for an attack and a release time in seconds. A time that
    /// is not above 0 gives a share of 0, so the output jumps to the
    /// detected value.
    #[inline]
    pub fn new(attack_seconds: f32, release_seconds: f32, sample_rate: f32) -> Self {
        Self {
            attack: share(attack_seconds, sample_rate),
            release: share(release_seconds, sample_rate),
        }
    }
}

/// The share for one time, or 0 for a time that is not above 0 or not finite.
/// It is [`pole`](super::pole)'s `exp(−1 / (time × rate))`, worked out in `f64`, so a very
/// long time still moves: in `f32` the share for 1000 s rounds to 1.
#[inline]
fn share(seconds: f32, sample_rate: f32) -> f64 {
    if seconds > 0.0 && seconds.is_finite() {
        (-1.0 / (f64::from(seconds) * f64::from(sample_rate))).exp()
    } else {
        0.0
    }
}

/// The running state of one follower.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Follower {
    /// The smoothed value: the level in Peak, the power in RMS. An `f64`, so
    /// a slow release does not stall when its step rounds away.
    smoothed: f64,
}

impl Follower {
    /// A follower at silence.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Back to silence.
    #[inline]
    pub fn reset(&mut self) {
        self.smoothed = 0.0;
    }

    /// The level now, as a linear amplitude.
    #[inline]
    pub fn level(&self, detection: Detection) -> f32 {
        match detection {
            Detection::Peak => self.smoothed as f32,
            Detection::Rms => self.smoothed.sqrt() as f32,
        }
    }

    /// Keeps the level when the detection changes from `from` to `to`. The
    /// state means the level in Peak and the power in RMS, so it is squared
    /// going to RMS and rooted going to Peak. Without this a steady level of
    /// 0.25 would jump to 0.5 on a switch to RMS.
    #[inline]
    pub fn switch_detection(&mut self, from: Detection, to: Detection) {
        self.smoothed = match (from, to) {
            (Detection::Peak, Detection::Rms) => self.smoothed * self.smoothed,
            (Detection::Rms, Detection::Peak) => self.smoothed.sqrt(),
            _ => self.smoothed,
        };
        if self.smoothed < FLOOR {
            self.smoothed = 0.0;
        }
    }

    /// Takes one sample and returns the level. Peak smooths `|x|`; RMS
    /// smooths `x²` and returns its square root. A sample that is not finite
    /// reads as 0.
    #[inline]
    pub fn tick(&mut self, x: f32, detection: Detection, coefficients: Coefficients) -> f32 {
        let x = if x.is_finite() { f64::from(x).abs() } else { 0.0 };
        let detected = match detection {
            Detection::Peak => x,
            Detection::Rms => x * x,
        };
        let share = if detected > self.smoothed {
            coefficients.attack
        } else {
            coefficients.release
        };
        self.smoothed = detected + share * (self.smoothed - detected);
        if self.smoothed < FLOOR || !self.smoothed.is_finite() {
            self.smoothed = 0.0;
        }
        self.level(detection)
    }
}

#[cfg(test)]
mod tests;
