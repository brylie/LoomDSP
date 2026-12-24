//! Sketches: instruments under trial that no algorithm crate holds yet.
//!
//! Each is our own code from a published method, named in its
//! [`Entry::source`](crate::Entry::source). When an instrument gets its
//! specification and its place in an algorithm crate, its sketch is deleted
//! here and the lab runs the real one (`docs/design/instrument-lab.md`,
//! rule 2).
//!
//! What is not from a source is said where it stands: the bodies and some
//! shares are round numbers of our own. They were chosen at 48 kHz, and
//! `at_rate` turns them into the same filter at another rate.

pub mod brass;
pub mod flute;
pub mod reed;

use crate::instrument::Play;
use kudelma_dsp::delay::DelayLine;

/// The lowest pitch a sketch plays, in hertz. It sets the length of the delay
/// lines.
pub const LOWEST_HZ: f32 = 30.0;

/// The share of the way to its target a one-pole filter moves at each sample,
/// for a time constant of `seconds`.
fn per_sample(seconds: f32, rate: f32) -> f32 {
    1.0 - (-1.0 / (seconds * rate)).exp()
}

/// The share of a one-pole filter that does at `rate` what `share` does at
/// 48 kHz.
fn at_rate(share: f32, rate: f32) -> f32 {
    if rate == 48_000.0 {
        return share;
    }
    1.0 - (1.0 - share).powf(48_000.0 / rate)
}

/// How far a one-pole filter of `share` delays a slow wave, in samples.
fn lag(share: f32) -> f32 {
    (1.0 - share) / share
}

/// A value worked out from a setting, kept until the setting changes.
#[derive(Clone, Copy)]
struct Kept {
    from: f32,
    value: f32,
}

impl Kept {
    /// Nothing worked out yet.
    fn new() -> Self {
        Self {
            from: f32::NAN,
            value: 0.0,
        }
    }

    /// What `work` makes of `from`.
    #[inline]
    fn of(&mut self, from: f32, work: impl FnOnce(f32) -> f32) -> f32 {
        if self.from != from {
            *self = Self {
                from,
                value: work(from),
            };
        }
        self.value
    }
}

/// A line that holds one period of the lowest pitch, with room to spare.
fn line(rate: f32) -> DelayLine {
    DelayLine::new(1.25 / LOWEST_HZ, rate)
}

/// The player's breath or arm: a note that swells in and out, and a pitch that
/// glides to the next note.
struct Gesture {
    /// How much the player blows or bows now, from 0 to 1.
    level: f32,
    /// The pitch now, in hertz.
    hz: f32,
    rise: f32,
    fall: f32,
    glide: f32,
}

impl Gesture {
    /// A player at rest.
    fn new(rate: f32) -> Self {
        Self {
            level: 0.0,
            hz: 0.0,
            rise: per_sample(0.026, rate),
            fall: per_sample(0.042, rate),
            glide: per_sample(0.005, rate),
        }
    }

    /// Moves one sample on.
    #[inline]
    fn tick(&mut self, play: &Play<'_>) {
        let (target, share) = if play.gate { (1.0, self.rise) } else { (0.0, self.fall) };
        self.level += share * (target - self.level);
        let hz = play.hz.max(LOWEST_HZ);
        if self.hz == 0.0 {
            self.hz = hz;
        }
        self.hz += self.glide * (hz - self.hz);
    }
}

/// Takes a constant offset out of a signal.
struct Steady {
    mean: f32,
    share: f32,
}

impl Steady {
    /// A filter that follows the mean over `seconds`.
    fn new(seconds: f32, rate: f32) -> Self {
        Self {
            mean: 0.0,
            share: per_sample(seconds, rate),
        }
    }

    /// `x` without its slow mean.
    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = x - self.mean;
        self.mean += self.share * y;
        y
    }
}

/// A percentage as a share of 1.
#[inline]
fn share(percent: f32) -> f32 {
    percent / 100.0
}

/// The bytes of `T` and of the delay lines it owns.
fn bytes_with<T>(lines: &[&DelayLine]) -> usize {
    size_of::<T>() + lines.iter().map(|line| line.heap_bytes()).sum::<usize>()
}

#[cfg(test)]
mod tests;
