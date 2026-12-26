//! The registry's checks of a slopes face: what it takes, and each bad
//! slopes face it refuses (module-faces.md, The slopes face).

use super::*;
use crate::{Slope, SlopesDraw};

/// The parameters of a module with a slopes face.
static PARAMS: [ParamSpec; 2] = [
    param("colour", 0.0, 1.0, 0.0, "").integer().choices(&["White", "Pink"]),
    param("level", 0.0, 1.0, 1.0, ""),
];

/// A flat line, and one that falls.
const FLAT: Slope = Slope {
    db_per_octave: 0.0,
    words: "even",
};
const FALLS: Slope = Slope {
    db_per_octave: -3.0,
    words: "softer highs",
};

/// What the good face draws.
const DRAW: SlopesDraw = SlopesDraw {
    choice: "colour",
    slopes: &[FLAT, FALLS],
};

/// The panel check of a module whose face draws `draw` with `handles`.
fn check(draw: SlopesDraw, handles: &'static [Handle]) -> Result<(), String> {
    let face: &'static FaceSpec = Box::leak(Box::new(FaceSpec {
        kind: FaceKind::Slopes,
        handles,
        reads: &[],
        mode: None,
        draws: FaceDraw::Slopes(draw),
    }));
    let widgets: &'static [Widget] = Box::leak(Box::new([
        Widget::face(0, 0, 11, 6, face),
        Widget::select(0, 6, "colour"),
        Widget::knob(7, 6, "level"),
    ]));
    let module = ModuleDescriptor {
        params: &PARAMS,
        panel: Panel::new(11, 9, widgets),
        ..NAMED
    };
    module.check_panel()
}

/// The registry takes a slopes face with a line for each choice, and
/// refuses a bad list, count, line, or handle, each by name.
#[test]
fn the_registry_refuses_each_bad_slopes_face() {
    assert_eq!(check(DRAW, &[]), Ok(()));
    let refused = |draw: SlopesDraw, expected: &str| {
        let error = check(draw, &[]).unwrap_err();
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    };
    let choice = "level";
    refused(SlopesDraw { choice, ..DRAW }, "no such parameter with choices");
    let slopes = &[FALLS];
    refused(SlopesDraw { slopes, ..DRAW }, "1 slopes for the 2 choices");
    const RISES: Slope = Slope {
        db_per_octave: 3.0,
        words: "bright",
    };
    let slopes = &[FLAT, RISES];
    refused(SlopesDraw { slopes, ..DRAW }, "flat or fall");
    let slopes = &[FLAT, FLAT];
    refused(SlopesDraw { slopes, ..DRAW }, "needs a line that falls");
    const HANDLE: &[Handle] = &[Handle::along("level")];
    let error = check(DRAW, HANDLE).unwrap_err();
    assert!(error.contains("no handles"), "{error}");
}
