//! The logistic map, `x → r x (1 − x)`: one line that settles, doubles its
//! period again and again, and turns chaotic as `r` rises (R. M. May,
//! "Simple Mathematical Models with Very Complicated Dynamics", *Nature* 261,
//! 1976). For `r` from 0 to 4 it maps 0 to 1 onto itself.
//!
//! In exact arithmetic the value reaches 0 only from 0 or 1, and stays there
//! for ever. In floating point, rounding can land on 1 (for example from 0.5
//! at r = 4), or a long run at a low `r` can shrink to 0, and the map would
//! then be silent at every `r`. So the value is held in [`FLOOR`] to
//! `1 − FLOOR`: near 0 it behaves as the theory says, and it can always
//! leave again when `r` rises.

/// The least distance the value keeps from 0 and from 1: 2^−32.
pub const FLOOR: f64 = 1.0 / 4_294_967_296.0;

/// The logistic map's state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Logistic {
    x: f64,
}

impl Logistic {
    /// A map at `x0`, held in 0 to 1.
    #[inline]
    pub fn new(x0: f64) -> Self {
        Self {
            x: if x0.is_finite() {
                x0.clamp(FLOOR, 1.0 - FLOOR)
            } else {
                0.5
            },
        }
    }

    /// The value now, from [`FLOOR`] to `1 − FLOOR`.
    #[inline]
    pub fn value(&self) -> f64 {
        self.x
    }

    /// One step with `r` held in 0 to 4. The value stays in [`FLOOR`] to
    /// `1 − FLOOR`. An `r` that is not a finite number leaves the value as it
    /// is.
    #[inline]
    pub fn step(&mut self, r: f64) -> f64 {
        if r.is_finite() {
            let r = r.clamp(0.0, 4.0);
            self.x = (r * self.x * (1.0 - self.x)).clamp(FLOOR, 1.0 - FLOOR);
        }
        self.x
    }
}

#[cfg(test)]
mod tests;
