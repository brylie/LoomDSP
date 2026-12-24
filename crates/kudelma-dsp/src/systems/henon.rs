//! Hénon's map: `x → 1 − a x² + y`, `y → b x`, a two-dimensional map with a
//! strange attractor at `a = 1.4`, `b = 0.3` (M. Hénon, "A Two-Dimensional
//! Mapping with a Strange Attractor", *Communications in Mathematical
//! Physics* 50, 1976).
//!
//! For some settings the path escapes to infinity. The map then starts
//! again from where it began, so it always stays in a bounded box.

/// How far from the origin the path may go before it counts as escaped.
pub const ESCAPE: f64 = 10.0;

/// Hénon's map's state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Henon {
    x: f64,
    y: f64,
    start: (f64, f64),
}

impl Henon {
    /// Hénon's own settings.
    pub const A: f64 = 1.4;
    /// Hénon's own settings.
    pub const B: f64 = 0.3;

    /// A map at `(x0, y0)`.
    #[inline]
    pub fn new(x0: f64, y0: f64) -> Self {
        let start = if x0.is_finite() && y0.is_finite() {
            (x0, y0)
        } else {
            (0.0, 0.0)
        };
        Self {
            x: start.0,
            y: start.1,
            start,
        }
    }

    /// The point now.
    #[inline]
    pub fn value(&self) -> (f64, f64) {
        (self.x, self.y)
    }

    /// One step. A point that escapes past [`ESCAPE`], or a setting that is
    /// not a finite number, starts the map again from its start.
    #[inline]
    pub fn step(&mut self, a: f64, b: f64) -> (f64, f64) {
        let x = 1.0 - a * self.x * self.x + self.y;
        let y = b * self.x;
        if x.is_finite() && y.is_finite() && x.abs() <= ESCAPE && y.abs() <= ESCAPE {
            (self.x, self.y) = (x, y);
        } else {
            (self.x, self.y) = self.start;
        }
        (self.x, self.y)
    }
}

#[cfg(test)]
mod tests;
