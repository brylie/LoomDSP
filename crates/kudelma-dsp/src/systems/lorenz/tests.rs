use super::super::flow::{Stepper, rk4};
use super::*;

/// The three rest points of the theory: the origin, and
/// `(±√(β(ρ−1)), ±√(β(ρ−1)), ρ−1)` (Strogatz, section 9.2).
#[test]
fn rest_points_do_not_move() {
    let lorenz = Lorenz::CLASSIC;
    let c = (lorenz.beta * (lorenz.rho - 1.0)).sqrt();
    for point in [[0.0, 0.0, 0.0], [c, c, lorenz.rho - 1.0], [-c, -c, lorenz.rho - 1.0]] {
        let d = lorenz.derivative(&point);
        assert!(d.iter().all(|v| v.abs() < 1e-12), "{point:?} moves by {d:?}");
    }
}

/// At the classic settings the path stays on the attractor, in a box that
/// holds it, and visits both wings.
#[test]
fn the_path_stays_on_the_attractor_and_visits_both_wings() {
    let mut stepper = Stepper::new([1.0, 1.0, 1.0]);
    let (mut left, mut right) = (0, 0);
    for _ in 0..200_000 {
        let [x, y, z] = stepper.advance(&Lorenz::CLASSIC, 0.005, 1.0);
        assert!(
            x.abs() < 25.0 && y.abs() < 35.0 && (0.0..60.0).contains(&z),
            "{x} {y} {z}"
        );
        if x < -5.0 {
            left += 1;
        }
        if x > 5.0 {
            right += 1;
        }
    }
    assert!(left > 10_000 && right > 10_000, "left {left}, right {right}");
}

/// Two starts a billionth apart part company: the path is chaotic.
#[test]
fn nearby_starts_diverge() {
    let mut a = [1.0, 1.0, 1.0];
    let mut b = [1.0 + 1e-9, 1.0, 1.0];
    for _ in 0..10_000 {
        a = rk4(&Lorenz::CLASSIC, &a, 0.005);
        b = rk4(&Lorenz::CLASSIC, &b, 0.005);
    }
    assert!((a[0] - b[0]).abs() > 1.0);
}

/// Below ρ = 1 every path falls to the origin.
#[test]
fn below_rho_1_it_rests_at_the_origin() {
    let mut x = [5.0, -3.0, 2.0];
    for _ in 0..20_000 {
        x = rk4(&Lorenz::with_rho(0.5), &x, 0.005);
    }
    assert!(x.iter().all(|v| v.abs() < 1e-6));
}

/// A path that starts exactly at the origin, or falls there below ρ = 1,
/// still leaves when ρ rises.
#[test]
fn it_leaves_the_origin() {
    let mut stepper = Stepper::new([0.0, 0.0, 0.0]);
    for _ in 0..50_000 {
        stepper.advance(&Lorenz::with_rho(0.5), 0.005, 1.0);
    }
    assert!(stepper.state()[0].abs() <= FLOOR);
    let mut far = 0.0f64;
    for _ in 0..5_000 {
        far = far.max(stepper.advance(&Lorenz::CLASSIC, 0.005, 1.0)[0].abs());
    }
    assert!(far > 5.0, "it reaches the attractor: {far}");
}
