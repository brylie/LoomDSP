//! A smooth line through drawn points that never overshoots them.
//!
//! Between two points the line is a cubic with a given slope at each end.
//! The slope at a point comes from the points on either side of it, so that
//! the line only rises or only falls between two points: a peak or a valley
//! is always at a point, and the line stays between the points' heights.
//!
//! The slope is M. Steffen's, "A simple method for monotonic interpolation in
//! one dimension", Astronomy and Astrophysics 239, 1990, pages 443 to 450.
//! That a cubic whose end slopes are each from 0 to 3 times the straight
//! line's slope only rises or only falls is from F. N. Fritsch and
//! R. E. Carlson, "Monotone Piecewise Cubic Interpolation", SIAM Journal on
//! Numerical Analysis 17(2), 1980, pages 238 to 246.
//!
//! ```
//! use kudelma_dsp::monotone::{Piece, slope_at};
//!
//! let (up, down) = (Piece { width: 1.0, slope: 2.0 }, Piece { width: 1.0, slope: -1.0 });
//! // A peak is level, so the line does not go over it.
//! assert_eq!(slope_at(up, down), 0.0);
//! // Points on one straight line keep its slope.
//! assert_eq!(slope_at(up, up), 2.0);
//! ```

/// The straight line between two neighbouring points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// How far it goes across. Above 0.
    pub width: f64,
    /// How much it rises for each 1 across.
    pub slope: f64,
}

/// The slope at a point between the pieces `left` and `right` (Steffen 1990):
/// the slope there of the parabola through the three points, but never more
/// than twice either piece's slope, and 0 where the pieces go opposite ways
/// or one is level.
#[inline]
#[must_use]
pub fn slope_at(left: Piece, right: Piece) -> f64 {
    if left.slope * right.slope <= 0.0 {
        return 0.0;
    }
    let parabola = (left.slope * right.width + right.slope * left.width) / (left.width + right.width);
    let most = 2.0 * left.slope.abs().min(right.slope.abs());
    parabola.abs().min(most).copysign(left.slope)
}

/// The slope at the free end of a piece whose own slope is `slope`, when its
/// other end has the slope `other`: the one that leaves no curve at the free
/// end, `(3 slope - other) / 2`, where the cubic's second derivative is 0. It
/// is held from 0 to 3 times `slope`, so the line does not overshoot.
#[inline]
#[must_use]
pub fn free_slope(slope: f64, other: f64) -> f64 {
    let free = 1.5 * slope - 0.5 * other;
    let (a, b) = (0.0_f64, 3.0 * slope);
    free.clamp(a.min(b), a.max(b))
}

/// The cubic from 0 at `t = 0` to 1 at `t = 1` whose slopes there are `from`
/// and `to`: a cubic Hermite piece, with its slopes given in units of the
/// straight line's. With both from 0 to 3 it only rises (Fritsch and Carlson
/// 1980). The result is held from 0 to 1, which only takes off a rounding
/// error.
///
/// ```
/// use kudelma_dsp::monotone::ease;
///
/// assert_eq!([ease(0.0, 0.0, 2.0), ease(1.0, 0.0, 2.0)], [0.0, 1.0]);
/// // With the straight line's slope at both ends it is that line.
/// assert_eq!(ease(0.25, 1.0, 1.0), 0.25);
/// ```
#[inline]
#[must_use]
pub fn ease(t: f64, from: f64, to: f64) -> f64 {
    let cubic = from + to - 2.0;
    let square = 3.0 - 2.0 * from - to;
    (t * (from + t * (square + t * cubic))).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests;
