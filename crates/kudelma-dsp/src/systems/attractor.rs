//! A point on a strange attractor: Lorenz's flow or Hénon's map, with one
//! control that moves each from a still point, through cycles, into chaos
//! (living-systems.md, Attractor).
//!
//! - **Lorenz** (E. N. Lorenz, "Deterministic Nonperiodic Flow", 1963) runs
//!   in fixed steps of [`LORENZ_STEP`] system time with the
//!   [`Stepper`] (rule 10). Chaos sets ρ from 14, where
//!   every path settles on one of two still points, to Lorenz's 28, where it
//!   never settles; the change happens near 24.74 (S. H. Strogatz,
//!   *Nonlinear Dynamics and Chaos*, 2nd ed., 2015, chapter 9). Its step
//!   event is each local maximum of `z`: the sequence of maxima is the one
//!   Lorenz studied, each one setting the next (Lorenz 1963).
//! - **Hénon** (M. Hénon, "A Two-Dimensional Mapping with a Strange
//!   Attractor", 1976) takes one step per event. Chaos sets `a` from 0.2,
//!   where the path settles on a still point (stable for `a` below about
//!   0.37 with `b = 0.3`), through cycles of 2, 4, and 8, to Hénon's 1.4
//!   (Strogatz, chapter 12).
//!
//! Only `+`, `-`, `*`, and `/` are used, so every machine walks the same path.
//!
//! ```
//! use kudelma_dsp::systems::attractor::Attractor;
//!
//! let mut a = Attractor::new();
//! let p = a.lorenz(1.0, 1.0);
//! assert!(p.x.is_finite() && p.z.is_finite());
//! ```

use super::flow::Stepper;
use super::henon::Henon;
use super::lorenz::Lorenz;

/// Lorenz's step, in units of its own time: 1/128. RK4 at this size keeps
/// Lorenz's path well within its rounding (W. H. Press et al., *Numerical Recipes*, 3rd ed., 2007, chapter 17).
pub const LORENZ_STEP: f64 = 1.0 / 128.0;

/// Lorenz's starting point: off the origin, which is a still point.
pub const LORENZ_START: [f64; 3] = [1.0, 1.0, 1.0];

/// Lorenz's ρ for a Chaos from 0 to 1: 14 to 28.
#[inline]
pub fn rho(chaos: f64) -> f64 {
    14.0 + 14.0 * clamp_unit(chaos)
}

/// Hénon's `a` for a Chaos from 0 to 1: 0.2 to 1.4.
#[inline]
pub fn henon_a(chaos: f64) -> f64 {
    0.2 + 1.2 * clamp_unit(chaos)
}

/// A value held to 0 to 1, with anything not finite as 1.
#[inline]
fn clamp_unit(v: f64) -> f64 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 1.0 }
}

/// Where the point is, in the system's own units, and whether a step event
/// happened.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// The first coordinate.
    pub x: f64,
    /// The second coordinate.
    pub y: f64,
    /// The third coordinate; 0 for Hénon, which has two.
    pub z: f64,
    /// True on a Hénon step, or at a local maximum of Lorenz's `z`.
    pub step: bool,
}

/// The two systems' states. Only the one in use moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attractor {
    lorenz: Stepper<3>,
    henon: Henon,
    /// The `z` Lorenz's read gave last.
    last_z: f64,
    /// Whether Lorenz's `z` was last seen rising.
    rising: bool,
}

impl Default for Attractor {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl Attractor {
    /// Both systems at their starts.
    #[inline]
    pub fn new() -> Self {
        Self {
            lorenz: Stepper::new(LORENZ_START),
            henon: Henon::new(0.0, 0.0),
            last_z: LORENZ_START[2],
            rising: false,
        }
    }

    /// Back to the starts.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Moves Lorenz's read on by `steps` steps of [`LORENZ_STEP`] at
    /// `chaos`. A `z` that turns from rising to falling is a step event.
    #[inline]
    pub fn lorenz(&mut self, steps: f64, chaos: f64) -> Point {
        let flow = Lorenz::with_rho(rho(chaos));
        let [x, y, z] = self.lorenz.advance(&flow, LORENZ_STEP, steps);
        let mut step = false;
        if z > self.last_z {
            self.rising = true;
        } else if z < self.last_z {
            step = self.rising;
            self.rising = false;
        }
        self.last_z = z;
        Point { x, y, z, step }
    }

    /// Where Lorenz's read is now, with no event.
    #[inline]
    pub fn lorenz_now(&self) -> Point {
        let [x, y, z] = self.lorenz.state();
        Point { x, y, z, step: false }
    }

    /// One step of Hénon's map at `chaos`, with `b = 0.3`.
    #[inline]
    pub fn henon(&mut self, chaos: f64) -> Point {
        let (x, y) = self.henon.step(henon_a(chaos), Henon::B);
        Point {
            x,
            y,
            z: 0.0,
            step: true,
        }
    }

    /// Where Hénon's map is now, with no event.
    #[inline]
    pub fn henon_now(&self) -> Point {
        let (x, y) = self.henon.value();
        Point {
            x,
            y,
            z: 0.0,
            step: false,
        }
    }
}

#[cfg(test)]
mod tests;
