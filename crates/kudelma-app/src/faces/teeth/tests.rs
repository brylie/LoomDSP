use super::*;

/// With no turns the line runs from end to end through each column's higher
/// side, and each column spans its two sides.
#[test]
fn a_plain_slope_is_its_own_line() {
    let (points, spans) = columns(&[], |x| 1.0 - x);
    assert_eq!(points.first(), Some(&[0.0, 1.0]));
    assert_eq!(points.last(), Some(&[1.0, 0.0]));
    assert!(points.windows(2).all(|pair| pair[0][0] < pair[1][0]), "left to right");
    assert!(points.iter().all(|[x, y]| (y - (1.0 - x)).abs() < 1e-6), "on the slope");
    assert_eq!(spans.len(), COLUMNS);
    assert!(spans.iter().all(|&[from, to, low, high]| from < to && low < high));
}

/// A tooth narrower than a column is drawn at its true place and height, and
/// a column with many teeth spans them all.
#[test]
fn no_tooth_is_missed() {
    // One peak in the middle of a column, and ten peaks and floors in the
    // last one.
    let tooth = 100.5 / COLUMNS as f32;
    let last = (COLUMNS - 1) as f32 / COLUMNS as f32;
    let crowd: Vec<f32> = (1..=20).map(|i| last + i as f32 * 0.000_2).collect();
    let height = |x: f32| {
        if x == tooth {
            1.0
        } else if let Some(i) = crowd.iter().position(|&place| place == x) {
            if i % 2 == 0 { 0.9 } else { 0.1 }
        } else {
            0.5
        }
    };
    let turns: Vec<f32> = std::iter::once(tooth).chain(crowd.iter().copied()).collect();
    let (points, spans) = columns(&turns, height);
    assert!(points.contains(&[tooth, 1.0]), "the tooth's own point");
    assert_eq!(spans[100][2..], [0.5, 1.0]);
    assert_eq!(spans[COLUMNS - 1][2..], [0.1, 0.9]);
}

/// Where the last column's edge is a floor among crowded teeth, the line still
/// ends at the top of the teeth, with no hook down to that floor.
#[test]
fn a_crowded_line_ends_at_the_top_of_its_teeth() {
    // A peak in the middle of each column and a floor at each of its sides.
    let turns: Vec<f32> = (1..=2 * COLUMNS)
        .map(|half| half as f32 / (2 * COLUMNS) as f32)
        .collect();
    let height = |x: f32| 0.5 - 0.5 * (x * COLUMNS as f32 * std::f32::consts::TAU).cos();
    assert!(height(1.0) < 0.01, "the edge is a floor");
    let (points, _) = columns(&turns, height);
    let [x, y] = *points.last().unwrap();
    assert!(x == 1.0 && y > 0.99, "ends at {x}, {y}");
}
