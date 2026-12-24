//! Small parts that the instruments share: one-pole filters by their time, knobs
//! whose middle is an instrument's usual setting, and the fade of a sound that
//! another takes the place of.

use crate::exact;

/// The sine and cosine of `x`, in radians, the same on every machine.
#[inline]
pub(crate) fn sin_cos(x: f32) -> (f32, f32) {
    let (sin, cos) = exact::sin_cos(f64::from(x));
    (sin as f32, cos as f32)
}

/// The angle of the point `(x, y)`, the same on every machine.
#[inline]
pub(crate) fn angle(y: f32, x: f32) -> f32 {
    exact::atan2(f64::from(y), f64::from(x)) as f32
}

/// How far the point `(x, y)` is from 0. Only for numbers whose squares fit.
#[inline]
pub(crate) fn far(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// `base` to the power of `power`, the same on every machine. `base` is above 0.
#[inline]
pub(crate) fn power(base: f32, power: f32) -> f32 {
    exact::exp2_wide(exact::ln(f64::from(base)) * core::f64::consts::LOG2_E * f64::from(power))
}

/// The share of the way to its target a one-pole filter moves in each sample, for
/// a time constant of `seconds`.
pub(crate) fn per_sample(seconds: f32, rate: f32) -> f32 {
    1.0 - exact::exp(-1.0 / (seconds * rate))
}

/// The share of a one-pole filter that does at `rate` what `share` does at
/// 48 kHz.
pub(crate) fn at_rate(share: f32, rate: f32) -> f32 {
    if rate == 48_000.0 {
        return share;
    }
    1.0 - power(1.0 - share, 48_000.0 / rate)
}

/// The way through three points as `at` goes from 0 to 1, the second at half.
pub(crate) fn through([from, half, to]: [f32; 3], at: f32) -> f32 {
    if at < 0.5 {
        from + (half - from) * 2.0 * at
    } else {
        half + (to - half) * (2.0 * at - 1.0)
    }
}

/// How long a sound takes to fall by 60 dB when two losses take from it at once, for
/// the time that each takes alone, in seconds.
pub(crate) fn both(one: f32, other: f32) -> f32 {
    one * other / (one + other)
}

/// How long what rang takes to fall by 1/e when another sound takes its place, in
/// seconds. Our own number: long enough that the change is no click.
const PARTING: f32 = 0.001;

/// The end of a sound that another one cuts off, so the change is no click.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Parting {
    /// The last sample given.
    last: f32,
    /// What is left of the sound that was cut off.
    left: f32,
    keeps: f32,
}

impl Parting {
    /// Nothing to end.
    pub(crate) fn new(rate: f32) -> Self {
        Self {
            last: 0.0,
            left: 0.0,
            keeps: exact::exp(-1.0 / (PARTING * rate)),
        }
    }

    /// The sound stops here, and starts to fade from its last sample.
    #[inline]
    pub(crate) fn cut(&mut self) {
        self.left = self.last;
    }

    /// `sound`, with what is left of the one before it.
    #[inline]
    pub(crate) fn tick(&mut self, sound: f32) -> f32 {
        self.last = sound;
        // Mostly there is nothing left.
        if self.left != 0.0 {
            self.last += self.left;
            self.left = if self.left.abs() < 1e-9 {
                0.0
            } else {
                self.left * self.keeps
            };
        }
        self.last
    }
}

#[cfg(test)]
mod tests;
