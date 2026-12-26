//! Registry checks for the fork (module-faces.md, The fork form).

use crate::descriptor::fixtures::*;
use crate::descriptor::*;

/// A gate display of one gate, named `name`.
const fn gate(name: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label: "Gate",
        description: "High while that way is.",
        kind: DisplayKind::Gate,
        range: DisplayRange::UNIT,
        text: None,
    }
}

/// The last choice: 0 before any, then 1 or 2.
const CHOICE: DisplaySpec = DisplaySpec {
    name: "choice",
    label: "Choice",
    description: "The last way taken.",
    kind: DisplayKind::Level,
    range: DisplayRange {
        min: 0.0,
        max: 2.0,
        unit: "",
        format: crate::DisplayFormat::Number { decimals: 0 },
    },
    text: None,
};

/// Both ways' gates and the last choice.
static DISPLAYS: [DisplaySpec; 3] = [gate("low"), gate("high"), CHOICE];

/// The odds, a share, and a gain that is no share.
static ODDS: [ParamSpec; 2] = [param("odds", 0.0, 1.0, 0.5, ""), GAIN];

/// A fork from `in` to `low` straight on and `high` below.
const DRAW: ForkDraw = ForkDraw {
    from: "in",
    ways: ["low", "high"],
    lit: ["low", "high"],
    choice: "choice",
    odds: "odds",
};

/// A fork face with this drawing and these reads.
const fn face(draw: ForkDraw, reads: &'static [&'static str]) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::Fork,
        handles: &[],
        reads,
        mode: None,
        draws: FaceDraw::Fork(draw),
    }
}

/// Checks a module with this face, at this size, and these displays.
fn check(face: &'static FaceSpec, size: u8, displays: &'static [DisplaySpec]) -> Result<(), String> {
    let widgets: &'static [Widget] = Box::leak(Box::new([Widget::face(0, 0, size, size, face)]));
    ModuleDescriptor {
        displays,
        params: &ODDS,
        panel: Panel::new(4, 4, widgets),
        ..NAMED
    }
    .check_panel()
}

/// The reads a fork needs.
const READS: &[&str] = &["low", "high", "choice"];

/// A fork that names its ports, reads its gates and its choice, and takes
/// its odds from a share passes, with no size of its own.
#[test]
fn a_fork_on_its_ports_passes() {
    static FACE: FaceSpec = face(DRAW, READS);
    assert_eq!(check(&FACE, 0, &DISPLAYS), Ok(()));
}

/// It stands on its ports' rows, so a size on the panel is refused.
#[test]
fn a_fork_has_no_size_of_its_own() {
    static FACE: FaceSpec = face(DRAW, READS);
    let error = check(&FACE, 3, &DISPLAYS).unwrap_err();
    assert!(error.contains("a fork or part cells, on their ports' rows"), "{error}");
}

/// Each name it draws must be a port, a read, and a display of the right
/// kind, and its odds a share.
#[test]
fn a_fork_refuses_what_it_cannot_draw() {
    static NO_INPUT: FaceSpec = face(ForkDraw { from: "gate", ..DRAW }, READS);
    static NO_OUTPUT: FaceSpec = face(
        ForkDraw {
            ways: ["low", "band"],
            ..DRAW
        },
        READS,
    );
    static ONE_WAY: FaceSpec = face(
        ForkDraw {
            ways: ["low", "low"],
            ..DRAW
        },
        READS,
    );
    static UNREAD: FaceSpec = face(DRAW, &["low", "high"]);
    static NOT_A_GATE: FaceSpec = face(
        ForkDraw {
            lit: ["low", "choice"],
            ..DRAW
        },
        READS,
    );
    static GATE_CHOICE: FaceSpec = face(ForkDraw { choice: "high", ..DRAW }, READS);
    static NO_SHARE: FaceSpec = face(ForkDraw { odds: "gain", ..DRAW }, READS);
    for (face, words) in [
        (&NO_INPUT, "no such input"),
        (&NO_OUTPUT, "no such output"),
        (&ONE_WAY, "two outputs"),
        (&UNREAD, "must read it"),
        (&NOT_A_GATE, "a gate display of one gate"),
        (&GATE_CHOICE, "as a level display"),
        (&NO_SHARE, "a share from 0 to 1"),
    ] {
        let error = check(face, 0, &DISPLAYS).unwrap_err();
        assert!(error.contains(words), "{words}: {error}");
    }
}

/// Which way an event goes is chance, so a handle is refused. The panel's
/// own handle checks would refuse it sooner, so the test asks the fork
/// check.
#[test]
fn a_fork_has_no_handles() {
    static HANDLE: [Handle; 1] = [Handle::along("gain")];
    static FACE: FaceSpec = FaceSpec {
        handles: &HANDLE,
        ..face(DRAW, READS)
    };
    let module = ModuleDescriptor {
        displays: &DISPLAYS,
        params: &ODDS,
        ..NAMED
    };
    let error = module.check_fork_draw(&FACE).unwrap_err();
    assert!(error.contains("no handles"), "{error}");
}
