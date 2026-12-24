//! Bit and rate reduction: a sample-and-hold driven by a phase, with jitter
//! on each hold's length; rounding to a step of `2^(1 - bits)`; and
//! triangular dither, one draw per taken sample. Built from first
//! principles, as `docs/design/shapers.md`, rules 17 to 22, gives
//! them. The dither's density follows from the sum of two uniform
//! values (Lipshitz, Wannamaker, and Vanderkooy, "Quantization and Dither: A
//! Theoretical Survey", J. Audio Eng. Soc. 40(5), 1992, not read; the
//! property used is elementary). Explainer:
//! `docs/learn/distortion-and-aliasing.md`.
//!
//! ```
//! use kudelma_dsp::reduce::{Hold, round_to, step_size};
//!
//! // A 1 kHz rate at 48 kHz holds every sample for 48 frames.
//! let mut hold = Hold::new(1);
//! let step = Hold::step(1_000.0, 48_000.0);
//! let taken: Vec<bool> = (0..96).map(|_| hold.tick(step, 0.0)).collect();
//! assert!(taken[0] && taken[48]);
//! assert_eq!(taken.iter().filter(|t| **t).count(), 2);
//! // 8 bits round to multiples of 2^-7.
//! assert_eq!(round_to(0.3, step_size(8.0)), 38.0 / 128.0);
//! ```

use crate::random::Rng;

/// How far below 1 the phase may stand and still take a sample (rule 18).
/// A sum of six steps of `1/6` lands a hair below 1 in `f64`, and a hold
/// one frame too long would follow.
pub const TAKE_TOLERANCE: f64 = 1e-9;

/// The sample-and-hold of rule 18, with the jitter of rule 20. A phase in
/// `f64` decides when to take a sample. Each frame it checks first, then
/// grows, so with the phase starting at 1 the first frame is taken and every
/// hold, the first included, has the same length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    phase: f64,
    /// The jitter draw for the running hold, from -1 up to 1: `r` of rule 20.
    spread: f64,
    rng: Rng,
    seed: u32,
}

impl Hold {
    /// A hold whose next frame is taken, with its jitter stream started from
    /// `seed`.
    #[inline]
    pub fn new(seed: u32) -> Self {
        Self {
            phase: 1.0,
            spread: 0.0,
            rng: Rng::new(seed),
            seed,
        }
    }

    /// Back to the state of `new` with the same seed: the next frame is
    /// taken, and the jitter stream starts again (rule 25).
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new(self.seed);
    }

    /// Starts the jitter stream again from `seed`, and keeps the phase: a
    /// copy that finds itself on another channel or voice (rule 22).
    #[inline]
    pub fn restart(&mut self, seed: u32) {
        self.rng = Rng::new(seed);
        self.seed = seed;
    }

    /// The nominal step per frame for a rate: `rate / f_s`. The rate is
    /// finite and not below 0, and the sample rate is above 0.
    #[inline]
    pub fn step(rate_hz: f32, sample_rate: f32) -> f64 {
        debug_assert!(rate_hz.is_finite() && rate_hz >= 0.0, "rate {rate_hz}");
        debug_assert!(
            sample_rate.is_finite() && sample_rate > 0.0,
            "sample rate {sample_rate}"
        );
        f64::from(rate_hz) / f64::from(sample_rate)
    }

    /// One frame, at the nominal `step` and `jitter` from 0 to 1. Returns
    /// true when this frame takes a sample. A taken frame draws the jitter
    /// for the next hold, whatever `jitter` is, so the stream does not
    /// depend on the setting. The factor `k = 1 / (1 + 0.5 jitter r)` is
    /// worked out each frame from that draw and the current `jitter`, as
    /// the step is from the current rate, so a turn acts on the next frame.
    /// The phase grows by `min(1, step k)`. A nominal step of 1 or more
    /// takes every frame, before `k`, so jitter cannot stretch a hold at or
    /// above the sample rate. `step` is finite and not below 0.
    #[inline]
    pub fn tick(&mut self, step: f64, jitter: f32) -> bool {
        debug_assert!(step.is_finite() && step >= 0.0, "step {step}");
        debug_assert!((0.0..=1.0).contains(&jitter), "jitter {jitter}");
        let taken = self.phase >= 1.0 - TAKE_TOLERANCE;
        if taken {
            self.phase -= 1.0;
            self.spread = 2.0 * f64::from(self.rng.draw()) - 1.0;
        }
        self.phase += if step >= 1.0 {
            1.0
        } else {
            let k = 1.0 / (1.0 + 0.5 * f64::from(jitter) * self.spread);
            (step * k).min(1.0)
        };
        taken
    }
}

/// The step for `bits`: `q = 2^(1 - bits)` (rule 19). `bits` need not be
/// whole, so a turn of the knob moves smoothly. At whole bits the step is
/// exactly a power of two: the whole part is a product of twos, and the
/// fraction's `2^0` is 1. `bits` is finite.
#[inline]
pub fn step_size(bits: f32) -> f32 {
    debug_assert!(bits.is_finite(), "bits {bits}");
    let exponent = 1.0 - bits;
    let whole = exponent.floor();
    2.0_f32.powi(whole as i32) * (exponent - whole).exp2()
}

/// `x` rounded to the nearest multiple of `q`, half away from 0 (rule 19).
/// Silence stays silence, and values past ±1 are rounded, not clipped. `x`
/// is finite, and `q` is finite and above 0. The sum is worked in `f64`, so
/// `x / q` cannot overflow for any finite `x`; at whole bits `q` is a power
/// of two, so the result is the same as in `f32` wherever that does not
/// overflow.
#[inline]
pub fn round_to(x: f32, q: f32) -> f32 {
    debug_assert!(x.is_finite(), "x {x}");
    debug_assert!(q.is_finite() && q > 0.0, "q {q}");
    let q = f64::from(q);
    (q * (f64::from(x) / q).round()) as f32
}

/// Triangular dither (rule 21): the sum of two uniform values from `-q/2`
/// to `q/2`, from its own seeded stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dither {
    rng: Rng,
    seed: u32,
}

impl Dither {
    /// A dither whose stream starts from `seed`.
    #[inline]
    pub fn new(seed: u32) -> Self {
        Self {
            rng: Rng::new(seed),
            seed,
        }
    }

    /// Back to the state of `new` with the same seed.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new(self.seed);
    }

    /// Starts the stream again from `seed` (rule 22).
    #[inline]
    pub fn restart(&mut self, seed: u32) {
        *self = Self::new(seed);
    }

    /// The next value for the step `q`, from `-q` up to `q`. A caller draws
    /// once per taken sample, so a hold stays flat. `q` is finite and
    /// above 0.
    #[inline]
    pub fn draw(&mut self, q: f32) -> f32 {
        debug_assert!(q.is_finite() && q > 0.0, "q {q}");
        let (a, b) = (self.rng.draw(), self.rng.draw());
        q * (a + b - 1.0)
    }
}

#[cfg(test)]
mod tests;
