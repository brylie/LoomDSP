use super::*;
use crate::descriptor::fixtures::*;
use crate::descriptor::{
    DataDefault, DataSlotSpec, DisplayKind, DisplayRange, DisplaySpec, LaneKind, ParamSpec, PatternSpec,
};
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
        shown_when: None,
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
            pins: None,
            markers: &[],
        }),
        saved: true,
        default: DataDefault::Empty,
        shown_when: None,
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
static GOOD: GridSpec = GridSpec::new(
    &[
        GridLane::new("Kick").length("steps").playing("step"),
        GridLane::new("Level"),
    ],
    16,
);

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

/// Two units a step and a lane, a marker row above, and a scrollbar row below only when the
/// slot holds more steps than the grid draws across.
#[test]
fn a_grid_is_two_units_a_step_and_a_lane() {
    static ALL: GridSpec = GridSpec::new(&[GridLane::new("A")], 4);
    static SHORT: [DataSlotSpec; 1] = [pattern("short", &[LaneKind::Gates], 4)];
    static ON_SHORT: [Widget; 1] = [Widget::grid(0, 0, "short", &ALL)];
    let short = ModuleDescriptor {
        data: &SHORT,
        panel: Panel::new(8, 4, &ON_SHORT),
        ..NAMED
    };
    assert!(short.check_panel().is_ok(), "{:?}", short.check_panel());
    assert_eq!(GOOD.size(), (30, 5));
    assert_eq!(WidgetKind::Grid { spec: &GOOD }.size(), (30, 5));
    assert_eq!(short.widget_size(&ON_SHORT[0]), (8, 4), "a caption row under one lane");
    assert!(!short.grid_scrolls(&ON_SHORT[0]));
    static PANEL: [Widget; 1] = [Widget::grid(0, 0, "scale", &GOOD)];
    let long = module(&PANEL);
    assert!(long.grid_scrolls(&PANEL[0]));
    assert_eq!(long.widget_size(&PANEL[0]), (30, 5 + BAR_UNITS));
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
    let lanes = |lanes: Vec<GridLane>| kept(GridSpec::new(Box::leak(lanes.into_boxed_slice()), 16));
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
    kept(GridSpec::new(&ONE, across))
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
            panel(vec![Widget::grid(0, 0, "empty", kept(GridSpec::new(&MANY, 16)))]),
        ),
        ..NAMED
    };
    assert!(tall.check_panel().is_err());
    assert_eq!(kept(GridSpec::new(&MANY, 16)).size().1, u8::MAX);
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
    static ONE: GridSpec = GridSpec::new(&[GridLane::new("Kick")], 16);
    static PANEL: [Widget; 2] = [Widget::grid_show(0, 0, "steps"), Widget::grid(0, 3, "steps", &ONE)];
    let module = picker_module(&PANEL);
    assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
    let picker = &PANEL[0];
    assert!(!picker.is_control());
    assert!(!picker.binds("steps"));
    assert_eq!(picker.params().count(), 0);
    assert_eq!(picker.shows_grid(), Some("steps"));
    assert_eq!(picker.data_slot(), None);
    assert_eq!(module.widget_size(picker), (6, 3));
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
    static ONE: GridSpec = GridSpec::new(&[GridLane::new("Kick")], 16);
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
static CHORDS: GridSpec = GridSpec::new(&[GridLane::new("Chords")], 16);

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
    assert_eq!(module.widget_size(root), (6, 3));
    assert_eq!(module.widget_size(&PANEL[3]), (18, 3));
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
    static STEPS: GridSpec = GridSpec::new(&[GridLane::new("Kick")], 16);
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

/// A module of NAMED's kind holding `slots`, with a step grid `spec` on
/// slot `slot` and room for it.
fn ring_module(slots: &'static [DataSlotSpec], slot: &'static str, spec: GridSpec) -> ModuleDescriptor {
    ModuleDescriptor {
        data: slots,
        panel: Panel::new(60, 60, panel(vec![Widget::grid(0, 0, slot, kept(spec))])),
        ..NAMED
    }
}

/// A ring draws gate lanes only, up to 4 of them, and every step its slot
/// holds, up to 32, so it never scrolls: the registry refuses a ring on a
/// slot that can hold values, more than 4 lanes, a slot of more than 32
/// steps, and one whose steps the ring does not all draw (panel-widgets.md,
/// Step grid, Layouts).
#[test]
fn the_registry_refuses_each_bad_ring() {
    static RINGS: [DataSlotSpec; 5] = [
        pattern("gates", &[LaneKind::Gates; 4], 16),
        pattern("mixed", &[LaneKind::Gates, LaneKind::Values], 16),
        pattern("many", &[LaneKind::Gates; 5], 16),
        pattern("long", &[LaneKind::Gates], 32),
        pattern("longest", &[LaneKind::Gates], 64),
    ];
    let named = |n: usize| -> &'static [GridLane] { Box::leak(vec![GridLane::new("Lane"); n].into_boxed_slice()) };
    let good = ring_module(&RINGS, "gates", GridSpec::new(named(4), 16).ring());
    assert!(good.check_panel().is_ok(), "{:?}", good.check_panel());
    let long = ring_module(&RINGS, "long", GridSpec::new(named(1), 32).ring());
    assert!(
        long.check_panel().is_ok(),
        "a ring of 32 steps: {:?}",
        long.check_panel()
    );
    let cases = [
        ("mixed", named(2), 16, "gate lanes only"),
        ("many", named(5), 16, "1 to 4 lanes"),
        ("long", named(1), 16, "every step its slot holds"),
        ("longest", named(1), 64, "1 to 32 steps"),
        ("gates", named(4), 8, "every step its slot holds"),
    ];
    for (slot, lanes, across, expected) in cases {
        let error = ring_module(&RINGS, slot, GridSpec::new(lanes, across).ring())
            .check_panel()
            .unwrap_err();
        assert!(error.contains("(step grid)"), "{error}");
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    }
    static CHORDS: [DataSlotSpec; 1] = [pattern("chords", &[LaneKind::Chords], 8)];
    let chords = ring_module(&CHORDS, "chords", GridSpec::new(named(1), 8).ring());
    assert!(chords.check_panel().unwrap_err().contains("gate lanes only"));
}

/// A ring grid is a square round its rings and the playing step's strip,
/// with no column of names and no scrollbar, and a caption row under it when
/// it has one lane. Every cell is 24 px long at its inner edge, with the
/// gap beside it, and the hole holds the names of four lanes.
#[test]
fn a_ring_grid_is_a_square_round_its_rings() {
    let lanes = |n: usize| -> &'static [GridLane] { Box::leak(vec![GridLane::new("Lane"); n].into_boxed_slice()) };
    let ring = |n: usize, across: u8| GridSpec::new(lanes(n), across).ring();
    for (across, one, three, four) in [(8, 10, 18, 22), (16, 14, 22, 26), (32, 24, 32, 36)] {
        assert_eq!(ring(1, across).size(), (one, one + 1), "a caption row under one lane");
        assert_eq!(ring(3, across).size(), (three, three));
        assert_eq!(ring(4, across).size(), (four, four));
    }
    for across in 1..=MAX_RING_STEPS {
        let spec = ring(4, across);
        let round = std::f32::consts::TAU * spec.ring_inner(3) as f32;
        assert!(round / f32::from(across) >= RING_CELL_PITCH as f32, "{across}");
        assert!(spec.ring_inner(3) >= RING_HOLE);
        assert_eq!(spec.ring_inner(0) - spec.ring_inner(1), RING_CELL_DEPTH + RING_GAP);
    }
    let three = ring(3, 16);
    static SLOT: [DataSlotSpec; 1] = [pattern("gates", &[LaneKind::Gates; 3], 16)];
    let module = ring_module(&SLOT, "gates", three);
    assert!(!module.grid_scrolls(&module.panel.widgets[0]), "a ring never scrolls");
}

/// A keys grid is one lane of 12 gates with no length and no attributes,
/// 14 by 7 units and its caption, and its root is a whole number that names
/// a key. Only a keys grid marks a root (panel-widgets.md, Step grid,
/// Layouts, Keys).
#[test]
fn the_registry_refuses_each_bad_keys_grid() {
    const ATTRIBUTES: DataSlotSpec = DataSlotSpec {
        kind: DataKind::Pattern(crate::PatternSpec {
            lanes: &[LaneKind::Gates],
            steps: 64,
            attributes: true,
        }),
        ..pattern("marked", &[LaneKind::Gates], 64)
    };
    static SLOTS: [DataSlotSpec; 5] = [
        pattern("notes", &[LaneKind::Gates], 64),
        pattern("values", &[LaneKind::Values], 64),
        pattern("two", &[LaneKind::Gates; 2], 64),
        pattern("short", &[LaneKind::Gates], 12),
        ATTRIBUTES,
    ];
    const ROOT: crate::ParamSpec = crate::ParamSpec {
        name: "root",
        label: "Root",
        description: "The root.",
        min: 0.0,
        max: 63.0,
        default: 0.0,
        unit: "",
        options: crate::ParamOptions::DEFAULT,
    };
    static PARAMS: [crate::ParamSpec; 5] = [
        crate::ParamSpec {
            name: "count",
            min: 1.0,
            max: 2.0,
            default: 1.0,
            ..ROOT
        }
        .integer(),
        crate::ParamSpec {
            name: "many",
            min: 1.0,
            max: 3.0,
            default: 1.0,
            ..ROOT
        }
        .integer(),
        ROOT.integer(),
        crate::ParamSpec {
            name: "past",
            max: 64.0,
            ..ROOT
        }
        .integer(),
        crate::ParamSpec { name: "loose", ..ROOT },
    ];
    const LEVEL: crate::DisplaySpec = crate::DisplaySpec {
        name: "active",
        label: "Active",
        description: "Which set is active.",
        kind: DisplayKind::Level,
        range: crate::DisplayRange {
            min: 0.0,
            max: 8.0,
            unit: "",
            format: crate::DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    };
    static DISPLAYS: [crate::DisplaySpec; 2] = [
        LEVEL,
        crate::DisplaySpec {
            name: "fired",
            kind: DisplayKind::Trigger,
            ..LEVEL
        },
    ];
    let check = |slot, spec: GridSpec| {
        let module = ModuleDescriptor {
            params: &PARAMS,
            displays: &DISPLAYS,
            ..ring_module(&SLOTS, slot, spec)
        };
        module.check_panel()
    };
    const NOTES: GridLane = GridLane::new("Scale");
    const SETS: GridSpec = GridSpec::keys(&[NOTES, NOTES]);
    let one = |lane: GridLane| -> &'static [GridLane] { Box::leak(Box::new([lane])) };
    let good = GridSpec::keys(one(NOTES.root("root")));
    assert!(check("notes", good).is_ok(), "{:?}", check("notes", good));
    assert_eq!(good.size(), (14, 8));
    let sets = SETS.one_of("active", "count");
    assert!(check("two", sets).is_ok(), "{:?}", check("two", sets));
    assert_eq!(sets.size(), (14, 8), "one set shows at a time");
    let cases = [
        ("values", GridSpec::keys(&[NOTES]), "one gate lane"),
        ("two", GridSpec::keys(&[NOTES, NOTES]), "one gate lane"),
        ("two", SETS.one_of("none", "count"), "a display value"),
        ("two", SETS.one_of("fired", "count"), "not a trigger"),
        ("two", SETS.one_of("active", "none"), "how many lanes"),
        ("two", SETS.one_of("active", "many"), "how many lanes"),
        ("two", SETS.one_of("active", "root"), "how many lanes"),
        (
            "two",
            GridSpec::keys(Box::leak(Box::new([NOTES, NOTES.playing("active")]))).one_of("active", "count"),
            "no playing step",
        ),
        (
            "two",
            GridSpec::new(&[NOTES, NOTES], 12).one_of("active", "count"),
            "only a keys grid draws",
        ),
        (
            "notes",
            GridSpec::new(&[NOTES], 12).empty("Nothing plays."),
            "only a keys grid draws",
        ),
        ("short", GridSpec::keys(&[NOTES]), "holds 64 steps"),
        ("marked", GridSpec::keys(&[NOTES]), "no step attributes"),
        ("notes", GridSpec::keys(one(NOTES.length("root"))), "no length"),
        (
            "notes",
            GridSpec::keys(one(NOTES.root("none"))),
            "root is a whole-number",
        ),
        (
            "notes",
            GridSpec::keys(one(NOTES.root("past"))),
            "root is a whole-number",
        ),
        (
            "notes",
            GridSpec::keys(one(NOTES.root("loose"))),
            "root is a whole-number",
        ),
        ("notes", GridSpec::new(one(NOTES.root("root")), 12), "only a keys grid"),
        ("notes", GridSpec::keys(&[NOTES]).partials(), "cells are notes"),
    ];
    for (slot, spec, expected) in cases {
        let error = check(slot, spec).expect_err(expected);
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    }
}

/// Half of a bar's drawn level, whatever the parameters.
fn half(_: &[f32], _: usize, drawn: f32) -> f32 {
    drawn * 0.5
}

/// The levels of [`BAR_SLOTS`]' `levels`, on a well 14 units wide.
static BARS: GridSpec = GridSpec::bars(&[GridLane::new("Levels").length("steps")], 32, (14, 6))
    .partials()
    .sounding(half);

/// Slots for bars grids: one of 32 levels, one of 64, one of gates, and one
/// of two lanes.
static BAR_SLOTS: [DataSlotSpec; 5] = [
    pattern("levels", &[LaneKind::Values], 32),
    pattern("most", &[LaneKind::Values], 64),
    pattern("gates", &[LaneKind::Gates], 32),
    pattern("two", &[LaneKind::Values, LaneKind::Values], 32),
    DataSlotSpec {
        kind: DataKind::Pattern(PatternSpec {
            lanes: &[LaneKind::Values],
            steps: 32,
            attributes: true,
        }),
        ..pattern("marked", &[LaneKind::Values], 32)
    },
];

/// A module with [`BAR_SLOTS`] and `widgets`.
fn bars_module(widgets: &'static [Widget]) -> ModuleDescriptor {
    ModuleDescriptor {
        data: &BAR_SLOTS,
        ..module(widgets)
    }
}

/// A bars grid is as large as its spec says, whatever the number of its
/// bars, with a row under the well for its expand mark, and never scrolls.
#[test]
fn a_bars_grid_has_the_size_its_spec_says() {
    static MOST: GridSpec = GridSpec::bars(&[GridLane::new("Levels")], 64, (28, 6));
    static PANEL: [Widget; 1] = [Widget::grid(0, 0, "levels", &BARS)];
    static WIDE: [Widget; 1] = [Widget::grid(0, 0, "most", &MOST)];
    for (widgets, size) in [(&PANEL, (14, 7)), (&WIDE, (28, 7))] {
        let module = bars_module(widgets);
        assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
        assert_eq!(module.widget_size(&widgets[0]), size);
        assert!(!module.grid_scrolls(&widgets[0]));
    }
}

/// The registry refuses each bars grid that makes no sense, and a level
/// function on a grid of another layout.
#[test]
fn the_registry_refuses_each_bad_bars_grid() {
    let lanes = |lanes: Vec<GridLane>| -> &'static [GridLane] { Box::leak(lanes.into_boxed_slice()) };
    let level = GridLane::new("Levels");
    let one = lanes(vec![level]);
    let cases = [
        ("gates", GridSpec::bars(one, 32, (14, 6)), "one value lane"),
        (
            "two",
            GridSpec::bars(lanes(vec![level, level]), 32, (14, 6)),
            "one value lane",
        ),
        ("marked", GridSpec::bars(one, 32, (14, 6)), "no step attributes"),
        ("levels", GridSpec::bars(one, 0, (14, 6)), "1 to 64 bars"),
        ("levels", GridSpec::bars(one, 65, (30, 6)), "1 to 64 bars"),
        ("levels", GridSpec::bars(one, 16, (14, 6)), "every step its slot holds"),
        ("levels", GridSpec::bars(one, 32, (10, 6)), "6 units across"),
        ("levels", GridSpec::bars(one, 32, (14, 4)), "5 grid units of height"),
        (
            "levels",
            GridSpec::bars(lanes(vec![level.playing("step")]), 32, (14, 6)),
            "no playing step",
        ),
        (
            "levels",
            GridSpec::bars(lanes(vec![level.length("long")]), 32, (14, 6)),
            "a lane's length",
        ),
        (
            "levels",
            GridSpec {
                sounding: Some(half),
                ..GridSpec::new(one, 16)
            },
            "only a bars grid",
        ),
    ];
    for (slot, spec, expected) in cases {
        let error = bars_module(panel(vec![Widget::grid(0, 0, slot, kept(spec))]))
            .check_panel()
            .unwrap_err();
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    }
}

/// Two bars grids are the same only when they show the same level function.
#[test]
fn a_grid_is_told_apart_by_its_level_function() {
    assert_eq!(BARS, BARS);
    assert_ne!(BARS, GridSpec { sounding: None, ..BARS });
}

/// A grid with a "+" cell is one step wider, and the registry takes it only
/// on one chord lane whose length is a parameter.
#[test]
fn a_cell_that_adds_a_step_has_its_place_and_its_rules() {
    static PLAIN: GridSpec = GridSpec::new(&[GridLane::new("Chords").length("long")], 8);
    static GATES: GridSpec = GridSpec::new(&[GridLane::new("Steps").length("long")], 8);
    let adding = kept(PLAIN.adding());
    assert_eq!(adding.size().0, PLAIN.size().0 + CELL_UNITS);
    assert_ne!(*adding, PLAIN);
    let refused = [kept(CHORDS.adding()), kept(GATES.adding())];
    for (slot, spec) in ["chords", "steps"].into_iter().zip(refused) {
        let error = chord_module(panel(vec![Widget::grid(0, 0, slot, spec)]))
            .check_panel()
            .unwrap_err();
        assert!(error.contains("a cell that adds a step"), "{error}");
    }
}
