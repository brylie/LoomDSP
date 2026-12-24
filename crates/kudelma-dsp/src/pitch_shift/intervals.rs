//! Three pitch shifters, one for each interval, and the low-passes that come
//! before the two that shift up, so no shift folds what it reads.
//!
//! Spec: `docs/design/delay-effect.md`, rules 23 to 25, and
//! `docs/design/reverb.md`, rule 18. The shifters are [`PitchShifter`]s;
//! the low-passes are 8th-order Butterworths, four SVF sections each, from
//! the pole angles `(2k + 1) π / 16` ([`butterworth_dampings`]).
//!
//! ```
//! use kudelma_dsp::pitch_shift::Intervals;
//!
//! let mut intervals = Intervals::new(48_000.0);
//! // Every shifter has the same window, so one mean serves all three.
//! assert_eq!(intervals.mean(), 1441.0);
//! let [up, fifth, down] = intervals.tick(0.5);
//! assert!(up.is_finite() && fifth.is_finite() && down.is_finite());
//! ```

use super::PitchShifter;
use crate::filter::butterworth_dampings;
use crate::filter::svf::{Coefficients, Svf};

/// The ratios, in order: an octave up, a fifth up, and an octave down.
pub const RATIOS: [f64; 3] = [2.0, 1.5, 0.5];

/// The low-passes' cutoffs before the octave up and the fifth up, as shares
/// of the sample rate: `0.45 f_s / ratio`. The octave down has none.
pub const LOW_PASS_SHARES: [f32; 2] = [0.225, 0.3];

/// Every shifter's window, in seconds. At 48 kHz the window is 2878 samples.
pub const WINDOW_SECONDS: f32 = 0.060;

/// The SVF sections in each low-pass: four make an 8th-order Butterworth.
const SECTIONS: usize = 4;

/// The three shifted copies of one signal, each shifter with a buffer of its
/// own, so all three can run at once and stay warm: a caller that switches
/// between intervals finds each shifter already holding a full window of
/// its source.
///
/// Memory is allocated in [`new`](Self::new) only. Use
/// [`copy_from`](Self::copy_from) on the audio thread: `clone` allocates.
#[derive(Debug, Clone, PartialEq)]
pub struct Intervals {
    /// The low-passes before the octave up and the fifth up.
    sections: [[Svf; SECTIONS]; 2],
    coefficients: [[Coefficients; SECTIONS]; 2],
    /// The octave up, the fifth up, and the octave down.
    shifters: [PitchShifter; 3],
}

impl Intervals {
    /// The low-passes and shifters at `sample_rate`, cleared. The cutoffs
    /// are worked out in `f32`, from [`LOW_PASS_SHARES`].
    #[inline]
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sections: [[Svf::new(); SECTIONS]; 2],
            coefficients: LOW_PASS_SHARES.map(|share| {
                butterworth_dampings::<SECTIONS>()
                    .map(|damping| Coefficients::new(share * sample_rate, damping, sample_rate))
            }),
            shifters: RATIOS.map(|ratio| PitchShifter::new(ratio, WINDOW_SECONDS, sample_rate)),
        }
    }

    /// One frame: `input` shifted by each interval, in the order of
    /// [`RATIOS`]. The octave up and the fifth up shift their low-passed
    /// copies; the octave down shifts `input` itself.
    #[inline]
    pub fn tick(&mut self, input: f32) -> [f32; 3] {
        let mut low = [input; 2];
        for ((low, sections), coefficients) in low.iter_mut().zip(&mut self.sections).zip(&self.coefficients) {
            for (section, &c) in sections.iter_mut().zip(coefficients) {
                *low = section.tick(*low, c).low;
            }
        }
        [
            self.shifters[0].tick(low[0]),
            self.shifters[1].tick(low[1]),
            self.shifters[2].tick(input),
        ]
    }

    /// The shifters' mean delay, in samples, the same for all three: how
    /// much later, on average, a shifted copy plays its input
    /// ([`PitchShifter::mean`]).
    #[inline]
    #[must_use]
    pub fn mean(&self) -> f64 {
        self.shifters[0].mean()
    }

    /// Takes over `other`'s low-passes and shifters, with no allocation.
    /// False, with nothing changed, when the two were made at different
    /// rates.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        let fits = self.coefficients == other.coefficients
            && self
                .shifters
                .iter()
                .zip(&other.shifters)
                .all(|(a, b)| a.ratio() == b.ratio() && a.window() == b.window());
        if !fits {
            return false;
        }
        self.sections = other.sections;
        // Every shifter has the same ratio and window, so every copy succeeds.
        self.shifters
            .iter_mut()
            .zip(&other.shifters)
            .fold(true, |copied, (a, b)| a.copy_from(b) && copied)
    }

    /// Clears the low-passes and the shifters.
    #[inline]
    pub fn reset(&mut self) {
        self.sections.iter_mut().flatten().for_each(Svf::reset);
        self.shifters.iter_mut().for_each(PitchShifter::reset);
    }

    /// The bytes the shifters hold on the heap.
    #[inline]
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        self.shifters.iter().map(PitchShifter::heap_bytes).sum()
    }
}

#[cfg(test)]
mod tests;
