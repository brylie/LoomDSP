use super::*;
use crate::descriptor::fixtures::*;
use crate::descriptor::{DataDefault, DataSlotSpec, DisplayRange, DisplaySpec, LaneKind, ParamSpec, PatternSpec};
use crate::{CurveSpec, Panel};

/// A pattern slot named `name` with `lanes` lanes of gates and `steps` steps.
const fn pattern(name: &'static str, lanes: &'static [LaneKind], steps: usize) -> DataSlotSpec {
    DataSlotSpec {
        name,
        label: "Pattern",
        description: "Lanes of steps.",
        kind: DataKind::Pattern(PatternSpec {
            lanes,
            steps,
            attributes: false,
        }),
        saved: true,
        default: DataDefault::Empty,
    }
}

/// Two lanes, a 32-step pattern called `scale`, and a curve.
static SLOTS: [DataSlotSpec; 2] = [
    pattern("scale", &[LaneKind::Gates, LaneKind::Values], 32),
    DataSlotSpec {
        name: "curve",
        label: "Curve",
        description: "A curve.",
        kind: DataKind::Curve(CurveSpec {
            wrap: false,
            odd: false,
            markers: &[],
        }),
        saved: true,
        default: DataDefault::Empty,
    },
];

/// A parameter that shares its name with the pattern slot, a length, one
/// too long, and one that is not a whole number.
static PARAMS: [ParamSpec; 4] = [
    param("scale", 0.0, 4.0, 0.0, "").integer(),
    param("steps", 1.0, 32.0, 16.0, "").integer(),
    param("long", 1.0, 64.0, 16.0, "").integer(),
    param("half", 1.0, 32.0, 16.0, ""),
];

/// A playing step and a trigger.
static DISPLAYS: [DisplaySpec; 2] = [
    DisplaySpec {
        name: "step",
        label: "Step",
        description: "The playing step.",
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

/// Both lanes, the first with a length and a playing step, 16 across.
static GOOD: GridSpec = GridSpec {
    lanes: &[
        GridLane::new("Kick").length("steps").playing("step"),
        GridLane::new("Level"),
    ],
    across: 16,
};

/// A module with `widgets` on a panel 35 units wide and 10 high, room for
/// a grid that scrolls under a row of knobs.
fn module(widgets: &'static [Widget]) -> ModuleDescriptor {
    ModuleDescriptor {
        params: &PARAMS,
        displays: &DISPLAYS,
        data: &SLOTS,
        panel: Panel::new(35, 10, widgets),
        ..NAMED
    }
}

/// A step grid edits a data slot and is no control: it binds no name, so a
/// knob on a parameter of the same name is the only thing found by it, as
/// MIDI learn and a modulation drop look for it.
#[test]
fn a_grid_binds_its_slot_and_no_parameter() {
    static PANEL: [Widget; 2] = [Widget::knob(0, 0, "scale"), Widget::grid(0, 3, "scale", &GOOD)];
    let module = module(&PANEL);
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    let (knob, grid) = (&PANEL[0], &PANEL[1]);
    assert!(!grid.is_control());
    assert!(!grid.binds("scale") && !grid.binds(""));
    assert_eq!(grid.data_slot(), Some("scale"));
    assert_eq!(grid.params().count(), 0);
    assert_eq!(grid.probed_output(), None);
    assert!(knob.binds("scale") && knob.data_slot().is_none());
    let found: Vec<_> = PANEL.iter().filter(|w| w.binds("scale")).collect();
    assert_eq!(found, [knob]);
    assert_eq!(grid.kind, WidgetKind::Grid { spec: &GOOD });
    assert_ne!(grid.kind, WidgetKind::Knob);
}

/// Two units a step and a lane, a marker row above, a column of lane names
/// only with more than one lane, and a scrollbar row below only when the
/// slot holds more steps than the grid draws across.
#[test]
fn a_grid_is_two_units_a_step_and_a_lane() {
    static ALL: GridSpec = GridSpec {
        lanes: &[GridLane::new("A")],
        across: 4,
    };
    static SHORT: [DataSlotSpec; 1] = [pattern("short", &[LaneKind::Gates], 4)];
    static ON_SHORT: [Widget; 1] = [Widget::grid(0, 0, "short", &ALL)];
    let short = ModuleDescriptor {
        data: &SHORT,
        panel: Panel::new(8, 4, &ON_SHORT),
        ..NAMED
    };
    assert!(short.check_panel().is_ok(), "{:?}", short.check_panel());
    assert_eq!((ALL.label_units(), GOOD.label_units()), (0, LABEL_UNITS));
    assert_eq!(GOOD.size(), (35, 5));
    assert_eq!(WidgetKind::Grid { spec: &GOOD }.size(0), (35, 5));
    assert_eq!(short.widget_size(&ON_SHORT[0]), (8, 4), "a caption row under one lane");
    assert!(!short.grid_scrolls(&ON_SHORT[0]));
    static PANEL: [Widget; 1] = [Widget::grid(0, 0, "scale", &GOOD)];
    let long = module(&PANEL);
    assert!(long.grid_scrolls(&PANEL[0]));
    assert_eq!(long.widget_size(&PANEL[0]), (35, 5 + BAR_UNITS));
    assert!(!long.grid_scrolls(&Widget::knob(0, 0, "scale")));
}

/// `spec`, kept for the rest of the test run, as a panel's spec is.
fn kept(spec: GridSpec) -> &'static GridSpec {
    Box::leak(Box::new(spec))
}

/// `widgets`, kept for the rest of the test run, as a panel's widgets are.
fn panel(widgets: Vec<Widget>) -> &'static [Widget] {
    Box::leak(widgets.into_boxed_slice())
}

/// The registry refuses each kind of bad step grid, with a message that
/// names the grid and its slot.
#[test]
fn the_registry_refuses_each_bad_grid() {
    let lanes = |lanes: Vec<GridLane>| {
        kept(GridSpec {
            lanes: Box::leak(lanes.into_boxed_slice()),
            across: 16,
        })
    };
    let on = |slot, spec| panel(vec![Widget::grid(0, 0, slot, spec)]);
    let kick = GridLane::new("Kick");
    let level = GridLane::new("Level");
    let cases: [(&'static [Widget], &str); 15] = [
        (on("steps", &GOOD), "no such data slot"),
        (on("curve", &GOOD), "needs a pattern slot"),
        (
            panel(vec![
                Widget::grid(0, 0, "scale", &GOOD),
                Widget::grid(0, 0, "scale", &GOOD),
            ]),
            "one step grid on a panel",
        ),
        (on("scale", lanes(vec![kick])), "names each lane of its slot"),
        (
            on("scale", lanes(vec![kick, level, level])),
            "names each lane of its slot",
        ),
        (
            on("scale", kept(GridSpec { across: 0, ..GOOD })),
            "1 to 16 steps across",
        ),
        (
            on("scale", kept(GridSpec { across: 17, ..GOOD })),
            "1 to 16 steps across",
        ),
        (on("scale", lanes(vec![GridLane::new(" "), level])), "needs a label"),
        (
            on("scale", lanes(vec![kick.length("nothing"), level])),
            "a lane's length",
        ),
        (on("scale", lanes(vec![kick.length("long"), level])), "a lane's length"),
        (on("scale", lanes(vec![kick.length("scale"), level])), "a lane's length"),
        (on("scale", lanes(vec![kick.length("half"), level])), "a lane's length"),
        (
            panel(vec![Widget::grid(0, 0, "scale", &GOOD).captioned("Steps")]),
            "no caption of its own",
        ),
        (
            on("scale", lanes(vec![kick.playing("nothing"), level])),
            "a display value of this module",
        ),
        (
            on("scale", lanes(vec![kick.playing("hit"), level])),
            "cannot be a trigger",
        ),
    ];
    for (widgets, expected) in cases {
        let error = module(widgets).check_panel().unwrap_err();
        assert!(error.contains("panel widget `"), "{error}");
        assert!(error.contains("(step grid)"), "{error}");
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    }
    // A grid wider than its slot, on a slot of 4 steps.
    static SHORT: [DataSlotSpec; 1] = [pattern("short", &[LaneKind::Gates], 4)];
    let short = ModuleDescriptor {
        data: &SHORT,
        panel: Panel::new(32, 9, on("short", lanes_of_one(5))),
        ..NAMED
    };
    let error = short.check_panel().unwrap_err();
    assert!(error.contains("no more than its slot holds"), "{error}");
}

/// One lane, `across` steps across.
fn lanes_of_one(across: u8) -> &'static GridSpec {
    static ONE: [GridLane; 1] = [GridLane::new("A")];
    kept(GridSpec { lanes: &ONE, across })
}

/// A slot that makes no sense is left to the slot check, which names it
/// better: the grid on it adds no message of its own.
#[test]
fn a_bad_slot_is_the_slot_checks_to_name() {
    static EMPTY: [DataSlotSpec; 1] = [pattern("empty", &[], 16)];
    let module = ModuleDescriptor {
        data: &EMPTY,
        panel: Panel::new(32, 9, panel(vec![Widget::grid(0, 0, "empty", lanes_of_one(16))])),
        ..NAMED
    };
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    assert!(EMPTY[0].problem().is_some());
}

/// A grid far too big is refused, never sized into an overflow, also on a
/// slot that makes no sense, which the grid check leaves to the slot check.
#[test]
fn a_grid_too_big_is_refused_not_overflowed() {
    static EMPTY: [DataSlotSpec; 1] = [pattern("empty", &[], 16)];
    let wide = ModuleDescriptor {
        data: &EMPTY,
        panel: Panel::new(32, 9, panel(vec![Widget::grid(0, 0, "empty", lanes_of_one(200))])),
        ..NAMED
    };
    let error = wide.check_panel().unwrap_err();
    assert!(error.contains("1 to 16 steps across"), "{error}");
    static MANY: [GridLane; 200] = [GridLane::new("A"); 200];
    let tall = ModuleDescriptor {
        data: &EMPTY,
        panel: Panel::new(
            32,
            9,
            panel(vec![Widget::grid(
                0,
                0,
                "empty",
                kept(GridSpec {
                    lanes: &MANY,
                    across: 16,
                }),
            )]),
        ),
        ..NAMED
    };
    assert!(tall.check_panel().is_err());
    assert_eq!(
        kept(GridSpec {
            lanes: &MANY,
            across: 16
        })
        .size()
        .1,
        u8::MAX
    );
}

/// A pattern slot of `steps` gate steps whose steps have attributes.
const fn with_attributes(name: &'static str, steps: usize) -> DataSlotSpec {
    DataSlotSpec {
        kind: DataKind::Pattern(PatternSpec {
            lanes: &[LaneKind::Gates],
            steps,
            attributes: true,
        }),
        ..pattern(name, &[LaneKind::Gates], steps)
    }
}

/// A module with a 16-step slot `steps` that has attributes, the slot
/// `scale` that has none, and `widgets` on a panel 35 units wide and 14
/// high.
fn picker_module(widgets: &'static [Widget]) -> ModuleDescriptor {
    static SLOTS: [DataSlotSpec; 2] = [
        with_attributes("steps", 16),
        pattern("scale", &[LaneKind::Gates, LaneKind::Values], 16),
    ];
    ModuleDescriptor {
        params: &PARAMS,
        data: &SLOTS,
        panel: Panel::new(35, 14, widgets),
        ..NAMED
    }
}

/// An attribute picker binds no name: it is a select list of its grid's
/// view, the size of one, and names its grid's slot. Neither it nor its
/// grid reads a display, as a light does.
#[test]
fn an_attribute_picker_is_no_control() {
    static ONE: GridSpec = GridSpec {
        lanes: &[GridLane::new("Kick")],
        across: 16,
    };
    static PANEL: [Widget; 2] = [Widget::grid_show(0, 0, "steps"), Widget::grid(0, 2, "steps", &ONE)];
    let module = picker_module(&PANEL);
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    let picker = &PANEL[0];
    assert!(!picker.is_control());
    assert!(!picker.binds("steps"));
    assert_eq!(picker.params().count(), 0);
    assert_eq!(picker.shows_grid(), Some("steps"));
    assert_eq!(picker.data_slot(), None);
    assert_eq!(module.widget_size(picker), (6, 2));
    assert!(!module.widget_takes_modulation(picker));
    assert!(!picker.reads_display(), "a picker reads no display");
    assert!(!PANEL[1].reads_display(), "nor does its grid");
    assert!(Widget::light(0, 0, "steps").reads_display());
    assert!(!Widget::knob(0, 0, "steps").reads_display());
}

/// The registry refuses an attribute picker with no grid, after its grid,
/// on a slot with no attributes, a second one on a grid, and one over its
/// grid, each naming the picker.
#[test]
fn the_registry_refuses_each_bad_attribute_picker() {
    static ONE: GridSpec = GridSpec {
        lanes: &[GridLane::new("Kick")],
        across: 16,
    };
    let grid = Widget::grid(0, 2, "steps", &ONE);
    let scale = Widget::grid(0, 8, "scale", &GOOD);
    let cases: [(&'static [Widget], &str); 5] = [
        (
            panel(vec![Widget::grid_show(0, 0, "steps")]),
            "needs a step grid on its slot",
        ),
        (
            panel(vec![grid, Widget::grid_show(0, 0, "steps")]),
            "comes before its step grid",
        ),
        (
            panel(vec![Widget::grid_show(0, 6, "scale"), scale]),
            "a slot whose steps have attributes",
        ),
        (
            panel(vec![
                Widget::grid_show(0, 0, "steps"),
                Widget::grid_show(6, 0, "steps"),
                grid,
            ]),
            "one attribute picker",
        ),
        (panel(vec![Widget::grid_show(0, 2, "steps"), grid]), "overlaps"),
    ];
    for (widgets, expected) in cases {
        let error = picker_module(widgets).check_panel().unwrap_err();
        assert!(
            error.contains("(attribute picker)") || error.contains("(step grid)"),
            "{error}"
        );
        assert!(
            error.contains("panel widget `steps`") || error.contains("panel widget `scale`"),
            "{error}"
        );
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    }
}

/// A module with a 16-step chord slot `chords`, the gate slot `steps`,
/// and `widgets` on a panel 35 units wide and 14 high.
fn chord_module(widgets: &'static [Widget]) -> ModuleDescriptor {
    static SLOTS: [DataSlotSpec; 2] = [
        pattern("chords", &[LaneKind::Chords], 16),
        pattern("steps", &[LaneKind::Gates], 16),
    ];
    ModuleDescriptor {
        params: &PARAMS,
        data: &SLOTS,
        panel: Panel::new(35, 14, widgets),
        ..NAMED
    }
}

/// The step grid of the `chords` slot.
static CHORDS: GridSpec = GridSpec {
    lanes: &[GridLane::new("Chords")],
    across: 16,
};

/// A chord list binds no name: it is a select list of its grid's chord
/// slot, the size of one, and names the slot and the field it edits.
#[test]
fn a_chord_list_is_no_control() {
    static PANEL: [Widget; 4] = [
        Widget::grid(0, 0, "chords", &CHORDS),
        Widget::chord_field(0, 6, "chords", ChordField::Root),
        Widget::chord_field(6, 6, "chords", ChordField::Shape),
        Widget::chord_field(12, 6, "chords", ChordField::Inversion).wide(18),
    ];
    let module = chord_module(&PANEL);
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    let root = &PANEL[1];
    assert!(!root.is_control());
    assert!(!root.binds("chords"));
    assert_eq!(root.params().count(), 0);
    assert_eq!(root.picks_chord(), Some(("chords", ChordField::Root)));
    assert_eq!(root.serves_grid(), Some("chords"));
    assert_eq!(root.shows_grid(), None, "it is no attribute picker");
    assert_eq!(root.data_slot(), None);
    assert_eq!(module.widget_size(root), (6, 2));
    assert_eq!(module.widget_size(&PANEL[3]), (18, 2));
    assert!(!module.widget_takes_modulation(root));
    assert!(!root.reads_display());
    assert_eq!(ChordField::ALL.map(ChordField::label), ["Root", "Shape", "Inversion"]);
}

/// The registry refuses a chord list with no grid, before its grid, on a
/// grid with no chord lanes, a second list for one field, and one over its
/// grid, each naming the list.
#[test]
fn the_registry_refuses_each_bad_chord_list() {
    let grid = Widget::grid(0, 0, "chords", &CHORDS);
    static STEPS: GridSpec = GridSpec {
        lanes: &[GridLane::new("Kick")],
        across: 16,
    };
    let gates = Widget::grid(0, 0, "steps", &STEPS);
    let root = |slot| Widget::chord_field(0, 6, slot, ChordField::Root);
    let cases: [(&'static [Widget], &str); 5] = [
        (panel(vec![root("chords")]), "needs a step grid on its slot"),
        (
            panel(vec![
                Widget::chord_field(0, 0, "chords", ChordField::Root),
                Widget::grid(0, 2, "chords", &CHORDS),
            ]),
            "comes after its step grid",
        ),
        (panel(vec![gates, root("steps")]), "whose lanes are chord lanes"),
        (
            panel(vec![
                grid,
                root("chords"),
                Widget::chord_field(6, 6, "chords", ChordField::Root),
            ]),
            "one chord list for each field",
        ),
        (
            panel(vec![grid, Widget::chord_field(0, 2, "chords", ChordField::Shape)]),
            "overlaps",
        ),
    ];
    for (widgets, expected) in cases {
        let error = chord_module(widgets).check_panel().unwrap_err();
        assert!(
            error.contains("(root list)") || error.contains("(shape list)") || error.contains("(step grid)"),
            "{error}"
        );
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    }
}
