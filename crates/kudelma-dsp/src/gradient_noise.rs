//! Seeded gradient noise in one dimension, and layers of it.
//!
//! Gradient noise gives a random slope at each whole number, a lattice
//! point, and blends the two lines through the nearest points (K. Perlin,
//! "An Image Synthesizer", SIGGRAPH 1985). The blend is the fade
//! `6t^5 - 15t^4 + 10t^3`, whose first and second derivatives are 0 at both
//! ends, so the curve has no kink and no jump in its curvature at a lattice
//! point (K. Perlin, "Improving Noise", SIGGRAPH 2002). The value at every
//! lattice point is 0.
//!
//! [`Fbm`] adds layers of it, each twice as fast and half as tall as the one
//! before: fractional Brownian motion, "Fractal noise" in the module
//! catalogue (MT-MOD-10).
//!
//! Everything here uses only `+`, `-`, `*`, `/`, and `floor` on `f64`, which
//! IEEE 754 rounds the same way on every machine, so the same seed gives the
//! same bits everywhere. The slopes come from mixing the seed, the layer,
//! and the lattice point's number with the finaliser of MurmurHash3, as
//! [`crate::random::Rng`] does.
//!
//! ```
//! use kudelma_dsp::gradient_noise::{Fbm, gradient_noise};
//!
//! assert_eq!(gradient_noise(7, 0, 3, 0.0), 0.0);
//! let mut a = Fbm::new(7);
//! let mut b = Fbm::new(7);
//! let first = a.tick(0.01, 4);
//! assert_eq!(b.tick(0.01, 4), first);
//! assert!((-1.0..=1.0).contains(&first));
//! ```

/// The most layers [`Fbm`] adds.
pub const MOST_LAYERS: u32 = 8;

/// The 32-bit finaliser of MurmurHash3 (A. Appleby, public domain): every
/// input bit changes about half of the output bits.
#[inline]
fn mix(word: u32) -> u32 {
    let mut x = word;
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    x
}

/// The slope at lattice point `point` of `layer` for `seed`, from -1 up to
/// but not including 1. Two mixes, so neighbouring points, layers, and seeds
/// give unrelated slopes.
#[inline]
pub fn slope(seed: u32, layer: u32, point: u32) -> f64 {
    let word = mix(mix(seed ^ layer.wrapping_mul(0x9E37_79B9)) ^ point);
    // The top 24 bits, so the value is exact in `f32` too.
    f64::from(word >> 8) / f64::from(1u32 << 23) - 1.0
}

/// The fade from 0 to 1: `6t^5 - 15t^4 + 10t^3`, for `t` from 0 to 1.
#[inline]
pub fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Gradient noise of `layer` for `seed`, at `along` (0 to 1) past lattice
/// point `point`. From -1/2 to 1/2; 0 at every lattice point.
#[inline]
pub fn gradient_noise(seed: u32, layer: u32, point: u32, along: f64) -> f64 {
    debug_assert!((0.0..1.0).contains(&along), "along must be 0 to 1, got {along}");
    let left = slope(seed, layer, point) * along;
    let right = slope(seed, layer, point.wrapping_add(1)) * (along - 1.0);
    left + (right - left) * fade(along)
}

/// Layers of gradient noise, each twice as fast and half as tall as the last,
/// summed and scaled so the result stays from -1 to 1.
///
/// The position is a lattice point and a fraction of the first layer. Layer
/// `k` reads the position times `2^k`, which `f64` computes exactly, so every
/// layer stays in step with the first at any speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fbm {
    seed: u32,
    /// The first layer's lattice point. Wraps after 2^32 points.
    point: u32,
    /// How far past `point`, from 0 to 1.
    along: f64,
}

impl Fbm {
    /// Noise for `seed`, at the start of its curve.
    #[inline]
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            point: 0,
            along: 0.0,
        }
    }

    /// The seed the slopes come from.
    #[inline]
    pub fn seed(&self) -> u32 {
        self.seed
    }

    /// Takes a new seed. The position stays.
    #[inline]
    pub fn set_seed(&mut self, seed: u32) {
        self.seed = seed;
    }

    /// Back to the start of the curve, with the same seed.
    #[inline]
    pub fn reset(&mut self) {
        self.point = 0;
        self.along = 0.0;
    }

    /// The value now with `layers` layers (1 to [`MOST_LAYERS`]), from -1 to
    /// 1.
    #[inline]
    pub fn value(&self, layers: u32) -> f64 {
        let layers = layers.clamp(1, MOST_LAYERS);
        let (mut sum, mut heights, mut height, mut scale) = (0.0, 0.0, 1.0, 1.0);
        for layer in 0..layers {
            let scaled = self.along * scale;
            let whole = scaled.floor();
            // `whole` is below 2^layers, so the cast is exact.
            let point = (self.point << layer).wrapping_add(whole as u32);
            sum += height * gradient_noise(self.seed, layer, point, scaled - whole);
            heights += height;
            height *= 0.5;
            scale *= 2.0;
        }
        // One layer's noise is at most 1/2, so the sum is at most
        // `heights / 2`.
        2.0 * sum / heights
    }

    /// The value now with `layers` layers, then moves on by `step` lattice
    /// points of the first layer (0 or more; a step of 1 or more skips whole
    /// points).
    #[inline]
    pub fn tick(&mut self, step: f64, layers: u32) -> f64 {
        debug_assert!(step.is_nan() || step >= 0.0, "step must not be negative, got {step}");
        let value = self.value(layers);
        // A NaN or infinite step moves nothing, so the state stays finite.
        let step = if step.is_finite() { step.max(0.0) } else { 0.0 };
        let along = self.along + step;
        let whole = along.floor();
        // Wrapping is the point: the curve repeats after 2^32 points.
        self.point = self.point.wrapping_add(whole as u64 as u32);
        self.along = along - whole;
        value
    }
}

#[cfg(test)]
mod tests;
