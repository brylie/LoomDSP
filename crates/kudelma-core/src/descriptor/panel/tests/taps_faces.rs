//! The registry's checks of a taps face: what it takes, and each bad taps
//! face it refuses (module-faces.md, The taps face).

use super::*;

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
        follows_tempo: false,
        beats: false,
        signed: false,
        choice_place: Some(by_index),
        band: 0,
        edge: None,
        direct: None,
        sweep: None,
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
                follows_tempo: false,
                beats: false,
                signed: false,
                choice_place: Some(by_index),
                band: 0,
                edge: None,
                direct: None,
                sweep: None,
            },
            ..TAPS
        }));
        refused(face, &TIME_NOW, "two positive ends");
    }
    // Beat ticks on a face that does not follow the tempo.
    static STILL_TICKS: FaceSpec = FaceSpec {
        draws: FaceDraw::Taps {
            time: one_second,
            stems: no_stems,
            line: no_words,
            axis: [0.001, 10.0],
            follows_tempo: false,
            beats: true,
            signed: false,
            choice_place: Some(by_index),
            band: 0,
            edge: None,
            direct: None,
            sweep: None,
        },
        ..TAPS
    };
    refused(&STILL_TICKS, &TIME_NOW, "does not follow the tempo");
    // No `time_now` read.
    static NO_READ: FaceSpec = FaceSpec { reads: &[], ..TAPS };
    refused(&NO_READ, &TIME_NOW, "reads `time_now`");
    // A level handle with a second axis.
    static LEVEL_ACROSS: FaceSpec = FaceSpec {
        handles: &[Handle {
            along: "feedback",
            across: Some("time"),
            instead: None,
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
    refused(
        &PERCENT,
        &TIME_NOW,
        "a time in seconds, a placed choice, a sweep's depth, or a level",
    );
    // A choice handle with nothing to place it.
    static UNPLACED: FaceSpec = FaceSpec {
        draws: FaceDraw::Taps {
            time: one_second,
            stems: no_stems,
            line: no_words,
            axis: [0.001, 10.0],
            follows_tempo: false,
            beats: false,
            signed: false,
            choice_place: None,
            band: 0,
            edge: None,
            direct: None,
            sweep: None,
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
}

/// The registry refuses a taps panel whose choice handle has any twin but its
/// select, and a choice as a level handle (module-faces.md, The registry
/// checks it).
#[test]
fn the_registry_refuses_a_taps_choice_without_its_select() {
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
