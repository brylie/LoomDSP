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
        Widget::select(0, 5, "mode"),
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
        panel: Panel::new(6, 7, widgets),
        displays: &[],
        data: &[],
        roles: &[],
    };
    let valid = descriptor(&VALID, &PARAMS);
    assert!(valid.check_panel().is_ok());
    assert_eq!(valid.widget_size(&VALID[0]), (6, 5));
    assert_eq!(valid.widget_size(&VALID[1]), (6, 2));
    assert_eq!(Widget::select(0, 5, "mode"), VALID[1]);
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
            panel: Panel::new(6, 2, &SELECT),
            ..NAMED
        };
        descriptor.check_panel().map_err(|error| error.to_string())
    };
    assert!(check(spec(1.0, 128.0).integer()).is_ok());
    let too_long = check(spec(1.0, 129.0).integer()).unwrap_err();
    assert!(too_long.contains("select list"), "{too_long}");
    assert!(check(spec(1.0, 4.0)).is_err(), "not a whole number");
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
    assert!(descriptor(&TALL, 2, 6).check_panel().is_ok());
    assert!(descriptor(&WIDE, 6, 2).check_panel().is_ok());
    assert!(descriptor(&TALL, 2, 5).check_panel().unwrap_err().contains("outside"));
    assert!(descriptor(&WIDE, 5, 2).check_panel().unwrap_err().contains("outside"));
    assert!(descriptor(&MISSING, 2, 6).check_panel().is_err());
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
    assert!(check(&GOOD, 6, 2).is_ok());
    assert!(check(&TALL, 2, 6).is_ok());
    assert!(check(&RANGES, 6, 2).is_ok());
    assert!(check(&GOOD, 5, 2).unwrap_err().contains("outside"));
    for bad in [&WIDER, &CURVED, &LISTS] {
        assert!(check(bad, 6, 2).unwrap_err().contains("same range"));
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
    static GOOD: [Widget; 2] = [Widget::readout(0, 0, 3, "level"), Widget::readout(0, 2, 6, "level")];
    static MISSING: [Widget; 1] = [Widget::readout(0, 0, 3, "nothing")];
    static TRIGGER: [Widget; 1] = [Widget::readout(0, 0, 3, "hit")];
    static WIDTH: [Widget; 1] = [Widget::readout(0, 0, 4, "level")];
    // 12 units is only for a readout whose module forms its text.
    static WIDE: [Widget; 1] = [Widget::readout(0, 0, 12, "level")];
    static WIDE_TEXT: [Widget; 1] = [Widget::readout_text(0, 0, 12, "level", |_| String::new())];
    let descriptor = |widgets| ModuleDescriptor {
        displays: &LEVEL,
        panel: Panel::new(12, 4, widgets),
        ..NAMED
    };
    assert!(descriptor(&GOOD).check_panel().is_ok());
    assert!(descriptor(&WIDE_TEXT).check_panel().is_ok());
    assert!(!GOOD[0].is_control(), "a readout is a display");
    for (widgets, why) in [
        (&MISSING[..], "needs a display value"),
        (&TRIGGER[..], "cannot show a trigger"),
        (&WIDTH[..], "3 or 6"),
        (&WIDE[..], "or 12 with its own text"),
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
    let descriptor = |widgets| ModuleDescriptor {
        params: &PARAMS,
        outputs: &OUTPUTS,
        panel: Panel::new(9, 6, widgets),
        ..NAMED
    };
    assert!(descriptor(&GOOD).check_panel().is_ok());
    for bad in [&NO_OUTPUT, &NO_MODE, &NOT_A_CHOICE, &NO_SUCH_CHOICE, &ON_A_CONTROL] {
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
        K::Fader { vertical: true }
    ));
    assert!(matches!(
        one(Widget::fader_horizontal(1, 2, "p"), "p").kind,
        K::Fader { vertical: false }
    ));
    assert!(matches!(one(Widget::number(1, 2, "p"), "p").kind, K::Number));
    assert!(matches!(one(Widget::toggle(1, 2, "p"), "p").kind, K::Toggle));
    assert!(matches!(one(Widget::radio(1, 2, "p"), "p").kind, K::Radio));
    assert!(matches!(
        one(Widget::segmented(1, 2, 3, "p"), "p").kind,
        K::Segmented { width: 3 }
    ));
    assert!(matches!(one(Widget::scope(1, 2, "out"), "out").kind, K::Scope));
    assert!(matches!(one(Widget::spectrum(1, 2, "out"), "out").kind, K::Spectrum));
    assert!(matches!(
        one(Widget::level_history(1, 2, "out"), "out").kind,
        K::LevelHistory
    ));
    assert!(matches!(
        one(Widget::xy_scope(1, 2, "l", "r"), "l").kind,
        K::XyScope { y: "r" }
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
    assert_eq!(
        shown.shown_when,
        Some(ShownWhen {
            param: "view",
            choices: &[1]
        })
    );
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
        range_db: [-48.0, 24.0],
        every_response: false,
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
    // A handle on a whole number.
    static WHOLE_FACE: FaceSpec = FaceSpec {
        handles: &[Handle::both("cutoff", "steps")],
        ..FACE
    };
    static WHOLE_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &WHOLE_FACE),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "steps"),
    ];
    refused(&WHOLE, &WHOLE_PANEL, 7, "not a whole number");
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
            range_db: [-48.0, 24.0],
            every_response: false,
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
            range_db: [-48.0, 24.0],
            every_response: false,
        },
        ..FACE
    };
    static NONE_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &NONE),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    refused(&WHOLE, &NONE_PANEL, 7, "at least one response");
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
    // A number line: an input or output it draws that the module lacks,
    // and a handle with two axes.
    let line_refused = |widgets: &'static [Widget], expected: &str| {
        let module = ModuleDescriptor {
            params: &WHOLE,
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
            form: crate::LineForm::Limits {
                input: "nothing",
                output: "low",
            },
        },
    };
    static NO_INPUT_PANEL: [Widget; 1] = [Widget::face(0, 0, 8, 4, &NO_INPUT)];
    line_refused(&NO_INPUT_PANEL, "input `nothing`: no such input");
    static NO_OUTPUT: FaceSpec = FaceSpec {
        draws: FaceDraw::NumberLine {
            form: crate::LineForm::Limits {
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
            form: crate::LineForm::Limits {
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
        Widget::number(0, 6, "gain"),
    ];
    let module = ModuleDescriptor {
        panel: Panel::new(8, 8, &TWINS),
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
            | WidgetKind::Number
            | WidgetKind::Toggle
            | WidgetKind::Radio
            | WidgetKind::Select
            | WidgetKind::Segmented { .. }
            | WidgetKind::XyPad { .. }
            | WidgetKind::Range { .. } => true,
            WidgetKind::Light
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
            | WidgetKind::Button { .. } => false,
        }
    }
    fn sample(_: &[f32], x: f32, _: f32) -> f32 {
        x
    }
    static GRID: GridSpec = GridSpec {
        lanes: &[GridLane::new("Kick")],
        across: 4,
    };
    static CURVE: crate::CurveWidget = crate::CurveWidget::new(9, 6, "time", "level");
    // A face needs a face description of its own; its arm above still
    // makes it choose.
    for kind in [
        WidgetKind::Knob,
        WidgetKind::Fader { vertical: true },
        WidgetKind::Number,
        WidgetKind::Toggle,
        WidgetKind::Radio,
        WidgetKind::Select,
        WidgetKind::GridShow,
        WidgetKind::ChordField {
            field: crate::ChordField::Root,
        },
        WidgetKind::Segmented { width: 6 },
        WidgetKind::XyPad { y: "y" },
        WidgetKind::Range {
            high: "high",
            vertical: false,
        },
        WidgetKind::Light,
        WidgetKind::Readout { width: 3, text: None },
        WidgetKind::Meter,
        WidgetKind::Scope,
        WidgetKind::LevelHistory,
        WidgetKind::Spectrum,
        WidgetKind::XyScope { y: "y" },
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

/// A taps face's time for the registry tests: one second, never held.
fn one_second(_: &[f32], _: crate::Tempo, _: f64) -> (f64, bool) {
    (1.0, false)
}

/// A taps face's picture for the registry tests: nothing.
fn no_stems(_: &[f32], _: crate::Tempo, _: f64) -> crate::TapsPicture {
    crate::TapsPicture::default()
}

/// A choice's place for the registry tests: its index in seconds.
fn by_index(_: &[f32], _: crate::Tempo, index: usize) -> f64 {
    index as f64
}

/// A taps face's line for the registry tests.
fn no_words(_: &PanelRead<'_>) -> String {
    String::new()
}

/// The parameters of a module with a taps face: a time, a choice of note,
/// and a level.
static TAPS_PARAMS: [ParamSpec; 3] = [
    param("time", 0.001, 2.0, 0.5, "s"),
    param("note", 0.0, 1.0, 0.0, "").integer().choices(&["1/4", "1/8"]),
    param("feedback", 0.0, 100.0, 50.0, "%"),
];

/// The display a taps face reads: the time the module uses now.
static TIME_NOW: [DisplaySpec; 1] = [DisplaySpec {
    name: "time_now",
    label: "Time now",
    description: "The time read now.",
    kind: DisplayKind::Level,
    range: DisplayRange::UNIT,
    text: None,
}];

/// [`TAPS`] with its Note handle as a level handle, which the registry
/// refuses.
static LEVEL_NOTE: FaceSpec = FaceSpec {
    handles: &[Handle::along("time"), Handle::level("note"), Handle::level("feedback")],
    ..TAPS
};

/// A taps face with a time, a placed choice, and a level handle.
static TAPS: FaceSpec = FaceSpec {
    kind: FaceKind::Taps,
    handles: &[Handle::along("time"), Handle::along("note"), Handle::level("feedback")],
    reads: &["time_now"],
    mode: None,
    draws: FaceDraw::Taps {
        time: one_second,
        stems: no_stems,
        line: no_words,
        axis: [0.001, 10.0],
        beats: false,
        signed: false,
        choice_place: Some(by_index),
    },
};

/// A taps face's handles: a time in seconds, a choice it places, and a
/// level, each with one axis. A select twins the choice (module-faces.md,
/// The taps face, and A choice as a handle's twin).
#[test]
fn a_taps_face_takes_a_time_a_placed_choice_and_a_level() {
    static PANEL: [Widget; 4] = [
        Widget::face(0, 0, 9, 5, &TAPS),
        Widget::knob(0, 5, "time"),
        Widget::select(3, 5, "note"),
        Widget::knob(0, 8, "feedback"),
    ];
    let module = ModuleDescriptor {
        params: &TAPS_PARAMS,
        displays: &TIME_NOW,
        panel: Panel::new(9, 11, &PANEL),
        ..NAMED
    };
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    assert!(PANEL[2].is_twin_of("note"));
    assert!(TAPS.handles[2].level && !TAPS.handles[0].level);
    assert_eq!(FaceKind::Taps.words(), "taps");
}

/// The registry refuses each kind of bad taps face, with a message that
/// names it (module-faces.md, The registry checks it).
#[test]
fn the_registry_refuses_each_bad_taps_face() {
    let refused = |face: &'static FaceSpec, displays: &'static [DisplaySpec], expected: &str| {
        // One panel per face: the widgets borrow it for 'static.
        let widgets: &'static [Widget] = Box::leak(Box::new([
            Widget::face(0, 0, 9, 5, face),
            Widget::knob(0, 5, "time"),
            Widget::select(3, 5, "note"),
            Widget::knob(0, 8, "feedback"),
        ]));
        let module = ModuleDescriptor {
            params: &TAPS_PARAMS,
            displays,
            panel: Panel::new(9, 11, widgets),
            ..NAMED
        };
        let error = module.check_panel().unwrap_err();
        assert!(error.contains("panel widget `face` (taps)"), "{error}");
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    };
    // An axis with its ends swapped, one at zero, and one not finite.
    for axis in [[10.0, 0.001], [0.0, 10.0], [0.001, f32::INFINITY]] {
        let face: &'static FaceSpec = Box::leak(Box::new(FaceSpec {
            draws: FaceDraw::Taps {
                time: one_second,
                stems: no_stems,
                line: no_words,
                axis,
                beats: false,
                signed: false,
                choice_place: Some(by_index),
            },
            ..TAPS
        }));
        refused(face, &TIME_NOW, "two positive ends");
    }
    // No `time_now` read.
    static NO_READ: FaceSpec = FaceSpec { reads: &[], ..TAPS };
    refused(&NO_READ, &TIME_NOW, "reads `time_now`");
    // A level handle with a second axis.
    static LEVEL_ACROSS: FaceSpec = FaceSpec {
        handles: &[Handle {
            along: "feedback",
            across: Some("time"),
            level: true,
        }],
        ..TAPS
    };
    refused(&LEVEL_ACROSS, &TIME_NOW, "a level handle moves up and down only");
    // A time handle with a second axis.
    static TIME_ACROSS: FaceSpec = FaceSpec {
        handles: &[Handle::both("time", "feedback")],
        ..TAPS
    };
    refused(&TIME_ACROSS, &TIME_NOW, "handles have one axis");
    // A handle along something that is no time, choice, or level.
    static PERCENT: FaceSpec = FaceSpec {
        handles: &[Handle::along("feedback")],
        ..TAPS
    };
    refused(&PERCENT, &TIME_NOW, "a time in seconds, a placed choice, or a level");
    // A choice handle with nothing to place it.
    static UNPLACED: FaceSpec = FaceSpec {
        draws: FaceDraw::Taps {
            time: one_second,
            stems: no_stems,
            line: no_words,
            axis: [0.001, 10.0],
            beats: false,
            signed: false,
            choice_place: None,
        },
        ..TAPS
    };
    refused(&UNPLACED, &TIME_NOW, "gives each choice a place");
    // A face that places choices, with no handle on one.
    static NO_CHOICE: FaceSpec = FaceSpec {
        handles: &[Handle::along("time"), Handle::level("feedback")],
        ..TAPS
    };
    refused(&NO_CHOICE, &TIME_NOW, "no handle is on a choice");
    // A choice handle with a knob twin, and with none.
    for twin in [Widget::knob(3, 5, "note"), Widget::knob(3, 5, "time")] {
        let widgets: &'static [Widget] = Box::leak(Box::new([
            Widget::face(0, 0, 9, 5, &TAPS),
            Widget::knob(0, 5, "time"),
            twin,
            Widget::knob(0, 8, "feedback"),
        ]));
        let module = ModuleDescriptor {
            params: &TAPS_PARAMS,
            displays: &TIME_NOW,
            panel: Panel::new(9, 11, widgets),
            ..NAMED
        };
        let error = module.check_panel().unwrap_err();
        assert!(error.contains("a choice's twin is a select"), "{error}");
    }
    // A choice handle with its select and a knob on it too, the knob first:
    // the knob would be its twin, so the panel is refused.
    let widgets: &'static [Widget] = Box::leak(Box::new([
        Widget::face(0, 0, 9, 5, &TAPS),
        Widget::knob(0, 5, "time"),
        Widget::knob(3, 5, "note"),
        Widget::select(5, 5, "note"),
        Widget::knob(0, 8, "feedback"),
    ]));
    let module = ModuleDescriptor {
        params: &TAPS_PARAMS,
        displays: &TIME_NOW,
        panel: Panel::new(9, 11, widgets),
        ..NAMED
    };
    let error = module.check_panel().unwrap_err();
    assert!(error.contains("its select alone"), "{error}");
    // A choice as a level handle: it would move up and down, never to its
    // place, so the face is refused.
    let widgets: &'static [Widget] = Box::leak(Box::new([
        Widget::face(0, 0, 9, 5, &LEVEL_NOTE),
        Widget::knob(0, 5, "time"),
        Widget::select(3, 5, "note"),
        Widget::knob(0, 8, "feedback"),
    ]));
    let module = ModuleDescriptor {
        params: &TAPS_PARAMS,
        displays: &TIME_NOW,
        panel: Panel::new(9, 11, widgets),
        ..NAMED
    };
    let error = module.check_panel().unwrap_err();
    assert!(error.contains("never a level handle"), "{error}");
}
