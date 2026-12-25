//! A seeded random stream, for anything that must play the same on every load.
//!
//! The stream is xorshift32 (G. Marsaglia, "Xorshift RNGs", Journal of
//! Statistical Software 8(14), 2003). Its shifts are 13, 17, and 5, one of the
//! full-period triples. Xorshift is poor just after a small seed:
//! seeds 1 and 2 begin with small, similar values. So the start state goes
//! through the 32-bit finaliser of MurmurHash3 (A. Appleby, public domain),
//! which spreads similar words apart. Each input bit changes about half of the
//! output bits.
//!
//! ```
//! use kudelma_dsp::random::Rng;
//!
//! let (mut a, mut b) = (Rng::new(42), Rng::new(42));
//! let first = a.draw();
//! assert!((0.0..1.0).contains(&first));
//! assert_eq!(b.draw(), first);
//! ```

/// One xorshift32 step: moves `state` on and returns the new value. `state` must
/// not be 0, because 0 only ever gives 0.
#[inline]
pub fn xorshift32(state: &mut u32) -> u32 {
    debug_assert!(*state != 0, "xorshift32 stays at 0 forever");
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

/// A seeded stream of numbers from 0 up to but not including 1. The same word
/// gives the same numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rng(u32);

impl Rng {
    /// A stream started from `word`, which can be any value. Similar words give
    /// unrelated streams.
    #[inline]
    pub fn new(word: u32) -> Self {
        let mut x = word;
        x ^= x >> 16;
        x = x.wrapping_mul(0x85EB_CA6B);
        x ^= x >> 13;
        x = x.wrapping_mul(0xC2B2_AE35);
        x ^= x >> 16;
        // The finaliser maps exactly one word to 0, where xorshift would stay.
        Self(x.max(1))
    }

    /// A stream started from a 64-bit `word`, folded to 32 bits by
    /// [`fold_wide`]. Two words give the same stream only when their folds
    /// match: by chance, about 1 in 2^32 for any pair, because the stream
    /// keeps 32 bits of state.
    #[inline]
    pub fn from_wide(word: u64) -> Self {
        Self::new(fold_wide(word))
    }

    /// The next value, from 0 up to but not including 1. Only the top 24 bits
    /// are used: an `f32` holds them exactly, so the result cannot round up to
    /// 1, and a chance of 1 always passes.
    #[inline]
    pub fn draw(&mut self) -> f32 {
        (xorshift32(&mut self.0) >> 8) as f32 / (1u32 << 24) as f32
    }

    /// The next value as a whole 32-bit number, never 0. For a chance too
    /// small for [`draw`](Self::draw), whose steps are 1 / 2^24: an event of
    /// chance p happens when the word is below `p × 2^32`, to within 1 /
    /// 2^32.
    #[inline]
    pub fn word(&mut self) -> u32 {
        xorshift32(&mut self.0)
    }
}

/// The 64-bit finaliser of MurmurHash3 (A. Appleby, public domain): a
/// one-to-one mix in which each input bit changes about half of the output
/// bits.
#[inline]
pub const fn fmix64(word: u64) -> u64 {
    let mut x = word;
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    x = x.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    x ^= x >> 33;
    x
}

/// A 64-bit word mixed by [`fmix64`] and folded to 32 bits, the top half
/// XORed into the bottom. Every input bit reaches every output bit, so
/// words that differ only in their top half still fold apart. For a stream
/// ([`Rng::from_wide`]) or an algorithm that takes a 32-bit seed word.
#[inline]
pub const fn fold_wide(word: u64) -> u32 {
    let x = fmix64(word);
    (x ^ (x >> 32)) as u32
}

/// A slow random motion from -1 to 1: a seeded value drawn once a period,
/// joined to the next by a raised cosine, so it has no corner. A tape's wow
/// takes it with a period of 1 s (delay-effect.md, rule 20), and the Reverb's
/// Spring with a period of 0.5 s (reverb.md, rule 17).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drift {
    /// How far through the period between two values, from 0 to 1.
    along: f64,
    /// The value the period started at, from -1 to 1.
    from: f64,
    /// The value the period ends at, from -1 to 1.
    to: f64,
    rng: Rng,
    /// The seed, kept for a reset.
    seed: u32,
    /// How far one frame moves through a period.
    step: f64,
}

impl Drift {
    /// A drift from `seed` with a new value every `period` seconds at
    /// `sample_rate`. A period of 1 s steps by exactly `1 / sample_rate`.
    #[inline]
    pub fn new(seed: u32, period: f64, sample_rate: f32) -> Self {
        let mut drift = Self {
            along: 0.0,
            from: 0.0,
            to: 0.0,
            rng: Rng::new(seed),
            seed,
            step: 1.0 / (period * f64::from(sample_rate)),
        };
        drift.reset();
        drift
    }

    /// Starts again from the seed.
    #[inline]
    pub fn reset(&mut self) {
        self.rng = Rng::new(self.seed);
        self.along = 0.0;
        self.from = self.draw();
        self.to = self.draw();
    }

    /// Takes a new seed and keeps the place: the motion goes on to the value
    /// it was moving to, and the values after that come from `seed`. So a
    /// seed changed while it plays makes no step.
    #[inline]
    pub fn reseed(&mut self, seed: u32) {
        self.seed = seed;
        self.rng = Rng::new(seed);
    }

    /// A random value from -1 to 1.
    #[inline]
    fn draw(&mut self) -> f64 {
        f64::from(self.rng.draw()) * 2.0 - 1.0
    }

    /// The value now, from -1 to 1, then one frame on.
    #[inline]
    pub fn tick(&mut self) -> f64 {
        let joined = self.from + (self.to - self.from) * (1.0 - (core::f64::consts::PI * self.along).cos()) / 2.0;
        self.along += self.step;
        if self.along >= 1.0 {
            self.along -= 1.0;
            self.from = self.to;
            self.to = self.draw();
        }
        joined
    }
}

#[cfg(test)]
mod tests;
