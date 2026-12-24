//! A saw kept as band-limited copies, read at a phase. [`crate::oscillator`]
//! plays its saw and its pulse from it.
//!
//! The copies ("levels") are one cycle each, summed from the saw's Fourier
//! series and cut at a top harmonic. The reader picks the level whose top
//! harmonic stays below half the sample rate at the phase's step, so no
//! harmonic it plays can fold back. It mixes that level with the next one up,
//! so a pitch sweep has no step. This is the method of the wavetables
//! (`docs/design/wavetables.md`, ADR-0065) with three differences, because
//! there is one small table here and not up to 256 frames:
//!
//! - The levels are a quarter of an octave apart, not half. Two neighbours are
//!   mixed, and the upper one lacks the top harmonics, so a mix dulls the top
//!   `1 - 2^(-2/4)` of the band at most: above 17 kHz at 48 kHz.
//! - The weight moves in a straight line with the number of harmonics that
//!   fit. It needs no logarithm, whose last bit differs between machines.
//! - A very slow phase goes over to the plain wave ([`SLOW`], [`STILL`]).
//!
//! The table is built with [`crate::exact`]'s sine and an FFT of sums and
//! products, so it holds the same bits on every machine.
//!
//! The Fourier series is from first principles. The level pick is measured in
//! the tests: the aliasing, the level of each harmonic, and the change to the
//! plain wave.
//!
//! ```
//! use kudelma_dsp::saw_table::SawTable;
//!
//! let table = SawTable::new();
//! // A still phase reads the plain wave.
//! assert_eq!(table.saw(0.75, 0.0), 0.5);
//! // A step of 0.3 leaves room for one harmonic: a sine.
//! let sine = -2.0 / std::f32::consts::PI * (std::f32::consts::TAU * 0.75).sin();
//! assert!((table.saw(0.75, 0.3) - sine).abs() < 1e-4);
//! ```

use crate::fft::{Complex, Fft};
use crate::interpolate::catmull_rom;
use crate::phase::wrap;

/// The top harmonic of each level: a quarter of an octave apart while they are
/// whole numbers that far apart, then every whole number down to a sine.
const TOPS: [usize; 36] = [
    1_023,
    861,
    724,
    609,
    512,
    431,
    362,
    304,
    256,
    215,
    181,
    152,
    128,
    108,
    91,
    76,
    64,
    54,
    45,
    38,
    32,
    27,
    23,
    19,
    16,
    13,
    11,
    9,
    8,
    7,
    6,
    5,
    4,
    3,
    2,
    1,
];

/// The most harmonics a level keeps.
const HIGHEST: usize = TOPS[0];

/// The longest level, in samples.
const LONGEST: usize = 4_096;

/// The shortest level, in samples.
const SHORTEST: usize = 128;

/// From this many harmonics below half the sample rate, level 0 plays alone
/// and the plain wave starts to mix in: a pitch of 20 Hz at 48 kHz, a quarter
/// of an octave below the pitch where level 0's top harmonic stops fitting.
pub const SLOW: f32 = 1_216.0;

/// From this many harmonics below half the sample rate, the plain wave plays
/// alone: a pitch of 4.9 Hz at 48 kHz.
pub const STILL: f32 = 4.0 * SLOW;

/// The samples of a level: 16 for each cycle of its top harmonic, so the
/// cubic between samples keeps that harmonic, as a power of two from
/// [`SHORTEST`] to [`LONGEST`].
const fn length(top: usize) -> usize {
    let wanted = (16 * top).next_power_of_two();
    if wanted < SHORTEST {
        SHORTEST
    } else if wanted > LONGEST {
        LONGEST
    } else {
        wanted
    }
}

/// Where each level starts, and the end of the last.
const STARTS: [usize; TOPS.len() + 1] = {
    let mut starts = [0; TOPS.len() + 1];
    let mut level = 0;
    while level < TOPS.len() {
        starts[level + 1] = starts[level] + length(TOPS[level]);
        level += 1;
    }
    starts
};

/// For each whole number of harmonics that fit, the first level with no more.
const LEVEL_FOR: [u8; HIGHEST + 1] = {
    let mut levels = [(TOPS.len() - 1) as u8; HIGHEST + 1];
    let mut fit = 1;
    while fit <= HIGHEST {
        let mut level = 0;
        while TOPS[level] > fit {
            level += 1;
        }
        levels[fit] = level as u8;
        fit += 1;
    }
    levels
};

/// The levels a step reads, and how they mix.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pick {
    /// The level with the most harmonics that all fit.
    level: usize,
    /// The share of the next level up, from 0 to 1.
    next: f32,
    /// The share of the plain wave, from 0 to 1.
    plain: f32,
}

impl Pick {
    /// The pick for a phase step, from 0 to 1/2 in size. A step of 0, below
    /// 0, or not a number is a still phase.
    #[inline]
    fn of(step: f32) -> Self {
        let still = Self {
            level: 0,
            next: 0.0,
            plain: 1.0,
        };
        if step.is_nan() || step <= 0.0 {
            return still;
        }
        // How many harmonics fit below half the sample rate.
        let fit = 0.5 / step;
        if fit >= STILL {
            return still;
        }
        if fit >= SLOW {
            return Self {
                plain: (fit - SLOW) / (STILL - SLOW),
                ..still
            };
        }
        let level = usize::from(LEVEL_FOR[(fit as usize).min(HIGHEST)]);
        let top = TOPS[level] as f32;
        let above = if level == 0 { SLOW } else { TOPS[level - 1] as f32 };
        // At the level's own top the next level plays alone, where the next
        // pair takes over. The last level is a sine, with none after it.
        let next = if level + 1 < TOPS.len() {
            (above - fit) / (above - top)
        } else {
            0.0
        };
        Self {
            level,
            next,
            plain: 0.0,
        }
    }
}

/// The plain saw at `t` from 0 to 1, with no band limit.
#[inline]
fn plain_saw(t: f32) -> f32 {
    2.0 * t - 1.0
}

/// A saw of height 1 in band-limited levels. It is about 260 KB and never
/// changes, so any number of voices can share one. Memory is allocated in
/// [`SawTable::new`] only.
#[derive(Debug, Clone, PartialEq)]
pub struct SawTable {
    samples: Box<[f32]>,
}

impl Default for SawTable {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl SawTable {
    /// Builds the levels. It allocates and takes about a millisecond on a desktop, so never
    /// call it on an audio thread.
    #[must_use]
    #[inline]
    pub fn new() -> Self {
        let mut samples = vec![0.0; STARTS[TOPS.len()]].into_boxed_slice();
        let mut size = LONGEST;
        // One FFT for each length, longest first, as the levels lie.
        while size >= SHORTEST {
            let fft = Fft::new(size);
            let mut bins = vec![Complex::default(); size];
            for (level, &top) in TOPS.iter().enumerate().filter(|&(_, &top)| length(top) == size) {
                bins.fill(Complex::default());
                for (h, bin) in bins.iter_mut().enumerate().take(top + 1).skip(1) {
                    // The saw `2t - 1` is the sum of `-2 / (π h) sin(2π h t)`.
                    // The imaginary part of `Σ b e^(-iθ)` is `-Σ b sin θ`.
                    bin.re = std::f64::consts::FRAC_2_PI / h as f64;
                }
                fft.forward(&mut bins);
                for (sample, bin) in samples[STARTS[level]..STARTS[level + 1]].iter_mut().zip(&bins) {
                    *sample = bin.im as f32;
                }
            }
            size /= 2;
        }
        Self { samples }
    }

    /// Level `level` at `t` from 0 to 1, through the cubic.
    #[inline]
    fn read(&self, level: usize, t: f32) -> f32 {
        let samples = &self.samples[STARTS[level]..STARTS[level + 1]];
        let mask = samples.len() - 1;
        let x = t * samples.len() as f32;
        let whole = x.floor();
        let i = whole as usize;
        let at = |k: usize| samples[k & mask];
        catmull_rom(at(i.wrapping_sub(1)), at(i), at(i + 1), at(i + 2), x - whole)
    }

    /// The picked levels at `t`, mixed.
    #[inline]
    fn levels(&self, pick: Pick, t: f32) -> f32 {
        let low = self.read(pick.level, t);
        if pick.next > 0.0 {
            low + pick.next * (self.read(pick.level + 1, t) - low)
        } else {
            low
        }
    }

    /// The saw at `t` from 0 to 1, rising from -1 to 1 with its jump at 0.
    /// `step` is the size of the phase step per sample, positive in either
    /// direction. The wave ripples beside its jump, as any wave with no
    /// harmonics past a limit does, so it passes 1 by up to about 0.18.
    #[inline]
    #[must_use]
    pub fn saw(&self, t: f32, step: f32) -> f32 {
        debug_assert!((0.0..=1.0).contains(&t), "phase {t}");
        let pick = Pick::of(step);
        if pick.plain >= 1.0 {
            return plain_saw(t);
        }
        let y = self.levels(pick, t);
        y + pick.plain * (plain_saw(t) - y)
    }

    /// The pulse at `t` from 0 to 1: high up to `width`, then low. `width` is
    /// between 0 and 1, and `step` as for [`SawTable::saw`]. It is the
    /// difference of two saws `width` apart, which is flat but for their two
    /// jumps. Its mean is that of the plain pulse, `2 width - 1`.
    ///
    /// The ripples of both jumps add up, so it passes 1 by up to about a
    /// third on a high, narrow pulse.
    #[inline]
    #[must_use]
    pub fn pulse(&self, t: f32, width: f32, step: f32) -> f32 {
        debug_assert!(width > 0.0 && width < 1.0, "width {width}");
        debug_assert!((0.0..=1.0).contains(&t), "phase {t}");
        let plain = if t < width { 1.0 } else { -1.0 };
        let pick = Pick::of(step);
        if pick.plain >= 1.0 {
            return plain;
        }
        let y = self.levels(pick, wrap(t - width)) - self.levels(pick, t) + (2.0 * width - 1.0);
        y + pick.plain * (plain - y)
    }
}

#[cfg(test)]
mod tests;
