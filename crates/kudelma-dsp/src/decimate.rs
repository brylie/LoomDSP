//! Filtering a signal made at several times the sample rate down to it.
//!
//! A wave with a jump has harmonics without end, and made at the sample rate
//! they fold back as false tones. [`Decimator`] takes the wave made faster and
//! filters the whole of it down, in two stages:
//!
//! 1. Each sample is cut into [`CELLS`] cells. Where the wave jumps, a cell is
//!    the mean of [`POINTS`] points spread evenly over it, so a jump lands in
//!    its place to 1/64 of a sample ([`Decimator::fill_fine`]). Where the wave
//!    is smooth, the point in the middle of a cell is as good as the mean, and
//!    far cheaper ([`Decimator::fill_smooth`]).
//! 2. A low-pass filter runs over the cells, and gives one sample for every
//!    [`CELLS`].
//!
//! The filter is a sinc under a Kaiser window, symmetric, so every frequency
//! is late by the same [`DELAY`], a whole number of samples. It is short on
//! purpose: a longer one is flatter at the top of the band and later.
//!
//! From first principles. The filter is the one [`crate::resample`] uses, with
//! its Kaiser window. Its length and edge, the window's parameter, and the
//! numbers of cells and points were chosen by measuring synced waves.
//!
//! ```
//! use kudelma_dsp::decimate::{DELAY, Decimator};
//!
//! let mut decimator = Decimator::new();
//! // A step to 1 that came a quarter of a sample before this one.
//! let mut out = decimator.fill_fine(|before| if before <= 0.25 { 1.0 } else { 0.0 });
//! assert!(out.abs() < 0.1);
//! for _ in 0..2 * DELAY {
//!     out = decimator.fill_smooth(|_| 1.0);
//! }
//! // A steady signal passes unchanged.
//! assert!((out - 1.0).abs() < 1e-6);
//! ```

use crate::exact;
use std::f64::consts::PI;

/// How many samples late the output is. The filter's length follows from it,
/// so this one number trades delay against a brighter, cleaner band.
pub const DELAY: usize = 2;

/// How many cells a sample is cut into: the rate the filter runs at.
pub const CELLS: usize = 4;

/// How many points a cell takes the mean of where the wave jumps.
pub const POINTS: usize = 16;

/// The length of the filter, in cells.
const TAPS: usize = 2 * DELAY * CELLS;

/// The middle of the filter's slope, as a share of the sample rate: 20 kHz at
/// 48 kHz.
const EDGE: f64 = 20.0 / 48.0;

/// The Kaiser window's parameter.
const BETA: f64 = 2.5;

/// A filter from a faster signal down to the sample rate. It holds its memory
/// in place, so it never allocates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decimator {
    /// The filter.
    taps: [f32; TAPS],
    /// The last cells, written twice, [`TAPS`] apart, so the filter always
    /// reads one unbroken run.
    history: [[f32; TAPS]; 2],
    /// Where the next cell goes, below [`TAPS`]. It is a whole sample's cells
    /// from 0.
    next: usize,
}

impl Default for Decimator {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl Decimator {
    /// A silent decimator.
    #[must_use]
    #[inline]
    pub fn new() -> Self {
        let middle = (TAPS - 1) as f64 / 2.0;
        let cutoff = 2.0 * EDGE / CELLS as f64;
        let mut wanted = [0.0f64; TAPS];
        for (i, tap) in wanted.iter_mut().enumerate() {
            // The middle falls between two taps, so `x` is never 0.
            let x = i as f64 - middle;
            let edge = x / middle;
            *tap = exact::sin(PI * cutoff * x) / (PI * x) * bessel_i0(BETA * (1.0 - edge * edge).max(0.0).sqrt());
        }
        // Scaled so a steady signal passes unchanged.
        let sum: f64 = wanted.iter().sum();
        Self {
            taps: wanted.map(|tap| (tap / sum) as f32),
            history: [[0.0; TAPS]; 2],
            next: 0,
        }
    }

    /// Back to silence.
    #[inline]
    pub fn reset(&mut self) {
        self.history = [[0.0; TAPS]; 2];
        self.next = 0;
    }

    /// The next sample of a signal with no jump in it. `at` gives the signal
    /// `before` samples before this one, from 1 down to 0.
    #[inline]
    pub fn fill_smooth(&mut self, at: impl Fn(f64) -> f64) -> f32 {
        self.fill(|cell| at(1.0 - (cell as f64 + 0.5) / CELLS as f64))
    }

    /// The next sample of a signal that may jump, as [`Self::fill_smooth`]
    /// with [`POINTS`] times the points.
    #[inline]
    pub fn fill_fine(&mut self, at: impl Fn(f64) -> f64) -> f32 {
        self.fill(|cell| {
            let points: [f64; POINTS] =
                core::array::from_fn(
                    |point| at(1.0 - ((cell * POINTS + point) as f64 + 0.5) / (CELLS * POINTS) as f64),
                );
            points.iter().sum::<f64>() / POINTS as f64
        })
    }

    /// Fills the whole memory with a smooth signal, as if it had played until
    /// now. `at` is as for [`Self::fill_smooth`], for the
    /// filter's whole length before.
    #[inline]
    pub fn prefill(&mut self, at: impl Fn(f64) -> f64) {
        for sample in (0..2 * DELAY).rev() {
            self.fill_smooth(|before| at(sample as f64 + before));
        }
    }

    /// Takes one sample's cells and gives the output.
    #[inline]
    fn fill(&mut self, value: impl Fn(usize) -> f64) -> f32 {
        for cell in 0..CELLS {
            let x = value(cell) as f32;
            self.history[0][self.next + cell] = x;
            self.history[1][self.next + cell] = x;
        }
        self.next = (self.next + CELLS) % TAPS;
        // Four sums side by side, so the loop runs as vector code. The order
        // of the sums is fixed, so the bits are too.
        let recent = &self.history.as_flattened()[self.next..self.next + TAPS];
        let mut sums = [0.0f32; 4];
        for (cells, taps) in recent.as_chunks::<4>().0.iter().zip(self.taps.as_chunks::<4>().0) {
            for ((sum, x), tap) in sums.iter_mut().zip(cells).zip(taps) {
                *sum += x * tap;
            }
        }
        sums.iter().sum()
    }
}

/// The modified Bessel function of the first kind, order 0, by its
/// power series. For `x` up to [`BETA`] the terms past the 20th are below
/// the last bit.
fn bessel_i0(x: f64) -> f64 {
    let quarter = x * x / 4.0;
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..=20 {
        term *= quarter / f64::from(k * k);
        sum += term;
    }
    sum
}

#[cfg(test)]
mod tests;
