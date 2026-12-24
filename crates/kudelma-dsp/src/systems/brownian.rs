//! A particle in a box from -1 to 1 that wanders smoothly.
//!
//! Random pushes change its velocity, and drag pulls the velocity back toward
//! rest: the velocity is an Ornstein-Uhlenbeck process (G. E. Uhlenbeck and
//! L. S. Ornstein, "On the Theory of the Brownian Motion", Physical Review
//! 36(5), 1930). Each step uses the exact update of D. T. Gillespie, "Exact
//! numerical simulation of the Ornstein-Uhlenbeck process and its integral",
//! Physical Review E 54(2), 1996, equations 3.3 to 3.5a:
//!
//! `v <- a v + s sqrt(1 - a^2) n`, with `a = exp(-dt / glide)`,
//!
//! where `s` is the velocity's standard deviation once settled and `n` a
//! random number with mean 0 and variance 1. So the velocity settles to the
//! same spread at any sample rate. The position adds `v dt` each step (first
//! principles), and the walls at -1 and 1 reflect it: past 1, the position
//! comes back by its overshoot and the velocity turns round.
//!
//! `n` is the sum of four seeded uniform draws, scaled to variance 1: the
//! Irwin-Hall distribution, close to a normal and bounded at about 3.5. It
//! needs only exact arithmetic. `a` takes one `exp` when a setting changes:
//! the system is not chaotic, so a last-bit difference between machines does
//! not grow.
//!
//! ```
//! use kudelma_dsp::random::Rng;
//! use kudelma_dsp::systems::brownian::{Brownian, Settings};
//!
//! let settings = Settings::new(0.2, 0.5, 48_000.0);
//! let mut particle = Brownian::new(Rng::new(7));
//! for _ in 0..48_000 {
//!     let (position, _velocity) = particle.tick(&settings);
//!     assert!((-1.0..=1.0).contains(&position));
//! }
//! ```

use crate::random::Rng;

/// `sqrt(3)`: the scale that gives the sum of four uniform draws, less 2,
/// a variance of 1. Each draw's variance is 1/12, so the sum's is 1/3.
const UNIT_VARIANCE: f64 = 1.732_050_807_568_877_2;

/// The step's numbers, computed when a setting changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How much of the velocity is left after one step, `exp(-dt / glide)`.
    keep: f64,
    /// How large one step's push is.
    push: f64,
    /// One step, in seconds.
    dt: f64,
    /// The largest velocity, so a wild setting cannot run away.
    most: f64,
}

impl Settings {
    /// Settings for a settled velocity spread of `speed` (units of position
    /// per second, above 0) and a drag time of `glide_seconds` (above 0), at
    /// `sample_rate`.
    #[inline]
    pub fn new(speed: f64, glide_seconds: f64, sample_rate: f32) -> Self {
        let dt = 1.0 / f64::from(sample_rate.max(1.0));
        let speed = if speed.is_finite() { speed.max(0.0) } else { 0.0 };
        let glide = if glide_seconds.is_finite() {
            glide_seconds.max(1e-6)
        } else {
            1.0
        };
        let keep = (-dt / glide).exp();
        Self {
            keep,
            push: speed * (1.0 - keep * keep).sqrt(),
            dt,
            most: 10.0 * speed,
        }
    }
}

/// The particle: its place, its velocity, and its random stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Brownian {
    position: f64,
    velocity: f64,
    rng: Rng,
}

impl Brownian {
    /// A particle at rest in the middle, with pushes from `rng`.
    #[inline]
    pub fn new(rng: Rng) -> Self {
        Self {
            position: 0.0,
            velocity: 0.0,
            rng,
        }
    }

    /// Back to rest in the middle, with the pushes from `rng`.
    #[inline]
    pub fn restart(&mut self, rng: Rng) {
        *self = Self::new(rng);
    }

    /// Takes its pushes from `rng` from now on, leaving the particle where it
    /// is.
    #[inline]
    pub fn reseed(&mut self, rng: Rng) {
        self.rng = rng;
    }

    /// A random number with mean 0 and variance 1.
    #[inline]
    fn normal(&mut self) -> f64 {
        let sum: f64 = (0..4).map(|_| f64::from(self.rng.draw())).sum();
        (sum - 2.0) * UNIT_VARIANCE
    }

    /// The position (-1 to 1) and velocity now, then one step on.
    #[inline]
    pub fn tick(&mut self, settings: &Settings) -> (f64, f64) {
        let now = (self.position, self.velocity);
        let n = self.normal();
        let velocity = settings.keep * self.velocity + settings.push * n;
        let mut velocity = velocity.clamp(-settings.most, settings.most);
        let mut position = self.position + velocity * settings.dt;
        if position > 1.0 {
            position = 2.0 - position;
            velocity = -velocity;
        } else if position < -1.0 {
            position = -2.0 - position;
            velocity = -velocity;
        }
        self.position = position.clamp(-1.0, 1.0);
        self.velocity = velocity;
        now
    }
}

#[cfg(test)]
mod tests;
