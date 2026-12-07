//! Reading between samples.
//!
//! Three readers, from cheapest to cleanest. Each passes through every
//! sample, so a whole-number position reads that sample exactly.
//!
//! - [`linear`]: the straight line between two samples. Exact for a
//!   polynomial up to degree 1.
//! - [`catmull_rom`]: the 4-point cubic that `DelayLine`, the wavetable
//!   reader, and `SampleRead` share. Its slope at a sample is half the
//!   difference of that sample's two neighbours. Exact up to degree 2.
//! - [`lagrange6`]: the 6-point, 5th-order Lagrange polynomial. Exact up to
//!   degree 5, and it keeps more of the top octave than the cubic.
//!
//! Background: E. Catmull and R. Rom, "A Class of Local Interpolating Splines",
//! in *Computer Aided Geometric Design*, 1974, pages 317 to 326. T. I. Laakso,
//! V. Välimäki, M. Karjalainen, and U. K. Laine, "Splitting the Unit Delay:
//! Tools for Fractional Delay Filter Design", *IEEE Signal Processing
//! Magazine* 13(1), 1996, pages 30 to 60 (Lagrange interpolation). See
//! `docs/learn/delays-and-interpolation.md`.
//!
//! ```
//! use loom_dsp::interpolate::catmull_rom;
//!
//! // On a sample, the cubic is that sample.
//! assert_eq!(catmull_rom(0.0, 1.0, 2.0, 3.0, 0.0), 1.0);
//! // A straight line stays straight.
//! assert_eq!(catmull_rom(0.0, 1.0, 2.0, 3.0, 0.5), 1.5);
//! ```

/// The value a fraction `t` (0 to 1) of the way from `y0` to `y1`, on the
/// Catmull-Rom cubic through `before`, `y0`, `y1`, and `after`.
#[inline]
#[must_use]
pub fn catmull_rom(before: f32, y0: f32, y1: f32, after: f32, t: f32) -> f32 {
    let c0 = y0;
    let c1 = 0.5 * (y1 - before);
    let c2 = before - 2.5 * y0 + 2.0 * y1 - 0.5 * after;
    let c3 = 0.5 * (after - before) + 1.5 * (y0 - y1);
    ((c3 * t + c2) * t + c1) * t + c0
}

/// The value a fraction `t` (0 to 1) of the way from `y0` to `y1`, on the
/// straight line between them.
#[inline]
#[must_use]
pub fn linear(y0: f32, y1: f32, t: f32) -> f32 {
    y0 + t * (y1 - y0)
}

/// The value a fraction `t` (0 to 1) of the way from `y[2]` to `y[3]`, on the
/// 5th-order Lagrange polynomial through all six samples `y`, which sit at
/// positions -2 to 3. The weight of each sample is its Lagrange basis
/// polynomial at `t` (Laakso et al. 1996, the section on Lagrange
/// interpolation).
///
/// ```
/// use loom_dsp::interpolate::lagrange6;
///
/// let y = [-2.0, -1.0, 0.0, 1.0, 2.0, 3.0];
/// // On a sample, the polynomial is that sample.
/// assert_eq!(lagrange6(&y, 0.0), 0.0);
/// // A straight line stays straight.
/// assert!((lagrange6(&y, 0.5) - 0.5).abs() < 1e-6);
/// ```
#[inline]
#[must_use]
pub fn lagrange6(y: &[f32; 6], t: f32) -> f32 {
    // The distance from `t` to each of the six positions.
    let (a, b, c, d, e, f) = (t + 2.0, t + 1.0, t, t - 1.0, t - 2.0, t - 3.0);
    // Products of the distances to every position but one, built from the
    // two ends, so each weight costs two multiplications.
    let ab = a * b;
    let abc = ab * c;
    let abcd = abc * d;
    let ef = e * f;
    let def = d * ef;
    let cdef = c * def;
    let weights = [
        -(b * cdef) / 120.0,
        (a * cdef) / 24.0,
        -(ab * def) / 12.0,
        (abc * ef) / 12.0,
        -(abcd * f) / 24.0,
        (abcd * e) / 120.0,
    ];
    weights.iter().zip(y).map(|(w, y)| w * y).sum()
}

#[cfg(test)]
mod tests;
