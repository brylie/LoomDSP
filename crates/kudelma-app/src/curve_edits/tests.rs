//! Tests for a curve's edits: the limits each keeps (panel-widgets.md,
//! Curve, Pointer and Options).

use super::{edited, kept_for_marker};
use kudelma_canvas::CurveEdit;
use kudelma_core::{Curve, CurvePoint, CurveSpec};

/// A curve with no options.
const PLAIN: CurveSpec = CurveSpec {
    wrap: false,
    odd: false,
    pins: None,
    markers: &[],
};

/// A curve that repeats.
const WRAP: CurveSpec = CurveSpec { wrap: true, ..PLAIN };

/// A transfer curve that is the same turned around its centre.
const ODD: CurveSpec = CurveSpec { odd: true, ..PLAIN };

/// A curve with a hold marker.
const HOLD: CurveSpec = CurveSpec {
    markers: &[kudelma_core::CurveMarker::new("hold", "Hold")],
    ..PLAIN
};

/// The curve through `points`, each `[x, y]`, straight between them.
fn curve(points: &[[f32; 2]]) -> Curve {
    Curve::of_points(points.iter().map(|&[x, y]| CurvePoint::new(x, y)).collect(), Vec::new())
}

/// The points of `curve` as `[x, y]`.
fn places(curve: &Curve) -> Vec<[f32; 2]> {
    curve.points().iter().map(|p| [p.x, p.y]).collect()
}

/// A point moves between its neighbours, never past them, and its value
/// stays from 0 to 1.
#[test]
fn a_point_stays_between_its_neighbours() {
    let start = curve(&[[0.0, 0.0], [0.25, 0.5], [0.75, 0.5], [1.0, 1.0]]);
    let moved = edited(
        &start,
        &PLAIN,
        &CurveEdit::Move {
            point: 1,
            to: [0.4, 0.9],
        },
    )
    .unwrap();
    assert_eq!(places(&moved)[1], [0.4, 0.9]);
    let past = edited(
        &start,
        &PLAIN,
        &CurveEdit::Move {
            point: 1,
            to: [0.9, 1.5],
        },
    )
    .unwrap();
    assert_eq!(places(&past)[1], [0.75, 1.0], "held at its right neighbour and at 1");
    let before = edited(
        &start,
        &PLAIN,
        &CurveEdit::Move {
            point: 2,
            to: [-3.0, -1.0],
        },
    )
    .unwrap();
    assert_eq!(places(&before)[2], [0.25, 0.0], "held at its left neighbour and at 0");
}

/// An end point moves only up and down.
#[test]
fn an_end_point_moves_only_up_and_down() {
    let start = curve(&[[0.0, 0.0], [1.0, 1.0]]);
    let first = edited(
        &start,
        &PLAIN,
        &CurveEdit::Move {
            point: 0,
            to: [0.3, 0.6],
        },
    )
    .unwrap();
    assert_eq!(places(&first)[0], [0.0, 0.6]);
    let last = edited(
        &start,
        &PLAIN,
        &CurveEdit::Move {
            point: 1,
            to: [0.3, 0.2],
        },
    )
    .unwrap();
    assert_eq!(places(&last)[1], [1.0, 0.2]);
}

/// An edit that changes nothing gives no curve, so it makes no undo step.
#[test]
fn an_edit_that_changes_nothing_gives_none() {
    let start = curve(&[[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]]);
    assert!(
        edited(
            &start,
            &PLAIN,
            &CurveEdit::Move {
                point: 1,
                to: [0.5, 0.5]
            }
        )
        .is_none()
    );
    assert!(
        edited(
            &start,
            &PLAIN,
            &CurveEdit::Move {
                point: 9,
                to: [0.5, 0.5]
            }
        )
        .is_none()
    );
    assert!(edited(&start, &PLAIN, &CurveEdit::Bend { segment: 2, bend: 0.5 }).is_none());
    assert!(
        edited(
            &start,
            &PLAIN,
            &CurveEdit::Move {
                point: 1,
                to: [f32::NAN, 0.5]
            }
        )
        .is_none()
    );
}

/// A segment's bend is held from -1 to 1.
#[test]
fn a_bend_is_held_from_minus_one_to_one() {
    let start = curve(&[[0.0, 0.0], [1.0, 1.0]]);
    let bent = edited(&start, &PLAIN, &CurveEdit::Bend { segment: 0, bend: 3.0 }).unwrap();
    assert_eq!(bent.points()[0].bend, 1.0);
    let back = edited(&bent, &PLAIN, &CurveEdit::Bend { segment: 0, bend: 0.0 }).unwrap();
    assert_eq!(back.points()[0].bend, 0.0);
}

/// A jump and a flat section take no bend, since it would not show; one
/// that they hold from before can be cleared.
#[test]
fn a_flat_section_and_a_jump_take_no_bend() {
    let mut points: Vec<CurvePoint> = [[0.0, 0.2], [0.5, 0.2], [0.5, 0.9], [1.0, 0.1]]
        .map(|[x, y]| CurvePoint::new(x, y))
        .to_vec();
    points[0].bend = 0.4;
    let start = Curve::of_points(points, Vec::new());
    let bend = |segment, bend| edited(&start, &PLAIN, &CurveEdit::Bend { segment, bend });
    assert_eq!(bend(0, 0.5), None);
    assert_eq!(bend(1, 0.5), None);
    assert_eq!(bend(2, 0.5).unwrap().points()[2].bend, 0.5);
    assert_eq!(bend(0, 0.0).unwrap().points()[0].bend, 0.0);
}

/// A new point lies on the curve where it is added, takes the bend of the
/// segment it splits, and keeps a marker on the point it was on.
#[test]
fn a_point_is_added_on_the_curve() {
    let points = vec![
        CurvePoint::new(0.0, 0.0),
        CurvePoint {
            x: 0.5,
            y: 1.0,
            bend: 0.5,
            smooth: false,
        },
        CurvePoint::new(1.0, 0.0),
    ];
    let start = Curve::of_points(points, vec![("hold".to_owned(), 1)]);
    let added = edited(&start, &HOLD, &CurveEdit::Add { x: 0.25 }).unwrap();
    assert_eq!(added.points().len(), 4);
    assert_eq!(added.points()[1].x, 0.25);
    assert_eq!(added.points()[1].y, start.value_at(0.25));
    assert_eq!(added.marker("hold"), Some(2), "the marker stays on its point");
    let bent = edited(&start, &HOLD, &CurveEdit::Add { x: 0.75 }).unwrap();
    assert_eq!(bent.points()[2].bend, 0.5, "the new point takes its segment's bend");
}

/// No point is added where one is, or past the most a curve holds.
#[test]
fn a_point_is_not_added_on_a_point_or_past_the_most() {
    let start = curve(&[[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]]);
    assert!(edited(&start, &PLAIN, &CurveEdit::Add { x: 0.5 }).is_none());
    let full: Vec<[f32; 2]> = (0..Curve::MAX_POINTS)
        .map(|i| [i as f32 / (Curve::MAX_POINTS - 1) as f32, 0.0])
        .collect();
    assert!(edited(&curve(&full), &PLAIN, &CurveEdit::Add { x: 0.001 }).is_none());
}

/// A middle point is removed; an end point and a point holding a marker
/// stay.
#[test]
fn a_point_is_removed_but_not_an_end_or_a_marker() {
    let points = vec![
        CurvePoint::new(0.0, 0.0),
        CurvePoint::new(0.3, 1.0),
        CurvePoint::new(0.6, 0.5),
        CurvePoint::new(1.0, 0.0),
    ];
    let start = Curve::of_points(points, vec![("hold".to_owned(), 2)]);
    let removed = edited(&start, &HOLD, &CurveEdit::Remove { point: 1 }).unwrap();
    assert_eq!(places(&removed), vec![[0.0, 0.0], [0.6, 0.5], [1.0, 0.0]]);
    assert_eq!(removed.marker("hold"), Some(1), "the marker follows its point");
    assert!(edited(&start, &HOLD, &CurveEdit::Remove { point: 0 }).is_none());
    assert!(edited(&start, &HOLD, &CurveEdit::Remove { point: 3 }).is_none());
    assert!(
        edited(&start, &HOLD, &CurveEdit::Remove { point: 2 }).is_none(),
        "it holds the marker"
    );
    // The status line says why, in the marker's own label.
    assert_eq!(
        kept_for_marker(&start, &HOLD, 2).as_deref(),
        Some("This point holds the Hold marker.")
    );
    assert_eq!(kept_for_marker(&start, &HOLD, 1), None, "no marker there");
}

/// With wrap, moving either end's value moves both, so the curve still
/// ends where it starts.
#[test]
fn wrap_keeps_both_ends_at_one_value() {
    let start = curve(&[[0.0, 0.2], [0.5, 1.0], [1.0, 0.2]]);
    let first = edited(
        &start,
        &WRAP,
        &CurveEdit::Move {
            point: 0,
            to: [0.0, 0.6],
        },
    )
    .unwrap();
    assert_eq!((first.points()[0].y, first.points()[2].y), (0.6, 0.6));
    let last = edited(
        &start,
        &WRAP,
        &CurveEdit::Move {
            point: 2,
            to: [1.0, 0.1],
        },
    )
    .unwrap();
    assert_eq!((last.points()[0].y, last.points()[2].y), (0.1, 0.1));
}

/// With odd symmetry an edit on either half moves both, turned around the
/// centre, and the centre point stays.
#[test]
fn odd_symmetry_holds_in_every_edit() {
    let start = curve(&[[0.0, 0.0], [0.25, 0.1], [0.5, 0.5], [0.75, 0.9], [1.0, 1.0]]);
    let right = edited(
        &start,
        &ODD,
        &CurveEdit::Move {
            point: 3,
            to: [0.8, 0.7],
        },
    )
    .unwrap();
    assert_eq!(places(&right)[3], [0.8, 0.7]);
    let p = places(&right)[1];
    assert!(
        (p[0] - 0.2).abs() < 1e-6 && (p[1] - 0.3).abs() < 1e-6,
        "the twin follows: {p:?}"
    );
    let left = edited(
        &start,
        &ODD,
        &CurveEdit::Move {
            point: 1,
            to: [0.2, 0.3],
        },
    )
    .unwrap();
    assert_eq!(places(&left)[3], [0.8, 0.7], "an edit on the left half moves its twin");
    assert!(
        edited(
            &start,
            &ODD,
            &CurveEdit::Move {
                point: 2,
                to: [0.5, 0.8]
            }
        )
        .is_none()
    );
    let bent = edited(&start, &ODD, &CurveEdit::Bend { segment: 0, bend: 0.4 }).unwrap();
    assert_eq!((bent.points()[0].bend, bent.points()[3].bend), (0.4, -0.4));
    let added = edited(&start, &ODD, &CurveEdit::Add { x: 0.1 }).unwrap();
    assert_eq!(added.points().len(), 7, "a point and its twin");
}

/// A marker moves to any point, an end included, and the point it left can
/// then go; a marker the slot does not declare, or a point past the last,
/// edits nothing, and a marker the curve lacks is placed.
#[test]
fn a_marker_moves_to_any_point() {
    let start = Curve::of_points(
        [[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]]
            .iter()
            .map(|&[x, y]| CurvePoint::new(x, y))
            .collect(),
        vec![("hold".to_owned(), 1)],
    );
    let moved = edited(&start, &HOLD, &CurveEdit::Mark { marker: 0, point: 2 }).unwrap();
    assert_eq!(moved.marker("hold"), Some(2));
    let removed = edited(&moved, &HOLD, &CurveEdit::Remove { point: 1 }).unwrap();
    assert_eq!(places(&removed), vec![[0.0, 0.0], [1.0, 0.0]]);
    assert_eq!(removed.marker("hold"), Some(1), "it follows its point");
    assert_eq!(edited(&start, &HOLD, &CurveEdit::Mark { marker: 0, point: 1 }), None);
    assert_eq!(edited(&start, &HOLD, &CurveEdit::Mark { marker: 1, point: 0 }), None);
    assert_eq!(edited(&start, &HOLD, &CurveEdit::Mark { marker: 0, point: 3 }), None);
    let bare = curve(&[[0.0, 0.0], [1.0, 1.0]]);
    let placed = edited(&bare, &HOLD, &CurveEdit::Mark { marker: 0, point: 0 }).unwrap();
    assert_eq!(placed.marker("hold"), Some(0));
}

/// Which points of `curve` play as smooth.
fn smooth(curve: &Curve) -> Vec<bool> {
    (0..curve.points().len()).map(|point| curve.is_smooth(point)).collect()
}

/// A point turns smooth and back. An end of a curve that does not repeat,
/// and a point beside a jump, stay corners.
#[test]
fn a_point_turns_smooth_and_back() {
    let start = curve(&[[0.0, 0.0], [0.5, 1.0], [1.0, 0.3]]);
    let turn = |curve: &Curve, point, smooth| edited(curve, &PLAIN, &CurveEdit::Smooth { point, smooth });
    let round = turn(&start, 1, true).unwrap();
    assert_eq!(smooth(&round), [false, true, false]);
    assert_eq!(turn(&round, 1, false).unwrap(), start);
    assert_eq!(
        [turn(&start, 0, true), turn(&start, 2, true), turn(&start, 9, true)],
        [None, None, None]
    );
    let jump = curve(&[[0.0, 0.0], [0.5, 1.0], [0.5, 0.2], [1.0, 0.3]]);
    assert_eq!([turn(&jump, 1, true), turn(&jump, 2, true)], [None, None]);
}

/// The two ends of a curve that repeats turn together.
#[test]
fn a_repeating_curve_turns_both_ends() {
    let start = curve(&[[0.0, 0.5], [0.25, 1.0], [0.75, 0.0], [1.0, 0.5]]);
    for point in [0, 3] {
        let edit = CurveEdit::Smooth { point, smooth: true };
        let round = edited(&start, &WRAP, &edit).unwrap();
        assert_eq!(smooth(&round), [true, false, false, true]);
    }
}

/// A turn on the left half of an odd curve turns the twin too.
#[test]
fn an_odd_curve_turns_both_twins() {
    let start = curve(&[[0.0, 0.0], [0.25, 0.4], [0.5, 0.5], [0.75, 0.6], [1.0, 1.0]]);
    let edit = CurveEdit::Smooth { point: 1, smooth: true };
    assert_eq!(
        smooth(&edited(&start, &ODD, &edit).unwrap()),
        [false, true, false, true, false]
    );
}

/// The ends are never removed, so no smooth point becomes one. A new point
/// is smooth when one beside it is.
#[test]
fn a_new_point_takes_the_kind_beside_it() {
    let start = curve(&[[0.0, 0.0], [0.4, 1.0], [0.7, 0.2], [1.0, 0.3]]);
    let turn = CurveEdit::Smooth { point: 1, smooth: true };
    let round = edited(&start, &PLAIN, &turn).unwrap();
    for point in [0, 3] {
        assert_eq!(edited(&round, &PLAIN, &CurveEdit::Remove { point }), None);
    }
    let added = |x| edited(&round, &PLAIN, &CurveEdit::Add { x }).unwrap();
    assert_eq!(smooth(&added(0.2)), [false, true, true, false, false]);
    assert_eq!(smooth(&added(0.9)), [false, true, false, false, false]);
}

/// A smooth end hides a segment's bend and keeps it: no edit changes it, and
/// it shapes the line again when both ends are corners.
#[test]
fn a_smooth_point_keeps_the_bends_beside_it() {
    let start = curve(&[[0.0, 0.0], [0.5, 1.0], [1.0, 0.3]]);
    let bent = edited(&start, &PLAIN, &CurveEdit::Bend { segment: 0, bend: 0.6 }).unwrap();
    let round = edited(&bent, &PLAIN, &CurveEdit::Smooth { point: 1, smooth: true }).unwrap();
    for bend in [0.0, -0.3] {
        assert_eq!(edited(&round, &PLAIN, &CurveEdit::Bend { segment: 0, bend }), None);
    }
    let back = edited(
        &round,
        &PLAIN,
        &CurveEdit::Smooth {
            point: 1,
            smooth: false,
        },
    )
    .unwrap();
    assert_eq!(back, bent);
}

/// A slot that pins its ends at 0.
const PINS: CurveSpec = CurveSpec {
    pins: Some([0.0, 0.0]),
    ..PLAIN
};

/// A pinned end does not move, and the points between do. Unpinned, the ends
/// move, and stay unpinned when they are back where the slot pins them. A pin
/// puts both back in one edit.
#[test]
fn pinned_ends_move_only_once_unpinned() {
    let start = curve(&[[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]]);
    let to = |curve: &Curve, point, y| edited(curve, &PINS, &CurveEdit::Move { point, to: [0.5, y] });
    assert_eq!([to(&start, 0, 0.4), to(&start, 2, 0.4)], [None, None]);
    let lower = to(&start, 1, 0.8).unwrap();
    assert!(lower.is_pinned(&PINS));
    let free = edited(&start, &PINS, &CurveEdit::Pin { pinned: false }).unwrap();
    assert_eq!(places(&free), places(&start), "the shape stays");
    let raised = to(&to(&free, 0, 0.2).unwrap(), 2, 0.6).unwrap();
    assert_eq!(places(&raised), [[0.0, 0.2], [0.5, 1.0], [1.0, 0.6]]);
    let back = to(&to(&raised, 0, 0.0).unwrap(), 2, 0.0).unwrap();
    assert!(!back.is_pinned(&PINS), "only the player pins");
    let pinned = edited(&raised, &PINS, &CurveEdit::Pin { pinned: true }).unwrap();
    assert_eq!(pinned, start);
    assert_eq!(edited(&pinned, &PINS, &CurveEdit::Pin { pinned: true }), None);
    assert_eq!(edited(&start, &PLAIN, &CurveEdit::Pin { pinned: false }), None);
}
