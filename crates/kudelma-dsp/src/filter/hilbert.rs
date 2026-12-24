//! The Hilbert pair: two chains of first-order all-pass sections whose
//! outputs have the same level and phases 90 degrees apart over a band, so
//! together they are the analytic signal of the input.
//!
//! Sources: B. Gold, A. V. Oppenheim, and C. M. Rader, "Theory and
//! Implementation of the Discrete Hilbert Transform", Symposium on Computer
//! Processing in Communications, 1969; A. V. Oppenheim and R. W. Schafer,
//! *Discrete-Time Signal Processing*, chapter 12. The coefficients are fixed
//! digital constants, fitted by `scripts/hilbert_pair_fit.py`
//! (`docs/design/filters.md`, rules 41 and 42). To fit them again, run
//! `uv run --no-project --with numpy --with scipy python -I
//! scripts/hilbert_pair_fit.py`; it prints the same numbers on every run.
//!
//! ```
//! use kudelma_dsp::filter::hilbert::Hilbert;
//!
//! let mut pair = Hilbert::new();
//! let outputs = pair.tick(0.0);
//! assert_eq!((outputs.real, outputs.imaginary), (0.0, 0.0));
//! ```

use super::FLUSH;

/// The sections in each chain (rule 41).
const SECTIONS: usize = 7;

/// The lowest frequency of the band where the phases are 90 degrees apart,
/// as a share of the sample rate.
pub const BAND_LOW: f64 = 1.04e-4;
/// The highest frequency of the band, as a share of the sample rate.
pub const BAND_HIGH: f64 = 0.45;
/// The largest error of the phase difference over the band, in degrees, as
/// the fit reached it (rule 42).
pub const PHASE_ERROR_DEGREES: f64 = 0.5007;

/// Fitted by scripts/hilbert_pair_fit.py: 7 + 7 sections,
/// band 0.000104 f_s to 0.45 f_s, largest phase error 0.5007 degrees. The
/// Real chain's coefficients, from the lowest pole frequency up.
pub(crate) const REAL: [f64; SECTIONS] = [
    -0.9990073339270873,
    -0.9945890049737766,
    -0.9731901307927662,
    -0.8729646712841226,
    -0.49390999190184603,
    0.2649168721901102,
    0.877139867035966,
];

/// The Imaginary chain's coefficients, from the same fit.
pub(crate) const IMAGINARY: [f64; SECTIONS] = [
    -0.9997302793230891,
    -0.9976092811956571,
    -0.9879170337375082,
    -0.9410724701743192,
    -0.7367941308725152,
    -0.13697518666748648,
    0.6115267257228122,
];

/// Both outputs for one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outputs {
    /// The input with its phase moved.
    pub real: f32,
    /// The same, 90 degrees behind `real` over the band.
    pub imaginary: f32,
}

impl Outputs {
    /// `sqrt(real² + imaginary²)`: the input's amplitude, without the ripple
    /// of a rectifier.
    #[inline]
    pub fn envelope(self) -> f32 {
        self.real.hypot(self.imaginary)
    }
}

/// One chain of first-order all-pass sections in transposed form, with
/// `f64` state: a coefficient near -1 puts a pole near 1, where `f32`
/// state loses precision.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Chain {
    state: [f64; SECTIONS],
}

impl Chain {
    /// Runs `x` through every section: `y = a x + s`, then `s = x - a y`,
    /// which is `(a + z^-1) / (1 + a z^-1)`. A state below [`FLUSH`] is
    /// cleared, so silence in settles to exact zeros.
    #[inline]
    fn tick(&mut self, mut x: f64, coefficients: &[f64; SECTIONS]) -> f64 {
        for (state, &a) in self.state.iter_mut().zip(coefficients) {
            let y = a * x + *state;
            *state = x - a * y;
            if state.abs() < f64::from(FLUSH) {
                *state = 0.0;
            }
            x = y;
        }
        x
    }
}

/// The running state of the pair.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hilbert {
    real: Chain,
    imaginary: Chain,
}

impl Hilbert {
    /// Creates a pair with cleared state.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears the pair's memory.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Processes one sample. `input` must be finite.
    #[inline]
    pub fn tick(&mut self, input: f32) -> Outputs {
        let x = f64::from(input);
        Outputs {
            real: self.real.tick(x, &REAL) as f32,
            imaginary: self.imaginary.tick(x, &IMAGINARY) as f32,
        }
    }
}

#[cfg(test)]
mod tests;
