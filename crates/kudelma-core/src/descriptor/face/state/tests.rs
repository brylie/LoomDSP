use crate::descriptor::fixtures::*;
use crate::descriptor::*;

/// A view of the fixture's two outputs.
const VIEW: StateView = StateView {
    x: "low",
    y: "high",
    dots: false,
    cycles: 3,
};

/// A state space face with these views, whose path counts cycles of `rate`.
const fn face(kind: FaceKind, views: &'static [StateView], rate: &'static str) -> FaceSpec {
    FaceSpec {
        kind,
        handles: &[],
        reads: &[],
        mode: None,
        draws: FaceDraw::StateSpace(StateDraw {
            views,
            view: |_| 0,
            shape: |_| Vec::new(),
            rate,
            place: |_, _| "",
        }),
    }
}

/// The registry's answer for a module with this face.
fn check(face: &'static FaceSpec) -> Result<(), String> {
    let widgets: &'static [Widget] = Box::leak(Box::new([Widget::face(0, 0, 12, 12, face)]));
    ModuleDescriptor {
        panel: Panel::new(12, 12, widgets),
        ..NAMED
    }
    .check_panel()
}

/// A state space face draws two outputs of its module and counts its path in
/// cycles of one of its parameters, at least one; anything else is refused
/// (module-faces.md, The shape form).
#[test]
fn a_state_space_draws_outputs_and_counts_cycles() {
    static LOST: [StateView; 1] = [StateView { y: "ghost", ..VIEW }];
    static SHORT: [StateView; 1] = [StateView { cycles: 0, ..VIEW }];
    static GOOD: FaceSpec = face(FaceKind::StateSpace, &[VIEW], "cutoff");
    static EMPTY: FaceSpec = face(FaceKind::StateSpace, &[], "cutoff");
    static NO_PORT: FaceSpec = face(FaceKind::StateSpace, &LOST, "cutoff");
    static NO_RATE: FaceSpec = face(FaceKind::StateSpace, &[VIEW], "ghost");
    static NO_PATH: FaceSpec = face(FaceKind::StateSpace, &SHORT, "cutoff");
    static WRONG_KIND: FaceSpec = face(FaceKind::Bar, &[VIEW], "cutoff");
    assert_eq!(check(&GOOD), Ok(()));
    for (wrong, says) in [
        (&EMPTY, "at least one view"),
        (&NO_PORT, "`ghost`: no such output"),
        (&NO_RATE, "`ghost`: no such parameter"),
        (&NO_PATH, "at least one cycle"),
        (&WRONG_KIND, "state space kind"),
    ] {
        let error = check(wrong).unwrap_err();
        assert!(error.contains(says), "{error}");
    }
}

/// A view past the last is the last, so no parameter value can leave the
/// face with nothing to draw.
#[test]
fn a_view_past_the_last_is_the_last() {
    let draw = StateDraw {
        views: &[VIEW, StateView { dots: true, ..VIEW }],
        view: |_| 9,
        shape: |_| Vec::new(),
        rate: "cutoff",
        place: |_, _| "",
    };
    assert!(draw.view_at(&[]).dots);
    assert_eq!(draw.trail(&[]).cycles, 3);
}
