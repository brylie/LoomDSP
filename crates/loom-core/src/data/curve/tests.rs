use super::*;

/// A spec with no options.
const PLAIN: CurveSpec = CurveSpec {
    wrap: false,
    odd: false,
    markers: &["hold"],
};

/// The curve of `points`, each `(x, y, bend)`, that must fit.
fn curve(points: &[(f32, f32, f32)]) -> Curve {
    let (curve, cut) = cut_curve(points);
    assert!(cut.is_nothing(), "{cut}");
    curve
}

/// The curve of `points`, and what was cut.
fn cut_curve(points: &[(f32, f32, f32)]) -> (Curve, Cut) {
    let points = points.iter().map(|&(x, y, bend)| CurvePoint { x, y, bend });
    Curve::new(points.collect(), [])
}

/// The straight curve is one value, however it was made.
#[test]
fn the_straight_curve_is_the_default() {
    let drawn = curve(&[(0.0, 0.0, 0.0), (1.0, 1.0, 0.0)]);
    assert_eq!(drawn, Curve::straight());
    assert_eq!(Curve::default().points(), STRAIGHT);
    assert_eq!(drawn.fitted(&PLAIN), None);
}

/// Every number ends in its range, the ends are at 0 and 1, and no point is
/// left of the one before it.
#[test]
fn points_are_limited() {
    let (curve, cut) = cut_curve(&[
        (0.1, -1.0, 2.0),
        (0.6, 0.5, f32::NAN),
        (0.4, f32::INFINITY, 0.5),
        (0.9, 1.0, 0.5),
    ]);
    let expected = [
        CurvePoint {
            x: 0.0,
            y: 0.0,
            bend: 1.0,
        },
        CurvePoint {
            x: 0.6,
            y: 0.5,
            bend: 0.0,
        },
        CurvePoint {
            x: 0.6,
            y: 1.0,
            bend: 0.5,
        },
        CurvePoint {
            x: 1.0,
            y: 1.0,
            bend: 0.0,
        },
    ];
    assert_eq!(curve.points(), expected);
    assert_eq!(cut.limited, 7);
    assert_eq!(cut.points, 0);
}

/// Too many points keep the start and the end, and too few make no curve.
#[test]
fn the_number_of_points_is_cut() {
    let many: Vec<_> = (0..70).map(|n| (n as f32 / 69.0, n as f32 / 100.0, 0.0)).collect();
    let (cut_to, cut) = cut_curve(&many);
    assert_eq!(cut_to.points().len(), Curve::MAX_POINTS);
    assert_eq!(cut_to.points()[62].y, 0.62);
    assert_eq!(cut_to.points()[63], CurvePoint::new(1.0, 0.69));
    assert_eq!(cut.points, 6);
    for few in [&[][..], &[(0.5, 0.5, 0.0)]] {
        let (curve, cut) = cut_curve(few);
        assert!(curve.is_short());
        assert!(cut.is_nothing(), "the slot counts it");
    }
}

/// A marker names a point that is there. One on the last point stays on it
/// when points before it are left out.
#[test]
fn markers_stay_on_their_points() {
    let points: Vec<_> = (0..70).map(|n| CurvePoint::new(n as f32 / 69.0, 0.0)).collect();
    let set = |name: &str, point| (name.to_string(), point);
    let (curve, cut) = Curve::new(
        points,
        [set("end", 69), set("hold", 2), set("gone", 65), set("far", 99)],
    );
    assert_eq!(curve.marker("end"), Some(63));
    assert_eq!(curve.marker("hold"), Some(2));
    assert_eq!(curve.marker("gone"), None);
    assert_eq!(cut.markers, 2);
    let (fitted, cut) = curve.fitted(&PLAIN).unwrap();
    assert_eq!(fitted.markers(), [set("hold", 2)]);
    assert_eq!(cut.markers, 1, "the slot has no such marker");
}

/// A curve that wraps ends where it starts.
#[test]
fn a_curve_that_wraps_ends_where_it_starts() {
    let spec = CurveSpec { wrap: true, ..PLAIN };
    let saw = curve(&[(0.0, 0.25, 0.0), (1.0, 1.0, 0.0)]);
    let (fitted, cut) = saw.fitted(&spec).unwrap();
    assert_eq!(fitted.points()[1].y, 0.25);
    assert_eq!(cut.limited, 1);
    assert_eq!(fitted.fitted(&spec), None, "it fits now");
}

/// The left half follows the right one, point by point and bend by bend, and a
/// curve that was fitted once fits.
#[test]
fn an_odd_curve_is_the_same_turned_around() {
    let spec = CurveSpec { odd: true, ..PLAIN };
    let drawn = curve(&[(0.0, 0.5, 0.0), (0.5, 0.2, 0.25), (0.75, 1.0, -0.5), (1.0, 0.75, 0.0)]);
    let (fitted, _) = drawn.fitted(&spec).unwrap();
    let expected = [
        CurvePoint {
            x: 0.0,
            y: 0.25,
            bend: 0.5,
        },
        CurvePoint {
            x: 0.25,
            y: 0.0,
            bend: -0.25,
        },
        CurvePoint {
            x: 0.5,
            y: 0.5,
            bend: 0.25,
        },
        CurvePoint {
            x: 0.75,
            y: 1.0,
            bend: -0.5,
        },
        CurvePoint {
            x: 1.0,
            y: 0.75,
            bend: 0.0,
        },
    ];
    assert_eq!(fitted.points(), expected);
    assert_eq!(fitted.fitted(&spec), None);
    assert_eq!(Curve::straight().fitted(&spec), None, "a straight line is odd");
    // With no point in the centre, the segment across it is straight.
    let open = curve(&[(0.0, 0.0, 0.7), (1.0, 0.8, 0.0)]);
    let (fitted, _) = open.fitted(&spec).unwrap();
    assert_eq!(
        fitted.points(),
        [CurvePoint::new(0.0, 1.0 - 0.8), CurvePoint::new(1.0, 0.8)]
    );
    // Both options: the ends meet in the middle.
    let both = CurveSpec { wrap: true, ..spec };
    let (fitted, _) = drawn.fitted(&both).unwrap();
    assert_eq!(fitted.points()[0].y, 0.5);
    assert_eq!(fitted.points()[4].y, 0.5);
    assert_eq!(fitted.fitted(&both), None);
    // The most points an odd curve has.
    let many: Vec<_> = (0..64)
        .map(|n| (if n < 1 { 0.0 } else { 0.6 + n as f32 / 157.5 }, 0.1, 0.0))
        .collect();
    let (fitted, cut) = cut_curve(&many).0.fitted(&spec).unwrap();
    assert_eq!(fitted.points().len(), 62);
    assert_eq!(cut.points, 63 - 31, "the right half has room for 31");
    assert_eq!(fitted.fitted(&spec), None);
}

/// The spec of an odd curve that may have a `hold` marker and a `start` one.
const ODD: CurveSpec = CurveSpec {
    wrap: false,
    odd: true,
    markers: &["hold", "start"],
};

/// A curve that is already odd stays as it is, whatever its centre is like, and
/// however its numbers were rounded.
#[test]
fn an_odd_curve_is_not_changed() {
    let step = [(0.0, 0.0, 0.0), (0.5, 0.0, 0.0), (0.5, 1.0, 0.0), (1.0, 1.0, 0.0)];
    let three = [
        (0.0, 0.0, 0.25),
        (0.5, 0.0, 0.5),
        (0.5, 0.5, -0.5),
        (0.5, 1.0, -0.25),
        (1.0, 1.0, 0.0),
    ];
    let rounded = [(0.0, 0.1, 0.3), (0.1, 0.3, 0.0), (0.9, 0.7, -0.3), (1.0, 0.9, 0.0)];
    let full: Vec<_> = (0..64).map(|n| (n as f32 / 63.0, n as f32 / 63.0, 0.0)).collect();
    for points in [&step[..], &three, &rounded, &full] {
        assert_eq!(curve(points).fitted(&ODD), None, "{points:?}");
    }
}

/// A jump in the centre stays: the right half keeps its side, and the left one
/// gets the same upside down. One point in the centre is in the middle.
#[test]
fn a_jump_in_the_centre_stays() {
    let jump = curve(&[
        (0.0, 0.0, 0.0),
        (0.5, 0.3, 0.0),
        (0.5, 0.4, 0.0),
        (0.5, 0.75, 0.5),
        (1.0, 1.0, 0.0),
    ]);
    let (fitted, cut) = jump.fitted(&ODD).unwrap();
    let expected = [(0.0, 0.0, -0.5), (0.5, 0.25, 0.0), (0.5, 0.75, 0.5), (1.0, 1.0, 0.0)];
    assert_eq!(fitted, curve(&expected));
    assert_eq!(cut.points, 0, "both points to its left are now the one");
    assert_eq!(fitted.fitted(&ODD), None);
    let one = curve(&[(0.0, 0.0, 0.0), (0.5, 0.75, 0.5), (1.0, 1.0, 0.0)]);
    let (fitted, _) = one.fitted(&ODD).unwrap();
    let expected = [(0.0, 0.0, -0.5), (0.5, 0.5, 0.5), (1.0, 1.0, 0.0)];
    assert_eq!(fitted, curve(&expected));
}

/// A marker goes where its point goes, and is left out when its point is.
#[test]
fn markers_move_with_their_points() {
    let set = |name: &str, point| (name.to_string(), point);
    let points = |list: &[(f32, f32)]| list.iter().map(|&(x, y)| CurvePoint::new(x, y)).collect();
    let drawn = points(&[(0.0, 0.0), (0.5, 0.5), (0.75, 1.0), (1.0, 1.0)]);
    let (drawn, _) = Curve::new(drawn, [set("hold", 2), set("start", 0)]);
    let (fitted, cut) = drawn.fitted(&ODD).unwrap();
    assert_eq!(fitted.points().len(), 5);
    let hold = fitted.marker("hold").unwrap();
    assert_eq!(fitted.points()[hold], CurvePoint::new(0.75, 1.0));
    assert_eq!(fitted.marker("start"), Some(0));
    assert_eq!(cut.markers, 0);
    // A point of the left half that the right half has no twin for.
    let gone = points(&[(0.0, 0.0), (0.3, 0.5), (1.0, 1.0)]);
    let (gone, _) = Curve::new(gone, [set("hold", 1), set("start", 0)]);
    let (fitted, cut) = gone.fitted(&ODD).unwrap();
    assert_eq!(fitted.markers(), [set("start", 0)]);
    assert_eq!((cut.markers, cut.points), (1, 1));
    // A point that the centre has no room for.
    let many = (0..64).map(|n| {
        if n == 0 {
            (0.0, 0.0)
        } else {
            (0.5 + n as f32 / 126.0, 0.5)
        }
    });
    let many: Vec<_> = many.collect();
    let (many, _) = Curve::new(points(&many), [set("hold", 1), set("start", 40)]);
    let (fitted, cut) = many.fitted(&ODD).unwrap();
    assert_eq!(fitted.points().len(), 62);
    assert_eq!(cut.points, 32, "of the right half");
    assert_eq!(fitted.markers(), [set("hold", 31)]);
    assert_eq!(fitted.points()[31], many.points()[1]);
}
