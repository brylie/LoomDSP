//! The logistic map as a modulation source: one knob, Chaos, moves it from
//! one settled value, through cycles of 2, 4, and 8, into chaos (R. M. May,
//! "Simple Mathematical Models with Very Complicated Dynamics", *Nature*
//! 261, 1976; S. H. Strogatz, *Nonlinear Dynamics and Chaos*, 2nd ed., 2015,
//! chapter 10).
//!
//! Chaos maps to `r = 2.8 + 1.2 × chaos`. Below `r = 3` (Chaos 1/6) the
//! value settles on `1 − 1/r`. At 3 it starts a cycle of 2, at
//! `1 + sqrt(6)` (about 3.449) a cycle of 4, at about 3.544 a cycle of 8,
//! and from about 3.5699 (M. J. Feigenbaum, "Quantitative Universality for
//! a Class of Nonlinear Transformations", 1978) it is chaotic. At `r = 4`
//! it fills the whole range. Below `r = 1` the map dies to 0, which is no use
//! as a source, so Chaos starts at 2.8.
//!
//! Only `*` and `-` are used, so every machine gives the same bits.
//!
//! ```
//! use kudelma_dsp::systems::iterated_map::{IteratedMap, r};
//!
//! // At Chaos 0, r = 2.8 and the value settles on 1 − 1/2.8.
//! let mut map = IteratedMap::new(0.5);
//! for _ in 0..200 {
//!     map.step(0.0);
//! }
//! assert!((map.value() - (1.0 - 1.0 / r(0.0))).abs() < 1e-9);
//! ```

use super::logistic::Logistic;

/// The lowest `r`, at Chaos 0.
pub const LOWEST_R: f64 = 2.8;

/// How far `r` rises across Chaos, to 4 at Chaos 1.
pub const R_SPAN: f64 = 1.2;

/// `r` for a Chaos from 0 to 1. A Chaos that is not finite counts as 1.
#[inline]
pub fn r(chaos: f64) -> f64 {
    let chaos = if chaos.is_finite() { chaos.clamp(0.0, 1.0) } else { 1.0 };
    LOWEST_R + R_SPAN * chaos
}

/// The logistic map, started from a chosen value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IteratedMap {
    map: Logistic,
}

impl IteratedMap {
    /// A map at `start`, held off 0 and 1 by
    /// [`FLOOR`](super::logistic::FLOOR).
    #[inline]
    pub fn new(start: f64) -> Self {
        Self {
            map: Logistic::new(start),
        }
    }

    /// Puts the value back at `start`.
    #[inline]
    pub fn reset(&mut self, start: f64) {
        self.map = Logistic::new(start);
    }

    /// The value now, from 0 to 1.
    #[inline]
    pub fn value(&self) -> f64 {
        self.map.value()
    }

    /// One step at `chaos`, giving the new value.
    #[inline]
    pub fn step(&mut self, chaos: f64) -> f64 {
        self.map.step(r(chaos))
    }
}

#[cfg(test)]
mod tests;
