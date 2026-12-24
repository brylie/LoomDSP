//! A pitch shifter: two heads that move through a short buffer at a fixed
//! speed, crossfaded so that neither is heard where it wraps.
//!
//! Spec: `docs/design/delay-effect.md`, rules 23 and 25. Explainer:
//! `docs/learn/echoes-and-reverberation.md`.
//!
//! Sources:
//!
//! - J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus",
//!   J. Audio Eng. Soc. 45(10), 1997, section 4.4.3: a delay that changes by
//!   `1 - r` samples a sample plays at `r` times the speed, so the pitch
//!   moves by the ratio r; section 6.2.12: the splice crossfaded with a
//!   raised cosine.
//!
//! Taking each head's level from its own place in the window, rather than
//! from a clock the two heads share, is our own derivation: a head's level
//! is then 0 wherever it wraps, at any speed and in either direction, and
//! the two levels still sum to 1.
//!
//! ```
//! use kudelma_dsp::pitch_shift::PitchShifter;
//!
//! let mut up = PitchShifter::new(2.0, 0.06, 48_000.0);
//! // The echo sits, on average, half a window behind the input.
//! assert_eq!(up.mean(), 1441.0);
//! let out = up.tick(0.5);
//! assert!(out.is_finite());
//! ```

use crate::delay::DelayLine;
use core::f32::consts::PI;

mod intervals;
pub use intervals::{Intervals, LOW_PASS_SHARES, RATIOS, WINDOW_SECONDS};

/// The nearest a head comes to the write: 2 samples, as for any loop that
/// reads before it writes ([`DelayLine::read`]).
const NEAREST: f64 = 2.0;

/// A pitch shifter with a fixed ratio, on a buffer of its own.
///
/// - The window W runs from 2 samples to the buffer's longest delay:
///   `W = max_samples - 2`.
/// - Head A's delay d moves by `1 - r` samples every frame and wraps inside
///   the window. Head B stays half a window from A.
/// - A's level is `sin²(π (d - 2) / W)`, and B's is 1 minus that, which is
///   B's own `sin²` because it sits W/2 away. So each head's level comes
///   from its own place, it is near 0 on the frame it wraps (at most
///   `sin²(π |1 - r| / W)`, within f32 rounding), and the two always sum to 1.
/// - It reads, then writes, so a head at d reads the input of d frames ago,
///   and the level-weighted mean delay is exactly `2 + W / 2` ([`mean`](Self::mean)).
/// - A steady tone comes out as lines `2 |1 - r| f_s / W` apart around
///   `r` times its frequency, the window's own beat.
///
/// Memory is allocated in [`new`](Self::new) only. Use
/// [`copy_from`](Self::copy_from) on the audio thread: `clone` allocates.
#[derive(Debug, Clone, PartialEq)]
pub struct PitchShifter {
    line: DelayLine,
    /// The speed of the read: 2 is an octave up, 1/2 an octave down.
    ratio: f64,
    /// The window, in samples.
    window: f64,
    /// Head A's delay, in samples, from 2 up to `2 + window`.
    delay: f64,
}

impl PitchShifter {
    /// A shifter by `ratio` over a window of `window_seconds` at
    /// `sample_rate`. A ratio that is not finite or not above 0 gives 1.
    #[inline]
    pub fn new(ratio: f64, window_seconds: f32, sample_rate: f32) -> Self {
        let line = DelayLine::new(window_seconds, sample_rate);
        let window = Self::window_for(window_seconds, sample_rate);
        let ratio = if ratio.is_finite() && ratio > 0.0 { ratio } else { 1.0 };
        Self {
            line,
            ratio,
            window,
            delay: NEAREST + window / 2.0,
        }
    }

    /// The ratio it shifts by.
    #[inline]
    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    /// The window, in samples.
    #[inline]
    pub fn window(&self) -> f64 {
        self.window
    }

    /// The mean delay of what it plays, in samples: `2 + W / 2`. A caller
    /// that wants the shifted echo at a time T reads its input `T - mean`
    /// sooner.
    #[inline]
    pub fn mean(&self) -> f64 {
        NEAREST + self.window / 2.0
    }

    /// The window, in samples, that [`new`](Self::new) gives for
    /// `window_seconds` at `sample_rate`, worked out with no buffer.
    #[inline]
    pub fn window_for(window_seconds: f32, sample_rate: f32) -> f64 {
        (DelayLine::samples_for(window_seconds, sample_rate) as f64 - NEAREST).max(1.0)
    }

    /// The [`mean`](Self::mean) delay of a shifter with this window at this
    /// rate, worked out with no buffer, so a caller can know it before it
    /// builds one.
    #[inline]
    pub fn mean_for(window_seconds: f32, sample_rate: f32) -> f64 {
        NEAREST + Self::window_for(window_seconds, sample_rate) / 2.0
    }

    /// The two heads' delays now, in samples, A then B.
    #[inline]
    pub fn delays(&self) -> [f64; 2] {
        [self.delay, self.wrapped(self.delay + self.window / 2.0)]
    }

    /// The two heads' levels now, A then B. They sum to 1.
    #[inline]
    pub fn levels(&self) -> [f32; 2] {
        // The argument is a share of the window, in [0, 1], so f32 holds it
        // to 6e-8; the heads still move in f64.
        let sine = (PI * ((self.delay - NEAREST) / self.window) as f32).sin();
        let a = sine * sine;
        [a, 1.0 - a]
    }

    /// `delay` wrapped into the window, `[2, 2 + W)`.
    #[inline]
    fn wrapped(&self, delay: f64) -> f64 {
        if delay >= NEAREST + self.window {
            delay - self.window
        } else if delay < NEAREST {
            delay + self.window
        } else {
            delay
        }
    }

    /// One frame: reads both heads at their levels, writes `input`, and moves
    /// the heads on by `1 - r`. A sample that is not finite is written as 0.
    #[inline]
    pub fn tick(&mut self, input: f32) -> f32 {
        let [a, b] = self.delays();
        let [level_a, level_b] = self.levels();
        let out = level_a * self.line.read(a) + level_b * self.line.read(b);
        self.line.write(if input.is_finite() { input } else { 0.0 });
        self.delay = self.wrapped(self.delay + (1.0 - self.ratio));
        out
    }

    /// Takes over another shifter's buffer and heads, with no allocation.
    /// False when the two differ in ratio or in length, so heads that move at
    /// another speed are never copied.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        if self.ratio != other.ratio || self.window != other.window || !self.line.copy_from(&other.line) {
            return false;
        }
        self.delay = other.delay;
        true
    }

    /// Clears the buffer and puts the heads back where [`new`](Self::new)
    /// put them.
    #[inline]
    pub fn reset(&mut self) {
        self.line.reset();
        self.delay = self.mean();
    }

    /// The bytes its buffer holds on the heap.
    #[inline]
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        self.line.heap_bytes()
    }
}

#[cfg(test)]
mod tests;
