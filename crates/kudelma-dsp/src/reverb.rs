//! The parts of a reverb built on a feedback delay network (FDN): the feedback
//! matrix, the absorption filters that set the decay and the damping, prime
//! line lengths, the input diffusers, stratified early reflections, and the
//! network itself ([reverb, rules 5 to 16](../../docs/design/reverb.md)). And
//! a spring, which is no network: two loops per side of stretched all-passes
//! ([rule 17](../../docs/design/reverb.md), in [`spring`]).
//!
//! Each part takes plain numbers. Which numbers make a room or a hall is the
//! module's (`core.fx.reverb`).
//!
//! Sources:
//! - J. O. Smith III, *Physical Audio Signal Processing*, CCRMA, Stanford
//!   University, online book: "Feedback Delay Networks", "Householder Feedback
//!   Matrix", "Choice of Delay Lengths", "Achieving Desired Reverberation
//!   Times", "Schroeder Allpass Sections", and "Early Reflections".
//! - J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters",
//!   J. Audio Eng. Soc. 45(9), 1997, sections 1.3.1, 1.3.2, and 1.3.7.
//!
//! ```
//! use kudelma_dsp::reverb::{Absorber, LINES, mix};
//!
//! // A line of 4800 samples at 48 kHz, a 2 s decay, no damping: each pass
//! // takes 10^(-3 × 0.1 / 2) of the level, so 20 passes fall 60 dB.
//! let absorption = Absorber::new(48_000.0).absorption(4800.0, 2.0, 0.0);
//! assert!((absorption.gain - 10f64.powf(-0.15)).abs() < 1e-12);
//! // The matrix keeps energy: the sum of squares doubles, before its 1/√2.
//! let mixed = mix([1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
//! let energy: f32 = mixed.iter().map(|x| x * x).sum();
//! assert!((energy - 2.0).abs() < 1e-6 && mixed.len() == LINES);
//! ```

use crate::filter::svf::Coefficients;
use core::f64::consts::{LN_10, PI};

mod diffuser;
mod network;
mod primes;
pub mod spring;
mod taps;

pub use diffuser::{Diffuser, STAGES};
pub use network::{Fdn, Settings};
pub use primes::PrimeTable;
pub use taps::{EarlyReflections, MOST_TAPS, Taps, tap_level};

/// The lines in the network.
pub const LINES: usize = 8;

/// The gain at which each side's input enters its four lines: 24 dB below a
/// network fed at 1/2, so the lines stay below the soft limit's knee (rule 5).
pub const INPUT_GAIN: f32 = 1.0 / 32.0;

/// The gain on each side's sum of eight reads: 16/√8, which with the input's
/// 1/32 gives the level of a network fed at 1/2 and read at 1/√8 (rule 5).
pub const OUTPUT_GAIN: f32 = 4.0 * core::f32::consts::SQRT_2;

/// The sign of each line in the left side's output: row 1 of the 8 × 8
/// Hadamard matrix (rule 5).
pub const LEFT_SIGNS: [f32; LINES] = hadamard_row(1);

/// The sign of each line in the right side's output: row 2 of the 8 × 8
/// Hadamard matrix, orthogonal to the left's (rule 5).
pub const RIGHT_SIGNS: [f32; LINES] = hadamard_row(2);

/// The frequency at which damping sets its decay target, in Hz (rule 11).
pub const DAMPING_HZ: f64 = 5000.0;

/// The lowest cutoff the absorption's low-pass takes, in Hz (rule 11).
pub const LOWEST_CUTOFF_HZ: f64 = 1000.0;

/// The most the low-pass's integrator gain, `tan(π f_c / f_s)`, may be. As
/// damping nears 0 the gain grows without bound and the low-pass nears a plain
/// pass, so this holds it finite and keeps the change continuous (rule 11).
pub const MOST_INTEGRATOR_GAIN: f64 = 1e4;

/// The damping of a 12 dB/octave Butterworth SVF: `1 / Q` with Q = 1/√2.
pub const BUTTERWORTH: f32 = core::f32::consts::SQRT_2;

/// Row `row` of the 8 × 8 Hadamard matrix: the sign for line j is `(-1)` to
/// the number of bits that `row` and j share.
const fn hadamard_row(row: usize) -> [f32; LINES] {
    let mut signs = [1.0; LINES];
    let mut line = 0;
    while line < LINES {
        if (row & line).count_ones() % 2 == 1 {
            signs[line] = -1.0;
        }
        line += 1;
    }
    signs
}

/// Mixes the eight absorbed reads through `H_2 ⊗ A_4`, without the 1/√2 of
/// the normalised `H_2`, which the caller folds into the absorption gains
/// (rule 5). `A_4 = I - (1/2) 1 1ᵀ` takes 7 additions and one multiply on each
/// half, and `H_2` the sum and the difference of the halves: 22 additions.
#[inline]
#[must_use]
pub fn mix(h: [f32; LINES]) -> [f32; LINES] {
    let half = |a: f32, b: f32, c: f32, d: f32| {
        let s = 0.5 * (a + b + c + d);
        [a - s, b - s, c - s, d - s]
    };
    let low = half(h[0], h[1], h[2], h[3]);
    let high = half(h[4], h[5], h[6], h[7]);
    [
        low[0] + high[0],
        low[1] + high[1],
        low[2] + high[2],
        low[3] + high[3],
        low[0] - high[0],
        low[1] - high[1],
        low[2] - high[2],
        low[3] - high[3],
    ]
}

/// Line i of eight runs from `shortest` to `longest` in geometric steps:
/// `shortest × (longest / shortest)^(i / 7)` (rule 7). The units are the
/// caller's.
#[inline]
#[must_use]
pub fn geometric(shortest: f64, longest: f64) -> [f64; LINES] {
    let ratio = longest / shortest;
    core::array::from_fn(|i| shortest * ratio.powf(i as f64 / (LINES - 1) as f64))
}

/// One line's absorption filter: the gain g′ at low frequencies, and the
/// low-pass after it, if there is one (rule 11).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Absorption {
    /// The gain at 0 Hz, below 1.
    pub gain: f64,
    /// The low-pass's integrator gain `tan(π f_c / f_s)`, or `None` at damping
    /// 0, where the filter is the gain alone.
    pub integrator_gain: Option<f64>,
}

impl Absorption {
    /// The low-pass's settings. At damping 0 they are those of the highest
    /// cutoff, whose state then follows its input closely, so damping leaving
    /// 0 does not step.
    #[inline]
    #[must_use]
    pub fn coefficients(&self) -> Coefficients {
        let g = self.integrator_gain.unwrap_or(MOST_INTEGRATOR_GAIN);
        Coefficients::from_gain(g as f32, BUTTERWORTH)
    }
}

/// Works out absorption filters at one sample rate. The tangents it needs are
/// taken once, at `new`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Absorber {
    sample_rate: f64,
    /// `tan(π × 5 kHz / f_s)`.
    at_damping_hz: f64,
    /// `tan(π × 1 kHz / f_s)`, the lowest integrator gain.
    lowest: f64,
}

impl Absorber {
    /// An absorber for `sample_rate`, which must be above 10 kHz so that
    /// 5 kHz is below half of it. A debug build asserts it.
    #[inline]
    #[must_use]
    pub fn new(sample_rate: f64) -> Self {
        debug_assert!(
            sample_rate > 2.0 * DAMPING_HZ,
            "sample rate {sample_rate} Hz is not above 10 kHz"
        );
        Self {
            sample_rate,
            at_damping_hz: (PI * DAMPING_HZ / sample_rate).tan(),
            lowest: (PI * LOWEST_CUTOFF_HZ / sample_rate).tan(),
        }
    }

    /// The filter for a pass of `length` samples, so that every pass falls
    /// 60 dB in `decay` seconds at low frequencies, and at 5 kHz in
    /// `decay × (1 - 0.9 × damping)` where the 1 kHz floor allows. `damping`
    /// runs from 0 to 1 (rule 11).
    ///
    /// The low-pass is a Butterworth SVF whose gain at 5 kHz is ρ, relative to
    /// the gain at 0 Hz. Its bilinear form gives
    /// `tan(π f_c / f_s) = tan(π × 5 kHz / f_s) / (1 / ρ² - 1)^(1/4)`. The
    /// term `1 / ρ² - 1` is `exp_m1(6 ln(10) × M / f_s × (1 / T60_high -
    /// 1 / decay))` in `f64`, which keeps its precision when ρ is near 1. The
    /// gain g′ counts the low-pass's delay at 0 Hz, `√2 / (2 tan(π f_c / f_s))`.
    #[inline]
    #[must_use]
    pub fn absorption(&self, length: f64, decay: f64, damping: f64) -> Absorption {
        let fall = -3.0 * LN_10 / (self.sample_rate * decay);
        if damping <= 0.0 {
            return Absorption {
                gain: (fall * length).exp(),
                integrator_gain: None,
            };
        }
        let high = decay * (1.0 - 0.9 * damping.min(1.0));
        let exponent = 6.0 * LN_10 * length / self.sample_rate * (1.0 / high - 1.0 / decay);
        let term = exponent.exp_m1();
        let g = (self.at_damping_hz / term.sqrt().sqrt()).clamp(self.lowest, MOST_INTEGRATOR_GAIN);
        let delay = core::f64::consts::SQRT_2 / (2.0 * g);
        Absorption {
            gain: (fall * (length + delay)).exp(),
            integrator_gain: Some(g),
        }
    }
}

#[cfg(test)]
mod tests;
