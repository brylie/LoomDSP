//! Sine, cosine, `2^x`, `e^x`, the logarithms, and the arctangent from `+`, `-`,
//! `*`, `/`, `floor`, the square root, and exponent bits only, so every machine gives the same bits.
//!
//! # Sine and cosine
//!
//! The platform's `sin` and `cos` may differ in their last bit between
//! machines, and a chaotic system grows any difference until two machines
//! play two different sounds (living-systems.md, rule 1). These are written
//! out instead.
//!
//! **Reduction.** `x` is written as `k π/2 + r` with a whole number `k` and
//! `|r|` at most about `π/4`. `π/2` is split into three parts (W. J. Cody
//! and W. Waite, *Software Manual for the Elementary Functions*,
//! Prentice-Hall, 1980, chapter 8): the first two hold 33 significant bits
//! each, so `k` times either is exact while `|k|` is below 2^20, and the
//! third holds the rest. `r` is then exact to about 2^-100 relative to
//! `π/2`. Past `|x|` of about a million the reduction slowly loses bits,
//! but it stays the same on every machine.
//!
//! **Polynomials.** On `|r| <= π/4` the Taylor series of `sin` through
//! `r^17` and of `cos` through `r^18` leave out terms below 2^-55, under half
//! an ulp of the result (first principles: the first term left out bounds
//! the error of an alternating series whose terms shrink). The result is
//! within 2 ulp of the true value; tests compare with the platform's
//! functions loosely, because those differ between machines too.
//!
//! ```
//! use kudelma_dsp::exact::sin_cos;
//!
//! let (s, c) = sin_cos(0.0);
//! assert_eq!((s, c), (0.0, 1.0));
//! let (s, c) = sin_cos(1.0);
//! assert!((s - 0.841_470_984_807_896_5).abs() < 1e-15);
//! assert!((c - 0.540_302_305_868_139_8).abs() < 1e-15);
//! ```
//!
//! # `2^x`
//!
//! The platform's `exp2` is not fixed by IEEE 754 and may differ in its last
//! bit between machines. A logarithmic parameter's modulated value goes
//! through `2^x` (`ParamMapper::denormalize`), as does every pitch turned
//! into Hz and every level in dB turned into a gain, and a chaotic module grows a
//! last-bit difference into a different sound (modulation.md, Parameter
//! mapping, "The power of 2 is exact").
//! This one is the same everywhere.
//!
//! **Method** (first principles). `x = n + f` with `n` whole and `f` in
//! `[0, 1)`, both exact. `2^f = sqrt(2) 2^g` with `g = f - 1/2` in
//! `[-1/2, 1/2)`, and `2^g = e^h` with `h = g ln 2`, `|h| <= 0.347`. The Taylor
//! series of `e^h` through `h^13` leaves out terms below about 2^-58, far under
//! half an `f32` ulp, and `2^n` is made from its exponent bits, exactly. The
//! sum is in `f64` and rounds to `f32` once at the end, so the result is the
//! correctly rounded `2^x` except where it lies within about 2^-50 of a
//! rounding boundary, and the same on every machine there too.
//!
//! ```
//! use kudelma_dsp::exact::exp2;
//!
//! assert_eq!(exp2(0.0), 1.0);
//! assert_eq!(exp2(3.0), 8.0);
//! assert_eq!(exp2(-1.0), 0.5);
//! ```
//!
//! # The logarithms and the arctangent
//!
//! A string works its filters out from how much they take off a sine and how late
//! they give it, which are a logarithm and an angle. The slip of a bow grows any
//! difference in their last bits, as a chaotic system does. A logarithmic
//! parameter's span in octaves and a level in dB are logarithms too, and every
//! modulated value is scaled by the span (modulation.md, Parameter mapping).
//!
//! **Method** (first principles). `x = 2^e m` with `m` from `sqrt(1/2)` to
//! `sqrt(2)`, and `ln m = 2 (s + s^3/3 + s^5/5 + ...)` with `s = (m - 1) / (m + 1)`,
//! so `|s| <= 0.172` (M. Abramowitz and I. A. Stegun, *Handbook of
//! Mathematical Functions*, NBS, 1964, 4.1.27). `log2 x` is `e + ln m / ln 2`,
//! so a power of 2 gives its exponent exactly. The angle of a point is first
//! turned into the arctangent of a `t` from 0 to 1, and that is halved by `t / (1 + sqrt(1 + t^2))` until `t` is
//! at most 0.199, for `t - t^3/3 + t^5/5 - ...`. Both series leave out terms below
//! 2^-55. IEEE 754 fixes the square root, so it is the same on every machine.
//!
//! ```
//! use kudelma_dsp::exact::{atan2, ln, log2};
//!
//! assert_eq!(ln(1.0), 0.0);
//! assert_eq!(log2(1024.0), 10.0);
//! assert!((atan2(1.0, 1.0) - 0.785_398_163_397_448_3).abs() < 1e-15);
//! ```

/// `2/π`, rounded to the nearest `f64`.
const TWO_OVER_PI: f64 = core::f64::consts::FRAC_2_PI;
/// The first 33 significant bits of `π/2`.
const HALF_PI_1: f64 = 1.570_796_326_734_125_6;
/// The next 33 significant bits of `π/2`.
const HALF_PI_2: f64 = 6.077_100_506_303_966e-11;
/// The rest of `π/2`, rounded to the nearest `f64`.
const HALF_PI_3: f64 = 2.022_266_248_795_950_6e-21;

/// Taylor coefficients of `sin` after `r`: `-1/3!`, `1/5!`, ... `1/17!`.
/// Each is one division of exact whole numbers, rounded once.
const SIN: [f64; 8] = [
    -1.0 / 6.0,
    1.0 / 120.0,
    -1.0 / 5_040.0,
    1.0 / 362_880.0,
    -1.0 / 39_916_800.0,
    1.0 / 6_227_020_800.0,
    -1.0 / 1_307_674_368_000.0,
    1.0 / 355_687_428_096_000.0,
];

/// Taylor coefficients of `cos` after `1 - r^2/2`: `1/4!`, `-1/6!`, ...
/// `-1/18!`.
const COS: [f64; 8] = [
    1.0 / 24.0,
    -1.0 / 720.0,
    1.0 / 40_320.0,
    -1.0 / 3_628_800.0,
    1.0 / 479_001_600.0,
    -1.0 / 87_178_291_200.0,
    1.0 / 20_922_789_888_000.0,
    -1.0 / 6_402_373_705_728_000.0,
];

/// `sum c[i] y^i` by Horner's rule.
#[inline]
fn horner(c: &[f64; 8], y: f64) -> f64 {
    c.iter().rev().fold(0.0, |sum, &coefficient| sum * y + coefficient)
}

/// The sine and cosine of `x`, in radians. A value that is not finite gives
/// two NaNs.
#[inline]
pub fn sin_cos(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let k = (x * TWO_OVER_PI + 0.5).floor();
    let r = ((x - k * HALF_PI_1) - k * HALF_PI_2) - k * HALF_PI_3;
    let r2 = r * r;
    let s = r + r * r2 * horner(&SIN, r2);
    let c = 1.0 - 0.5 * r2 + r2 * r2 * horner(&COS, r2);
    // The quarter turn `k` falls in, from 0 to 3. `k` is whole, so the
    // remainder is exact.
    match (k - 4.0 * (k * 0.25).floor()) as u8 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// The sine of `x`, in radians ([`sin_cos`]).
#[inline]
pub fn sin(x: f64) -> f64 {
    sin_cos(x).0
}

/// The cosine of `x`, in radians ([`sin_cos`]).
#[inline]
pub fn cos(x: f64) -> f64 {
    sin_cos(x).1
}

/// `1/k!` for `k` from 0 to 13, each one division of exact whole numbers.
const TAYLOR: [f64; 14] = [
    1.0,
    1.0,
    1.0 / 2.0,
    1.0 / 6.0,
    1.0 / 24.0,
    1.0 / 120.0,
    1.0 / 720.0,
    1.0 / 5_040.0,
    1.0 / 40_320.0,
    1.0 / 362_880.0,
    1.0 / 3_628_800.0,
    1.0 / 39_916_800.0,
    1.0 / 479_001_600.0,
    1.0 / 6_227_020_800.0,
];

/// `2^x`, the same bits on every machine. A value that is not finite gives
/// what `f32::exp2` gives: NaN for NaN, infinity for infinity, and 0 for
/// minus infinity. A result past `f32`'s range is infinity or 0.
#[inline]
pub fn exp2(x: f32) -> f32 {
    exp2_wide(f64::from(x))
}

/// `2^x` for an `x` worked out in `f64`, such as `db × log2(10) / 20`,
/// rounded to `f32` once. Otherwise as [`exp2`].
#[inline]
pub fn exp2_wide(x: f64) -> f32 {
    if x.is_nan() {
        return f32::NAN;
    }
    if x >= 128.0 {
        return f32::INFINITY;
    }
    if x < -150.0 {
        return 0.0;
    }
    exp2_unrounded(x) as f32
}

/// `2^x` in `f64` before the one rounding to `f32`, for `x` from -150 to
/// below 128. Tests check it in `f64` too, where every term of the series
/// shows.
#[inline]
pub(crate) fn exp2_unrounded(x: f64) -> f64 {
    let n = x.floor();
    let h = (x - n - 0.5) * core::f64::consts::LN_2;
    let series = TAYLOR.iter().rev().fold(0.0, |sum, &c| sum * h + c);
    let fraction = core::f64::consts::SQRT_2 * series;
    // `n` is whole and from -150 to 127, so `2^n` is a normal `f64`, made
    // exactly from its exponent bits.
    let whole = f64::from_bits(((n as i64 + 1023) as u64) << 52);
    fraction * whole
}

/// `e^x`, the same bits on every machine ([`exp2_wide`]).
#[inline]
pub fn exp(x: f32) -> f32 {
    exp2_wide(f64::from(x) * core::f64::consts::LOG2_E)
}

/// `e^x - 1`, the same bits on every machine, and as exact near 0 as far from it.
#[inline]
pub fn exp_m1(x: f32) -> f32 {
    if x.abs() > 0.35 {
        return exp(x) - 1.0;
    }
    let x = f64::from(x);
    (x * TAYLOR[1..].iter().rev().fold(0.0, |sum, &c| sum * x + c)) as f32
}

/// `1 / (2 k + 1)` for `k` from 0 to 11, each rounded once.
const ODD: [f64; 12] = [
    1.0,
    1.0 / 3.0,
    1.0 / 5.0,
    1.0 / 7.0,
    1.0 / 9.0,
    1.0 / 11.0,
    1.0 / 13.0,
    1.0 / 15.0,
    1.0 / 17.0,
    1.0 / 19.0,
    1.0 / 21.0,
    1.0 / 23.0,
];

/// `x = 2^e m`, for a finite `x` above 0, as `e` and `ln m`, with `m` from
/// `sqrt(1/2)` to `sqrt(2)`. `ln m` is `2 atanh s` with `s = (m - 1) / (m + 1)`,
/// as the module's docs give. `m` is 1 for a power of 2, so `ln m` is then exactly 0.
#[inline]
fn log_parts(x: f64) -> (f64, f64) {
    // A subnormal number is made a normal one first, exactly.
    let (x, small) = if x < f64::MIN_POSITIVE {
        (x * (1u64 << 54) as f64, 54.0)
    } else {
        (x, 0.0)
    };
    let bits = x.to_bits();
    let mut e = (bits >> 52) as f64 - 1023.0 - small;
    let mut m = f64::from_bits(bits & ((1 << 52) - 1) | 1023 << 52);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1.0;
    }
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let series = ODD.iter().rev().fold(0.0, |sum, &c| sum * s2 + c);
    (e, 2.0 * s * series)
}

/// What the logarithms give for an `x` with no finite logarithm: NaN for NaN
/// or a negative number, minus infinity for 0, and infinity for infinity.
#[inline]
fn log_edge(x: f64) -> Option<f64> {
    if x.is_nan() || x < 0.0 {
        Some(f64::NAN)
    } else if x == 0.0 {
        Some(f64::NEG_INFINITY)
    } else if x == f64::INFINITY {
        Some(x)
    } else {
        None
    }
}

/// The natural logarithm of `x`, the same bits on every machine. 0 gives minus
/// infinity, and a negative number or NaN gives NaN.
#[inline]
pub fn ln(x: f64) -> f64 {
    if let Some(edge) = log_edge(x) {
        return edge;
    }
    let (e, ln_m) = log_parts(x);
    e * core::f64::consts::LN_2 + ln_m
}

/// The logarithm of `x` to base 2, the same bits on every machine: `e +
/// ln m / ln 2` for `x = 2^e m` ([`ln`]). A power of 2 gives its exponent
/// exactly. 0 gives minus infinity, and a negative number or NaN gives NaN.
#[inline]
pub fn log2(x: f64) -> f64 {
    if let Some(edge) = log_edge(x) {
        return edge;
    }
    let (e, ln_m) = log_parts(x);
    e + ln_m * core::f64::consts::LOG2_E
}

/// The angle of the point `(x, y)`, in radians from -π to π, the same bits on every
/// machine. The point (0, 0) has the angle 0. A value that is not finite gives NaN.
#[inline]
pub fn atan2(y: f64, x: f64) -> f64 {
    use core::f64::consts::{FRAC_PI_2, PI};
    if !(x.is_finite() && y.is_finite()) {
        return f64::NAN;
    }
    let (along, up) = (x.abs(), y.abs());
    let most = along.max(up);
    if most == 0.0 {
        return 0.0;
    }
    let mut t = along.min(up) / most;
    let mut times = 1.0;
    while t > 0.199 {
        t /= 1.0 + (1.0 + t * t).sqrt();
        times *= 2.0;
    }
    let t2 = -t * t;
    let angle = times * t * ODD.iter().rev().fold(0.0, |sum, &c| sum * t2 + c);
    let angle = if up > along { FRAC_PI_2 - angle } else { angle };
    let angle = if x < 0.0 { PI - angle } else { angle };
    if y < 0.0 { -angle } else { angle }
}

#[cfg(test)]
mod tests;
