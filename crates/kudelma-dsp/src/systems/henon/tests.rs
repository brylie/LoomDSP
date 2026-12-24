use super::*;

/// At Hénon's settings the path stays on the attractor, in a box that holds
/// it: x in −1.3 to 1.3, y in −0.4 to 0.4.
#[test]
fn the_path_stays_on_the_attractor() {
    let mut map = Henon::new(0.0, 0.0);
    for _ in 0..100_000 {
        let (x, y) = map.step(Henon::A, Henon::B);
        assert!(x.abs() < 1.3 && y.abs() < 0.4, "{x} {y}");
    }
}

/// The two fixed points of the theory do not move:
/// `x = (b − 1 ± √((1 − b)² + 4a)) / 2a`, `y = b x`.
#[test]
fn fixed_points_do_not_move() {
    let (a, b) = (Henon::A, Henon::B);
    for sign in [1.0, -1.0] {
        let x = (b - 1.0 + sign * ((1.0 - b) * (1.0 - b) + 4.0 * a).sqrt()) / (2.0 * a);
        let mut map = Henon::new(x, b * x);
        let (nx, ny) = map.step(a, b);
        assert!((nx - x).abs() < 1e-12 && (ny - b * x).abs() < 1e-12);
    }
}

/// A setting that sends the path to infinity starts it again instead.
#[test]
fn an_escape_starts_again() {
    let mut map = Henon::new(0.1, 0.0);
    for _ in 0..1_000 {
        let (x, y) = map.step(3.0, 0.3);
        assert!(x.abs() <= ESCAPE && y.abs() <= ESCAPE);
    }
    let (x, y) = map.step(f64::NAN, 0.3);
    assert_eq!((x, y), (0.1, 0.0));
}
