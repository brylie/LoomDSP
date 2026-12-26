//! Tests of the monotone cubic against its theory.

use super::*;

/// The piece between two points.
fn piece(from: (f64, f64), to: (f64, f64)) -> Piece {
    Piece {
        width: to.0 - from.0,
        slope: (to.1 - from.1) / (to.0 - from.0),
    }
}

/// On a parabola that is not too steep, the slope at a point is the
/// parabola's own, with even and with uneven widths.
#[test]
fn the_slope_is_the_parabolas() {
    let f = |x: f64| (x, x * x);
    for (left, right) in [(1.0, 1.0), (0.5, 1.5), (1.2, 0.3)] {
        let at = 4.0;
        let slope = slope_at(piece(f(at - left), f(at)), piece(f(at), f(at + right)));
        assert!((slope - 2.0 * at).abs() < 1e-12, "{left} and {right}: {slope}");
    }
}

/// A peak, a valley, and a point beside a level piece are level, and next to
/// a gentle piece the slope is at most twice that piece's.
#[test]
fn the_slope_is_held() {
    let of = |slope| Piece { width: 1.0, slope };
    for (left, right) in [(1.0, -2.0), (-1.0, 0.5), (0.0, 3.0), (-3.0, 0.0)] {
        assert_eq!(slope_at(of(left), of(right)), 0.0, "{left} and {right}");
    }
    assert_eq!(slope_at(of(0.1), of(5.0)), 0.2);
    assert_eq!(slope_at(of(-5.0), of(-0.1)), -0.2);
}

/// The cubic meets its ends and its slopes, and only rises for every pair of
/// slopes that the two rules above can give.
#[test]
fn the_cubic_only_rises() {
    let step = 1.0 / 1024.0;
    for a in 0..=12 {
        for b in 0..=12 {
            let (from, to) = (f64::from(a) * 0.25, f64::from(b) * 0.25);
            assert_eq!([ease(0.0, from, to), ease(1.0, from, to)], [0.0, 1.0]);
            let near = 1e-6;
            assert!((ease(near, from, to) / near - from).abs() < 1e-4);
            assert!(((1.0 - ease(1.0 - near, from, to)) / near - to).abs() < 1e-4);
            let mut before = 0.0;
            for n in 1..=1024 {
                let now = ease(f64::from(n) * step, from, to);
                assert!(now >= before - 1e-15, "{from} to {to} falls at {n}");
                before = now;
            }
        }
    }
}

/// The free end has no curve, and is held where that would overshoot.
#[test]
fn a_free_end_has_no_curve() {
    // The second derivative at 0 is twice the square term.
    for other in [0.0, 0.5, 1.0, 2.0] {
        let from = free_slope(1.0, other);
        assert!((3.0 - 2.0 * from - other).abs() < 1e-12, "{other}");
    }
    assert_eq!(free_slope(1.0, 9.0), 0.0);
    assert_eq!(free_slope(-1.0, 0.0), -1.5);
    assert_eq!(free_slope(-1.0, 9.0), -3.0);
}
