use super::*;

/// The bound of `the_unrounded_power_is_close_to_the_platform`, relative: about 9
/// `f64` ulp. The full series measures about 2 ulp, and one through `h^11` about
/// 39, so the bound leaves room for the platform's own last bit.
const WORST_UNROUNDED: f64 = 2e-15;

/// The three parts of `π/2` sum to it: their total, rounded, is the
/// nearest `f64` to `π/2`, and the first two parts have at most 33
/// significant bits, so `k` times either is exact.
#[test]
fn the_parts_of_half_pi_are_exact_splits() {
    assert_eq!(HALF_PI_1 + HALF_PI_2 + HALF_PI_3, core::f64::consts::FRAC_PI_2);
    for part in [HALF_PI_1, HALF_PI_2] {
        let bits = part.to_bits() & ((1 << 52) - 1);
        assert_eq!(bits & ((1 << 20) - 1), 0, "{part:e} has more than 33 bits");
    }
}

/// Values worked by hand: the quarter turns.
#[test]
fn quarter_turns() {
    use core::f64::consts::{FRAC_PI_2, PI};
    assert_eq!(sin_cos(0.0), (0.0, 1.0));
    let (s, c) = sin_cos(FRAC_PI_2);
    assert_eq!(s, 1.0);
    assert!(c.abs() < 1e-16);
    let (s, c) = sin_cos(PI);
    assert!(
        s.abs() < 1e-15 && s > 0.0,
        "sin of the f64 nearest π is about 1.2e-16, got {s:e}"
    );
    assert_eq!(c, -1.0);
    let (s, _) = sin_cos(-FRAC_PI_2);
    assert_eq!(s, -1.0);
}

/// Within a few ulp of the platform's functions over many turns, both
/// signs. The platform's own functions differ between machines in the last
/// bit, so the bound is loose.
#[test]
fn close_to_the_platform() {
    let mut worst: f64 = 0.0;
    for i in -200_000..=200_000 {
        let x = f64::from(i) * 0.000_731;
        let (s, c) = sin_cos(x);
        worst = worst.max((s - x.sin()).abs()).max((c - x.cos()).abs());
    }
    assert!(worst < 4.5e-16, "worst {worst:e}");
}

/// `sin^2 + cos^2` is 1 within rounding, far from 0 too.
#[test]
fn the_identity_holds_for_large_angles() {
    for x in [1e3, 12_345.678, 1e5, 987_654.321, -1e6] {
        let (s, c) = sin_cos(x);
        assert!((s * s + c * c - 1.0).abs() < 1e-15, "{x}");
        assert!((s - x.sin()).abs() < 1e-12, "{x}: {s} against {}", x.sin());
    }
}

/// A value that is not finite gives NaNs.
#[test]
fn non_finite_gives_nan() {
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let (s, c) = sin_cos(x);
        assert!(s.is_nan() && c.is_nan());
    }
}

/// Whole powers are exact.
#[test]
fn whole_powers_are_exact() {
    for n in -126..=127 {
        assert_eq!(exp2(n as f32), (n as f32).exp2(), "{n}");
    }
}

/// Within one `f32` ulp of the platform's `exp2` over the range a
/// parameter mapping uses (about -30 to 30 octaves), in fine steps.
#[test]
fn within_an_ulp_of_the_platform() {
    let mut differ = 0;
    for i in -3_000_000..=3_000_000 {
        let x = i as f32 * 1e-5;
        let (ours, theirs) = (exp2(x), x.exp2());
        let ulps = (ours.to_bits() as i64 - theirs.to_bits() as i64).abs();
        assert!(ulps <= 1, "{x}: {ours} against {theirs}");
        differ += usize::from(ulps != 0);
    }
    assert!(differ < 60_000, "{differ} of 6 million differ by an ulp");
}

/// Correctly rounded where it matters most: `2^x` for `x` with a fraction of a
/// half or a quarter is the `f32` nearest the exact value. The reference is
/// made from square roots in `f64`, which IEEE 754 fixes, so it is the same on
/// every machine: `2^(1/2) = sqrt 2` and `2^(1/4) = sqrt(sqrt 2)`.
#[test]
fn correctly_rounded_on_halves_and_quarters() {
    let half = 2f64.sqrt();
    let quarter = half.sqrt();
    assert_eq!(exp2(0.5), half as f32);
    assert_eq!(exp2(-0.5), (half / 2.0) as f32);
    assert_eq!(exp2(10.5), (half * 1024.0) as f32);
    assert_eq!(exp2(0.25), quarter as f32);
    assert_eq!(exp2(-0.25), (quarter / 2.0 * half) as f32);
    assert_eq!(exp2(0.75), (quarter * half) as f32);
    assert_eq!(exp2(-3.75), (quarter / 16.0) as f32);
    assert_eq!(exp2(5.25), (quarter * 32.0) as f32);
}

/// The same as `2^x` worked out in `f64` and rounded to `f32` once, on every
/// point of a dense grid over the octaves a parameter mapping and a pitch use.
/// Both are within far less than half an `f32` ulp of the true value, so they
/// round to the same `f32` unless the true value lies almost on a rounding
/// boundary, and no point of the grid does. A series cut to `h^8` or shorter
/// fails here. The terms after that change the sum by less than this grid's
/// roundings show, so `the_unrounded_power_is_close_to_the_platform` checks them.
#[test]
fn equals_the_f64_power_rounded_once() {
    let mut differ = Vec::new();
    for i in -4_000_000..=4_000_000 {
        let x = i as f32 * 7.629_394_5e-6;
        if exp2(x) != f64::from(x).exp2() as f32 {
            differ.push(x);
        }
    }
    assert!(
        differ.is_empty(),
        "{} differ, first {:?}",
        differ.len(),
        &differ[..differ.len().min(5)]
    );
}

/// Before its one rounding, the power is within a few `f64` ulp of the
/// platform's `f64` `exp2`, at every fraction of an octave. A series cut to
/// `h^11` or shorter fails here, though rounding to `f32` hides it. The last
/// term, `h^13`, adds under 2^-52, about an ulp, and stays within the bound.
#[test]
fn the_unrounded_power_is_close_to_the_platform() {
    let mut worst: f64 = 0.0;
    for i in -2_000_000..=2_000_000 {
        let x = f64::from(i) * 1.3e-5;
        let (ours, theirs) = (exp2_unrounded(x), x.exp2());
        worst = worst.max(((ours - theirs) / theirs).abs());
    }
    assert!(worst < WORST_UNROUNDED, "worst {worst:e}");
}

/// Values that are not finite or out of range give what `f32::exp2` gives.
#[test]
fn edges() {
    assert!(exp2(f32::NAN).is_nan());
    assert_eq!(exp2(f32::INFINITY), f32::INFINITY);
    assert_eq!(exp2(f32::NEG_INFINITY), 0.0);
    assert_eq!(exp2(200.0), f32::INFINITY);
    assert_eq!(exp2(-200.0), 0.0);
}

/// `e^x` is within an ulp of the platform's.
#[test]
fn exp_is_close_to_the_platform() {
    for i in -20_000..=20_000 {
        let x = i as f32 * 1e-3;
        let ulps = (exp(x).to_bits() as i64 - x.exp().to_bits() as i64).abs();
        assert!(ulps <= 1, "{x}: {} against {}", exp(x), x.exp());
    }
}

/// `e^x - 1` is close to the platform's, next to 0 too.
#[test]
fn exp_m1_is_close_to_the_platform() {
    for x in [
        0.0f32,
        1e-30,
        1e-7,
        -1e-7,
        3e-3,
        0.2,
        -0.3,
        0.349,
        0.351,
        -0.36,
        2.0,
        -9.0,
        20.0,
    ] {
        let (ours, theirs) = (exp_m1(x), x.exp_m1());
        assert!((ours - theirs).abs() <= 3e-7 * theirs.abs(), "{x}: {ours} {theirs}");
    }
}

/// The logarithm is close to the platform's from tiny to huge, near 1 too, and the
/// edges give what it gives.
#[test]
fn ln_is_close_to_the_platform() {
    for i in -60_000..=60_000 {
        let x = (f64::from(i) * 0.011).exp();
        let (ours, theirs) = (ln(x), x.ln());
        assert!(
            (ours - theirs).abs() <= 1e-15 * theirs.abs().max(1.0),
            "{x}: {ours} {theirs}"
        );
    }
    for x in [5e-324, 1e-310, f64::MIN_POSITIVE, f64::MAX] {
        assert!((ln(x) - x.ln()).abs() < 1e-12, "{x}");
    }
    assert_eq!(ln(1.0), 0.0);
    assert_eq!(ln(0.0), f64::NEG_INFINITY);
    assert_eq!(ln(f64::INFINITY), f64::INFINITY);
    assert!(ln(-1.0).is_nan() && ln(f64::NAN).is_nan());
}

/// The angle is close to the platform's all round the circle, at any distance.
#[test]
fn atan2_is_close_to_the_platform() {
    for i in -31_415..=31_415 {
        for far in [1e-9, 1.0, 1e9] {
            let (up, along) = (f64::from(i) * 1e-4).sin_cos();
            let (ours, theirs) = (atan2(far * up, far * along), (far * up).atan2(far * along));
            assert!((ours - theirs).abs() < 1.5e-15, "{i}: {ours} {theirs}");
        }
    }
    assert_eq!(atan2(0.0, 0.0), 0.0);
    assert_eq!(atan2(0.0, -1.0), core::f64::consts::PI);
    assert_eq!(atan2(-2.0, 0.0), -core::f64::consts::FRAC_PI_2);
    assert!(atan2(f64::NAN, 1.0).is_nan() && atan2(1.0, f64::INFINITY).is_nan());
}

/// `e^x` past the range of `f32`, near 0, and for what is no number, as the platform has it.
#[test]
fn exp_edges() {
    assert!(exp(f32::NAN).is_nan() && exp_m1(f32::NAN).is_nan());
    for (x, power, less) in [
        (f32::INFINITY, f32::INFINITY, f32::INFINITY),
        (f32::NEG_INFINITY, 0.0, -1.0),
        (89.0, f32::INFINITY, f32::INFINITY),
        (-110.0, 0.0, -1.0),
        (0.0, 1.0, 0.0),
        // A subnormal number, and the smallest one: `e^x - 1` is `x` itself.
        (1e-40, 1.0, 1e-40),
        (-1e-45, 1.0, -1e-45),
    ] {
        assert_eq!((exp(x), exp_m1(x)), (power, less), "{x:e}");
    }
    // The largest and the smallest powers that `f32` holds. The second is subnormal.
    assert!(exp(88.72).is_finite());
    assert!(exp(-100.0) > 0.0 && exp(-100.0) < f32::MIN_POSITIVE);
}

/// `log2` of a power of 2 is its exponent exactly, over the whole range of
/// `f64`, subnormal numbers included: `m` is then 1 and `ln m` is 0.
#[test]
fn log2_of_a_power_of_two_is_exact() {
    for e in -1074..=1023 {
        // Made from its bits: a normal power by its exponent, a subnormal one by
        // one mantissa bit.
        let x = if e >= -1022 {
            f64::from_bits(((e + 1023) as u64) << 52)
        } else {
            f64::from_bits(1 << (e + 1074))
        };
        assert_eq!(log2(x), f64::from(e), "2^{e}");
    }
}

/// Close to the platform's `log2` from tiny to huge and near 1. The platform's
/// differs between machines in its last bit, so the bound is loose.
#[test]
fn log2_is_close_to_the_platform() {
    for i in -60_000..=60_000 {
        let x = (f64::from(i) * 0.011).exp();
        let (ours, theirs) = (log2(x), x.log2());
        assert!(
            (ours - theirs).abs() <= 1e-15 * theirs.abs().max(1.0),
            "{x}: {ours} {theirs}"
        );
    }
}

/// Near 1, where the logarithm is near 0, `log2` is within a few `f64` ulp of the
/// platform's, relative to the result, on a dense grid with `|x - 1|` below 0.01.
/// The bound is relative, so it holds where `log2_is_close_to_the_platform`'s
/// absolute bound below 1 would let a small result be wrong in every bit. The
/// series' last two terms, `ODD[10]` and `ODD[11]`, add about 2^-57 and 2^-62 at the
/// edge of the reduced range, `|s|` of 0.172: under a sixth of an ulp of `ln m`
/// there. A series with either left out passes every test, so no test guards them.
#[test]
fn log2_near_one_is_close_relative_to_its_size() {
    let mut worst: f64 = 0.0;
    for i in -1_000_000..=1_000_000 {
        if i == 0 {
            continue;
        }
        let x = 1.0 + f64::from(i) * 1e-8;
        let (ours, theirs) = (log2(x), x.log2());
        worst = worst.max(((ours - theirs) / theirs).abs());
    }
    assert!(worst < WORST_NEAR_ONE, "worst {worst:e}");
}

/// The relative bound of `log2_near_one_is_close_relative_to_its_size`: 4 `f64` ulp.
const WORST_NEAR_ONE: f64 = 4.0 * f64::EPSILON;

/// `log2` undoes `exp2_wide` on every `f32` tried: the logarithm is off by far less
/// than half an `f32` ulp of the power, and an `f32` lies far from a rounding boundary,
/// so `2^log2(x)` rounds back to `x`. Steps of a prime number of bits cover every
/// exponent and many mantissas.
#[test]
fn log2_round_trips_through_exp2() {
    let mut bits = 1u32;
    while bits < f32::MAX.to_bits() {
        let x = f32::from_bits(bits);
        if x >= f32::MIN_POSITIVE {
            assert_eq!(exp2_wide(log2(f64::from(x))), x, "{x:e}");
        }
        bits += 1_009;
    }
}

/// What has no finite logarithm gives what the platform gives.
#[test]
fn log2_edges() {
    assert_eq!(log2(1.0), 0.0);
    assert_eq!(log2(0.0), f64::NEG_INFINITY);
    assert_eq!(log2(f64::INFINITY), f64::INFINITY);
    assert!(log2(-1.0).is_nan() && log2(f64::NAN).is_nan());
}
