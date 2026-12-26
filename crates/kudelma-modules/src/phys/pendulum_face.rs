//! Pendulum's face: the circle its arms can reach, the arms, and the path of
//! the tip (living-systems.md, Pendulum, rules 6 and 7).

use super::Pendulum;
use kudelma_core::{
    FaceDraw, FaceKind, FaceSpec, Handle, StateArms, StateDraw, StateLook, StatePath, StateRun, StateView,
};
use kudelma_dsp::systems::pendulum::tip;
use std::f64::consts::PI;

/// How many slow swings the path shows: enough for a tumble to fill the
/// circle, and few enough to follow the tip.
const SWINGS: u16 = 4;

/// The lines the circle is drawn with, enough to look round.
const CIRCLE_LINES: u16 = 96;

/// Where the end of both arms held in one line is, at `angle` from straight
/// down: on the circle they can reach.
fn reach(angle: f64) -> [f32; 2] {
    let (x, y) = tip(&[angle, angle, 0.0, 0.0]);
    [x as f32, y as f32]
}

/// The circle the tip can reach.
fn shape(_: &[f32]) -> Vec<StateRun> {
    let points = (0..=CIRCLE_LINES).map(|i| reach(2.0 * PI * f64::from(i) / f64::from(CIRCLE_LINES)));
    vec![StateRun {
        look: StateLook::Guide,
        points: points.collect(),
    }]
}

/// The pivot, the elbow, and the tip, by the two angles as phases, 0.5
/// straight down: the module's own arithmetic, with both arms in one line
/// for the elbow, which is halfway to where they would reach.
fn joints(phases: [f32; 2]) -> [[f32; 2]; 3] {
    let [first, second] = phases.map(|phase| (f64::from(phase) - 0.5) * 2.0 * PI);
    let (x, y) = tip(&[first, second, 0.0, 0.0]);
    [[0.0, 0.0], reach(first).map(|v| v * 0.5), [x as f32, y as f32]]
}

/// Lift's handle sits where the arms are let go from: on the circle, a share
/// of a half turn up from straight down.
fn handle(params: &[f32], _: usize) -> [f32; 2] {
    reach(f64::from(params[Pendulum::LIFT]) * PI)
}

/// Pendulum's face (module-faces.md, The shape form).
pub(super) static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::StateSpace,
    handles: &[Handle::level("lift")],
    reads: &[],
    mode: None,
    draws: FaceDraw::StateSpace(StateDraw {
        views: &[StateView {
            x: "x",
            y: "y",
            frame: [-1.0, 1.0],
            path: StatePath::Line,
            arms: Some(StateArms {
                reads: ["angle1", "angle2"],
                joints,
            }),
            cycles: SWINGS,
        }],
        view: |_| 0,
        shape,
        rule: None,
        rate: "rate",
        place: |_, _| String::new(),
        handle: Some(handle),
        tether: Some([0.0, 0.0]),
        live: None,
        image: None,
    }),
};

#[cfg(test)]
mod tests;
