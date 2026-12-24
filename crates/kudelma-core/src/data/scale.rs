//! The full scale of audio (ADR-0063, `docs/learn/audio-in-patches.md`).

/// The bits of a sample, with its sign, that audio in a patch keeps.
pub(super) const BITS: u32 = 24;

/// What the loudest sample that a file can hold stands for: a power of two. 1
/// for most audio, and more or less for a file of floats or of 32 bits.
///
/// *Why a power of two:* 24 bits times a power of two is exact in `f32`, so
/// saving and opening audio changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Scale {
    /// The power.
    exponent: i8,
}

impl Default for Scale {
    fn default() -> Self {
        Self::ONE
    }
}

impl Scale {
    /// Full scale is 1.
    pub const ONE: Self = Self { exponent: 0 };

    /// The smallest: below it, audio is quieter than 144 dB under full scale.
    pub const LEAST: Self = Self { exponent: -24 };

    /// The largest: no sample in memory is past [`Samples::LIMIT`](super::Samples::LIMIT).
    pub const MOST: Self = Self { exponent: 10 };

    /// Every scale, from [`Self::LEAST`] to [`Self::MOST`].
    pub fn all() -> impl Iterator<Item = Self> {
        (Self::LEAST.exponent..=Self::MOST.exponent).map(|exponent| Self { exponent })
    }

    /// The smallest scale that is not below `peak`, the loudest sample of some
    /// audio without its sign. [`Self::ONE`] for silence.
    pub fn of_peak(peak: f32) -> Self {
        if peak == 0.0 {
            return Self::ONE;
        }
        Self::all().find(|scale| scale.value() >= peak).unwrap_or(Self::MOST)
    }

    /// The scale that is this number, when there is one.
    pub fn from_value(value: f32) -> Option<Self> {
        Self::all().find(|scale| scale.value() == value)
    }

    /// The scale as a number.
    pub fn value(self) -> f32 {
        // The exponent of a float stands beside its digits, 127 too high.
        f32::from_bits(((127 + i32::from(self.exponent)) as u32) << 23)
    }

    /// The step between two values that audio at this scale can have.
    fn step(self) -> f64 {
        f64::from(self.value()) / f64::from(1 << (BITS - 1))
    }

    /// `sample` as a whole number of steps, the nearest there is. A sample of
    /// exactly the full scale, or past it, becomes the last step.
    pub fn to_steps(self, sample: f32) -> i32 {
        self.nearest(f64::from(sample))
    }

    /// Does what [`Self::to_steps`] does.
    pub(super) fn nearest(self, sample: f64) -> i32 {
        let most = f64::from((1 << (BITS - 1)) - 1);
        (sample / self.step()).round().clamp(-most - 1.0, most) as i32
    }

    /// The sample that is so many steps. Exact for up to 24 bits.
    pub fn from_steps(self, steps: i32) -> f32 {
        (f64::from(steps) * self.step()) as f32
    }
}

#[cfg(test)]
mod tests;
