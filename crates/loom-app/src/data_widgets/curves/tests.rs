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
