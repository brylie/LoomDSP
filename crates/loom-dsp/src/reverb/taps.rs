//! Early reflections: seeded, stratified taps on a delay line (reverb.md,
//! rule 8; JOS, "Early Reflections").

use crate::delay::DelayLine;
use crate::random::Rng;

/// The most taps a set holds.
pub const MOST_TAPS: usize = 12;

/// The time over which a tap's level halves, in seconds: a tap at t has level
/// `1 / (1 + t / 20 ms)` (rule 8).
const LEVEL_SECONDS: f64 = 0.020;

/// The level of a tap `seconds` after the pre-delay: `1 / (1 + t / 20 ms)`,
/// at most 1 (rule 8).
#[inline]
#[must_use]
pub fn tap_level(seconds: f64) -> f32 {
    (1.0 / (1.0 + seconds.max(0.0) / LEVEL_SECONDS)) as f32
}

/// A set of taps: each one's time at full size and its sign.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taps {
    count: usize,
    seconds: [f64; MOST_TAPS],
    signs: [f32; MOST_TAPS],
}

impl Taps {
    /// No taps.
    pub const NONE: Self = Self {
        count: 0,
        seconds: [0.0; MOST_TAPS],
        signs: [0.0; MOST_TAPS],
    };

    /// `count` taps (at most [`MOST_TAPS`]) from `first` to `last` seconds,
    /// stratified: the span is cut into `count` equal slots, and each tap lies
    /// at a seeded place inside its own slot, so taps never clump and they
    /// cover the span. Each sign is seeded too. The same seed gives the same
    /// taps. `first` and `last` are finite, with `0 <= first <= last`; a
    /// debug build asserts it.
    #[inline]
    #[must_use]
    pub fn stratified(seed: u32, count: usize, first: f64, last: f64) -> Self {
        debug_assert!(
            first.is_finite() && last.is_finite() && 0.0 <= first && first <= last,
            "tap times {first} to {last}"
        );
        let count = count.min(MOST_TAPS);
        let mut taps = Self::NONE;
        taps.count = count;
        let mut rng = Rng::new(seed);
        let slot = (last - first) / count.max(1) as f64;
        for i in 0..count {
            taps.seconds[i] = first + (i as f64 + f64::from(rng.draw())) * slot;
            taps.signs[i] = if rng.draw() < 0.5 { -1.0 } else { 1.0 };
        }
        taps
    }

    /// How many taps there are.
    #[inline]
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// Tap i's time at full size, in seconds.
    #[inline]
    #[must_use]
    pub fn seconds(&self, i: usize) -> f64 {
        self.seconds[i]
    }

    /// Tap i's sign, 1 or -1.
    #[inline]
    #[must_use]
    pub fn sign(&self, i: usize) -> f32 {
        self.signs[i]
    }
}

/// A set of taps placed at a size: each one's delay in samples and its signed
/// level. Reading costs one 4-point read a tap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflections {
    taps: Taps,
    delays: [f64; MOST_TAPS],
    levels: [f32; MOST_TAPS],
}

impl EarlyReflections {
    /// `taps` at `scale` times their full-size times, at `sample_rate`, in the
    /// ranges [`Self::set_scale`] asserts.
    #[inline]
    #[must_use]
    pub fn new(taps: Taps, scale: f64, sample_rate: f64) -> Self {
        let mut early = Self {
            taps,
            delays: [0.0; MOST_TAPS],
            levels: [0.0; MOST_TAPS],
        };
        early.set_scale(scale, sample_rate);
        early
    }

    /// The taps this set reads.
    #[inline]
    #[must_use]
    pub fn taps(&self) -> &Taps {
        &self.taps
    }

    /// Places the taps at `scale` times their full-size times. Each level is
    /// that of the tap's time at this scale. `scale` is finite and at least
    /// 0, and `sample_rate` finite and above 0; a debug build asserts both.
    #[inline]
    pub fn set_scale(&mut self, scale: f64, sample_rate: f64) {
        debug_assert!(scale.is_finite() && scale >= 0.0, "tap scale {scale}");
        debug_assert!(
            sample_rate.is_finite() && sample_rate > 0.0,
            "sample rate {sample_rate}"
        );
        for i in 0..self.taps.count {
            let seconds = self.taps.seconds[i] * scale;
            self.delays[i] = seconds * sample_rate;
            self.levels[i] = self.taps.signs[i] * tap_level(seconds);
        }
    }

    /// The sum of the taps, read from `line` `after` samples behind its next
    /// write plus each tap's delay. `after` is a [`DelayLine::read`] delay.
    #[inline]
    #[must_use]
    pub fn read(&self, line: &DelayLine, after: f64) -> f32 {
        (0..self.taps.count)
            .map(|i| self.levels[i] * line.read(after + self.delays[i]))
            .sum()
    }
}

#[cfg(test)]
mod tests;
