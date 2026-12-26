use super::*;
use crate::CurveMarker;

/// A spec with no options.
const PLAIN: CurveSpec = CurveSpec {
    wrap: false,
    odd: false,
    pins: None,
    markers: &[CurveMarker::new("hold", "Hold")],
};

/// The curve of `points`, each `(x, y, bend)`, that must fit.
fn curve(points: &[(f32, f32, f32)]) -> Curve {
    let (curve, cut) = cut_curve(points);
    assert!(cut.is_nothing(), "{cut}");
    curve
}

/// The curve of `points`, and what was cut.
fn cut_curve(points: &[(f32, f32, f32)]) -> (Curve, Cut) {
    let points = points.iter().map(|&(x, y, bend)| CurvePoint {
        bend,
        ..CurvePoint::new(x, y)
    });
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
            smooth: false,
        },
        CurvePoint {
            x: 0.6,
            y: 0.5,
            bend: 0.0,
            smooth: false,
        },
        CurvePoint {
            x: 0.6,
            y: 1.0,
            bend: 0.5,
            smooth: false,
        },
        CurvePoint {
            x: 1.0,
            y: 1.0,
            bend: 0.0,
            smooth: false,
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
            smooth: false,
        },
        CurvePoint {
            x: 0.25,
            y: 0.0,
            bend: -0.25,
            smooth: false,
        },
        CurvePoint {
            x: 0.5,
            y: 0.5,
            bend: 0.25,
            smooth: false,
        },
        CurvePoint {
            x: 0.75,
            y: 1.0,
            bend: -0.5,
            smooth: false,
        },
        CurvePoint {
            x: 1.0,
            y: 0.75,
            bend: 0.0,
            smooth: false,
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
    pins: None,
    markers: &[CurveMarker::new("hold", "Hold"), CurveMarker::new("start", "Start")],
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

/// Bends for the reading tests, both signs and the ends.
const BENDS: [f32; 7] = [-1.0, -0.6, -0.1, 0.0, 0.1, 0.6, 1.0];

/// The places a reading test reads at: 0 to 1 in steps of 1/200.
fn places() -> impl Iterator<Item = f32> {
    (0..=200).map(|step| step as f32 / 200.0)
}

/// At bend 0 a segment is exactly the straight line between its points, rounded
/// once (panel-widgets.md, Curve, The bend's shape).
#[test]
fn bend_0_is_exactly_the_straight_line() {
    let line = curve(&[(0.0, 0.2, 0.0), (0.3, 0.9, 0.0), (0.7, 0.1, 0.0), (1.0, 0.6, 0.0)]);
    let points = line.points();
    for x in places() {
        let at = points.iter().rposition(|point| point.x <= x).unwrap();
        let (a, b) = (points[at], points[(at + 1).min(points.len() - 1)]);
        let expected = if at + 1 == points.len() {
            a.y
        } else {
            let t = (f64::from(x) - f64::from(a.x)) / (f64::from(b.x) - f64::from(a.x));
            (f64::from(a.y) + (f64::from(b.y) - f64::from(a.y)) * t) as f32
        };
        assert_eq!(line.value_at(x).to_bits(), expected.to_bits(), "{x}");
    }
}

/// A positive bend lies above the straight line, rising or falling, and a
/// negative one below. Opposite bends are the same shape turned half a turn
/// about the segment's middle.
#[test]
fn opposite_bends_mirror_each_other() {
    for (from, to) in [(0.0, 1.0), (1.0, 0.0), (0.25, 0.75)] {
        for bend in BENDS {
            let bent = curve(&[(0.0, from, bend), (1.0, to, 0.0)]);
            let other = curve(&[(0.0, from, -bend), (1.0, to, 0.0)]);
            for x in places() {
                let line = from + (to - from) * x;
                let (value, back) = (bent.value_at(x), other.value_at(1.0 - x));
                // The half turn about the middle of the segment.
                let mirrored = from + to - back;
                assert!((value - mirrored).abs() < 1e-6, "{from}->{to} {bend} at {x}");
                if bend > 0.0 && x > 0.0 && x < 1.0 {
                    assert!(value > line, "{from}->{to} {bend} at {x}: above");
                } else if bend < 0.0 && x > 0.0 && x < 1.0 {
                    assert!(value < line, "{from}->{to} {bend} at {x}: below");
                }
            }
        }
    }
}

/// At each point's `x` the value is that point's `y`, bit for bit, at every bend,
/// on rising, falling, and flat segments. Past the ends it is held.
#[test]
fn the_ends_are_exact() {
    for bend in BENDS {
        let drawn = curve(&[
            (0.0, 0.1, bend),
            (0.2, 0.83, -bend),
            (0.45, 0.83, bend),
            (0.6, 0.07, bend),
            (1.0, 0.99, 0.0),
        ]);
        for point in drawn.points() {
            assert_eq!(drawn.value_at(point.x).to_bits(), point.y.to_bits(), "{bend} {point:?}");
        }
        assert_eq!(drawn.value_at(-3.0), 0.1);
        assert_eq!(drawn.value_at(7.0), 0.99);
        assert_eq!(drawn.value_at(f32::NAN), 0.1);
        // A flat segment stays flat, whatever its bend.
        assert_eq!(drawn.value_at(0.3), 0.83);
    }
}

/// Two points at one `x` are a jump: a reader there takes the right point's value,
/// and just before it the left one's.
#[test]
fn a_jump_takes_the_right_point() {
    let step = curve(&[(0.0, 0.0, 0.0), (0.5, 0.2, 0.0), (0.5, 0.9, 0.5), (1.0, 1.0, 0.0)]);
    assert_eq!(step.value_at(0.5), 0.9);
    let before = step.value_at(0.499_999);
    assert!((before - 0.2).abs() < 1e-5, "{before}");
    for start in [0, 1, 2] {
        let mut hint = start;
        assert_eq!(step.value_from(0.5, &mut hint), 0.9, "from {start}");
        assert_eq!(hint, 2, "from {start}");
    }
    // Just left of the jump, a hint past it searches back to the first segment.
    let mut hint = 2;
    let back = step.value_from(0.499_999, &mut hint);
    assert_eq!(back.to_bits(), before.to_bits());
    assert_eq!(hint, 0);
}

/// The walk from a hint gives the same bits as the search by halves, for rising
/// places, jumps back, and any hint.
#[test]
fn value_from_agrees_with_value_at() {
    let drawn = curve(&[
        (0.0, 0.5, 0.3),
        (0.1, 0.9, -0.8),
        (0.1, 0.2, 0.0),
        (0.4, 0.6, 1.0),
        (0.75, 0.0, -0.4),
        (1.0, 1.0, 0.0),
    ]);
    // A small seeded generator, so the test is the same on every run.
    let mut seed: u32 = 0x9e37_79b9;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut hint = 0;
    let mut x = 0.0_f32;
    for _ in 0..5_000 {
        let roll = next();
        x = if roll % 50 == 0 {
            (roll >> 8) as f32 / (1 << 24) as f32
        } else {
            (x + 0.003) % 1.0
        };
        assert_eq!(
            drawn.value_from(x, &mut hint).to_bits(),
            drawn.value_at(x).to_bits(),
            "{x}"
        );
        let mut any = (roll >> 3) as usize % 80;
        assert_eq!(
            drawn.value_from(x, &mut any).to_bits(),
            drawn.value_at(x).to_bits(),
            "{x} any hint"
        );
    }
}

/// An odd curve reads as the same turned upside down around its centre.
#[test]
fn an_odd_curve_reads_the_same_turned_around() {
    let spec = CurveSpec { odd: true, ..PLAIN };
    let drawn = curve(&[(0.0, 0.5, 0.0), (0.5, 0.5, 0.6), (0.8, 0.95, -0.3), (1.0, 1.0, 0.0)]);
    let (odd, _) = drawn.fitted(&spec).unwrap();
    for x in places() {
        let turned = 1.0 - odd.value_at(1.0 - x);
        assert!((odd.value_at(x) - turned).abs() < 1e-6, "{x}");
    }
}

/// The curve of `points`, each `(x, y, smooth)`, as a slot with `spec` holds
/// it.
fn drawn(points: &[(f32, f32, bool)], spec: &CurveSpec) -> Curve {
    let points = points.iter().map(|&(x, y, smooth)| CurvePoint {
        smooth,
        ..CurvePoint::new(x, y)
    });
    Curve::of_points(points.collect(), Vec::new()).fit(spec)
}

/// The curve's slope just left and just right of `x`.
fn slopes_beside(curve: &Curve, x: f32) -> [f32; 2] {
    let step = 1.0 / 1024.0;
    let at = |x| curve.value_at(x);
    [(at(x) - at(x - step)) / step, (at(x + step) - at(x)) / step]
}

/// At a smooth point the line has one slope, and at the same point as a
/// corner it has two.
#[test]
fn a_smooth_point_has_one_slope() {
    let with = |smooth| drawn(&[(0.0, 0.0, false), (0.5, 0.2, smooth), (1.0, 1.0, false)], &PLAIN);
    let [left, right] = slopes_beside(&with(true), 0.5);
    assert!((left - right).abs() < 0.02, "{left} and {right}");
    let [left, right] = slopes_beside(&with(false), 0.5);
    assert!((right - left - 1.2).abs() < 1e-3, "{left} and {right}");
}

/// Whatever the points and their kinds, the line passes through every point
/// and stays between the heights of the two beside it, rising or falling all
/// the way.
#[test]
fn a_smooth_line_never_overshoots() {
    let heights = [0.0, 1.0, 0.95, 0.1, 0.1, 0.12, 0.9, 1.0];
    let places = [0.0, 0.02, 0.3, 0.35, 0.6, 0.61, 0.98, 1.0];
    for kinds in 0..256_u32 {
        let points: Vec<_> = (0..8).map(|n| (places[n], heights[n], kinds >> n & 1 == 1)).collect();
        let curve = drawn(&points, &PLAIN);
        for pair in points.windows(2) {
            let ((x0, y0, _), (x1, y1, _)) = (pair[0], pair[1]);
            assert_eq!([curve.value_at(x0), curve.value_at(x1)], [y0, y1]);
            let mut before = y0;
            for n in 1..=64 {
                let now = curve.value_at(x0 + (x1 - x0) * n as f32 / 64.0);
                assert!(
                    (now - before) * (y1 - y0).signum() >= -1e-6,
                    "kinds {kinds:b}: {before} to {now}"
                );
                before = now;
            }
        }
    }
}

/// Both readers give the same bits on a smooth curve, from any hint.
#[test]
fn both_readers_agree_on_a_smooth_curve() {
    let curve = drawn(
        &[(0.0, 0.3, false), (0.2, 0.9, true), (0.7, 0.4, true), (1.0, 0.6, false)],
        &PLAIN,
    );
    for n in 0..=200 {
        let x = n as f32 / 200.0;
        for mut hint in 0..4 {
            assert_eq!(curve.value_from(x, &mut hint).to_bits(), curve.value_at(x).to_bits());
        }
    }
}

/// An end set to smooth keeps the setting in a slot that does not repeat the
/// curve and plays as a corner there. Back in a slot that repeats it, the
/// smooth shape returns.
#[test]
fn a_smooth_end_waits_for_a_slot_that_repeats() {
    let repeats = CurveSpec { wrap: true, ..PLAIN };
    // The lines beside the seam have slopes of 0.6 and 2.
    let points = [
        (0.0, 0.5, true),
        (0.25, 1.0, false),
        (0.5, 0.2, false),
        (1.0, 0.5, true),
    ];
    let round = drawn(&points, &repeats);
    assert!(round.is_smooth(0) && round.is_smooth(3));
    let step = 1.0 / 1024.0;
    let into = (round.value_at(1.0) - round.value_at(1.0 - step)) / step;
    let out = (round.value_at(step) - round.value_at(0.0)) / step;
    assert!(
        (into - 1.2).abs() < 0.05 && (out - 1.2).abs() < 0.05,
        "one slope through the seam: {into} and {out}"
    );
    let plain = round.fit(&PLAIN);
    assert!(plain.points()[0].smooth && plain.points()[3].smooth, "kept");
    assert!(!plain.is_smooth(0) && !plain.is_smooth(3), "no effect");
    let corners = points.map(|(x, y, _)| (x, y, false));
    let straight = drawn(&corners, &PLAIN);
    assert_ne!(
        round.value_at(0.1),
        straight.value_at(0.1),
        "smooth ends change the line"
    );
    for n in 0..=50 {
        let x = n as f32 / 50.0;
        assert_eq!(plain.value_at(x), straight.value_at(x));
    }
    assert_eq!(plain.fit(&repeats), round, "the shape returns");
    let (_, cut) = round.fitted(&PLAIN).unwrap();
    assert!(cut.is_nothing(), "no message: nothing is lost");
}

/// A smooth point that ends up first or last, as in a file made by hand, and
/// one beside a jump, play as corners. A segment between two of them bends by
/// hand.
#[test]
fn an_end_and_a_jump_are_corners() {
    let curve = drawn(
        &[(0.0, 0.0, true), (0.5, 1.0, true), (0.5, 0.2, true), (1.0, 0.7, true)],
        &PLAIN,
    );
    for point in 0..4 {
        assert!(
            !curve.is_smooth(point) && !curve.can_be_smooth(point, &PLAIN),
            "{point}"
        );
    }
    assert_eq!(curve.value_at(0.25), 0.5);
    assert!(curve.bends_at(0) && !curve.bends_at(1) && curve.bends_at(2));
}

/// The left half of an odd curve takes the kinds of the right half, and the
/// curve stays the same turned round.
#[test]
fn an_odd_curve_turns_its_kinds() {
    let spec = CurveSpec { odd: true, ..PLAIN };
    let points = [
        (0.0, 0.0, false),
        (0.25, 0.4, false),
        (0.5, 0.5, true),
        (0.75, 0.6, true),
        (1.0, 1.0, false),
    ];
    let curve = drawn(&points, &spec);
    assert!((1..4).all(|point| curve.is_smooth(point)));
    for n in 0..=40 {
        let x = n as f32 / 40.0;
        assert!((curve.value_at(x) + curve.value_at(1.0 - x) - 1.0).abs() < 1e-6);
    }
}

/// A slot that pins its ends at 0.
const PINS: CurveSpec = CurveSpec {
    pins: Some([0.0, 0.0]),
    ..PLAIN
};

/// Ends that stand where the slot pins them are pinned. Ends that stand
/// elsewhere are unpinned and keep their heights, so no shape changes, and
/// nothing is told. A slot that pins none has nothing to unpin.
#[test]
fn a_slot_pins_only_ends_that_are_already_there() {
    let at = |last: f32| Curve::of_points(vec![CurvePoint::new(0.0, 0.0), CurvePoint::new(1.0, last)], Vec::new());
    let (low, high) = (at(0.0).fit(&PINS), at(0.4).fit(&PINS));
    assert!(low.is_pinned(&PINS) && !low.is_unpinned());
    assert!(!high.is_pinned(&PINS) && high.is_unpinned());
    assert_eq!(high.points(), at(0.4).points());
    assert!(at(0.4).fitted(&PINS).unwrap().1.is_nothing());
    let free = at(0.0).unpinned(true).fit(&PINS);
    assert!(!free.is_pinned(&PINS), "the player's choice is kept");
    assert!(free.fitted(&PINS).is_none(), "and is not made again");
    assert!(!free.fit(&PLAIN).is_unpinned());
    assert!(!low.is_pinned(&PLAIN));
}
