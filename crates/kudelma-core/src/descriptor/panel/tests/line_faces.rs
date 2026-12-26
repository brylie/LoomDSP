//! The registry's checks of a number line face (module-faces.md, The
//! registry checks it).

use super::*;

/// The registry refuses a number line that draws an input or output the
/// module lacks, and one whose handle has two axes.
#[test]
fn the_registry_refuses_each_bad_number_line() {
    static PARAMS: [ParamSpec; 2] = [GAIN, CUTOFF];
    let line_refused = |widgets: &'static [Widget], expected: &str| {
        let module = ModuleDescriptor {
            params: &PARAMS,
            panel: Panel::new(15, 7, widgets),
            displays: &[],
            ..NAMED
        };
        let error = module.check_panel().unwrap_err();
        assert!(error.contains("panel widget `face` (number line)"), "{error}");
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    };
    static NO_INPUT: FaceSpec = FaceSpec {
        kind: FaceKind::NumberLine,
        handles: &[],
        reads: &[],
        mode: None,
        draws: FaceDraw::NumberLine {
            form: crate::LineForm::Remap {
                input: "nothing",
                output: "low",
            },
        },
    };
    static NO_INPUT_PANEL: [Widget; 1] = [Widget::face(0, 0, 8, 4, &NO_INPUT)];
    line_refused(&NO_INPUT_PANEL, "input `nothing`: no such input");
    static NO_OUTPUT: FaceSpec = FaceSpec {
        draws: FaceDraw::NumberLine {
            form: crate::LineForm::Remap {
                input: "in",
                output: "nothing",
            },
        },
        ..NO_INPUT
    };
    static NO_OUTPUT_PANEL: [Widget; 1] = [Widget::face(0, 0, 8, 4, &NO_OUTPUT)];
    line_refused(&NO_OUTPUT_PANEL, "output `nothing`: no such output");
    static ACROSS: FaceSpec = FaceSpec {
        handles: &[Handle::both("gain", "cutoff")],
        draws: FaceDraw::NumberLine {
            form: crate::LineForm::Remap {
                input: "in",
                output: "low",
            },
        },
        ..NO_INPUT
    };
    static ACROSS_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &ACROSS),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    line_refused(&ACROSS_PANEL, "a number line's handles have one axis");
}
