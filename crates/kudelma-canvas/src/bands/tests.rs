use super::*;

/// A thread's dots are the same from both ends, so a row and its band
/// mirror each other, and no two dots touch.
#[test]
fn a_thread_mirrors() {
    let (from, to) = (Point::new(10.0, 40.0), Point::new(60.0, 110.0));
    let dots = thread_dots(from, to, 6.0);
    assert_eq!((dots[0], dots[dots.len() - 1]), (from, to));
    for (a, b) in dots.iter().zip(dots.iter().rev()) {
        assert!(
            (a.x + b.x - 70.0).abs() < 0.2 && (a.y + b.y - 150.0).abs() < 0.2,
            "{a:?} {b:?}"
        );
    }
    for ends in dots.windows(2) {
        assert!((ends[1].x - ends[0].x).hypot(ends[1].y - ends[0].y) > 4.0);
    }
}

/// A thread between two level places is a straight row of dots.
#[test]
fn a_level_thread_is_straight() {
    let dots = thread_dots(Point::new(0.0, 5.0), Point::new(60.0, 5.0), 6.0);
    assert_eq!(dots.len(), 11);
    assert!(dots.iter().all(|dot| (dot.y - 5.0).abs() < 0.001));
}
