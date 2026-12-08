use super::*;
use loom_core::CurvePoint;

/// A curve of `points`, each `(x, y, bend)`.
fn curve(points: &[(f32, f32, f32)]) -> Curve {
    Curve::new(
        points.iter().map(|&(x, y, bend)| CurvePoint { x, y, bend }).collect(),
        [],
    )
    .0
}

/// A straight segment draws its two ends alone, and the points are the
/// curve's.
#[test]
fn a_straight_curve_draws_its_points_alone() {
    let data = curve_data(&curve(&[(0.0, 0.0, 0.0), (0.5, 1.0, 0.0), (1.0, 0.25, 0.0)]));
    assert_eq!(data.points, [[0.0, 0.0], [0.5, 1.0], [1.0, 0.25]]);
    assert_eq!(data.line, data.points);
}

/// A bent segment draws its line through the places between its ends,
/// each where the module reads the curve, in order, and still meets both
/// points exactly.
#[test]
fn a_bent_segment_is_drawn_where_the_module_reads_it() {
    let bent = curve(&[(0.0, 0.0, 0.7), (1.0, 1.0, 0.0)]);
    let data = curve_data(&bent);
    assert_eq!(data.line.len(), SAMPLES + 1);
    assert_eq!(data.line.first(), Some(&[0.0, 0.0]));
    assert_eq!(data.line.last(), Some(&[1.0, 1.0]));
    for pair in data.line.windows(2) {
        assert!(pair[1][0] > pair[0][0], "left to right");
    }
    for &[x, y] in &data.line {
        assert_eq!(y, bent.value_at(x), "{x}");
    }
    // Above the straight line for a positive bend.
    assert!(data.line[SAMPLES / 2][1] > data.line[SAMPLES / 2][0]);
}

/// A jump is an upright piece: the left point's value, then the right
/// point's, at one `x`, with no line drawn across it.
#[test]
fn a_jump_is_an_upright_piece() {
    let data = curve_data(&curve(&[
        (0.0, 0.0, 0.0),
        (0.5, 0.2, 0.9),
        (0.5, 0.9, 0.0),
        (1.0, 1.0, 0.0),
    ]));
    assert_eq!(data.line, [[0.0, 0.0], [0.5, 0.2], [0.5, 0.9], [1.0, 1.0]]);
}

/// A slot at its default draws its default: the descriptor's points, or
/// the straight line a new slot holds. A refresh with nothing new works no
/// curve out again.
#[test]
fn a_slot_at_its_default_draws_its_default() {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module("test.sequence").unwrap();
    app.commit();
    app.refresh_values();
    let descriptor = &loom_modules::test_modules::SEQUENCE;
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
