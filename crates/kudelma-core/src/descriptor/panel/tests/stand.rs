//! The registry's checks of a response curve's handle whose parameter is no
//! frequency (module-faces.md, A handle on a distance).

use super::*;

/// Where the test's handle stands: on mark 1, at 1 kHz.
fn at_one(_: &[f32], _: &crate::ResponseContext<'_>, _: Option<usize>) -> Option<(usize, f32)> {
    Some((1, 1_000.0))
}

/// What the test's curve draws, with a handle that stands for `time`.
const STANDS: FaceDraw = FaceDraw::ResponseCurve {
    responses: &["low"],
    magnitude: flat,
    axis: crate::ResponseAxis::Level([-48.0, 24.0]),
    every_response: false,
    peaks: None,
    turns: None,
    whole: None,
    follows_scale: false,
    stand: Some(crate::HandleStand {
        param: "time",
        at: at_one,
    }),
    line: None,
};

/// A handle in no Hz is taken where the face says where it stands, and a
/// stand for a parameter with no handle is refused.
#[test]
fn a_handle_in_no_hz_says_where_it_stands() {
    static PARAMS: [ParamSpec; 3] = [GAIN, CUTOFF, param("time", 1.0, 10.0, 1.0, "ms")];
    static TAKEN: FaceSpec = FaceSpec {
        handles: &[Handle::along("cutoff"), Handle::along("time")],
        draws: STANDS,
        ..FACE
    };
    static REFUSED: FaceSpec = FaceSpec {
        handles: &[Handle::along("cutoff")],
        draws: STANDS,
        ..FACE
    };
    static TAKEN_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 9, 4, &TAKEN),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "time"),
    ];
    static REFUSED_PANEL: [Widget; 2] = [Widget::face(0, 0, 9, 4, &REFUSED), Widget::knob(0, 4, "cutoff")];
    let check = |widgets: &'static [Widget]| {
        let module = ModuleDescriptor {
            params: &PARAMS,
            panel: Panel::new(15, 7, widgets),
            displays: &[],
            ..NAMED
        };
        module.check_panel()
    };
    check(&TAKEN_PANEL).unwrap();
    let error = check(&REFUSED_PANEL).unwrap_err();
    assert!(error.contains("`time` stands on the curve"), "{error}");
    let placed: Vec<&str> = TAKEN.placed_handles().map(|handle| handle.along).collect();
    assert_eq!(placed, ["cutoff"], "only the frequency has a band");
}
