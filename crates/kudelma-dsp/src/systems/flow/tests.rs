use super::*;

/// `dx/dt = -x`: its exact solution is `x0 e^(-t)`.
struct Decay;

impl Flow<1> for Decay {
    fn derivative(&self, x: &[f64; 1]) -> [f64; 1] {
        [-x[0]]
    }
}

/// A circle: `dx/dt = -y`, `dy/dt = x`.
struct Circle;

impl Flow<2> for Circle {
    fn derivative(&self, x: &[f64; 2]) -> [f64; 2] {
        [-x[1], x[0]]
    }
}

/// RK4 is fourth order: halving the step cuts the error after a fixed time
/// by about 16 (Numerical Recipes, section 17.1).
#[test]
fn rk4_is_fourth_order() {
    let error = |h: f64| {
        let mut x = [1.0];
        let n = (1.0 / h).round() as usize;
        for _ in 0..n {
            x = rk4(&Decay, &x, h);
        }
        (x[0] - (-1.0f64).exp()).abs()
    };
    let ratio = error(0.1) / error(0.05);
    assert!((14.0..18.0).contains(&ratio), "ratio {ratio}");
}

/// The path is the same however fast it is read: read at two speeds, the
/// state after the same number of whole steps is the same to the bit.
#[test]
fn the_path_does_not_depend_on_the_speed() {
    let mut slow = Stepper::new([1.0, 0.0]);
    let mut fast = Stepper::new([1.0, 0.0]);
    for _ in 0..1_000 {
        slow.advance(&Circle, 0.01, 0.25);
    }
    for _ in 0..250 {
        fast.advance(&Circle, 0.01, 1.0);
    }
    assert_eq!(slow.state(), fast.state());
    let s = slow.state();
    assert!((s[0] * s[0] + s[1] * s[1] - 1.0).abs() < 1e-9, "stays on the circle");
}

/// Between steps the read is a straight line from the last step to the next.
#[test]
fn between_steps_the_read_is_linear() {
    let mut stepper = Stepper::new([1.0]);
    let a = stepper.advance(&Decay, 0.1, 0.5)[0];
    let next = rk4(&Decay, &[1.0], 0.1)[0];
    assert!((a - (1.0 + (next - 1.0) * 0.5)).abs() < 1e-15);
}

/// A huge read takes at most [`MOST_STEPS`] steps, and a read that is not a
/// number moves nothing.
#[test]
fn wild_reads_are_bounded() {
    let mut a = Stepper::new([1.0]);
    let mut b = Stepper::new([1.0]);
    a.advance(&Decay, 0.01, 1e12);
    for _ in 0..MOST_STEPS {
        b.advance(&Decay, 0.01, 1.0);
    }
    assert_eq!(a.state(), b.state());
    let before = a.state();
    a.advance(&Decay, 0.01, f64::NAN);
    assert_eq!(a.state(), before);
}
