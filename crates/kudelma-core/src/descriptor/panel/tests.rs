use super::*;
use crate::descriptor::fixtures::*;
use crate::descriptor::{
    Channels, DisplayRange, ModuleRole, ParamOptions, ParamRange, PortDefault, PortRange, PortSpec,
};
use crate::signal::SignalType;

#[test]
fn button_mode_turns_a_gesture_into_a_value() {
    let toggle = ButtonMode::Toggle;
    assert_eq!(toggle.press(0.0), Some(1.0));
    assert_eq!(toggle.press(1.0), Some(0.0));
    assert_eq!(toggle.release(), None);
    assert_eq!(toggle.arrow(0.0, true), Some(1.0));
    assert_eq!(toggle.arrow(1.0, true), None);
    assert_eq!(toggle.arrow(1.0, false), Some(0.0));
    assert_eq!(toggle.arrow(0.0, false), None);

    let momentary = ButtonMode::Momentary;
    assert_eq!(momentary.press(0.0), Some(1.0));
    assert_eq!(momentary.release(), Some(0.0));
    assert_eq!(momentary.arrow(0.0, true), None);
    assert_eq!(momentary.arrow(1.0, false), None);
    assert_eq!(ButtonMode::from_value(0.0), ButtonMode::Toggle);
    assert_eq!(ButtonMode::from_value(1.0), ButtonMode::Momentary);
}

/// A button writes its latch in toggle mode and its hold in momentary
/// mode. Other controls write their bind.
#[test]
fn a_button_writes_the_parameter_its_mode_chooses() {
    const fn parameter(name: &'static str) -> ParamSpec {
        ParamSpec {
            name,
            label: name,
            description: "A test parameter.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
    }
    static BUTTONS: ModuleDescriptor = ModuleDescriptor {
        id: "test.buttons",
        version: 1,
        name: "Buttons",
        category: "Test",
        family: crate::Family::Interface,
        description: "A button and a toggle.",
        inputs: &[],
        outputs: &[],
        params: &[parameter("mode"), parameter("on"), parameter("hold").transient()],
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: Panel::new(
            9,
            3,
            &[Widget::button(0, 0, "on", "hold", "mode"), Widget::toggle(6, 0, "mode")],
        ),
        displays: &[],
        data: &[],
        roles: &[],
    };
    let button = &BUTTONS.panel.widgets[0];
    assert_eq!(BUTTONS.control_param(button, &[0.0, 0.0, 0.0]), Some(1));
    assert_eq!(BUTTONS.control_param(button, &[1.0, 0.0, 0.0]), Some(2));
    let toggle = &BUTTONS.panel.widgets[1];
    assert_eq!(BUTTONS.control_param(toggle, &[1.0, 0.0, 0.0]), Some(0));
    assert!(BUTTONS.params[2].is_transient());
    assert!(!BUTTONS.params[1].is_transient());
    // Built at run time too, not only in statics.
    assert!(parameter("x").transient().is_transient());
    assert_eq!(Widget::button(0, 0, "on", "hold", "mode"), *button);
}

/// A named mode can share a panel with a full-width result shape. The
/// registry rejects invalid choice and shape declarations before drawing.
#[test]
fn select_and_shape_panel_bindings_are_checked() {
    fn sample(_: &[f32], x: f32, _: f32) -> f32 {
        x
    }
    static OUTPUT: [PortSpec; 1] = [PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The shaped signal.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }];
    static PARAMS: [ParamSpec; 1] = [param("mode", 0.0, 1.0, 0.0, "").integer().choices(&["First", "Second"])];
    static NOT_WHOLE: [ParamSpec; 1] = [param("mode", 0.0, 1.0, 0.0, "")];
    static VALID: [Widget; 2] = [
        Widget::shape(0, 0, 6, "out", "Result", sample),
        Widget::select(0, 6, "mode"),
    ];
    static BAD_SHAPE: [Widget; 1] = [Widget::shape(0, 0, 0, "out", "Result", sample)];

    let descriptor = |widgets, params| ModuleDescriptor {
        id: "test.choice_shape",
        version: 1,
        name: "Choice and shape",
        category: "Test",
        family: crate::Family::Interface,
        description: "A panel validation test.",
        inputs: &[],
        outputs: &OUTPUT,
        params,
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: Panel::new(6, 9, widgets),
        displays: &[],
        data: &[],
        roles: &[],
    };
    let valid = descriptor(&VALID, &PARAMS);
    assert!(valid.check_panel().is_ok());
    assert_eq!(valid.widget_size(&VALID[0]), (6, 6));
    assert_eq!(valid.widget_size(&VALID[1]), (6, 3));
    assert_eq!(Widget::select(0, 6, "mode"), VALID[1]);
    assert_eq!(Widget::shape(0, 0, 6, "out", "Result", sample), VALID[0]);

    assert!(
        descriptor(&VALID, &NOT_WHOLE)
            .check_panel()
            .unwrap_err()
            .contains("select list")
    );
    assert!(
        descriptor(&BAD_SHAPE, &PARAMS)
            .check_panel()
            .unwrap_err()
            .contains("shape needs")
    );
}

/// A select list takes names or numbers, up to 128 values, and only on a
/// whole-number parameter (panel-widgets.md, Select list).
#[test]
fn a_select_list_needs_a_whole_number_with_at_most_128_values() {
    static SELECT: [Widget; 1] = [Widget::select(0, 0, "p")];
    let spec = |min, max| param("p", min, max, min, "voices");
    assert_eq!(spec(1.0, 4.0).integer().value_count(), 4);
    assert_eq!(
        spec(1.0, 2.0).integer().value_names(),
        ["1 voices", "2 voices"],
        "numbers with the unit"
    );
    let named = spec(0.0, 1.0).integer().choices(&["Off", "On"]);
    assert_eq!(named.value_names(), ["Off", "On"]);

    let check = |param: ParamSpec| -> Result<(), String> {
        let params: &'static [ParamSpec] = Box::leak(Box::new([param]));
        let descriptor = ModuleDescriptor {
            params,
            panel: Panel::new(6, 3, &SELECT),
            ..NAMED
        };
        descriptor.check_panel().map_err(|error| error.to_string())
    };
    assert!(check(spec(1.0, 128.0).integer()).is_ok());
    let too_long = check(spec(1.0, 129.0).integer()).unwrap_err();
    assert!(too_long.contains("select list"), "{too_long}");
    assert!(check(spec(1.0, 4.0)).is_err(), "not a whole number");
}

/// A two-way box takes a whole-number parameter with exactly two names,
/// neither held back, and is at least 5 units wide (panel-widgets.md,
/// Two-way box). Two numbers, three names, a held-back name, and a
/// continuous parameter are refused, with a message that names it.
#[test]
fn a_two_way_box_needs_exactly_two_names_none_held_back() {
    static TWO_WAY: [Widget; 1] = [Widget::two_way(0, 0, "p")];
    static NARROW: [Widget; 1] = [Widget::two_way(0, 0, "p").wide(4)];
    let check = |param: ParamSpec, widgets: &'static [Widget]| -> Result<(), String> {
        let params: &'static [ParamSpec] = Box::leak(Box::new([param]));
        let descriptor = ModuleDescriptor {
            params,
            panel: Panel::new(6, 3, widgets),
            ..NAMED
        };
        descriptor.check_panel().map_err(|error| error.to_string())
    };
    let spec = |max| param("p", 0.0, max, 0.0, "");
    assert!(check(spec(1.0).integer().choices(&["Seconds", "Notes"]), &TWO_WAY).is_ok());
    let refused = [
        spec(1.0).integer(),
        spec(2.0).integer().choices(&["Sine", "Triangle", "Square"]),
        spec(1.0).integer().choices(&["Seconds", "Notes"]).held_back(&[1]),
    ];
    for param in refused {
        let error = check(param, &TWO_WAY).unwrap_err();
        assert!(error.contains("two-way box needs"), "{error}");
    }
    assert!(
        check(spec(1.0).integer().choices(&["Peak", "RMS"]), &NARROW).is_err(),
        "4 is too narrow"
    );
}

/// A fader binds to any parameter, and the registry names it when the
/// parameter does not exist or the fader leaves the panel.
#[test]
fn a_fader_needs_a_parameter_and_room() {
    static PARAMS: [ParamSpec; 1] = [CUTOFF];
    static TALL: [Widget; 1] = [Widget::fader(0, 0, "cutoff")];
    static WIDE: [Widget; 1] = [Widget::fader_horizontal(0, 0, "cutoff")];
    static MISSING: [Widget; 1] = [Widget::fader(0, 0, "nothing")];
    let descriptor = |widgets, width, height| ModuleDescriptor {
        params: &PARAMS,
        panel: Panel::new(width, height, widgets),
        ..NAMED
    };
    assert!(descriptor(&TALL, 3, 8).check_panel().is_ok());
    assert!(descriptor(&WIDE, 6, 3).check_panel().is_ok());
    assert!(descriptor(&TALL, 3, 7).check_panel().unwrap_err().contains("outside"));
    assert!(descriptor(&WIDE, 5, 3).check_panel().unwrap_err().contains("outside"));
    assert!(descriptor(&MISSING, 3, 8).check_panel().is_err());
}

/// An XY pad needs two different parameters that exist and hide together, and
/// its own caption. Its parameters may have different mappings
/// (panel-widgets.md, XY pad).
#[test]
fn an_xy_pad_needs_two_parameters_that_hide_together() {
    const MODE: ParamSpec = param("mode", 0.0, 1.0, 0.0, "").integer();
    static PARAMS: [ParamSpec; 4] = [
        CUTOFF,
        GAIN,
        MODE,
        param("hidden", 0.0, 1.0, 0.0, "").shown_when("mode", &[1]),
    ];
    static GOOD: [Widget; 1] = [Widget::xy_pad(0, 0, "cutoff", "gain", "Place")];
    static SAME: [Widget; 1] = [Widget::xy_pad(0, 0, "gain", "gain", "Place")];
    static MISSING: [Widget; 1] = [Widget::xy_pad(0, 0, "gain", "nothing", "Place")];
    static BLANK: [Widget; 1] = [Widget::xy_pad(0, 0, "cutoff", "gain", " ")];
    static HALF: [Widget; 1] = [Widget::xy_pad(0, 0, "gain", "hidden", "Place")];
    let check = |widgets, size| {
        ModuleDescriptor {
            params: &PARAMS,
            panel: Panel::new(size, size, widgets),
            ..NAMED
        }
        .check_panel()
    };
    assert!(check(&GOOD, 6).is_ok());
    assert!(check(&GOOD, 5).unwrap_err().contains("outside"));
    assert!(check(&SAME, 6).unwrap_err().contains("different"));
    assert!(check(&MISSING, 6).unwrap_err().contains("second parameter"));
    assert!(check(&BLANK, 6).unwrap_err().contains("caption"));
    assert!(check(&HALF, 6).unwrap_err().contains("same choices"));
    assert!(GOOD[0].binds("cutoff") && GOOD[0].binds("gain") && !GOOD[0].binds("mode"));
    assert_eq!(GOOD[0].params().collect::<Vec<_>>(), ["cutoff", "gain"]);
}

/// A pad or a range cannot bind a whole number, because its arrows move by a
/// share of the track (panel-widgets.md, XY pad, and Range).
#[test]
fn a_widget_with_two_values_refuses_whole_numbers() {
    static PARAMS: [ParamSpec; 3] = [
        param("low", 0.0, 127.0, 0.0, "").integer(),
        param("high", 0.0, 127.0, 127.0, "").integer(),
        param("free", 0.0, 127.0, 0.0, ""),
    ];
    static RANGE: [Widget; 1] = [Widget::range(0, 0, "low", "high", "Notes")];
    static PAD: [Widget; 1] = [Widget::xy_pad(0, 0, "free", "high", "Notes")];
    for (widgets, width, height) in [(&RANGE, 6, 2), (&PAD, 6, 6)] {
        let problem = ModuleDescriptor {
            params: &PARAMS,
            panel: Panel::new(width, height, widgets),
            ..NAMED
        }
        .check_panel()
        .unwrap_err();
        assert!(problem.contains("whole-number"), "{problem}");
    }
}

/// A key step is a size in the parameter's units, and a control's position is
/// a share of the selected control range, so the two cannot be combined
/// (panel-widgets.md, Number).
#[test]
fn a_key_step_refuses_control_ranges() {
    const OFFERED: &[ParamRange] = &[ParamRange::new(-1.0, 1.0), ParamRange::new(-10.0, 10.0)];
    static PARAMS: [ParamSpec; 1] = [param("level", -10.0, 10.0, 0.0, "")
        .ranges(OFFERED, ParamRange::new(-1.0, 1.0))
        .key_step(1.0)];
    static WIDGETS: [Widget; 1] = [Widget::number(0, 0, "level")];
    let problem = ModuleDescriptor {
        params: &PARAMS,
        panel: Panel::new(6, 2, &WIDGETS),
        ..NAMED
    }
    .check_panel()
    .unwrap_err();
    assert!(problem.contains("key step"), "{problem}");
}

/// A range needs two parameters with the same range, mapping, and control
/// ranges, because both handles sit on one track (panel-widgets.md, Range).
#[test]
fn a_range_needs_parameters_that_share_a_track() {
    const OFFERED: &[ParamRange] = &[ParamRange::new(-1.0, 1.0), ParamRange::new(-10.0, 10.0)];
    const LESS: &[ParamRange] = &[ParamRange::new(-10.0, 10.0)];
    static PARAMS: [ParamSpec; 7] = [
        param("low", 0.0, 1.0, 0.0, ""),
        param("high", 0.0, 1.0, 1.0, ""),
        param("wider", 0.0, 2.0, 1.0, ""),
        param("curved", 0.1, 1.0, 1.0, "").logarithmic(),
        param("a", -10.0, 10.0, 0.0, "").ranges(OFFERED, ParamRange::new(-1.0, 1.0)),
        param("b", -10.0, 10.0, 1.0, "").ranges(OFFERED, ParamRange::new(-1.0, 1.0)),
        param("c", -10.0, 10.0, 1.0, "").ranges(LESS, ParamRange::new(-10.0, 10.0)),
    ];
    static GOOD: [Widget; 1] = [Widget::range(0, 0, "low", "high", "Span")];
    static TALL: [Widget; 1] = [Widget::range_vertical(0, 0, "low", "high", "Span")];
    static RANGES: [Widget; 1] = [Widget::range(0, 0, "a", "b", "Span")];
    static WIDER: [Widget; 1] = [Widget::range(0, 0, "low", "wider", "Span")];
    static CURVED: [Widget; 1] = [Widget::range(0, 0, "low", "curved", "Span")];
    static LISTS: [Widget; 1] = [Widget::range(0, 0, "a", "c", "Span")];
    let check = |widgets, width, height| {
        ModuleDescriptor {
            params: &PARAMS,
            panel: Panel::new(width, height, widgets),
            ..NAMED
        }
        .check_panel()
    };
    assert!(check(&GOOD, 6, 3).is_ok());
    assert!(check(&TALL, 3, 8).is_ok());
    assert!(check(&RANGES, 6, 3).is_ok());
    assert!(check(&GOOD, 5, 3).unwrap_err().contains("outside"));
    for bad in [&WIDER, &CURVED, &LISTS] {
        assert!(check(bad, 6, 3).unwrap_err().contains("same range"));
    }
}

/// A button shows one parameter. Its mode and hold do not count as bound, so a
/// lookup by name finds what it found before widgets could bind two.
#[test]
fn a_button_binds_only_its_own_parameter() {
    let button = Widget::button(0, 0, "gate", "held", "mode");
    assert!(button.binds("gate") && !button.binds("held") && !button.binds("mode"));
    assert_eq!(button.params().collect::<Vec<_>>(), ["gate"]);
}

/// The display values the ring and strip tests read: a step count and a
/// trigger.
static STEP_DISPLAYS: [DisplaySpec; 2] = [
    DisplaySpec {
        name: "step",
        label: "Step",
        description: "The step playing, from 1.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: 64.0,
            unit: "",
            format: crate::DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    },
    DisplaySpec {
        name: "hit",
        label: "Hit",
        description: "A trigger.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    },
];

/// A whole-number length and a free amount, for the ring tests.
static RING_PARAMS: [ParamSpec; 2] = [param("steps", 1.0, 64.0, 16.0, "").integer(), GAIN];

/// A ring needs a display value that counts (not a trigger) and a
/// whole-number length parameter, and it is a 2 × 2 display, not a control
/// (panel-widgets.md, Ring).
#[test]
fn a_ring_needs_a_counted_step_and_a_whole_number_length() {
    static GOOD: [Widget; 1] = [Widget::ring(0, 0, "step", "steps")];
    static TRIGGER: [Widget; 1] = [Widget::ring(0, 0, "hit", "steps")];
    static FREE: [Widget; 1] = [Widget::ring(0, 0, "step", "gain")];
    static NONE: [Widget; 1] = [Widget::ring(0, 0, "step", "nothing")];
    let descriptor = |widgets| ModuleDescriptor {
        displays: &STEP_DISPLAYS,
        params: &RING_PARAMS,
        panel: Panel::new(4, 4, widgets),
        ..NAMED
    };
    assert!(descriptor(&GOOD).check_panel().is_ok());
    assert!(!GOOD[0].is_control(), "a ring is a display");
    assert_eq!(GOOD[0].kind.size(), (2, 2));
    for widgets in [&TRIGGER[..], &FREE[..], &NONE[..]] {
        let error = descriptor(widgets).check_panel().unwrap_err();
        assert!(error.contains("a ring needs"), "{error}");
    }
}

/// A readout's strip draws a place from 0 to 1, so the registry refuses it
/// on a display value of another range (panel-widgets.md, Readout, Strip).
#[test]
fn a_readout_strip_needs_a_display_from_0_to_1() {
    static UNIT: [DisplaySpec; 1] = [DisplaySpec {
        name: "place",
        label: "Place",
        description: "A place in a cycle.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }];
    static ON_UNIT: [Widget; 1] = [Widget::readout(0, 0, 6, "place").strip()];
    static ON_STEP: [Widget; 1] = [Widget::readout(0, 0, 6, "step").strip()];
    let with = |displays, widgets| ModuleDescriptor {
        displays,
        panel: Panel::new(6, 3, widgets),
        ..NAMED
    };
    assert!(with(&UNIT, &ON_UNIT).check_panel().is_ok());
    let error = with(&STEP_DISPLAYS, &ON_STEP).check_panel().unwrap_err();
    assert!(error.contains("strip"), "{error}");
    // Only a readout takes a strip.
    assert_eq!(Widget::knob(0, 0, "gain").strip().kind, WidgetKind::Knob);
}

/// Only a number or a select list stands level with a grid's cells
/// (panels.md, Level with a grid's rows).
#[test]
fn only_a_number_or_a_select_list_stands_level_with_cells() {
    static NUMBER: [Widget; 1] = [Widget::number(0, 0, "gain").level_with_cells()];
    static KNOB: [Widget; 1] = [Widget::knob(0, 0, "gain").level_with_cells()];
    let with = |widgets, width| ModuleDescriptor {
        panel: Panel::new(width, 3, widgets),
        ..NAMED
    };
    assert!(with(&NUMBER, 5).check_panel().is_ok());
    let error = with(&KNOB, 3).check_panel().unwrap_err();
    assert!(error.contains("level with a grid's cells"), "{error}");
}

/// A panel beside the ports needs more outputs than inputs, so the output
/// column has rows the inputs do not (panels.md, Beside the ports).
#[test]
fn a_panel_beside_the_ports_needs_more_outputs_than_inputs() {
    static GAIN_KNOB: [Widget; 1] = [Widget::knob(0, 0, "gain")];
    static ONE: [PortSpec; 1] = [NAMED.inputs[0]];
    let panel = Panel::new(3, 3, &GAIN_KNOB).beside_ports();
    let even = ModuleDescriptor { panel, ..NAMED };
    let error = even.check_panel().unwrap_err();
    assert!(error.contains("more outputs than inputs"), "{error}");
    let more = ModuleDescriptor {
        inputs: &ONE,
        panel,
        ..NAMED
    };
    assert!(more.check_panel().is_ok());
}

/// The registry refuses a readout with no display value, on a trigger, or of
/// another width, and names the widget.
#[test]
fn a_readout_needs_a_level_display_and_a_known_width() {
    static LEVEL: [DisplaySpec; 2] = [
        DisplaySpec {
            name: "level",
            label: "Level",
            description: "A level.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "hit",
            label: "Hit",
            description: "A trigger.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
    ];
    static GOOD: [Widget; 2] = [Widget::readout(0, 0, 3, "level"), Widget::readout(0, 3, 6, "level")];
    static MISSING: [Widget; 1] = [Widget::readout(0, 0, 3, "nothing")];
    static TRIGGER: [Widget; 1] = [Widget::readout(0, 0, 3, "hit")];
    static WIDTH: [Widget; 1] = [Widget::readout(0, 0, 4, "level")];
    // 12 units is only for a readout whose module forms its text.
    static WIDE: [Widget; 1] = [Widget::readout(0, 0, 12, "level")];
    static WIDE_TEXT: [Widget; 1] = [Widget::readout_text(0, 0, 12, "level", |_| String::new())];
    // A readout with its own text may fill a well, 15 wide and 5 tall.
    static WELL: [Widget; 1] = [Widget::readout_text(0, 0, 15, "level", |_| String::new()).tall(5)];
    static FLAT: [Widget; 1] = [Widget::readout(0, 0, 3, "level").tall(0)];
    static ONE_ROW: [Widget; 1] = [Widget::readout(0, 0, 3, "level").tall(1)];
    let descriptor = |widgets| ModuleDescriptor {
        displays: &LEVEL,
        panel: Panel::new(15, 6, widgets),
        ..NAMED
    };
    assert!(descriptor(&GOOD).check_panel().is_ok());
    assert!(descriptor(&WIDE_TEXT).check_panel().is_ok());
    assert!(descriptor(&WELL).check_panel().is_ok());
    assert_eq!(WELL[0].kind.size(), (15, 5), "the text box fills the well");
    assert!(!GOOD[0].is_control(), "a readout is a display");
    for (widgets, why) in [
        (&MISSING[..], "needs a display value"),
        (&TRIGGER[..], "cannot show a trigger"),
        (&WIDTH[..], "3 or 6"),
        (&WIDE[..], "or more with its own text"),
        (&FLAT[..], "at least 2 grid rows tall"),
        (&ONE_ROW[..], "at least 2 grid rows tall"),
    ] {
        let error = descriptor(widgets).check_panel().unwrap_err();
        assert!(error.contains(why) && error.contains("Readout"), "{error}");
    }
}

/// A level history needs an output, and a display's own condition must name a
/// choice its module has. A control follows its parameter's condition instead
/// (panel-widgets.md, Level history).
#[test]
fn a_level_history_needs_an_output_and_a_real_condition() {
    const VIEW: ParamSpec = param("view", 0.0, 1.0, 0.0, "").integer().choices(&["Off", "On"]);
    static PARAMS: [ParamSpec; 2] = [VIEW, CUTOFF];
    static OUTPUTS: [PortSpec; 1] = [PortSpec {
        name: "out",
        label: "Out",
        signal: crate::SignalType::Audio,
        description: "The signal.",
        default: PortDefault::Value(0.0),
        range: crate::PortRange::Signal,
        channels: Channels::PerChannel,
    }];
    static GOOD: [Widget; 1] = [Widget::level_history(0, 0, "out").shown_when("view", &[1])];
    static NO_OUTPUT: [Widget; 1] = [Widget::level_history(0, 0, "nothing")];
    static NO_MODE: [Widget; 1] = [Widget::level_history(0, 0, "out").shown_when("nothing", &[1])];
    static NOT_A_CHOICE: [Widget; 1] = [Widget::level_history(0, 0, "out").shown_when("cutoff", &[1])];
    static NO_SUCH_CHOICE: [Widget; 1] = [Widget::level_history(0, 0, "out").shown_when("view", &[2])];
    static ON_A_CONTROL: [Widget; 1] = [Widget::knob(0, 0, "cutoff").shown_when("view", &[1])];
    // A second condition is checked as the first is.
    const fn either(param: &'static str, choices: &'static [u32]) -> Widget {
        Widget {
            shown_when: Some(ShownWhen {
                param: "view",
                choices: &[1],
                or: Some((param, choices)),
            }),
            ..Widget::level_history(0, 0, "out")
        }
    }
    static GOOD_OR: [Widget; 1] = [either("view", &[0])];
    static OR_NO_MODE: [Widget; 1] = [either("nothing", &[1])];
    static OR_NO_SUCH_CHOICE: [Widget; 1] = [either("view", &[2])];
    let descriptor = |widgets| ModuleDescriptor {
        params: &PARAMS,
        outputs: &OUTPUTS,
        panel: Panel::new(9, 6, widgets),
        ..NAMED
    };
    assert!(descriptor(&GOOD).check_panel().is_ok());
    assert!(descriptor(&GOOD_OR).check_panel().is_ok());
    for bad in [
        &NO_OUTPUT,
        &NO_MODE,
        &NOT_A_CHOICE,
        &NO_SUCH_CHOICE,
        &ON_A_CONTROL,
        &OR_NO_MODE,
        &OR_NO_SUCH_CHOICE,
    ] {
        assert!(descriptor(bad).check_panel().is_err());
    }
    let shown = descriptor(&GOOD);
    assert!(!shown.is_widget_shown(&GOOD[0], &[0.0, 0.0]));
    assert!(shown.is_widget_shown(&GOOD[0], &[1.0, 0.0]));
}

/// An XY scope binds two different outputs of its own module, and the registry
/// names the widget when it does not (panel-widgets.md, XY scope).
#[test]
fn an_xy_scope_needs_two_outputs_of_its_module() {
    const fn output(name: &'static str) -> PortSpec {
        PortSpec {
            name,
            label: name,
            signal: crate::SignalType::Audio,
            description: "The signal.",
            default: PortDefault::Value(0.0),
            range: crate::PortRange::Signal,
            channels: Channels::PerChannel,
        }
    }
    static OUTPUTS: [PortSpec; 2] = [output("a"), output("b")];
    static GOOD: [Widget; 1] = [Widget::xy_scope(0, 0, "a", "b")];
    static NO_X: [Widget; 1] = [Widget::xy_scope(0, 0, "nothing", "b")];
    static NO_Y: [Widget; 1] = [Widget::xy_scope(0, 0, "a", "nothing")];
    static SAME: [Widget; 1] = [Widget::xy_scope(0, 0, "a", "a")];
    let descriptor = |widgets| ModuleDescriptor {
        outputs: &OUTPUTS,
        panel: Panel::new(6, 6, widgets),
        ..NAMED
    };
    assert!(descriptor(&GOOD).check_panel().is_ok());
    assert!(descriptor(&NO_X).check_panel().unwrap_err().contains("XyScope"));
    for bad in [&NO_Y, &SAME] {
        let problem = descriptor(bad).check_panel().unwrap_err();
        assert!(problem.contains("two different outputs"), "{problem}");
    }
}

/// A scope of the module's state binds no output, and keeps its own window,
/// so one scope never reads ports and state both (panel-widgets.md, XY
/// scope, A module's state).
#[test]
fn a_state_scope_binds_no_output() {
    static STATE: [Widget; 1] = [Widget::xy_state(0, 0).dots()];
    static WITH_TRAIL: [Widget; 1] = [Widget::xy_state(0, 0).trail_cycles("rate", 4)];
    static WITH_OUTPUT: [Widget; 1] = [Widget {
        bind: "out",
        ..Widget::xy_state(0, 0)
    }];
    let descriptor = |widgets| ModuleDescriptor {
        panel: Panel::new(6, 6, widgets),
        ..NAMED
    };
    assert!(descriptor(&STATE).check_panel().is_ok());
    for bad in [&WITH_TRAIL, &WITH_OUTPUT] {
        let problem = descriptor(bad).check_panel().unwrap_err();
        assert!(problem.contains("binds no output"), "{problem}");
    }
}

/// Each widget builder sets its kind, place, and names. The registry only
/// calls them in `const` panels, which run at compile time, so this test is
/// where they run as code.
#[test]
fn widget_builders_set_kind_place_and_names() {
    use WidgetKind as K;
    let one = |w: Widget, bind: &str| {
        assert_eq!((w.x, w.y, w.bind()), (1, 2, bind), "{w:?}");
        assert_eq!((w.caption, w.shown_when), (None, None), "{w:?}");
        w
    };
    assert!(matches!(one(Widget::knob(1, 2, "p"), "p").kind, K::Knob));
    assert!(matches!(
        one(Widget::fader(1, 2, "p"), "p").kind,
        K::Fader {
            vertical: true,
            meters: None
        }
    ));
    assert!(matches!(
        one(Widget::fader_horizontal(1, 2, "p"), "p").kind,
        K::Fader {
            vertical: false,
            meters: None
        }
    ));
    assert!(matches!(
        one(Widget::number(1, 2, "p"), "p").kind,
        K::Number { symbol: None }
    ));
    assert!(matches!(one(Widget::toggle(1, 2, "p"), "p").kind, K::Toggle));
    assert!(matches!(one(Widget::scope(1, 2, "out"), "out").kind, K::Scope));
    assert!(matches!(one(Widget::spectrum(1, 2, "out"), "out").kind, K::Spectrum));
    assert!(matches!(
        one(Widget::level_history(1, 2, "out"), "out").kind,
        K::LevelHistory
    ));
    assert!(matches!(
        one(Widget::xy_scope(1, 2, "l", "r"), "l").kind,
        K::XyScope {
            y: "r",
            trail: None,
            unipolar: false,
            dots: false,
            state: false
        }
    ));
    assert!(matches!(
        one(Widget::momentary(1, 2, "go"), "go").kind,
        K::Button { mode: "", hold: "go" }
    ));

    // The two-parameter widgets carry their caption and second name.
    let pad = Widget::xy_pad(1, 2, "h", "v", "Pad");
    assert_eq!((pad.bind(), pad.second(), pad.caption), ("h", Some("v"), Some("Pad")));
    let range = Widget::range(1, 2, "lo", "hi", "Band");
    assert!(matches!(
        range.kind,
        K::Range {
            high: "hi",
            vertical: false
        }
    ));
    assert_eq!((range.second(), range.caption), (Some("hi"), Some("Band")));
    let tall = Widget::range_vertical(1, 2, "lo", "hi", "Band");
    assert!(matches!(tall.kind, K::Range { vertical: true, .. }));

    // The modifiers change only what they name.
    let captioned = Widget::knob(1, 2, "p").captioned("1");
    assert_eq!(captioned.caption, Some("1"));
    let shown = Widget::scope(1, 2, "out").shown_when("view", &[1]);
    assert_eq!(shown.shown_when, Some(ShownWhen::new("view", &[1])));
}

/// A response curve for the face tests: one handle, cutoff along and gain
/// across, and the `low` output's response.
fn flat(_: &[f32], _: usize, _: f32, _: f32) -> f32 {
    0.0
}

/// The face a filter-like module would have.
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::ResponseCurve,
    handles: &[Handle::both("cutoff", "gain")],
    reads: &[],
    mode: None,
    draws: FaceDraw::ResponseCurve {
        responses: &["low"],
        magnitude: flat,
        axis: crate::ResponseAxis::Level([-48.0, 24.0]),
        every_response: false,
        peaks: None,
        turns: None,
        whole: None,
        follows_scale: false,
        stand: None,
        line: None,
    },
};

/// A face binds no name, takes no typed value, and is not a control, so
/// every lookup of the control for its parameters finds the knob twin
/// (module-faces.md, A face is not a control).
#[test]
fn a_face_is_not_a_control() {
    let face = Widget::face(0, 0, 8, 4, &FACE);
    assert!(!face.is_control());
    assert!(!face.binds("cutoff") && !face.binds("gain") && !face.binds(""));
    assert_eq!(face.params().count(), 0);
    assert_eq!(face.handles(), FACE.handles);
    assert_eq!(face.probed_output(), None);
    assert_eq!(Widget::scope(0, 0, "low").probed_output(), Some("low"));
    assert_eq!(Widget::knob(0, 0, "gain").probed_output(), None);
    assert_eq!(
        FACE.handle_params().collect::<Vec<_>>(),
        ["cutoff", "gain"],
        "along, then across"
    );
    static PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &FACE),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    let module = ModuleDescriptor {
        panel: Panel::new(8, 7, &PANEL),
        ..NAMED
    };
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    assert_eq!(
        module.face().map(|(index, face)| (index, face.kind)),
        Some((0, FaceKind::ResponseCurve))
    );
    assert_eq!(module.widget_size(&PANEL[0]), (8, 4));
    assert!(module.is_widget_shown(&PANEL[0], &[]));
}

/// A measured face names the output its probe reads, as a spectrum does.
#[test]
fn a_measured_face_names_its_probed_output() {
    static MEASURED: FaceSpec = FaceSpec {
        kind: FaceKind::ResponseCurve,
        handles: &[],
        reads: &[],
        mode: None,
        draws: FaceDraw::Measured { output: "high" },
    };
    static PANEL: [Widget; 1] = [Widget::face(0, 0, 9, 5, &MEASURED)];
    let module = ModuleDescriptor {
        panel: Panel::new(9, 5, &PANEL),
        ..NAMED
    };
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    assert_eq!(PANEL[0].probed_output(), Some("high"));
    assert!(MEASURED.responses().is_empty());
}

/// The registry refuses each kind of bad face, with a message that names
/// the face (module-faces.md, The registry checks it).
#[test]
fn the_registry_refuses_each_bad_face() {
    static WHOLE: [ParamSpec; 3] = [GAIN, CUTOFF, param("steps", 0.0, 4.0, 0.0, "").integer()];
    static FLAT_HZ: [ParamSpec; 3] = [GAIN, CUTOFF, param("time", 1.0, 10.0, 1.0, "ms")];
    let refused = |params: &'static [ParamSpec], widgets: &'static [Widget], height: u8, expected: &str| {
        let module = ModuleDescriptor {
            params,
            panel: Panel::new(15, height, widgets),
            displays: &[],
            ..NAMED
        };
        let error = module.check_panel().unwrap_err();
        assert!(error.contains("panel widget `face` (response curve)"), "{error}");
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    };
    // Two faces on one panel.
    static TWO: [Widget; 4] = [
        Widget::face(0, 0, 8, 4, &FACE),
        Widget::face(8, 0, 7, 4, &FACE),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    refused(&WHOLE, &TWO, 7, "at most one face");
    // A handle on a parameter the module does not have.
    static NO_PARAM: FaceSpec = FaceSpec {
        handles: &[Handle::along("nothing")],
        ..FACE
    };
    static NO_PARAM_PANEL: [Widget; 1] = [Widget::face(0, 0, 8, 4, &NO_PARAM)];
    refused(&WHOLE, &NO_PARAM_PANEL, 4, "no such parameter");
    // A handle on a choice, on a face that places none.
    static PICK: [ParamSpec; 3] = [
        GAIN,
        CUTOFF,
        param("pick", 0.0, 1.0, 0.0, "").integer().choices(&["A", "B"]),
    ];
    static PICK_FACE: FaceSpec = FaceSpec {
        handles: &[Handle::both("cutoff", "pick")],
        ..FACE
    };
    static PICK_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &PICK_FACE),
        Widget::knob(0, 4, "cutoff"),
        Widget::select(3, 4, "pick"),
    ];
    refused(&PICK, &PICK_PANEL, 7, "gives each choice a place");
    // A handle on a button, whose value goes back by itself.
    static HOLD: [ParamSpec; 3] = [GAIN, CUTOFF, param("hold", 0.0, 1.0, 0.0, "").integer().transient()];
    static HOLD_FACE: FaceSpec = FaceSpec {
        handles: &[Handle::both("cutoff", "hold")],
        ..FACE
    };
    static HOLD_PANEL: [Widget; 2] = [Widget::face(0, 0, 8, 4, &HOLD_FACE), Widget::knob(0, 4, "cutoff")];
    refused(&HOLD, &HOLD_PANEL, 7, "a handle needs a value that stays");
    // One parameter on two axes.
    static TWICE: FaceSpec = FaceSpec {
        handles: &[Handle::both("cutoff", "cutoff")],
        ..FACE
    };
    static TWICE_PANEL: [Widget; 2] = [Widget::face(0, 0, 8, 4, &TWICE), Widget::knob(0, 4, "cutoff")];
    refused(&WHOLE, &TWICE_PANEL, 7, "on two axes");
    // No knob twin for the across parameter.
    static NO_TWIN: [Widget; 2] = [Widget::face(0, 0, 8, 4, &FACE), Widget::knob(0, 4, "cutoff")];
    refused(&WHOLE, &NO_TWIN, 7, "needs a knob twin");
    // A read that is no display value.
    static READS: FaceSpec = FaceSpec {
        reads: &["level"],
        ..FACE
    };
    static READS_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &READS),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    refused(&WHOLE, &READS_PANEL, 7, "no such display value");
    // A response that is no output.
    static NO_RESPONSE: FaceSpec = FaceSpec {
        draws: FaceDraw::ResponseCurve {
            responses: &["band"],
            magnitude: flat,
            axis: crate::ResponseAxis::Level([-48.0, 24.0]),
            every_response: false,
            peaks: None,
            turns: None,
            whole: None,
            follows_scale: false,
            stand: None,
            line: None,
        },
        ..FACE
    };
    static NO_RESPONSE_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &NO_RESPONSE),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    refused(&WHOLE, &NO_RESPONSE_PANEL, 7, "no such output");
    // A response curve with none.
    static NONE: FaceSpec = FaceSpec {
        draws: FaceDraw::ResponseCurve {
            responses: &[],
            magnitude: flat,
            axis: crate::ResponseAxis::Level([-48.0, 24.0]),
            every_response: false,
            peaks: None,
            turns: None,
            whole: None,
            follows_scale: false,
            stand: None,
            line: None,
        },
        ..FACE
    };
    static NONE_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &NONE),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    refused(&WHOLE, &NONE_PANEL, 7, "at least one response");
    // One that follows the scale with only the magnitude, which gets none.
    static NO_SCALE: FaceSpec = FaceSpec {
        draws: FaceDraw::ResponseCurve {
            responses: &["low"],
            magnitude: flat,
            axis: crate::ResponseAxis::Level([-48.0, 24.0]),
            every_response: false,
            peaks: None,
            turns: None,
            whole: None,
            follows_scale: true,
            stand: None,
            line: None,
        },
        ..FACE
    };
    static NO_SCALE_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &NO_SCALE),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    refused(&WHOLE, &NO_SCALE_PANEL, 7, "follows the scale needs `whole`");
    // A measured output the module does not have.
    static MEASURES: FaceSpec = FaceSpec {
        handles: &[],
        draws: FaceDraw::Measured { output: "band" },
        ..FACE
    };
    static MEASURES_PANEL: [Widget; 1] = [Widget::face(0, 0, 8, 4, &MEASURES)];
    refused(&WHOLE, &MEASURES_PANEL, 4, "measures `band`");
    // A response curve's handle along something that is not a frequency.
    static TIME: FaceSpec = FaceSpec {
        handles: &[Handle::along("time")],
        ..FACE
    };
    static TIME_PANEL: [Widget; 2] = [Widget::face(0, 0, 8, 4, &TIME), Widget::knob(0, 4, "time")];
    refused(&FLAT_HZ, &TIME_PANEL, 7, "frequency in Hz");
    // A control above the face, and one beside it.
    static ABOVE: [Widget; 3] = [
        Widget::knob(0, 0, "gain"),
        Widget::face(0, 3, 8, 4, &FACE),
        Widget::knob(0, 7, "cutoff"),
    ];
    refused(&WHOLE, &ABOVE, 10, "above or beside the face");
    static BESIDE: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &FACE),
        Widget::knob(9, 0, "gain"),
        Widget::knob(0, 4, "cutoff"),
    ];
    refused(&WHOLE, &BESIDE, 7, "above or beside the face");
    // A mode that is no choice parameter.
    static MODE: FaceSpec = FaceSpec {
        mode: Some("gain"),
        ..FACE
    };
    static MODE_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &MODE),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    refused(&WHOLE, &MODE_PANEL, 7, "mode `gain`");
    // No area.
    static EMPTY: [Widget; 3] = [
        Widget::face(0, 0, 0, 4, &FACE),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    refused(&WHOLE, &EMPTY, 7, "a width and a height");
}

/// A face's handle on a whole number is taken with its twin, and refused
/// without one, as any other handle (module-faces.md, A whole number's
/// handle).
#[test]
fn a_faces_handle_on_a_whole_number_needs_its_twin() {
    static WHOLE: [ParamSpec; 3] = [GAIN, CUTOFF, param("steps", 0.0, 4.0, 0.0, "").integer()];
    static STEPPED: FaceSpec = FaceSpec {
        handles: &[Handle::both("cutoff", "steps")],
        ..FACE
    };
    static TWINNED: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &STEPPED),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "steps"),
    ];
    static ALONE: [Widget; 2] = [Widget::face(0, 0, 8, 4, &STEPPED), Widget::knob(0, 4, "cutoff")];
    let check = |widgets: &'static [Widget]| {
        ModuleDescriptor {
            params: &WHOLE,
            panel: Panel::new(12, 7, widgets),
            displays: &[],
            ..NAMED
        }
        .check_panel()
    };
    assert_eq!(check(&TWINNED), Ok(()));
    let error = check(&ALONE).unwrap_err();
    assert!(
        error.contains("steps") && error.contains("needs a knob twin"),
        "{error}"
    );
}

/// The registry refuses a phase ring that names an output or a running gate
/// the module does not have (module-faces.md, Which phase ring is which).
#[test]
fn the_registry_refuses_each_bad_phase_ring() {
    const fn one(output: &'static str, running: Option<&'static str>) -> FaceSpec {
        FaceSpec {
            kind: FaceKind::PhaseRing,
            handles: &[],
            reads: &[],
            mode: None,
            draws: FaceDraw::PhaseRing {
                form: crate::RingForm::One {
                    output,
                    words: "Cycle phase",
                    from_transport: false,
                    running,
                    follows: None,
                },
            },
        }
    }
    let check = |widgets: &'static [Widget]| {
        let module = ModuleDescriptor {
            panel: Panel::new(15, 7, widgets),
            displays: &[],
            ..NAMED
        };
        module.check_panel()
    };
    static GOOD: FaceSpec = one("low", Some("low"));
    static GOOD_PANEL: [Widget; 1] = [Widget::face(0, 0, 8, 4, &GOOD)];
    assert_eq!(check(&GOOD_PANEL), Ok(()));
    static NO_OUTPUT: FaceSpec = one("nothing", None);
    static NO_OUTPUT_PANEL: [Widget; 1] = [Widget::face(0, 0, 8, 4, &NO_OUTPUT)];
    let error = check(&NO_OUTPUT_PANEL).unwrap_err();
    assert!(error.contains("ring on output `nothing`: no such output"), "{error}");
    static NO_GATE: FaceSpec = one("low", Some("nothing"));
    static NO_GATE_PANEL: [Widget; 1] = [Widget::face(0, 0, 8, 4, &NO_GATE)];
    let error = check(&NO_GATE_PANEL).unwrap_err();
    assert!(
        error.contains("ring that runs with `nothing`: no such output"),
        "{error}"
    );
    // Two rings that differ in their running gate alone are not equal.
    assert!(GOOD.draws == one("low", Some("low")).draws);
    assert!(GOOD.draws != one("low", None).draws);
}

/// A handle's twin may be a fader, a number, or one piece of a range, as
/// well as a knob (module-faces.md, The registry checks it).
#[test]
fn a_handle_twin_may_be_a_fader_a_number_or_a_range_piece() {
    static TWINS: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &FACE),
        Widget::fader_horizontal(0, 4, "cutoff"),
        Widget::number(0, 7, "gain"),
    ];
    let module = ModuleDescriptor {
        panel: Panel::new(8, 10, &TWINS),
        ..NAMED
    };
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    let range = Widget::range(0, 0, "cutoff", "gain", "Span");
    assert!(range.is_twin_of("gain") && range.is_second_piece("gain") && !range.is_second_piece("cutoff"));
    assert!(!Widget::light(0, 0, "cutoff").is_twin_of("cutoff"));
}

/// Every widget kind says whether it takes a dropped output. The match has no
/// catch-all, so a new kind does not build until it chooses, and the canvas,
/// the inspector, and the matrix then follow its choice (#431).
#[test]
fn every_widget_kind_says_whether_it_takes_modulation() {
    fn chosen(kind: &WidgetKind) -> bool {
        match kind {
            WidgetKind::Knob
            | WidgetKind::Fader { .. }
            | WidgetKind::Number { .. }
            | WidgetKind::Toggle
            | WidgetKind::Select
            | WidgetKind::TwoWay
            | WidgetKind::XyPad { .. }
            | WidgetKind::Range { .. }
            | WidgetKind::Crossings { .. } => true,
            WidgetKind::Light
            | WidgetKind::Ring { .. }
            | WidgetKind::Readout { .. }
            | WidgetKind::Meter
            | WidgetKind::Scope
            | WidgetKind::LevelHistory
            | WidgetKind::Spectrum
            | WidgetKind::XyScope { .. }
            | WidgetKind::Shape { .. }
            | WidgetKind::Face { .. }
            | WidgetKind::Grid { .. }
            | WidgetKind::Curve { .. }
            | WidgetKind::GridShow
            | WidgetKind::ChordField { .. }
            | WidgetKind::Button { .. }
            | WidgetKind::Cases
            | WidgetKind::Keys { .. } => false,
        }
    }
    fn sample(_: &[f32], x: f32, _: f32) -> f32 {
        x
    }
    static GRID: GridSpec = GridSpec::new(&[GridLane::new("Kick")], 4);
    static CURVE: crate::CurveWidget = crate::CurveWidget::new(9, 6, "time", "level");
    // A face needs a face description of its own; its arm above still
    // makes it choose.
    for kind in [
        WidgetKind::Knob,
        WidgetKind::Fader {
            vertical: true,
            meters: None,
        },
        WidgetKind::Number { symbol: None },
        WidgetKind::Toggle,
        WidgetKind::Select,
        WidgetKind::TwoWay,
        WidgetKind::GridShow,
        WidgetKind::ChordField {
            field: crate::ChordField::Root,
        },
        WidgetKind::XyPad { y: "y", corners: None },
        WidgetKind::Range {
            high: "high",
            vertical: false,
        },
        WidgetKind::Light,
        WidgetKind::Readout {
            width: 3,
            height: 2,
            text: None,
            empty: None,
            status: None,
            strip: false,
            lines: 0,
        },
        WidgetKind::Meter,
        WidgetKind::Scope,
        WidgetKind::LevelHistory,
        WidgetKind::Spectrum,
        WidgetKind::XyScope {
            y: "y",
            trail: None,
            unipolar: false,
            dots: false,
            state: false,
        },
        WidgetKind::Shape {
            width: 6,
            label: "Shape",
            sample,
            decorative: false,
        },
        WidgetKind::Button {
            mode: "mode",
            hold: "hold",
        },
        WidgetKind::Keys { octave: "octave" },
        WidgetKind::Grid { spec: &GRID },
        WidgetKind::Curve { spec: &CURVE },
    ] {
        assert_eq!(kind.takes_modulation(), chosen(&kind), "{kind:?}");
    }
}

/// The tile's rule and the inspector's rule, from one place: a control that
/// takes a drop, bound to a parameter modulation can target. A schedule edit
/// takes none on either, and so does a transient one; a button-only
/// parameter takes none; one not on the tile takes one in the inspector; and
/// a parameter bound by several widgets takes one there when at least one of
/// them does (#431, modulation.md, Which rows accept a drop).
#[test]
fn the_tile_and_the_inspector_share_one_drop_rule() {
    static PARAMS: [ParamSpec; 6] = [
        param("drive", 0.0, 1.0, 0.5, ""),
        param("voices", 1.0, 8.0, 1.0, "").integer().shapes_graph(),
        param("on", 0.0, 1.0, 0.0, "").integer(),
        param("hold", 0.0, 1.0, 0.0, "").integer().transient(),
        param("mode", 0.0, 1.0, 0.0, "").integer(),
        param("spare", 0.0, 1.0, 0.5, ""),
    ];
    static ALONE: [Widget; 3] = [
        Widget::knob(0, 0, "drive"),
        Widget::knob(3, 0, "voices"),
        Widget::button(6, 0, "on", "hold", "mode"),
    ];
    static SHARED: [Widget; 2] = [Widget::button(0, 0, "on", "hold", "mode"), Widget::knob(3, 0, "on")];
    let descriptor = |widgets: &'static [Widget]| ModuleDescriptor {
        id: "test.drops",
        version: 1,
        name: "Drops",
        category: "Test",
        family: crate::Family::Interface,
        description: "A drop rule test.",
        inputs: &[],
        outputs: &[],
        params: &PARAMS,
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: Panel::new(9, 3, widgets),
        displays: &[],
        data: &[],
        roles: &[],
    };
    let alone = descriptor(&ALONE);
    let tile: Vec<bool> = alone
        .panel
        .widgets
        .iter()
        .map(|w| alone.widget_takes_modulation(w))
        .collect();
    assert_eq!(tile, [true, false, false], "knob, a schedule edit's knob, a button");
    let row = |d: &ModuleDescriptor, name: &str| d.param_takes_modulation(&d.params[d.param_index(name).unwrap()]);
    assert!(row(&alone, "drive"));
    assert!(!row(&alone, "voices"), "a schedule edit");
    assert!(!row(&alone, "on"), "shown only as a button");
    assert!(!row(&alone, "hold"), "a transient one, though not on the tile");
    assert!(row(&alone, "spare"), "not on the tile");
    let shared = descriptor(&SHARED);
    assert!(row(&shared, "on"), "a knob beside the button takes it");
    assert!(shared.widget_takes_modulation(&shared.panel.widgets[1]));
    assert!(!shared.widget_takes_modulation(&shared.panel.widgets[0]));
    // A two-number control takes a drop only when both halves do, in either
    // order, so the order of the descriptor's parameters never decides.
    static PADS: [Widget; 2] = [
        Widget::xy_pad(0, 0, "drive", "voices", "Pad"),
        Widget::xy_pad(3, 0, "voices", "drive", "Pad"),
    ];
    let pads = descriptor(&PADS);
    assert!(!pads.widget_takes_modulation(&pads.panel.widgets[0]));
    assert!(!pads.widget_takes_modulation(&pads.panel.widgets[1]));
}

/// Every widget kind equals itself, the step grid's attribute picker and
/// chord lists too, and chord lists of different fields differ.
#[test]
fn a_picker_and_a_chord_list_equal_themselves() {
    assert_eq!(WidgetKind::GridShow, WidgetKind::GridShow);
    for field in ChordField::ALL {
        assert_eq!(WidgetKind::ChordField { field }, WidgetKind::ChordField { field });
    }
    assert_ne!(
        WidgetKind::ChordField {
            field: ChordField::Root
        },
        WidgetKind::ChordField {
            field: ChordField::Shape
        }
    );
    assert_ne!(WidgetKind::GridShow, WidgetKind::Select);
}

/// An XY scope's trail is its cycles over the rate, held from 20 ms to 60 s,
/// and a rate that is not a positive number gives the longest window.
#[test]
fn an_xy_trail_is_held_in_its_window() {
    let trail = XyTrail {
        rate: "rate",
        cycles: 16,
    };
    assert_eq!(trail.seconds(0.5), 32.0);
    assert_eq!(trail.seconds(0.01), XY_LONGEST_TRAIL);
    assert_eq!(trail.seconds(10_000.0), XY_SHORTEST_TRAIL);
    assert_eq!(trail.seconds(0.0), XY_LONGEST_TRAIL);
    assert_eq!(trail.seconds(f32::NAN), XY_LONGEST_TRAIL);
    let widget = Widget::xy_scope(0, 0, "x", "y").trail_cycles("rate", 16);
    assert_eq!(
        widget.kind,
        WidgetKind::XyScope {
            y: "y",
            trail: Some(trail),
            unipolar: false,
            dots: false,
            state: false
        }
    );
}

/// Twelve transient whole-number holds from 0 to 1, named `key1` on.
const fn hold(name: &'static str) -> ParamSpec {
    param(name, 0.0, 1.0, 0.0, "").integer().transient()
}

/// The parameters of a module with a Keys widget: an octave, then 12 holds.
static KEY_PARAMS: [ParamSpec; 13] = [
    param("octave", -4.0, 4.0, 0.0, "").integer(),
    hold("key1"),
    hold("key2"),
    hold("key3"),
    hold("key4"),
    hold("key5"),
    hold("key6"),
    hold("key7"),
    hold("key8"),
    hold("key9"),
    hold("key10"),
    hold("key11"),
    hold("key12"),
];

/// A Keys widget on a module with `params`, binding `first` and `octave`.
fn keys_module(params: &'static [ParamSpec], first: &'static str, octave: &'static str) -> ModuleDescriptor {
    let widgets: &'static [Widget] = Box::leak(Box::new([Widget::keys(0, 0, first, octave)]));
    ModuleDescriptor {
        params,
        panel: Panel::new(14, 5, widgets),
        ..NAMED
    }
}

/// A Keys widget binds 12 holds in a run and an octave: the registry takes
/// it, and finds their indexes. It is no control, so nothing learns,
/// modulates, or exposes its holds (panel-widgets.md, Keys).
#[test]
fn a_keys_widget_binds_twelve_holds_and_an_octave() {
    let module = keys_module(&KEY_PARAMS, "key1", "octave");
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    let widget = &module.panel.widgets[0];
    assert_eq!(module.keys_params(widget), Some((1..13, 0)));
    assert!(!widget.is_control());
    assert!(!widget.binds("key1") && !widget.binds("octave"));
    assert_eq!(widget.kind.size(), (14, 5));
    assert!(module.keys_params(&Widget::knob(0, 0, "octave")).is_none());
}

/// The registry refuses a Keys widget whose holds are too few, not
/// transient, or not 0 to 1, or whose octave is missing, not a whole
/// number, or transient.
#[test]
fn the_registry_refuses_a_keys_widget_that_does_not_fit() {
    let refused = |module: ModuleDescriptor, why: &str| {
        let problem = module.check_panel().expect_err(why);
        assert!(problem.contains("(keys)"), "{why}: {problem}");
    };
    refused(keys_module(&KEY_PARAMS, "key2", "octave"), "only 11 holds from key2");
    refused(keys_module(&KEY_PARAMS, "nothing", "octave"), "no first key");
    refused(keys_module(&KEY_PARAMS, "key1", "nothing"), "no octave");
    refused(keys_module(&KEY_PARAMS, "key1", "key1"), "a transient octave");
    static SAVED: [ParamSpec; 13] = {
        let mut params = KEY_PARAMS;
        params[5] = param("key5", 0.0, 1.0, 0.0, "").integer();
        params
    };
    refused(keys_module(&SAVED, "key1", "octave"), "a saved hold");
    static WIDE: [ParamSpec; 13] = {
        let mut params = KEY_PARAMS;
        params[12] = param("key12", 0.0, 2.0, 0.0, "").integer().transient();
        params
    };
    refused(keys_module(&WIDE, "key1", "octave"), "a hold up to 2");
    static SMOOTH: [ParamSpec; 13] = {
        let mut params = KEY_PARAMS;
        params[0] = param("octave", -4.0, 4.0, 0.0, "");
        params
    };
    refused(keys_module(&SMOOTH, "key1", "octave"), "a smooth octave");
}

/// A body face glows with a parameter that its module has, and two faces that glow
/// with different ones are not the same.
#[test]
fn a_body_glows_with_a_parameter_it_has() {
    const fn display(name: &'static str) -> DisplaySpec {
        DisplaySpec {
            name,
            label: "Swing",
            description: "How it moves.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        }
    }
    static READS: [DisplaySpec; 2] = [display("swing"), display("rings")];
    const fn body(glow: &'static str) -> FaceSpec {
        FaceSpec {
            kind: FaceKind::Body,
            handles: &[],
            reads: &["swing", "rings"],
            draws: FaceDraw::Body {
                shape: |_| crate::BodyShape::String,
                place: |_| 0.5,
                glow: Some(glow),
                swing: "swing",
                rings: "rings",
                rattle: None,
                moves: None,
                hardness: None,
                words: |_| crate::BodyWords::Time("Rings"),
                tones: None,
            },
            ..FACE
        }
    }
    static HAS: FaceSpec = body("gain");
    static LACKS: FaceSpec = body("nothing");
    static HAS_PANEL: [Widget; 2] = [Widget::face(0, 0, 8, 4, &HAS), Widget::knob(0, 4, "gain")];
    static LACKS_PANEL: [Widget; 2] = [Widget::face(0, 0, 8, 4, &LACKS), Widget::knob(0, 4, "gain")];
    static GAINS: [ParamSpec; 1] = [GAIN];
    let check = |widgets: &'static [Widget]| {
        ModuleDescriptor {
            params: &GAINS,
            panel: Panel::new(15, 7, widgets),
            displays: &READS,
            ..NAMED
        }
        .check_panel()
    };
    assert_eq!(check(&HAS_PANEL), Ok(()));
    let error = check(&LACKS_PANEL).unwrap_err();
    assert!(error.contains("glows with `nothing`: no such parameter"), "{error}");
    assert!(HAS.draws == HAS.draws && HAS.draws != LACKS.draws);
}

/// A body face has one handle at most, along the body or a level, and never
/// one with a second axis.
#[test]
fn a_body_has_one_handle_on_one_axis() {
    static READS: [DisplaySpec; 2] = [
        DisplaySpec {
            name: "swing",
            label: "Swing",
            description: "How it moves.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "rings",
            label: "Rings",
            description: "How long it rings.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
    ];
    const fn body(handles: &'static [Handle]) -> FaceSpec {
        FaceSpec {
            kind: FaceKind::Body,
            handles,
            reads: &["swing", "rings"],
            draws: FaceDraw::Body {
                shape: |_| crate::BodyShape::String,
                place: |_| 0.5,
                glow: None,
                swing: "swing",
                rings: "rings",
                rattle: None,
                moves: None,
                hardness: None,
                words: |_| crate::BodyWords::Time("Rings"),
                tones: None,
            },
            ..FACE
        }
    }
    static ALONG: FaceSpec = body(&[Handle::along("gain")]);
    static LEVEL: FaceSpec = body(&[Handle::level("gain")]);
    static BOTH: FaceSpec = body(&[Handle::both("gain", "cutoff")]);
    static TWO: FaceSpec = body(&[Handle::along("gain"), Handle::level("cutoff")]);
    static GAINS: [ParamSpec; 2] = [GAIN, CUTOFF];
    let check = |face: &'static FaceSpec| {
        let widgets: &'static [Widget] = Box::leak(Box::new([
            Widget::face(0, 0, 8, 4, face),
            Widget::knob(0, 4, "gain"),
            Widget::knob(4, 4, "cutoff"),
        ]));
        ModuleDescriptor {
            params: &GAINS,
            panel: Panel::new(15, 7, widgets),
            displays: &READS,
            ..NAMED
        }
        .check_panel()
    };
    assert_eq!(check(&ALONG), Ok(()));
    assert_eq!(check(&LEVEL), Ok(()));
    for refused in [&BOTH, &TWO] {
        let error = check(refused).unwrap_err();
        assert!(error.contains("one handle at most, on one axis"), "{error}");
    }
}

/// An empty contour, for the title band tests.
fn no_contour(_: &[f32]) -> crate::descriptor::Contour {
    crate::descriptor::Contour::new(1.0)
}

/// A contour face with a title band three units tall, and no handles.
static BANDED: FaceSpec = FaceSpec {
    kind: FaceKind::Contour,
    handles: &[],
    reads: &["place"],
    mode: None,
    draws: FaceDraw::Contour(crate::descriptor::ContourDraw {
        contour: no_contour,
        parts: &[],
        place: "place",
        band: 3,
        level: None,
    }),
};

/// A control may stand in a contour face's title band, and nowhere else on
/// a face: below the band, half out of it, or on a face with no band, the
/// registry refuses it (module-faces.md, The contour form).
#[test]
fn a_control_stands_on_a_face_only_in_its_title_band() {
    static PLACE: [DisplaySpec; 1] = [DisplaySpec {
        name: "place",
        label: "Place",
        description: "Where the contour is.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }];
    let check = |widgets: &'static [Widget]| {
        ModuleDescriptor {
            params: &[GAIN, CUTOFF],
            panel: Panel::new(15, 9, widgets),
            displays: &PLACE,
            ..NAMED
        }
        .check_panel()
    };
    static IN_BAND: [Widget; 3] = [
        Widget::knob(0, 0, "gain"),
        Widget::face(0, 0, 15, 6, &BANDED),
        Widget::knob(12, 0, "cutoff"),
    ];
    assert_eq!(check(&IN_BAND), Ok(()));
    // Refused, by the overlap or by the reading order, naming the control.
    let refused = |widgets: &'static [Widget]| {
        let error = check(widgets).unwrap_err();
        assert!(
            error.contains("overlaps `face`") || error.contains("control `gain` sits above or beside the face"),
            "{error}"
        );
    };
    static BELOW: [Widget; 2] = [Widget::face(0, 0, 15, 6, &BANDED), Widget::knob(0, 3, "gain")];
    refused(&BELOW);
    static ACROSS: [Widget; 2] = [Widget::face(0, 0, 15, 6, &BANDED), Widget::knob(0, 1, "gain")];
    refused(&ACROSS);
    static NO_BAND: [Widget; 3] = [
        Widget::face(0, 0, 15, 6, &FACE),
        Widget::knob(0, 0, "gain"),
        Widget::knob(3, 6, "cutoff"),
    ];
    refused(&NO_BAND);
}

/// A bar face that reads its `place` and `running` and stands for a
/// trigger display.
static BAR: FaceSpec = FaceSpec {
    kind: FaceKind::Bar,
    handles: &[],
    reads: &["place", "running"],
    mode: None,
    draws: FaceDraw::Bar(crate::descriptor::BarDraw::Transport {
        place: "place",
        running: "running",
        beat: Some("beat"),
    }),
};

/// The registry takes a bar face that reads what it draws and stands for
/// a trigger display, and refuses one that does not read its place, or
/// that stands for a level (module-faces.md, The bar form).
#[test]
fn a_bar_face_reads_its_place_and_stands_for_a_trigger() {
    /// One test display value.
    const fn spec(name: &'static str, kind: DisplayKind) -> DisplaySpec {
        DisplaySpec {
            name,
            label: name,
            description: "A test value.",
            kind,
            range: DisplayRange::UNIT,
            text: None,
        }
    }
    /// The Transport's three display values; `beat` of the given kind.
    const fn displays(beat: DisplayKind) -> [DisplaySpec; 3] {
        [
            spec("place", DisplayKind::Level),
            spec("running", DisplayKind::Level),
            spec("beat", beat),
        ]
    }
    static TRIGGER: [DisplaySpec; 3] = displays(DisplayKind::Trigger);
    static LEVEL: [DisplaySpec; 3] = displays(DisplayKind::Level);
    static ON_BAR: [Widget; 1] = [Widget::face(0, 0, 12, 4, &BAR)];
    static ON_BLIND: [Widget; 1] = [Widget::face(0, 0, 12, 4, &BLIND)];
    static BLIND: FaceSpec = FaceSpec {
        reads: &["running"],
        ..BAR
    };
    let check = |widgets: &'static [Widget], displays: &'static [DisplaySpec]| {
        ModuleDescriptor {
            panel: Panel::new(12, 4, widgets),
            displays,
            ..NAMED
        }
        .check_panel()
    };
    assert_eq!(check(&ON_BAR, &TRIGGER), Ok(()));
    let error = check(&ON_BAR, &LEVEL).unwrap_err();
    assert!(error.contains("must be a trigger display"), "{error}");
    let error = check(&ON_BLIND, &TRIGGER).unwrap_err();
    assert!(error.contains("so it must read it"), "{error}");
}

/// A joined box is a number or a select list followed by one just to its
/// right, as tall, with no caption; the registry refuses any other pair
/// (panel-widgets.md, Joined boxes).
#[test]
fn a_joined_box_needs_its_partner_beside_it() {
    let check = |widgets: &'static [Widget]| {
        ModuleDescriptor {
            params: &[GAIN, CUTOFF],
            panel: Panel::new(8, 3, widgets),
            ..NAMED
        }
        .check_panel()
    };
    static JOINED: [Widget; 2] = [
        Widget::number(0, 0, "gain").captioned("Both").joined("/").wide(4),
        Widget::number(4, 0, "cutoff").captioned("").wide(4),
    ];
    assert_eq!(check(&JOINED), Ok(()));
    static CAPTIONED: [Widget; 2] = [
        Widget::number(0, 0, "gain").joined("/").wide(4),
        Widget::number(4, 0, "cutoff").wide(4),
    ];
    static APART: [Widget; 2] = [
        Widget::number(0, 0, "gain").joined("/").wide(3),
        Widget::number(4, 0, "cutoff").captioned("").wide(4),
    ];
    static ALONE: [Widget; 1] = [Widget::number(0, 0, "gain").joined("/").wide(4)];
    static KNOB: [Widget; 2] = [
        Widget::knob(0, 0, "gain").joined("/"),
        Widget::number(3, 0, "cutoff").captioned("").wide(4),
    ];
    for widgets in [&CAPTIONED[..], &APART[..], &ALONE[..], &KNOB[..]] {
        let error = check(widgets).unwrap_err();
        assert!(error.contains("a joined box"), "{error}");
    }
}

mod band_reads;
mod cases;
mod line_faces;
mod read_out_faces;
mod shared_axis;
mod slopes_faces;
mod split_faces;
mod stand;
mod sweep_faces;
mod taps_faces;
