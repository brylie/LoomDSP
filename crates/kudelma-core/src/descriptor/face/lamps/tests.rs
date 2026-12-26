//! Registry checks for the lamp column (module-faces.md, The lamp column).

use crate::descriptor::fixtures::*;
use crate::descriptor::*;

/// The lit port's display value, counted from 1.
static PICKED: [DisplaySpec; 1] = [DisplaySpec {
    name: "picked",
    label: "Picked",
    description: "The output in use, from 1.",
    kind: DisplayKind::Level,
    range: DisplayRange {
        min: 0.0,
        max: 2.0,
        unit: "",
        format: crate::DisplayFormat::Number { decimals: 0 },
    },
    text: None,
}];

/// A count from 1 to 2, one for each of the fixture's two outputs.
static TWO: [ParamSpec; 1] = [param("count", 1.0, 2.0, 2.0, "").integer()];

/// The count and a free number for a handle to move.
static WITH_GAIN: [ParamSpec; 2] = [param("count", 1.0, 2.0, 2.0, "").integer(), GAIN];

/// A count up to 3, one more than the fixture has outputs.
static THREE: [ParamSpec; 1] = [param("count", 1.0, 3.0, 2.0, "").integer()];

/// A column beside both outputs, lit by `picked`.
const DRAW: LampsDraw = LampsDraw {
    outputs: true,
    first: 0,
    cells: LampCells::Count("count"),
    lit: LampLit::Port("picked"),
    fade: None,
    noun: "outputs",
    words: LampWords::Port("gets the input"),
    off: None,
    names: false,
};

/// A lamp face with these reads and handles.
const fn face(reads: &'static [&'static str], handles: &'static [Handle]) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::Lamps,
        handles,
        reads,
        mode: None,
        draws: FaceDraw::Lamps(DRAW),
    }
}

/// Checks a module with this face, at this size, and these parameters.
fn check(face: &'static FaceSpec, size: u8, params: &'static [ParamSpec]) -> Result<(), String> {
    let widgets: &'static [Widget] = Box::leak(Box::new([Widget::face(0, 0, size, size, face)]));
    ModuleDescriptor {
        displays: &PICKED,
        params,
        panel: Panel::new(4, 4, widgets),
        ..NAMED
    }
    .check_panel()
}

/// A column that reads its display, counts by a whole number, and has a
/// port for each cell passes.
#[test]
fn a_lamp_column_on_its_ports_passes() {
    static FACE: FaceSpec = face(&["picked"], &[]);
    assert_eq!(check(&FACE, 0, &TWO), Ok(()));
}

/// A column that does not read its lit display is refused.
#[test]
fn a_lamp_column_must_read_its_lit_display() {
    static FACE: FaceSpec = face(&[], &[]);
    let error = check(&FACE, 0, &TWO).unwrap_err();
    assert!(error.contains("must read it"), "{error}");
}

/// A count whose top passes the ports on its side is refused.
#[test]
fn a_lamp_column_needs_a_port_for_each_cell() {
    static FACE: FaceSpec = face(&["picked"], &[]);
    let error = check(&FACE, 0, &THREE).unwrap_err();
    assert!(error.contains("a port for each cell"), "{error}");
}

/// Its inputs move it, so a handle is refused. The panel's own handle
/// checks would refuse this one sooner, so the test asks the lamp check.
#[test]
fn a_lamp_column_has_no_handles() {
    static HANDLES: [Handle; 1] = [Handle {
        along: "gain",
        across: None,
        instead: None,
        level: false,
    }];
    static FACE: FaceSpec = face(&["picked"], &HANDLES);
    let module = ModuleDescriptor {
        displays: &PICKED,
        params: &WITH_GAIN,
        ..NAMED
    };
    let error = module.check_lamps_draw(&FACE).unwrap_err();
    assert!(error.contains("no handles"), "{error}");
}

/// It stands on its ports' rows, so a face with a panel size is refused.
#[test]
fn a_lamp_column_has_no_panel_size() {
    static FACE: FaceSpec = face(&["picked"], &[]);
    let error = check(&FACE, 2, &TWO).unwrap_err();
    assert!(error.contains("lamp column"), "{error}");
}

/// A mask is never blended, so a column lit by one with a fade is refused.
#[test]
fn a_lamp_column_lit_by_a_mask_has_no_fade() {
    static FACE: FaceSpec = FaceSpec {
        kind: FaceKind::Lamps,
        handles: &[],
        reads: &["picked"],
        mode: None,
        draws: FaceDraw::Lamps(LampsDraw {
            lit: LampLit::Mask("picked"),
            fade: Some(("picked", "picked")),
            ..DRAW
        }),
    };
    let module = ModuleDescriptor {
        displays: &PICKED,
        params: &TWO,
        ..NAMED
    };
    let error = module.check_lamps_draw(&FACE).unwrap_err();
    assert!(error.contains("never blended"), "{error}");
}

/// A column lit by a mask reads its mask display as any column reads its
/// lit port.
#[test]
fn a_lamp_column_lit_by_a_mask_passes() {
    static FACE: FaceSpec = FaceSpec {
        kind: FaceKind::Lamps,
        handles: &[],
        reads: &["picked"],
        mode: None,
        draws: FaceDraw::Lamps(LampsDraw {
            lit: LampLit::Mask("picked"),
            words: LampWords::Code,
            ..DRAW
        }),
    };
    assert_eq!(check(&FACE, 0, &TWO), Ok(()));
}

/// Checks a module with these widgets and the `picked` display.
fn check_widgets(widgets: &'static [Widget]) -> Result<(), String> {
    ModuleDescriptor {
        displays: &PICKED,
        params: &TWO,
        panel: Panel::new(4, 4, widgets),
        ..NAMED
    }
    .check_panel()
}

/// A light beside an output's jack passes, and takes no grid place
/// (module-faces.md, A lamp beside one jack).
#[test]
fn a_light_beside_an_output_passes_and_takes_no_room() {
    static WIDGETS: [Widget; 1] = [Widget::light(0, 0, "picked").beside("high")];
    assert_eq!(check_widgets(&WIDGETS), Ok(()));
    let module = ModuleDescriptor {
        displays: &PICKED,
        panel: Panel::new(4, 4, &WIDGETS),
        ..NAMED
    };
    assert_eq!(module.widget_size(&WIDGETS[0]), (0, 0));
}

/// A light beside a jack takes no room, so it overlaps no widget on the
/// panel, whatever its grid place says.
#[test]
fn a_light_beside_a_jack_overlaps_nothing() {
    static WIDGETS: [Widget; 2] = [
        Widget::knob(0, 0, "count"),
        Widget::light(1, 1, "picked").beside("high"),
    ];
    assert_eq!(check_widgets(&WIDGETS), Ok(()));
}

/// Only a light stands beside a jack.
#[test]
fn only_a_light_stands_beside_a_jack() {
    static WIDGETS: [Widget; 1] = [Widget::readout(0, 0, 3, "picked").beside("high")];
    assert!(check_widgets(&WIDGETS).is_err_and(|e| e.contains("only a light")));
}

/// A light stands beside an output: not an input, and not a missing port.
#[test]
fn a_light_stands_beside_an_output_only() {
    static INPUT: [Widget; 1] = [Widget::light(0, 0, "picked").beside("cutoff")];
    static MISSING: [Widget; 1] = [Widget::light(0, 0, "picked").beside("nowhere")];
    for widgets in [&INPUT, &MISSING] {
        assert!(check_widgets(widgets).is_err_and(|e| e.contains("is not one")));
    }
}

/// One lamp beside a port, and none beside a port a lamp column covers.
#[test]
fn a_covered_or_doubled_port_has_no_lamp() {
    static FACE: FaceSpec = face(&["picked"], &[]);
    static COVERED: [Widget; 2] = [
        Widget::face(0, 0, 0, 0, &FACE),
        Widget::light(0, 0, "picked").beside("high"),
    ];
    static TWICE: [Widget; 2] = [
        Widget::light(0, 0, "picked").beside("high"),
        Widget::light(0, 0, "picked").beside("high"),
    ];
    assert!(check_widgets(&COVERED).is_err_and(|e| e.contains("covers")));
    assert!(check_widgets(&TWICE).is_err_and(|e| e.contains("one lamp")));
}

/// A module with these ports, role, and one meter in the row of `port`.
fn check_port_meter(
    inputs: &'static [PortSpec],
    outputs: &'static [PortSpec],
    role: ModuleRole,
    widgets: &'static [Widget],
) -> Result<(), String> {
    ModuleDescriptor {
        inputs,
        outputs,
        role,
        panel: Panel::new(0, 0, widgets),
        ..NAMED
    }
    .check_panel()
}

/// A meter stands in the row of an audio output module's input or of an
/// output, when the other half of the row is empty, and takes no room
/// (module-faces.md, The meter in a port row).
#[test]
fn a_meter_stands_in_a_row_with_an_empty_half() {
    static ON_INPUT: [Widget; 1] = [Widget::port_meter("cutoff")];
    static ON_OUTPUT: [Widget; 1] = [Widget::port_meter("high")];
    let (inputs, outputs) = (NAMED.inputs, NAMED.outputs);
    assert_eq!(
        check_port_meter(inputs, &[], ModuleRole::AudioOutput(None), &ON_INPUT),
        Ok(())
    );
    assert_eq!(check_port_meter(&[], outputs, NAMED.role, &ON_OUTPUT), Ok(()));
    assert_eq!(NAMED.widget_size(&ON_INPUT[0]), (0, 0));
    let module = ModuleDescriptor {
        inputs: &[],
        panel: Panel::new(0, 0, &ON_OUTPUT),
        ..NAMED
    };
    assert!(!module.is_growable(&[]), "it keeps its size");
    assert!(!module.has_port_lamp(&[]), "it is no lamp");
}

/// The registry refuses the meter where the other half of the row holds a
/// port, on a port the module does not have, on the input of a module that
/// is no audio output, and twice in one row.
#[test]
fn a_port_meter_needs_its_port_and_its_room() {
    static ON_INPUT: [Widget; 1] = [Widget::port_meter("cutoff")];
    static ON_OUTPUT: [Widget; 1] = [Widget::port_meter("high")];
    static MISSING: [Widget; 1] = [Widget::port_meter("nowhere")];
    static TWICE: [Widget; 2] = [Widget::port_meter("high"), Widget::port_meter("high")];
    let (inputs, outputs) = (NAMED.inputs, NAMED.outputs);
    let refused = |result: Result<(), String>, why: &str| {
        let error = result.expect_err(why);
        assert!(error.contains(why), "{error}");
    };
    refused(
        check_port_meter(inputs, outputs, NAMED.role, &ON_OUTPUT),
        "the other half",
    );
    refused(
        check_port_meter(inputs, outputs, ModuleRole::AudioOutput(None), &ON_INPUT),
        "the other half",
    );
    refused(check_port_meter(&[], outputs, NAMED.role, &MISSING), "is no port");
    refused(
        check_port_meter(inputs, &[], NAMED.role, &ON_INPUT),
        "only an audio output",
    );
    refused(
        check_port_meter(&[], outputs, NAMED.role, &TWICE),
        "one widget in the row",
    );
}

/// A mask of the two outputs' gates, and one of a single gate.
static GATES: [DisplaySpec; 2] = [
    DisplaySpec {
        name: "both",
        label: "Both",
        description: "Each output's gate.",
        kind: DisplayKind::Gate,
        range: DisplayRange::gates(2),
        text: None,
    },
    DisplaySpec {
        name: "one",
        label: "One",
        description: "One gate.",
        kind: DisplayKind::Gate,
        range: DisplayRange::UNIT,
        text: None,
    },
];

/// Checks a module with these widgets and the gate displays.
fn check_gates(displays: &'static [DisplaySpec], widgets: &'static [Widget]) -> Result<(), String> {
    ModuleDescriptor {
        displays,
        params: &[],
        panel: Panel::new(4, 4, widgets),
        ..NAMED
    }
    .check_panel()
}

/// Checks a panel of `widgets` on a module with four inputs and `outputs`.
fn check_rows(widgets: &'static [Widget], outputs: &'static [PortSpec]) -> Result<(), String> {
    static INPUTS: [PortSpec; 4] = [port("a"), port("b"), port("c"), port("d")];
    ModuleDescriptor {
        inputs: &INPUTS,
        outputs,
        params: &TWO,
        panel: Panel::new(5, 3, widgets),
        ..NAMED
    }
    .check_panel()
}

/// A column of a fixed two ports, lit by gate mask `lit`, which `reads`
/// names.
const fn gate_face(lit: &'static str, reads: &'static [&'static str]) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::Lamps,
        handles: &[],
        reads,
        mode: None,
        draws: FaceDraw::Lamps(LampsDraw {
            cells: LampCells::Ports(2),
            lit: LampLit::Mask(lit),
            words: LampWords::Code,
            ..DRAW
        }),
    }
}

/// A gate mask's range says how many gates it holds: 0 to 2ⁿ − 1, and a
/// single gate's is the unit range (telemetry.md, Gate values, rule 7).
#[test]
fn a_gate_range_gives_its_gate_count() {
    assert_eq!(
        DisplayRange::gates(1),
        DisplayRange {
            format: crate::DisplayFormat::Number { decimals: 0 },
            ..DisplayRange::UNIT
        }
    );
    assert_eq!(DisplayRange::UNIT.gate_count(), Some(1));
    assert_eq!(DisplayRange::gates(2).gate_count(), Some(2));
    assert_eq!(DisplayRange::gates(16).max, 65_535.0);
    assert_eq!(DisplayRange::gates(16).gate_count(), Some(16));
    for (min, max) in [(0.0, 2.0), (0.0, 0.0), (1.0, 3.0), (0.0, 1.5), (0.0, 131_071.0)] {
        let range = DisplayRange {
            min,
            max,
            ..DisplayRange::UNIT
        };
        assert_eq!(range.gate_count(), None, "{min} to {max}");
    }
}

/// The registry refuses a gate display whose range no mask has.
#[test]
fn a_gate_display_has_a_mask_range() {
    static BAD: [DisplaySpec; 1] = [DisplaySpec {
        range: DisplayRange {
            min: 0.0,
            max: 2.0,
            unit: "",
            format: crate::DisplayFormat::Number { decimals: 0 },
        },
        ..GATES[0]
    }];
    assert_eq!(check_gates(&GATES, &[]), Ok(()));
    let error = check_gates(&BAD, &[]).unwrap_err();
    assert!(
        error.contains("display `both`: a gate's range is 0 to 2ⁿ − 1"),
        "{error}"
    );
}

/// A column of two cells lit by a mask of two gates passes; lit by a
/// single gate it reads a bit nobody publishes, so it is refused.
#[test]
fn a_lamp_column_reads_no_gate_past_its_mask() {
    static BOTH: FaceSpec = gate_face("both", &["both"]);
    static ONE: FaceSpec = gate_face("one", &["one"]);
    static BOTH_PANEL: [Widget; 1] = [Widget::face(0, 0, 0, 0, &BOTH)];
    static ONE_PANEL: [Widget; 1] = [Widget::face(0, 0, 0, 0, &ONE)];
    assert_eq!(check_gates(&GATES, &BOTH_PANEL), Ok(()));
    let error = check_gates(&GATES, &ONE_PANEL).unwrap_err();
    assert!(
        error.contains("a lamp column of 2 cells reads `one`, which holds fewer gates"),
        "{error}"
    );
}

/// A light says one gate's "on" or "off", so it may not stand for a mask
/// of two; one gate is fine.
#[test]
fn only_a_face_reads_more_than_one_gate() {
    static ONE: [Widget; 1] = [Widget::light(0, 0, "one")];
    static BOTH: [Widget; 1] = [Widget::light(0, 0, "both")];
    assert_eq!(check_gates(&GATES, &ONE), Ok(()));
    let error = check_gates(&GATES, &BOTH).unwrap_err();
    assert!(
        error.contains("panel widget `both`: only a face reads more than one gate"),
        "{error}"
    );
}

/// A column of voices takes its light and its words as voices too, and reads
/// both of its displays.
#[test]
fn a_column_of_voices_is_voices_throughout() {
    const VOICES: LampsDraw = LampsDraw {
        cells: LampCells::Voices(2),
        lit: LampLit::Voices {
            first: "picked",
            count: "picked",
        },
        words: LampWords::Voices,
        ..DRAW
    };
    assert_eq!(VOICES.reads().count(), 2);
    let checked = |draw: LampsDraw| {
        let face: &'static FaceSpec = Box::leak(Box::new(FaceSpec {
            draws: FaceDraw::Lamps(draw),
            ..face(&["picked"], &[])
        }));
        check(face, 0, &TWO)
    };
    assert_eq!(checked(VOICES), Ok(()));
    let error = checked(LampsDraw {
        words: LampWords::Code,
        ..VOICES
    })
    .unwrap_err();
    assert!(error.contains("column of voices"), "{error}");
    let error = checked(LampsDraw {
        cells: LampCells::Voices(3),
        ..VOICES
    })
    .unwrap_err();
    assert!(error.contains("a port for each cell"), "{error}");
}

/// A number stands in the port row of an input with no output across from
/// it, and takes no room on the panel (panels.md, Beside an input).
#[test]
fn a_number_stands_in_an_empty_port_row() {
    static WIDGETS: [Widget; 1] = [Widget::number(0, 0, "count").beside("b")];
    static ONE: [PortSpec; 1] = [port("out")];
    assert_eq!(check_rows(&WIDGETS, &ONE), Ok(()));
    let size = NAMED.widget_size(&WIDGETS[0]);
    assert_eq!(size, (0, 0));
}

/// A number is refused beside an output, a missing port, a jack across from
/// it, with no output on the tile, and as the second in its row.
#[test]
fn a_number_is_refused_in_a_row_it_cannot_have() {
    static B: [Widget; 1] = [Widget::number(0, 0, "count").beside("b")];
    static OUTPUT: [Widget; 1] = [Widget::number(0, 0, "count").beside("out")];
    static TWICE: [Widget; 2] = [
        Widget::number(0, 0, "count").beside("b"),
        Widget::number(0, 0, "count").beside("b"),
    ];
    static ONE: [PortSpec; 1] = [port("out")];
    static BOTH: [PortSpec; 2] = [port("out"), port("more")];
    let refused = |result: Result<(), String>, why: &str| {
        assert!(result.as_ref().is_err_and(|e| e.contains(why)), "{why}: {result:?}");
    };
    refused(check_rows(&OUTPUT, &ONE), "is not one");
    refused(check_rows(&B, &BOTH), "has an output");
    refused(check_rows(&B, &[]), "needs an output");
    refused(check_rows(&TWICE, &ONE), "one number");
}
