//! The registry's checks of a split face: what it takes, and each bad split
//! face it refuses (module-faces.md, The split face).

use super::*;
use crate::SplitDraw;

/// Levels for the registry tests: the tone alone.
fn levels(_: &[f32]) -> [f32; 2] {
    [1.0, 0.0]
}

/// The parameters of a module with a split face.
static PARAMS: [ParamSpec; 2] = [
    param("frequency", 0.1, 20_000.0, 100.0, "Hz"),
    param("mix", 0.0, 1.0, 1.0, ""),
];

/// What the good face draws.
const DRAW: SplitDraw = SplitDraw {
    tone: 440.0,
    spacing: "frequency",
    levels,
    replaced_by: "in",
};

/// The panel check of a module whose face draws `draw` with `handles`.
fn check(draw: SplitDraw, handles: &'static [Handle]) -> Result<(), String> {
    let face: &'static FaceSpec = Box::leak(Box::new(FaceSpec {
        kind: FaceKind::Split,
        handles,
        reads: &[],
        mode: None,
        draws: FaceDraw::Split(draw),
    }));
    let widgets: &'static [Widget] = Box::leak(Box::new([
        Widget::face(0, 0, 11, 5, face),
        Widget::knob(0, 5, "frequency"),
        Widget::knob(4, 5, "mix"),
    ]));
    let module = ModuleDescriptor {
        params: &PARAMS,
        panel: Panel::new(11, 8, widgets),
        ..NAMED
    };
    module.check_panel()
}

/// The registry takes a split face with one handle on both axes, and
/// refuses a bad tone, spacing, input, or handle, each by name.
#[test]
fn the_registry_refuses_each_bad_split_face() {
    const BOTH: &[Handle] = &[Handle::both("frequency", "mix")];
    assert_eq!(check(DRAW, BOTH), Ok(()));
    let refused = |draw: SplitDraw, handles: &'static [Handle], expected: &str| {
        let error = check(draw, handles).unwrap_err();
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    };
    refused(SplitDraw { tone: 0.0, ..DRAW }, BOTH, "a frequency above 0");
    refused(SplitDraw { spacing: "mix", ..DRAW }, BOTH, "no such parameter in Hz");
    let replaced_by = "nothing";
    refused(SplitDraw { replaced_by, ..DRAW }, BOTH, "no such input");
    const ALONG: &[Handle] = &[Handle::along("frequency")];
    refused(DRAW, &[], "one handle");
    refused(DRAW, ALONG, "one handle");
}
