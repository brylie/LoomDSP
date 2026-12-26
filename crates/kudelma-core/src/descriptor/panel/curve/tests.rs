use super::*;
use crate::descriptor::fixtures::*;
use crate::descriptor::{DataDefault, DataSlotSpec, DisplayKind, DisplayRange, DisplaySpec, LaneKind, PatternSpec};
use crate::{CurveMarker, CurveSpec, Panel};

/// A curve slot called `curve`, and a pattern slot called `pattern`.
static SLOTS: [DataSlotSpec; 2] = [
    DataSlotSpec {
        name: "curve",
        label: "Shape",
        description: "A drawn shape.",
        kind: DataKind::Curve(CurveSpec {
            wrap: false,
            odd: false,
            pins: None,
            markers: &[],
        }),
        saved: true,
        default: DataDefault::Empty,
        shown_when: None,
    },
    DataSlotSpec {
        name: "pattern",
        label: "Pattern",
        description: "Lanes of steps.",
        kind: DataKind::Pattern(PatternSpec {
            lanes: &[LaneKind::Gates],
            steps: 16,
            attributes: false,
        }),
        saved: true,
        default: DataDefault::Empty,
        shown_when: None,
    },
];

/// A place from 0 to 1, a trigger, and a count of beats.
static DISPLAYS: [DisplaySpec; 3] = [
    DisplaySpec {
        name: "place",
        label: "Place",
        description: "Where the curve is read.",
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
    DisplaySpec {
        name: "beats",
        label: "Beats",
        description: "Beats from 0 to 4.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            max: 4.0,
            ..DisplayRange::UNIT
        },
        text: None,
    },
];

/// A module with `widgets` on a panel 20 units wide and 14 high.
fn module(widgets: &'static [Widget]) -> ModuleDescriptor {
    ModuleDescriptor {
        displays: &DISPLAYS,
        data: &SLOTS,
        panel: Panel::new(20, 14, widgets),
        ..NAMED
    }
}

/// The smallest curve a panel takes.
static SMALLEST: CurveWidget = CurveWidget::new(9, 6, "time", "level");

/// `spec`, kept for the rest of the test run, as a panel's spec is.
fn kept(spec: CurveWidget) -> &'static CurveWidget {
    Box::leak(Box::new(spec))
}

/// `widgets`, kept for the rest of the test run, as a panel's widgets are.
fn panel(widgets: Vec<Widget>) -> &'static [Widget] {
    Box::leak(widgets.into_boxed_slice())
}

/// A curve edits its data slot and is no control: it binds no name, reads
/// no display of its slot's name, takes no modulation, and is the size it
/// declares.
#[test]
fn a_curve_binds_its_slot_and_no_parameter() {
    static SPEC: CurveWidget = CurveWidget::new(12, 7, "time", "level").position("place");
    static PANEL: [Widget; 1] = [Widget::curve(0, 0, "curve", &SPEC)];
    let module = module(&PANEL);
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    let curve = &PANEL[0];
    assert!(!curve.is_control());
    assert!(!curve.reads_display());
    assert!(!curve.binds("curve") && !curve.binds("place"));
    assert_eq!(curve.data_slot(), Some("curve"));
    assert_eq!(curve.params().count(), 0);
    assert!(!curve.kind.takes_modulation());
    assert_eq!(module.widget_size(curve), (12, 7));
    assert_eq!(curve.kind, WidgetKind::Curve { spec: &SPEC });
    static PLAIN: CurveWidget = CurveWidget::new(12, 7, "time", "level");
    assert_ne!(curve.kind, WidgetKind::Curve { spec: &PLAIN });
}

/// The registry refuses each kind of bad curve, with a message that names
/// the curve and its slot.
#[test]
fn the_registry_refuses_each_bad_curve() {
    let spec = |width, height, position| {
        kept(CurveWidget {
            position,
            ..CurveWidget::new(width, height, "time", "level")
        })
    };
    let words = |x_word, y_word| {
        panel(vec![Widget::curve(
            0,
            0,
            "curve",
            kept(CurveWidget::new(9, 6, x_word, y_word)),
        )])
    };
    let on = |slot, position| panel(vec![Widget::curve(0, 0, slot, spec(9, 6, position))]);
    let sized = |width, height| panel(vec![Widget::curve(0, 0, "curve", spec(width, height, None))]);
    let snap = |divisions| {
        panel(vec![Widget::curve(
            0,
            0,
            "curve",
            kept(CurveWidget::new(9, 6, "time", "level").snap(CurveSnap::Even(divisions))),
        )])
    };
    let coloured = |output| {
        panel(vec![Widget::curve(
            0,
            0,
            "curve",
            kept(CurveWidget::new(9, 6, "time", "level").signal_of(output)),
        )])
    };
    let cases: [(&'static [Widget], &str); 18] = [
        (snap(1), "2 to 64 steps"),
        (coloured("nothing"), "its colour from an output of this module"),
        (snap(65), "2 to 64 steps"),
        (on("nothing", None), "no such data slot"),
        (on("pattern", None), "needs a curve slot"),
        (sized(8, 6), "at least 9 units wide and 6 high"),
        (sized(9, 5), "at least 9 units wide and 6 high"),
        (
            panel(vec![Widget::curve(0, 0, "curve", spec(9, 6, None)).captioned("Shape")]),
            "no caption of its own",
        ),
        (
            panel(vec![
                Widget::curve(0, 0, "curve", spec(9, 6, None)),
                Widget::curve(10, 0, "curve", spec(9, 6, None)),
            ]),
            "one curve on a panel",
        ),
        (on("curve", Some("nothing")), "a display value of this module"),
        (on("curve", Some("hit")), "cannot be a trigger"),
        (on("curve", Some("beats")), "from 0 to 1"),
        (words("", "level"), "axis words"),
        (words("time", " "), "axis words"),
        (words("Time", "level"), "axis words"),
        (words("time_s", "level"), "axis words"),
        (words("time", "level 2"), "axis words"),
        (words("time of the note", "level"), "axis words"),
    ];
    for (widgets, expected) in cases {
        let error = module(widgets).check_panel().unwrap_err();
        assert!(error.contains("panel widget `"), "{error}");
        assert!(error.contains("(curve)"), "{error}");
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    }
    // A colour from an output the module has is fine.
    assert!(module(coloured("low")).check_panel().is_ok());
    // A snap of 2 and of 64 steps are both fine.
    for divisions in [2, 64] {
        assert!(module(snap(divisions)).check_panel().is_ok(), "{divisions}");
    }
    // One or two words, as a shaper's "in" and "out" or "cut-off".
    for (x_word, y_word) in [("in", "out"), ("phase", "cut-off"), ("note time", "level")] {
        let module = module(words(x_word, y_word));
        assert!(
            module.check_panel().is_ok(),
            "{x_word} {y_word}: {:?}",
            module.check_panel()
        );
    }
}

/// A slot that makes no sense is left to the slot check, which names it
/// better: the curve on it adds no message of its own.
#[test]
fn a_bad_curve_slot_is_the_slot_checks_to_name() {
    static BAD: [DataSlotSpec; 1] = [DataSlotSpec {
        name: "bad",
        label: "Bad",
        description: "Too many markers.",
        kind: DataKind::Curve(CurveSpec {
            wrap: false,
            odd: false,
            pins: None,
            markers: &[CurveMarker::new("a", "A"), CurveMarker::new("a", "A")],
        }),
        saved: true,
        default: DataDefault::Empty,
        shown_when: None,
    }];
    static PANEL: [Widget; 1] = [Widget::curve(0, 0, "bad", &SMALLEST)];
    let module = ModuleDescriptor {
        data: &BAD,
        panel: Panel::new(9, 6, &PANEL),
        ..NAMED
    };
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    assert!(BAD[0].problem().is_some());
}
