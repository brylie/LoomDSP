//! A phaser's chain: first-order all-pass sections in series at one break
//! frequency, with feedback from the last section to the first through one
//! sample of delay.
//!
//! Each section passes every frequency at unit gain and turns the phase by
//! `-2 atan(w)` of the warped frequency `w` ([`one_pole::all_pass_phase`]).
//! `N` sections turn it `N` times as far. Added to the dry signal in equal
//! parts, every frequency where the chain's phase is an odd multiple of
//! half a cycle cancels, so `N` sections make `N / 2` notches
//! ([`notch_hz`]). This is first principles from the section's phase
//! formula, and the tests check it (`docs/design/dsp-algorithms.md`,
//! Algorithms and sources). The section itself is [`OnePole`]'s all-pass.
//!
//! ```
//! use kudelma_dsp::filter::one_pole::Coefficients;
//! use kudelma_dsp::filter::phaser::Phaser;
//!
//! let mut phaser = Phaser::new();
//! let coefficients = Coefficients::new(800.0, 48_000.0);
//! let wet = phaser.tick(0.5, coefficients, 4, 0.5);
//! assert!(wet.is_finite());
//! ```

use super::one_pole::{self, Coefficients, OnePole};
use super::{flushed, prewarp};

/// The most sections a chain holds.
pub const MOST_STAGES: usize = 12;

/// The most feedback [`Phaser::tick`] takes, either sign. Each section has
/// unit gain, so the loop's gain is `|feedback|` at every frequency, and any
/// value below 1 is stable. The loop's peak gain is `1 / (1 - |feedback|)`.
pub const MOST_FEEDBACK: f32 = 0.9;

/// A chain of up to [`MOST_STAGES`] first-order all-pass sections and its
/// feedback memory.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Phaser {
    stages: [OnePole; MOST_STAGES],
    /// The chain's output on the last sample: the feedback's one-sample
    /// delay.
    last: f32,
    /// How many sections the last sample ran, so a lowered count can clear
    /// the sections it leaves.
    active: usize,
}

impl Phaser {
    /// A chain at rest.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears every section and the feedback memory.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// One sample through the first `stages` sections, all at
    /// `coefficients`: the wet signal, before any mix with the dry.
    /// `input` must be finite, `stages` at most [`MOST_STAGES`] (more are
    /// taken as that many), and `feedback` within ±[`MOST_FEEDBACK`]. When
    /// `stages` is lower than on the last sample, the sections it leaves are
    /// set at rest, so raising it again starts them quiet instead of
    /// replaying old state as a burst. Each state below
    /// [`super::FLUSH`] is set to 0, so a chain ringing down reaches exact
    /// zeros.
    #[inline]
    pub fn tick(&mut self, input: f32, coefficients: Coefficients, stages: usize, feedback: f32) -> f32 {
        debug_assert!(input.is_finite(), "input {input}");
        debug_assert!(feedback.abs() <= MOST_FEEDBACK, "feedback {feedback}");
        let count = stages.min(MOST_STAGES);
        if count < self.active {
            self.stages[count..self.active].fill(OnePole::default());
        }
        self.active = count;
        let mut y = input + feedback * self.last;
        for stage in &mut self.stages[..count] {
            y = stage.tick(y, coefficients).all_pass();
            stage.flush();
        }
        self.last = flushed(y);
        y
    }
}

/// The phase of `stages` sections at `cutoff_hz`, measured at `at_hz`, in
/// radians: `stages` times one section's phase, from 0 at DC to
/// `-stages × π` at half the sample rate. With no feedback.
#[inline]
pub fn phase(cutoff_hz: f32, stages: usize, at_hz: f32, sample_rate: f32) -> f32 {
    stages as f32 * one_pole::all_pass_phase(cutoff_hz, at_hz, sample_rate)
}

/// The frequency of notch `k`, from 0 at the lowest, of `stages` sections at
/// `cutoff_hz` mixed in equal parts with the dry signal, with no feedback.
/// The chain's phase is `-(2k + 1) π` there, so one section's is
/// `-(2k + 1) π / stages`: `w = tan((2k + 1) π / (2 stages))` on the warped
/// axis, mapped back through the bilinear transform. `k` runs from 0 to
/// `stages / 2 - 1`; past that there is no notch below half the sample
/// rate, and the result is `None`.
#[inline]
pub fn notch_hz(k: usize, cutoff_hz: f32, stages: usize, sample_rate: f32) -> Option<f32> {
    if stages == 0 || 2 * k + 1 >= stages {
        return None;
    }
    let angle = (2 * k + 1) as f64 * core::f64::consts::PI / (2 * stages) as f64;
    let w = angle.tan() * f64::from(prewarp(cutoff_hz, sample_rate));
    Some((f64::from(sample_rate) / core::f64::consts::PI * w.atan()) as f32)
}

#[cfg(test)]
mod tests;
