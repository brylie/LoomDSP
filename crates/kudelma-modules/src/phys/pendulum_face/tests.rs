use super::*;
use crate::phys::PENDULUM;
use kudelma_dsp::systems::pendulum::phase;

/// The distance between two points.
fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// From the two angle outputs the face finds the tip that X and Y carry, and
/// an elbow with an arm of the same length on each side of it.
#[test]
fn the_joints_follow_the_angles() {
    for (a1, a2) in [(0.0, 0.0), (0.4, 2.0), (-2.5, 7.0), (3.0, -3.0)] {
        let [pivot, elbow, end] = joints([phase(a1) as f32, phase(a2) as f32]);
        let (x, y) = tip(&[a1, a2, 0.0, 0.0]);
        assert!(far(end, [x as f32, y as f32]) < 1e-5, "{a1} and {a2}: {end:?}");
        assert!((far(pivot, elbow) - 0.5).abs() < 1e-5 && (far(elbow, end) - 0.5).abs() < 1e-5);
    }
}

/// Lift's handle is where the arms are let go from: hanging at 0, level at
/// half, straight up at full, always on the circle.
#[test]
fn the_handle_is_where_the_arms_are_let_go() {
    for (lift, place) in [(0.0, [0.0, -1.0]), (0.5, [1.0, 0.0]), (1.0, [0.0, 1.0])] {
        let mut params: Vec<f32> = PENDULUM.params.iter().map(|p| p.default).collect();
        params[Pendulum::LIFT] = lift;
        assert!(far(handle(&params, 0), place) < 1e-6, "Lift {lift}");
    }
    let circle = &shape(&[])[0].points;
    assert!(circle.iter().all(|&p| (far(p, [0.0, 0.0]) - 1.0).abs() < 1e-6));
}
