//! The registry's checks of a sweep face: what it takes, and each bad sweep
//! face it refuses (module-faces.md, The sweep face).

use super::*;
use crate::{SignalType, SweepDraw};

/// A path for the registry tests: it never moves.
fn path(_: &[f32], _: f32) -> f32 {
    100.0
}

/// The parameters of a module with a sweep face.
static PARAMS: [ParamSpec; 4] = [
    param("start", 1.0, 20_000.0, 20.0, "Hz"),
    param("end", 1.0, 20_000.0, 2_000.0, "Hz"),
    param("time", 0.1, 10.0, 1.0, "s"),
    param("curve", 0.0, 1.0, 0.0, ""),
];

/// What the good face draws.
const DRAW: SweepDraw = SweepDraw {
    path,
    other: path,
    axis: [1.0, 20_000.0],
    now: "pitch",
    follows: "in",
    time: "time",
    curve: "curve",
};

/// The panel check of a module whose face draws `draw` with `handles`.
fn check(draw: SweepDraw, handles: &'static [Handle]) -> Result<(), String> {
    let face: &'static FaceSpec = Box::leak(Box::new(FaceSpec {
        kind: FaceKind::Sweep,
        handles,
        reads: &[],
        mode: None,
        draws: FaceDraw::Sweep(draw),
    }));
    let widgets: &'static [Widget] = Box::leak(Box::new([
        Widget::face(0, 0, 15, 7, face),
        Widget::knob(0, 7, "start"),
        Widget::knob(4, 7, "end"),
        Widget::knob(8, 7, "time"),
        Widget::knob(12, 7, "curve"),
    ]));
    let mut pitch = NAMED.outputs[0];
    pitch.name = "pitch";
    pitch.signal = SignalType::Pitch;
    let module = ModuleDescriptor {
        params: &PARAMS,
        outputs: Box::leak(Box::new([pitch])),
        panel: Panel::new(16, 10, widgets),
        ..NAMED
    };
    module.check_panel()
}

/// The registry takes a sweep face with two level handles over its axis, and
/// refuses a bad axis, output, input, parameter, or handle, each by name.
#[test]
fn the_registry_refuses_each_bad_sweep_face() {
    const BOTH: &[Handle] = &[Handle::level("start"), Handle::level("end")];
    assert_eq!(check(DRAW, BOTH), Ok(()));
    let refused = |draw: SweepDraw, handles: &'static [Handle], expected: &str| {
        let error = check(draw, handles).unwrap_err();
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    };
    let axis = [0.0, 20_000.0];
    refused(SweepDraw { axis, ..DRAW }, BOTH, "above 0 Hz");
    refused(SweepDraw { now: "out", ..DRAW }, BOTH, "no such pitch output");
    let follows = "nothing";
    refused(SweepDraw { follows, ..DRAW }, BOTH, "no such input");
    refused(SweepDraw { time: "speed", ..DRAW }, BOTH, "no parameter `speed`");
    let axis = [20.0, 20_000.0];
    refused(SweepDraw { axis, ..DRAW }, BOTH, "over its whole axis");
    const ALONG: &[Handle] = &[Handle::along("start"), Handle::level("end")];
    refused(DRAW, ALONG, "two level handles");
}
