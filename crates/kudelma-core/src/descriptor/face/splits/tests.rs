use crate::descriptor::fixtures::*;
use crate::descriptor::*;

/// A split picture with these handles, of `output`'s values.
const fn face(kind: FaceKind, handles: &'static [Handle], output: &'static str) -> FaceSpec {
    FaceSpec {
        kind,
        handles,
        reads: &[],
        mode: None,
        draws: FaceDraw::Splits(SplitsDraw { dots: |_| &[], output }),
    }
}

/// The registry's answer for a module with this face over a Cutoff knob.
fn check(face: &'static FaceSpec) -> Result<(), String> {
    let widgets: &'static [Widget] =
        Box::leak(Box::new([Widget::face(0, 0, 8, 6, face), Widget::knob(0, 6, "cutoff")]));
    ModuleDescriptor {
        panel: Panel::new(8, 9, widgets),
        ..NAMED
    }
    .check_panel()
}

/// A split picture draws an output of its module and has one handle, which
/// moves along the control it runs over; anything else is refused
/// (module-faces.md, The split picture).
#[test]
fn a_split_picture_runs_along_one_control() {
    static ALONG: [Handle; 1] = [Handle::along("cutoff")];
    static LEVEL: [Handle; 1] = [Handle::level("cutoff")];
    static GOOD: FaceSpec = face(FaceKind::Splits, &ALONG, "low");
    static NO_PORT: FaceSpec = face(FaceKind::Splits, &ALONG, "ghost");
    static NO_HANDLE: FaceSpec = face(FaceKind::Splits, &[], "low");
    static UPRIGHT: FaceSpec = face(FaceKind::Splits, &LEVEL, "low");
    static OTHER: FaceSpec = face(FaceKind::Waveform, &ALONG, "low");
    assert_eq!(check(&GOOD), Ok(()));
    for (spec, why) in [
        (&NO_PORT, "`ghost`: no such output"),
        (&NO_HANDLE, "one handle"),
        (&UPRIGHT, "one handle"),
        (&OTHER, "split picture kind"),
    ] {
        let error = check(spec).unwrap_err();
        assert!(error.contains(why), "{error}");
    }
}
