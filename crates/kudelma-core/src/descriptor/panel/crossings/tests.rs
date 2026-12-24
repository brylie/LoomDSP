//! Registry checks for the crossing grid (panel-widgets.md, Crossing grid).

use crate::descriptor::fixtures::*;
use crate::descriptor::*;

/// A level on the decibel mapping, as the Matrix's.
const fn level(name: &'static str) -> ParamSpec {
    param(name, 0.0, 2.0, 1.0, "").decibels()
}

/// A mute of Off and On.
const fn mute(name: &'static str) -> ParamSpec {
    param(name, 0.0, 1.0, 0.0, "").integer().choices(&["Off", "On"])
}

/// Two levels, two mutes, and a free number that is not in decibels.
static PARAMS: [ParamSpec; 5] = [level("a"), level("b"), mute("mute_a"), mute("mute_b"), GAIN];

/// One row, the fixture's `in`, by its two outputs.
const fn spec(cells: &'static [Crossing]) -> CrossingSpec {
    CrossingSpec {
        key: "crossings",
        rows: &["in"],
        columns: &["low", "high"],
        cells,
        width: 6,
        height: 4,
        turns: None,
    }
}

/// Checks a module whose panel holds a crossing grid of `spec`.
fn check(spec: &'static CrossingSpec) -> Result<(), String> {
    let widgets: &'static [Widget] = Box::leak(Box::new([Widget::crossings(0, 0, spec)]));
    ModuleDescriptor {
        params: &PARAMS,
        panel: Panel::new(6, 4, widgets),
        ..NAMED
    }
    .check_panel()
}

/// A grid whose every crossing has a decibel level and an Off and On mute
/// passes, and binds every level and mute.
#[test]
fn a_crossing_grid_of_levels_and_mutes_passes() {
    static GOOD: CrossingSpec = spec(&[
        Crossing {
            level: "a",
            mute: "mute_a",
        },
        Crossing {
            level: "b",
            mute: "mute_b",
        },
    ]);
    assert_eq!(check(&GOOD), Ok(()));
    let widget = Widget::crossings(0, 0, &GOOD);
    assert!(widget.is_control());
    assert_eq!(widget.params().collect::<Vec<_>>(), ["a", "mute_a", "b", "mute_b"]);
    assert!(widget.binds("mute_b") && !widget.binds("gain"));
    assert_eq!(
        GOOD.cell(0, 1),
        Some(&Crossing {
            level: "b",
            mute: "mute_b"
        })
    );
    assert_eq!(GOOD.cell(0, 2), None);
    assert_eq!(GOOD.cell(1, 0), None, "past the last row");
    assert_eq!(GOOD.cell(usize::MAX, 0), None, "a row far past the end");
}

/// The registry refuses a cell missing its level or its mute, a level off
/// the decibel mapping, a mute that is not Off and On, a parameter bound
/// twice, and a grid with a crossing too few.
#[test]
fn the_registry_refuses_each_bad_crossing_grid() {
    static NO_LEVEL: CrossingSpec = spec(&[
        Crossing {
            level: "nothing",
            mute: "mute_a",
        },
        Crossing {
            level: "b",
            mute: "mute_b",
        },
    ]);
    static NO_MUTE: CrossingSpec = spec(&[
        Crossing {
            level: "a",
            mute: "nothing",
        },
        Crossing {
            level: "b",
            mute: "mute_b",
        },
    ]);
    static LINEAR: CrossingSpec = spec(&[
        Crossing {
            level: "gain",
            mute: "mute_a",
        },
        Crossing {
            level: "b",
            mute: "mute_b",
        },
    ]);
    static NOT_A_MUTE: CrossingSpec = spec(&[
        Crossing { level: "a", mute: "b" },
        Crossing {
            level: "b",
            mute: "mute_b",
        },
    ]);
    static TWICE: CrossingSpec = spec(&[
        Crossing {
            level: "a",
            mute: "mute_a",
        },
        Crossing {
            level: "a",
            mute: "mute_b",
        },
    ]);
    static SHORT: CrossingSpec = spec(&[Crossing {
        level: "a",
        mute: "mute_a",
    }]);
    for (spec, words) in [
        (&NO_LEVEL, "no such parameter"),
        (&NO_MUTE, "mute names no parameter"),
        (&LINEAR, "decibel mapping"),
        (&NOT_A_MUTE, "Off and On"),
        (&TWICE, "twice"),
        (&SHORT, "one crossing for each"),
    ] {
        let error = check(spec).unwrap_err();
        assert!(error.contains(words), "{error}");
    }
}

/// Rows name inputs and columns name outputs.
#[test]
fn rows_are_inputs_and_columns_are_outputs() {
    static CELLS: [Crossing; 2] = [
        Crossing {
            level: "a",
            mute: "mute_a",
        },
        Crossing {
            level: "b",
            mute: "mute_b",
        },
    ];
    static ROW_OUTPUT: CrossingSpec = CrossingSpec {
        rows: &["low"],
        ..spec(&CELLS)
    };
    static COLUMN_INPUT: CrossingSpec = CrossingSpec {
        columns: &["in", "cutoff"],
        ..spec(&CELLS)
    };
    assert!(check(&ROW_OUTPUT).unwrap_err().contains("names an input"));
    assert!(check(&COLUMN_INPUT).unwrap_err().contains("names an output"));
}

/// A grid's turns must name display values the module has.
#[test]
fn the_registry_refuses_turns_that_name_no_display() {
    static CELLS: [Crossing; 2] = [
        Crossing {
            level: "a",
            mute: "mute_a",
        },
        Crossing {
            level: "b",
            mute: "mute_b",
        },
    ];
    static TURNED: CrossingSpec = CrossingSpec {
        turns: Some(Turns {
            rotation: "rotation",
            fading: "fading",
            mix: "mix",
        }),
        ..spec(&CELLS)
    };
    assert!(check(&TURNED).unwrap_err().contains("turns name a display"));
}

/// A grid needs a key, and no two grids of one panel share one.
#[test]
fn the_registry_refuses_a_grid_with_no_key() {
    static CELLS: [Crossing; 2] = [
        Crossing {
            level: "a",
            mute: "mute_a",
        },
        Crossing {
            level: "b",
            mute: "mute_b",
        },
    ];
    static NO_KEY: CrossingSpec = CrossingSpec {
        key: "",
        ..spec(&CELLS)
    };
    assert!(check(&NO_KEY).unwrap_err().contains("needs a key"));
}
