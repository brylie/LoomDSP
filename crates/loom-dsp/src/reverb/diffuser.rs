//! Input diffusion: Schroeder all-passes in series (reverb.md, rule 6).

use crate::delay::Allpass;

/// The all-passes in one side's diffuser.
pub const STAGES: usize = 4;

/// Four Schroeder all-passes in series with one gain. They smear a sharp
/// attack into a dense cloud before it reaches the network (Dattorro 1997,
/// Part 1, section 1.3.1). Each keeps every frequency's level.
#[derive(Debug, Clone, PartialEq)]
pub struct Diffuser {
    stages: [Allpass; STAGES],
}

impl Diffuser {
    /// Allocates each stage for delays up to `longest[i]` samples.
    #[inline]
    #[must_use]
    pub fn new(longest: [usize; STAGES]) -> Self {
        Self {
            stages: longest.map(Allpass::with_samples),
        }
    }

    /// Clears every stage.
    #[inline]
    pub fn reset(&mut self) {
        self.stages.iter_mut().for_each(Allpass::reset);
    }

    /// Takes over `other`'s memory, with no allocation. False, with nothing
    /// changed, when any stage was made with a different length: every stage
    /// is compared before the first is copied.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        let fits = self
            .stages
            .iter()
            .zip(&other.stages)
            .all(|(a, b)| a.heap_bytes() == b.heap_bytes());
        fits && self.stages.iter_mut().zip(&other.stages).all(|(a, b)| a.copy_from(b))
    }

    /// The bytes the stages hold on the heap.
    #[inline]
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        self.stages.iter().map(Allpass::heap_bytes).sum()
    }

    /// One sample through the four stages, at `lengths` in samples (read
    /// between samples, so they may glide) and all-pass gain `gain`. At gain 0
    /// each stage is a plain delay of its length.
    #[inline]
    pub fn tick(&mut self, input: f32, lengths: &[f64; STAGES], gain: f32) -> f32 {
        self.stages
            .iter_mut()
            .zip(lengths)
            .fold(input, |x, (stage, &length)| stage.tick(x, length, gain))
    }
}

#[cfg(test)]
mod tests;
