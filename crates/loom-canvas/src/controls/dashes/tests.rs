//! Tests for the dashes of a joined line.

use super::*;

/// A dash of 4 and a space of 3, as the tokens have it.
const DASH: [f32; 2] = [4.0, 3.0];

/// A point.
fn p(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

/// The length of a piece.
fn length((from, to): &(Point, Point)) -> f32 {
    (to.x - from.x).hypot(to.y - from.y)
}

/// Along a flat line the dashes and spaces have the lengths asked for, and
/// the last dash ends with the line.
#[test]
fn a_flat_line_is_dashed_at_the_lengths_asked_for() {
    let pieces = dashes(&[p(0.0, 5.0), p(16.0, 5.0)], DASH);
    let spans: Vec<(f32, f32)> = pieces.iter().map(|(a, b)| (a.x, b.x)).collect();
    assert_eq!(spans, [(0.0, 4.0), (7.0, 11.0), (14.0, 16.0)]);
}

/// A slope and a vertical jump are dashed by their own length, so a steep
/// part has dashes as long as a flat one.
#[test]
fn a_slope_and_a_jump_are_dashed_along_their_length() {
    for end in [p(0.0, 18.0), p(18.0, 0.0), p(10.8, 14.4)] {
        let pieces = dashes(&[p(0.0, 0.0), end], DASH);
        assert_eq!(pieces.len(), 3, "{end:?}");
        for piece in &pieces {
            assert!((length(piece) - 4.0).abs() < 1e-3, "{end:?}: {piece:?}");
        }
    }
}

/// A dash goes on round a corner, as two pieces that meet there.
#[test]
fn a_dash_goes_on_round_a_corner() {
    let pieces = dashes(&[p(0.0, 0.0), p(3.0, 0.0), p(3.0, 10.0)], DASH);
    assert_eq!(pieces[0], (p(0.0, 0.0), p(3.0, 0.0)));
    assert_eq!(pieces[1], (p(3.0, 0.0), p(3.0, 1.0)));
    assert_eq!(pieces[2], (p(3.0, 4.0), p(3.0, 8.0)));
    assert_eq!(pieces.len(), 3);
}

/// Many short pieces give the same dashes as one long piece, so a curve's
/// samples do not change them.
#[test]
fn the_number_of_points_does_not_change_the_dashes() {
    let many: Vec<Point> = (0..=128).map(|i| p(i as f32 * 0.5, 0.0)).collect();
    let on = |points: &[Point]| -> f32 { dashes(points, DASH).iter().map(length).sum() };
    let whole = on(&[p(0.0, 0.0), p(64.0, 0.0)]);
    assert!((on(&many) - whole).abs() < 1e-2);
}

/// A line shorter than one dash is drawn whole, and fewer than two points
/// draw nothing.
#[test]
fn a_short_line_is_whole_and_a_point_is_nothing() {
    assert_eq!(dashes(&[p(1.0, 1.0), p(3.0, 1.0)], DASH), [(p(1.0, 1.0), p(3.0, 1.0))]);
    assert!(dashes(&[p(1.0, 1.0)], DASH).is_empty());
    assert!(dashes(&[], DASH).is_empty());
    assert!(dashes(&[p(1.0, 1.0), p(1.0, 1.0)], DASH).is_empty());
}

/// A space too short to move along the line is passed over, and a dash too
/// short is drawn as nothing. Neither loses the rest of the line.
#[test]
fn a_length_too_short_to_move_does_not_lose_the_rest() {
    let line = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)];
    let drawn = |dash| -> f32 { dashes(&line, dash).iter().map(length).sum() };
    assert!((drawn([4.0, 1e-9]) - 20.0).abs() < 1e-3, "{}", drawn([4.0, 1e-9]));
    assert!(drawn([1e-9, 3.0]) < 1e-3);
    let spans = |dash| dashes(&[p(100.0, 0.0), p(110.0, 0.0)], dash).len();
    assert_eq!(spans([4.0, 1e-9]), 3, "4, 4, and 2");
}

/// Lengths that cannot be dashes leave the line whole, and so do dashes far
/// too short for the line, however many they would be.
#[test]
fn lengths_that_are_no_dash_leave_the_line_whole() {
    let line = [p(0.0, 0.0), p(10.0, 0.0)];
    for bad in [
        [0.0, 3.0],
        [4.0, 0.0],
        [-1.0, 3.0],
        [f32::NAN, 3.0],
        [1e-9, 1e-9],
        [0.0004, 0.0004],
    ] {
        assert_eq!(dashes(&line, bad), [(line[0], line[1])], "{bad:?}");
    }
    let many = dashes(&line, [0.0006, 0.0006]).len();
    assert!((8_000..9_000).contains(&many), "{many}: short, but within the limit");
}
