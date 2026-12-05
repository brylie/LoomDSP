//! Shimmer's warm parts (delay-effect.md, rules 23 to 25): two 8th-order
//! low-passes on the main head's read and three pitch shifters, one for
//! each interval. They run in every mode, so when Shimmer starts, or its
//! interval changes, every shifter already holds a full window of its own
//! source and none folds its own history.

use super::Side;
use super::colour::Colour;
use loom_dsp::pitch_shift::PitchShifter;

/// The shifters' window, in seconds (rule 25). The window is the line's
/// longest delay less 2 samples: 2878 samples at 48 kHz.
pub(super) const WINDOW_SECONDS: f32 = 0.060;
/// The ratios, in the order of `interval`'s choices: Octave up, Fifth up,
/// and Octave down (rule 23).
pub(super) const RATIOS: [f64; 3] = [2.0, 1.5, 0.5];
/// The low-passes' cutoffs before Octave up and Fifth up, as shares of the
/// sample rate: `0.45 f_s / ratio` (rule 24).
pub(super) const LOW_PASS_SHARES: [f32; 2] = [0.225, 0.3];

/// One side's three shifted reads of `read`, the main head's last tap, in
/// the order of `interval`'s choices. Octave up and Fifth up shift its
/// low-passed copies, and Octave down shifts it directly (rule 24).
#[inline]
pub(super) fn shift(colour: &Colour, side: &mut Side, shifters: &mut [PitchShifter; 3], read: f32) -> [f32; 3] {
    let mut low = [read; 2];
    for ((low, sections), coefficients) in low.iter_mut().zip(&mut side.low_passes).zip(&colour.low_passes) {
        for (section, &c) in sections.iter_mut().zip(coefficients) {
            *low = section.tick(*low, c).low;
        }
    }
    [
        shifters[0].tick(low[0]),
        shifters[1].tick(low[1]),
        shifters[2].tick(read),
    ]
}
