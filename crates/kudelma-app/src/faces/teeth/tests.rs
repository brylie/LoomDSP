use super::*;
use std::f32::consts::TAU;

/// The turns and the height of a comb whose teeth are `width` columns apart,
/// from a floor at 0, up to 1.
fn even(width: f32) -> (Vec<f32>, impl Fn(f32) -> f32) {
    let half = 0.5 * width / COLUMNS as f32;
    let turns = (1..).map(|turn| turn as f32 * half).take_while(|&x| x <= 1.0).collect();
    (turns, move |x: f32| 0.5 - 0.5 * (x / (2.0 * half) * TAU).cos())
}

/// With no turns the line is the curve from end to end, with no fill.
#[test]
fn a_plain_slope_is_its_own_line() {
    let (points, spans) = teeth(&[], |x| 1.0 - x);
    assert_eq!(points.first(), Some(&[0.0, 1.0]));
    assert_eq!(points.last(), Some(&[1.0, 0.0]));
    assert!(points.windows(2).all(|pair| pair[0][0] < pair[1][0]), "left to right");
    assert!(points.iter().all(|[x, y]| (y - (1.0 - x)).abs() < 1e-6), "on the slope");
    assert!(spans.is_empty());
}

/// Teeth with room are a line alone, through every peak and every floor at
/// its true place, also where they fall between two columns' sides.
#[test]
fn teeth_with_room_are_a_line_through_every_turn() {
    let (turns, height) = even(7.3);
    let (points, spans) = teeth(&turns, &height);
    assert!(spans.is_empty());
    assert!(points.windows(2).all(|pair| pair[0][0] < pair[1][0]), "left to right");
    for &turn in &turns {
        assert!(points.contains(&[turn, height(turn)]), "the turn at {turn}");
    }
}

/// Crowded teeth are the line of their peaks, with no dip, and an even fill
/// from the line of their floors up to that line. The line runs
/// level to the edge, with no hook, though a floor is there.
#[test]
fn crowded_teeth_are_the_line_of_their_peaks() {
    for width in [0.4, 1.0, 2.7, 3.9] {
        let (turns, height) = even(width);
        let (points, spans) = teeth(&turns, &height);
        assert!(points.len() <= 2 * COLUMNS, "{width}");
        let line: Vec<_> = points.iter().filter(|point| point[0] >= turns[0]).collect();
        assert!(line.iter().all(|point| point[1] > 0.999), "{width}: {line:?}");
        assert_eq!(points.last().unwrap()[0], 1.0);
        assert!(
            spans
                .iter()
                .all(|&[from, to, low, top]| from < to && low <= top && top > 0.999)
        );
        assert_eq!(spans.last().unwrap()[1], 1.0);
        assert!(
            spans.iter().all(|span| span[2] < 0.001),
            "{width}: every column's foot is a floor"
        );
    }
}

/// Where the teeth close up, the line changes over at a peak: the last whose
/// tooth has room. Before it is no fill, and after it no point under the
/// peaks.
#[test]
fn the_line_changes_over_at_a_peak() {
    // The first peak at a tenth of the axis, each gap 0.9 of the one before.
    let (mut place, mut gap, mut peaks) = (0.1, 0.1, Vec::new());
    while place < 1.0 && peaks.len() < 60 {
        peaks.push(place);
        gap *= 0.9;
        place += gap;
    }
    let mut turns = vec![peaks[0]];
    for pair in peaks.windows(2) {
        turns.extend([0.5 * (pair[0] + pair[1]), pair[1]]);
    }
    let height = |x: f32| {
        let after = peaks.partition_point(|&peak| peak <= x);
        match (after.checked_sub(1).map(|before| peaks[before]), peaks.get(after)) {
            (Some(from), Some(to)) => 0.5 + 0.5 * ((x - from) / (to - from) * TAU).cos(),
            _ => 1.0,
        }
    };
    let room = side(TOOTH);
    let last = peaks.windows(2).position(|pair| pair[1] - pair[0] < room).unwrap();
    let change = peaks[last];
    assert!(last > 0, "some teeth have room");
    let (points, spans) = teeth(&turns, height);
    assert_eq!(spans[0][0], change, "the fill starts at the peak");
    assert!(points.contains(&[change, height(change)]), "the line goes through it");
    assert!(
        points
            .iter()
            .filter(|point| point[0] >= change)
            .all(|point| point[1] > 0.999)
    );
    let floors = turns.iter().skip(1).step_by(2).filter(|&&floor| floor < change);
    for &floor in floors {
        assert!(points.contains(&[floor, height(floor)]), "the floor at {floor}");
    }
}

/// The line of damped peaks falls with them, and the fill never stands over
/// it.
#[test]
fn a_damped_line_follows_its_peaks() {
    let (turns, height) = even(2.0);
    let (points, spans) = teeth(&turns, |x| height(x) * (1.0 - 0.5 * x));
    let line: Vec<_> = points.iter().filter(|point| point[0] >= turns[0]).collect();
    assert!(line.windows(2).all(|pair| pair[0][1] >= pair[1][1]), "falling");
    assert!(spans.iter().all(|span| span[3] <= along(&points, span[0]) + 1e-6));
}

/// The line without its fill is the same line: through every turn with
/// room, and where the teeth crowd, on the line of their peaks, with few
/// points and few heights worked out.
#[test]
fn the_line_alone_follows_the_same_peaks() {
    for width in [0.4, 1.0, 2.7, 3.9, 7.3] {
        let (turns, height) = even(width);
        let falling = |x: f32| height(x) * (1.0 - 0.5 * x);
        let (points, _) = teeth(&turns, falling);
        let asked = std::cell::Cell::new(0);
        let alone = tops(&turns, |x| {
            asked.set(asked.get() + 1);
            falling(x)
        });
        assert!(
            alone.windows(2).all(|pair| pair[0][0] < pair[1][0]),
            "{width}: left to right"
        );
        assert_eq!(alone.last().unwrap()[0], 1.0, "{width}: to the edge");
        for &[x, y] in alone.iter().filter(|point| point[0] >= turns[0]) {
            assert!((along(&points, x) - y).abs() < 0.01, "{width}: at {x}");
        }
        assert!(asked.get() < 400, "{width}: {} heights", asked.get());
    }
}
