//! Reading between samples.
//!
//! [`catmull_rom`] is the 4-point cubic that `DelayLine`, the wavetable
//! reader, and `SampleRead` share: it passes through every sample, and its slope at a sample is
//! half the difference of that sample's two neighbours.
//!
//! Background: E. Catmull and R. Rom, "A Class of Local Interpolating Splines",
//! in *Computer Aided Geometric Design*, 1974, pages 317 to 326. See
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

#[cfg(test)]
mod tests;
