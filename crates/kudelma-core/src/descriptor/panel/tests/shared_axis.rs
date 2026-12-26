//! One handle axis that two parameters share (module-faces.md, A handle
//! whose second axis changes with the mode).

use super::*;

/// Two parameters on one axis may never both show.
#[test]
fn two_parameters_on_one_axis_never_both_show() {
    static PARAMS: [ParamSpec; 3] = [GAIN, CUTOFF, param("time", 1.0, 10.0, 1.0, "ms")];
    static BOTH_SHOW: FaceSpec = FaceSpec {
        handles: &[Handle::either("cutoff", "gain", "time")],
        ..FACE
    };
    static BOTH_SHOW_PANEL: [Widget; 4] = [
        Widget::face(0, 0, 9, 4, &BOTH_SHOW),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
        Widget::knob(6, 4, "time"),
    ];
    let module = ModuleDescriptor {
        params: &PARAMS,
        panel: Panel::new(15, 7, &BOTH_SHOW_PANEL),
        displays: &[],
        ..NAMED
    };
    let error = module.check_panel().unwrap_err();
    assert!(error.contains("panel widget `face` (response curve)"), "{error}");
    assert!(error.contains("only in modes that hide the first"), "{error}");
}
