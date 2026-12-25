//! Tests for the sweep face in the app, on the Swept Sine.

use super::*;
use crate::faces::tests::one;
use kudelma_core::{ParamKey, input, output, param};
use kudelma_modules::osc::OSCILLATOR;
use kudelma_modules::osc::SWEEP;

/// What the module's face draws.
fn draw() -> SweepDraw {
    let FaceDraw::Sweep(draw) = SWEEP.face().unwrap().1.draws else {
        panic!("a sweep face");
    };
    draw
}

/// The module's parameters with these changed.
fn params(changed: &[(ParamKey, f32)]) -> Vec<f32> {
    let mut params = SWEEP.default_params();
    for (key, value) in changed {
        params[key.index()] = *value;
    }
    params
}

/// The face's value at these parameters.
fn at(changed: &[(ParamKey, f32)], follows: bool) -> FaceValue {
    let (controller, id) = one(&SWEEP);
    let mut node = controller.graph().node(id).unwrap().clone();
    node.params = params(changed);
    value(&SWEEP, SWEEP.face().unwrap().1, &node, follows)
}

/// Exponential is a straight line and Linear bends over it, each drawn
/// faint while the other is chosen, and both run from Start to End.
#[test]
fn exponential_is_straight_and_linear_bends() {
    let middle = |line: &[[f32; 2]]| line[line.len() / 2][1];
    let ends = |line: &[[f32; 2]]| (line[0][1], line[line.len() - 1][1]);
    let exponential = at(&[], false);
    let FacePicture::Sweep(picture) = &exponential.picture else {
        panic!("a sweep picture");
    };
    let path = &exponential.curves[0].points;
    let (start, end) = ends(path);
    assert!((middle(path) - (start + end) * 0.5).abs() < 1e-4);
    assert!(middle(&picture.other) > middle(path) + 0.1);
    let (other_start, other_end) = ends(&picture.other);
    assert!((other_start - start).abs() < 1e-4 && (other_end - end).abs() < 1e-4);
    let linear = at(&[(param!(SWEEP, "curve"), 1.0)], false);
    assert_eq!(linear.curves[0].points, picture.other);
}

/// The bars stand at the ends of the path, Start at the left and End at the
/// right, also on a sweep down.
#[test]
fn the_bars_stand_at_the_ends_of_the_path() {
    let value = at(
        &[(param!(SWEEP, "start"), 5_000.0), (param!(SWEEP, "end"), 50.0)],
        false,
    );
    let path = &value.curves[0].points;
    let [start, end] = &value.handles[..] else {
        panic!("two handles");
    };
    assert_eq!([start.x, start.y], path[0]);
    assert_eq!([end.x, end.y], path[path.len() - 1]);
    assert!(start.y > end.y);
}

/// A frequency gives back its place on the path, on both curves, up and
/// down; with both ends the same there is none, so there is no dot.
#[test]
fn a_frequency_says_where_the_sweep_is() {
    let (start, end, curve) = (param!(SWEEP, "start"), param!(SWEEP, "end"), param!(SWEEP, "curve"));
    for (from, to) in [(20.0, 20_000.0), (3_000.0, 80.0)] {
        for shape in [0.0, 1.0] {
            let params = params(&[(start, from), (end, to), (curve, shape)]);
            for x in [0.1, 0.5, 0.9] {
                let found = place(draw(), &params, (draw().path)(&params, x)).unwrap();
                assert!((found - x).abs() < 2e-3, "{from} to {to}, {shape}: {x} gave {found}");
            }
        }
    }
    assert_eq!(place(draw(), &params(&[(start, 440.0), (end, 440.0)]), 440.0), None);
}

/// The dot reads the module's own pitch output, and there is none before the
/// first reading.
#[test]
fn the_dot_follows_the_pitch_output() {
    let (controller, id) = one(&SWEEP);
    let node = controller.graph().node(id).unwrap();
    let mut readings = FaceReadings::default();
    let dot =
        |readings: &FaceReadings| live(&controller, (id, node), draw(), now(id, &SWEEP, draw(), readings)).dots[0];
    assert_eq!(dot(&readings), None);
    let port = output!(SWEEP, "pitch").index();
    let hz = (20.0_f32 * 20_000.0).sqrt();
    readings
        .lasts
        .insert(OutputRef { module: id, port }, pitch::from_hz(hz));
    let [x, y] = dot(&readings).expect("a dot");
    assert!((x - 0.5).abs() < 1e-3, "{x}");
    assert!((y - height(draw(), hz)).abs() < 1e-4, "{y}");
}

/// The modulated path is drawn only while it differs.
#[test]
fn a_modulated_path_is_drawn_where_it_plays() {
    let set = params(&[]);
    assert!(live_points(draw(), &set, &set).is_empty());
    let moved = params(&[(param!(SWEEP, "end"), 2_000.0)]);
    let path = live_points(draw(), &set, &moved);
    assert_eq!(path[path.len() - 1][1], height(draw(), 2_000.0));
}

/// The spoken line says both ends, the time, and the curve; with a cable in
/// Phase it says that instead of the time, which then sets nothing.
#[test]
fn the_line_says_the_sweep() {
    assert_eq!(
        at(&[], false).line,
        "Swept Sine frequency path. Start 20 Hz, end 20.0 kHz, time 2.0 s, curve Exponential."
    );
    assert_eq!(
        at(&[], true).line,
        "Swept Sine frequency path. Start 20 Hz, end 20.0 kHz, curve Exponential. Following the Phase input."
    );
}

/// The face finds the cable in Phase in the graph.
#[test]
fn the_face_sees_a_cable_in_phase() {
    let (mut controller, id) = one(&SWEEP);
    assert!(!follows(controller.graph(), id, &SWEEP, draw()));
    let osc = controller.add_module(&OSCILLATOR).unwrap();
    controller
        .connect_ports(osc, output!(OSCILLATOR, "out"), id, input!(SWEEP, "phase"))
        .unwrap();
    assert!(follows(controller.graph(), id, &SWEEP, draw()));
}
