use super::*;
use kudelma_core::{CurvePoint, data_index};
use kudelma_modules::test_modules;

/// A curve of `points`, each `(x, y, bend)`.
fn curve(points: &[(f32, f32, f32)]) -> Curve {
    Curve::new(
        points
            .iter()
            .map(|&(x, y, bend)| CurvePoint {
                bend,
                ..CurvePoint::new(x, y)
            })
            .collect(),
        [],
    )
    .0
}

/// A straight segment draws its two ends alone, and the points are the
/// curve's.
#[test]
fn a_straight_curve_draws_its_points_alone() {
    let data = curve_data(&curve(&[(0.0, 0.0, 0.0), (0.5, 1.0, 0.0), (1.0, 0.25, 0.0)]), "x", "y");
    assert_eq!(data.points, [[0.0, 0.0], [0.5, 1.0], [1.0, 0.25]]);
    assert_eq!(data.line, data.points);
}

/// A bent segment draws its line through places between its ends, each
/// where the module reads the curve, left to right, and still meets both
/// points exactly. At the steepest bends, rising and falling, the middle
/// of every piece lies within the tolerance of the curve, so a larger view
/// draws the bend the module plays.
#[test]
fn a_bent_segment_is_drawn_where_the_module_reads_it() {
    for (from, to, bend) in [(0.0, 1.0, 1.0), (0.0, 1.0, -1.0), (1.0, 0.0, 1.0), (1.0, 0.0, -1.0)] {
        let bent = curve(&[(0.0, from, bend), (1.0, to, 0.0)]);
        let data = curve_data(&bent, "x", "y");
        assert!(data.line.len() > 2, "the bend is drawn");
        assert!(data.line.len() <= 1025, "at most 1,024 pieces");
        assert_eq!(data.line.first(), Some(&[0.0, from]));
        assert_eq!(data.line.last(), Some(&[1.0, to]));
        for &[x, y] in &data.line[1..data.line.len() - 1] {
            assert_eq!(y, bent.value_at(x), "{x}");
        }
        for pair in data.line.windows(2) {
            let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
            assert!(x1 > x0, "left to right");
            let middle = bent.value_at((x0 + x1) * 0.5);
            let off = (middle - (y0 + y1) * 0.5).abs();
            assert!(off <= TOLERANCE, "bend {bend} from {from}: {off} off at {x0}..{x1}");
        }
    }
    // Above the straight line for a positive bend on a rise.
    let data = curve_data(&curve(&[(0.0, 0.0, 0.7), (1.0, 1.0, 0.0)]), "x", "y");
    assert!(data.line.iter().all(|&[x, y]| y >= x));
}

/// The canvas puts a bend handle at the middle of a segment, moved by its
/// share of the bend: that is the line the module reads, rising and
/// falling, at every bend.
#[test]
fn the_bend_handle_lies_on_the_line_the_module_reads() {
    for (from, to) in [(0.0_f32, 1.0_f32), (0.9, 0.2)] {
        for bend in [-1.0, -0.4, 0.0, 0.25, 1.0] {
            let read = curve(&[(0.0, from, bend), (1.0, to, 0.0)]).value_at(0.5);
            let handle = (from + to) * 0.5 + (to - from).abs() * bend * kudelma_canvas::BEND_REACH;
            assert!((read - handle).abs() < 1e-6, "bend {bend}: {read} and {handle}");
        }
    }
}

/// On an odd curve the left half is the right half turned round, and each
/// handle still lies on the line.
#[test]
fn an_odd_curve_s_handles_lie_on_its_line() {
    let spec = CurveSpec {
        odd: true,
        pins: None,
        wrap: false,
        markers: &[],
    };
    let mut odd = curve(&[
        (0.0, 0.0, 0.0),
        (0.25, 0.4, 0.0),
        (0.5, 0.5, 0.0),
        (0.75, 0.6, 0.0),
        (1.0, 1.0, 0.0),
    ]);
    for (segment, bend) in [(0, 0.7), (2, -0.6)] {
        let edit = kudelma_canvas::CurveEdit::Bend { segment, bend };
        odd = crate::curve_edits::edited(&odd, &spec, &edit).expect("a bend");
    }
    let data = curve_data(&odd, "in", "out");
    for section in 0..4 {
        let [x, y] = data.bend_middle(section).expect("a section that bends");
        assert!((odd.value_at(x) - y).abs() < 1e-5, "section {section}");
    }
}

/// A jump is an upright piece: the left point's value, then the right
/// point's, at one `x`, with no line drawn across it.
#[test]
fn a_jump_is_an_upright_piece() {
    let data = curve_data(
        &curve(&[(0.0, 0.0, 0.0), (0.5, 0.2, 0.9), (0.5, 0.9, 0.0), (1.0, 1.0, 0.0)]),
        "x",
        "y",
    );
    assert_eq!(data.line, [[0.0, 0.0], [0.5, 0.2], [0.5, 0.9], [1.0, 1.0]]);
}

/// A slot at its default draws its default: the descriptor's points, or
/// the straight line a new slot holds. A refresh with nothing new works no
/// curve out again.
#[test]
fn a_slot_at_its_default_draws_its_default() {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap();
    app.commit();
    app.refresh_values();
    let descriptor = &test_modules::SEQUENCE;
    let on = |slot| {
        descriptor
            .panel
            .widgets
            .iter()
            .position(|w| w.data_slot() == Some(slot))
            .unwrap()
    };
    let tile = crate::surface::drawn_tile(&app.session.hierarchy, id.0);
    let views = app.session.data_widgets.views();
    assert_eq!(views.curve(tile, on("curve")).unwrap().points, [[0.0, 0.0], [1.0, 1.0]]);
    assert_eq!(
        views.curve(tile, on("shape")).unwrap().points,
        [[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]]
    );
    let builds = app.session.data_widgets.builds();
    app.refresh_values();
    assert_eq!(app.session.data_widgets.builds(), builds);
}

/// A curve's words are a summary in its axis words, then its points while
/// there are at most eight; with more, the summary alone.
#[test]
fn a_curve_says_its_summary_then_its_few_points() {
    let few = [[0.0, 0.0], [0.25, 0.8], [0.25, 0.1], [1.0, 0.8]];
    assert_eq!(
        curve_words("time", "level", &few),
        "4 points, time 0.00 to 1.00, level 0.00 to 0.80, highest at time 0.25: \
         point 1 of 4, time 0.00, level 0.00; point 2 of 4, time 0.25, level 0.80; \
         point 3 of 4, time 0.25, level 0.10; point 4 of 4, time 1.00, level 0.80"
    );
    let eight: Vec<[f32; 2]> = (0..8).map(|i| [i as f32 / 7.0, 0.5]).collect();
    assert!(curve_words("phase", "level", &eight).contains("; point 8 of 8, phase 1.00, level 0.50"));
    let many: Vec<[f32; 2]> = (0..9).map(|i| [i as f32 / 8.0, i as f32 / 8.0]).collect();
    assert_eq!(
        curve_words("phase", "level", &many),
        "9 points, phase 0.00 to 1.00, level 0.00 to 1.00, highest at phase 1.00"
    );
}

/// A new curve in the slot is worked out once and drawn, and setting the
/// slot back to its default draws the default again. A refresh with
/// nothing new in between works nothing out.
#[test]
fn a_new_curve_is_worked_out_once_and_its_default_returns() {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap();
    app.commit();
    app.refresh_values();
    let descriptor = &test_modules::SEQUENCE;
    let slot = data_index!(test_modules::SEQUENCE, "curve");
    let index = (descriptor.panel.widgets.iter())
        .position(|w| w.data_slot() == Some("curve"))
        .unwrap();
    let tile = crate::surface::drawn_tile(&app.session.hierarchy, id.0);
    let drawn = |app: &crate::App| {
        app.session
            .data_widgets
            .views()
            .curve(tile, index)
            .unwrap()
            .points
            .clone()
    };
    let straight = drawn(&app);
    assert_eq!(straight, [[0.0, 0.0], [1.0, 1.0]]);
    let builds = app.session.data_widgets.builds();
    let new = curve(&[(0.0, 0.2, 0.0), (0.5, 0.9, 0.0), (1.0, 0.4, 0.0)]);
    app.session
        .controller
        .set_data(id, slot, SlotData::Curve(Arc::new(new)))
        .unwrap();
    app.commit();
    app.refresh_values();
    assert_eq!(drawn(&app), [[0.0, 0.2], [0.5, 0.9], [1.0, 0.4]]);
    assert_eq!(app.session.data_widgets.builds(), builds + 1);
    app.refresh_values();
    assert_eq!(app.session.data_widgets.builds(), builds + 1, "nothing new");
    app.session.controller.set_data(id, slot, SlotData::Empty).unwrap();
    app.commit();
    app.refresh_values();
    assert_eq!(drawn(&app), straight, "the default line returns");
    assert_eq!(app.session.data_widgets.builds(), builds + 2);
}

/// Even steps are the same across and up; beats are four a beat across,
/// whatever the beat's note value, and the default even steps up.
#[test]
fn a_snap_takes_its_steps_from_the_bar() {
    use kudelma_core::{CurveSnap, TimeSignature};
    assert_eq!(snap_steps(CurveSnap::Even(8), TimeSignature::new(3, 4)), [8, 8]);
    assert_eq!(snap_steps(CurveSnap::Beats, TimeSignature::FOUR_FOUR), [16, 16]);
    assert_eq!(snap_steps(CurveSnap::Beats, TimeSignature::new(3, 4)), [12, 16]);
    assert_eq!(snap_steps(CurveSnap::Beats, TimeSignature::new(7, 8)), [28, 16]);
}

/// A segment with smooth ends is drawn where the module reads it, also when
/// it bends one way and then the other and its middle lies on the straight
/// line.
#[test]
fn a_smooth_segment_is_drawn_where_the_module_reads_it() {
    let points = [(0.0, 0.5), (0.2, 0.0), (0.6, 1.0), (1.0, 0.4)].map(|(x, y)| CurvePoint {
        smooth: true,
        ..CurvePoint::new(x, y)
    });
    let curve = Curve::of_points(points.to_vec(), Vec::new());
    let data = curve_data(&curve, "x", "y");
    for n in 0..=1000 {
        let x = n as f32 / 1000.0;
        let (drawn, read) = (data.height_at(x).unwrap(), curve.value_at(x));
        assert!((drawn - read).abs() <= TOLERANCE * 1.5, "at {x}: {drawn}, not {read}");
    }
    assert!(!data.bends_at(1) && data.bend_middle(1).is_none(), "no handle");
}

/// Each point says its kind: an end of a curve that does not repeat and a
/// point beside a jump are always corners, and an end of one that repeats is
/// not.
#[test]
fn a_point_says_why_it_is_always_a_corner() {
    let plain = CurveSpec {
        wrap: false,
        odd: false,
        pins: None,
        markers: &[],
    };
    let curve = curve(&[
        (0.0, 0.5, 0.0),
        (0.3, 1.0, 0.0),
        (0.6, 0.2, 0.0),
        (0.6, 0.9, 0.0),
        (1.0, 0.5, 0.0),
    ]);
    let kinds = |spec: &CurveSpec| [0, 1, 2, 3, 4].map(|point| point_kind(&curve, spec, point));
    use PointKind::{Corner, End, Jump};
    assert_eq!(kinds(&plain), [End, Corner, Jump, Jump, End]);
    let repeats = CurveSpec { wrap: true, ..plain };
    assert_eq!(kinds(&repeats), [Corner, Corner, Jump, Jump, Corner]);
}
