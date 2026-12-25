//! Shapes that bend a phase: each takes a place in the cycle and gives another,
//! so what the phase drives speeds up and slows down inside the cycle.
//!
//! Three of them start at 0, only rise, and end at 1, so the cycles still line
//! up and the number of wraps stays the same. [`bend`] and [`s_curve`] are the
//! bias and gain functions of C. Schlick, "Fast Alternatives to Perlin's Bias
//! and Gain Functions", Graphics Gems IV, 1994, pages 401 to 403. [`skew`] is
//! two straight lines, and [`mirror`] runs up and back. Those two are from
//! first principles.
//!
//! **Amount.** It runs from -1 to 1, and 0 changes nothing, bit for bit. A
//! value outside is held at the end, and NaN counts as 0. At the ends the
//! steepest part runs 8 times as fast as the input. The flattest runs 8 times
//! as slow in a bend and an S-curve, and at 8/15 of the speed in a skew, whose
//! two lines each cover half of the output. So a wrap stays a jump of over half a cycle, which is how a reader
//! tells it from a step, while the amount holds still and the input moves less
//! than 1/16 of a cycle per sample.
//!
//! **Range.** The phase is wrapped first, and NaN and infinity give 0. The
//! result is from 0 up to but not including 1. The sums are in `f64` and are
//! rounded to `f32` once, last, because in `f32` a rising phase gave results
//! that step back by a rounding error.
//!
//! See `docs/learn/phase-and-cycles.md`.
//!
//! ```
//! use kudelma_dsp::phase::warp;
//!
//! // A bend moves the middle of the cycle later.
//! assert!(warp::bend(0.5, 1.0) < 0.5);
//! // The opposite amount undoes it.
//! let there = warp::bend(0.3, 0.6);
//! assert!((warp::bend(there, -0.6) - 0.3).abs() < 1e-6);
//! // A mirror goes up and back.
//! assert_eq!(warp::mirror(0.25), 0.5);
//! assert_eq!(warp::mirror(0.75), 0.5);
//! ```

use super::{LAST, wrap};

/// How far the amount goes, for a steepest slope of 8: `(1 + x) / (1 - x)` is 8
/// at 7/9.
const BEND_RANGE: f64 = 7.0 / 9.0;
/// How far the amount moves the corner of [`skew`] from the middle, for a
/// steepest slope of 8: half a cycle in the last sixteenth.
const SKEW_RANGE: f64 = 7.0 / 16.0;

/// Slow, then fast with a positive amount; fast, then slow with a negative one.
/// The amount with the opposite sign undoes it.
#[inline]
pub fn bend(phase: f32, amount: f32) -> f32 {
    out(bend_within(place(phase), amount))
}

/// [`bend`] over a place `t` from 0 to 1 with both ends included, in `f64` and
/// not wrapped: 0 gives 0 and 1 gives 1 exactly, at every amount. A drawn
/// curve's segments use it, so a segment and a phase bend alike
/// (panel-widgets.md, Curve). Amount 0 gives `t`, bit for bit. A `t` outside
/// 0 to 1 is held at the end, and NaN counts as 0.
///
/// ```
/// use kudelma_dsp::phase::warp::bend_within;
///
/// assert_eq!(bend_within(1.0, 0.7), 1.0);
/// assert_eq!(bend_within(0.3, 0.0), 0.3);
/// assert!(bend_within(0.5, 1.0) < 0.5);
/// ```
#[inline]
#[must_use]
pub fn bend_within(t: f64, amount: f32) -> f64 {
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    if held(amount) == 0.0 {
        t
    } else {
        bias(t, steepness(amount))
    }
}

/// Slow at both ends and fast in the middle with a positive amount, and the
/// other way round with a negative one. The middle stays the middle. The amount
/// with the opposite sign undoes it.
#[inline]
pub fn s_curve(phase: f32, amount: f32) -> f32 {
    let (p, r) = (place(phase), steepness(amount));
    out(if p < 0.5 {
        0.5 * bias(2.0 * p, r)
    } else {
        1.0 - 0.5 * bias(2.0 - 2.0 * p, r)
    })
}

/// Two straight lines that meet at the middle of the output: the first half of
/// the cycle takes longer with a positive amount and shorter with a negative
/// one. It is the swing of two steps per cycle.
#[inline]
pub fn skew(phase: f32, amount: f32) -> f32 {
    let corner = 0.5 + SKEW_RANGE * f64::from(held(amount));
    out(skew_at_corner(place(phase), corner))
}

/// [`skew`]'s two lines in `f64`, with the corner given as a place: the
/// place `p`, from 0 up to 1, before the corner maps to the first half of the
/// output and after it to the second half. The Clock's swing uses it with
/// the swing share as the corner, so a swung Clock and a skew agree
/// (clock.md, Clock details, Swing).
///
/// `corner` must be above 0 and below 1. It does not round, so a caller that
/// wants a phase rounds the result to `f32` once, last.
///
/// ```
/// use kudelma_dsp::phase::warp::skew_at_corner;
///
/// // At the corner the output is half way, and the halves are straight lines.
/// assert_eq!(skew_at_corner(2.0 / 3.0, 2.0 / 3.0), 0.5);
/// assert_eq!(skew_at_corner(1.0 / 3.0, 2.0 / 3.0), 0.25);
/// ```
#[inline]
#[must_use]
pub fn skew_at_corner(p: f64, corner: f64) -> f64 {
    if p < corner {
        0.5 * p / corner
    } else {
        0.5 + 0.5 * (p - corner) / (1.0 - corner)
    }
}

/// Up to the top in the first half of the cycle and back in the second, so what
/// it drives plays forward, then backward. The output never wraps.
#[inline]
pub fn mirror(phase: f32) -> f32 {
    out(1.0 - (2.0 * place(phase) - 1.0).abs())
}

/// Up to the top and back, with the way back starting at the place `at`, from
/// 0 to 1. Each part reaches from end to end, so a shorter one runs faster.
/// The output never wraps, except at the two ends of `at`.
///
/// Three places are exact, bit for bit. The middle is [`mirror`]. At 1 the
/// phase only runs forward, so it is the wrapped input. At 0 it only runs
/// backward, and an input of 0 stays 0, so the cycles still line up. An `at`
/// outside 0 to 1 is held at the end, and NaN counts as the middle.
///
/// ```
/// use kudelma_dsp::phase::warp::turn;
///
/// // Three quarters of the cycle go up, and the last quarter comes back.
/// assert_eq!(turn(0.375, 0.75), 0.5);
/// assert_eq!(turn(0.875, 0.75), 0.5);
/// assert_eq!(turn(0.25, 0.0), 0.75);
/// ```
#[inline]
#[must_use]
pub fn turn(phase: f32, at: f32) -> f32 {
    if at == 0.5 || at.is_nan() {
        return mirror(phase);
    }
    let p = place(phase);
    if at >= 1.0 {
        p as f32
    } else if at <= 0.0 {
        wrap(1.0 - p as f32)
    } else {
        let at = f64::from(at);
        out(if p < at { p / at } else { (1.0 - p) / (1.0 - at) })
    }
}

/// The phase as a place in the cycle. NaN and infinity give 0.
#[inline]
fn place(phase: f32) -> f64 {
    if phase.is_finite() { f64::from(wrap(phase)) } else { 0.0 }
}

/// The amount inside its range. NaN gives 0.
#[inline]
fn held(amount: f32) -> f32 {
    if amount.is_nan() { 0.0 } else { amount.clamp(-1.0, 1.0) }
}

/// The slope of [`bias`] at the end of the cycle: 1/8 to 8, and 1 at amount 0.
#[inline]
fn steepness(amount: f32) -> f64 {
    let x = BEND_RANGE * f64::from(held(amount));
    (1.0 + x) / (1.0 - x)
}

/// Schlick's bias, written with its end slope `r`. It starts at slope `1 / r`.
#[inline]
fn bias(p: f64, r: f64) -> f64 {
    p / (p + r * (1.0 - p))
}

/// Rounds to `f32` once, and holds the result below 1, where a phase just below
/// 1 can round up to it.
#[inline]
fn out(p: f64) -> f32 {
    (p as f32).min(LAST)
}

#[cfg(test)]
mod tests;
