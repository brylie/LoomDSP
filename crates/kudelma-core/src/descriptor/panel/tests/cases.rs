//! The registry's checks of rule squares and of the rows face beside them
//! (panel-widgets.md, Rule squares; module-faces.md, The rows form).

use super::*;
use crate::{FaceDraw, FaceKind, FaceSpec, MAX_READOUT, RowsDraw, RowsState};

/// A rule, a step count, a number that is not whole, and a count past the
/// longest row.
static PARAMS: [ParamSpec; 4] = [
    param("rule", 0.0, 255.0, 30.0, "").integer(),
    param("steps", 1.0, 32.0, 16.0, "").integer(),
    param("loose", 0.0, 255.0, 30.0, ""),
    param("long", 1.0, 64.0, 16.0, "").integer(),
];

/// The step a rows face reads.
static STEP: [DisplaySpec; 1] = [DisplaySpec {
    name: "step",
    label: "Step",
    description: "The step now, from 1.",
    kind: DisplayKind::Level,
    range: DisplayRange {
        min: 0.0,
        max: 32.0,
        unit: "",
        format: crate::DisplayFormat::Number { decimals: 0 },
    },
    text: None,
}];

/// Checks a module with `widgets` on a 16 by 16 panel.
fn check(widgets: Vec<Widget>) -> Result<(), String> {
    ModuleDescriptor {
        params: &PARAMS,
        displays: &STEP,
        panel: Panel::new(16, 16, Box::leak(widgets.into_boxed_slice())),
        ..NAMED
    }
    .check_panel()
}

/// Squares with a number for the same rule pass, and are no control of
/// their own: the number is where a name finds the rule.
#[test]
fn rule_squares_stand_beside_a_number_for_the_same_rule() {
    let squares = Widget::cases(0, 0, "rule");
    assert_eq!(check(vec![squares, Widget::number(0, 4, "rule")]), Ok(()));
    assert_eq!(squares.kind.size(), (16, 3));
    assert!(!squares.binds("rule"));
}

/// Squares are refused with no number for their rule, with a number for
/// another parameter only, and on a parameter that is not a whole number
/// from 0 to 255.
#[test]
fn the_registry_refuses_rule_squares_that_do_not_fit() {
    let alone = check(vec![Widget::cases(0, 0, "rule")]).unwrap_err();
    assert!(alone.contains("a number for the same parameter"), "{alone}");
    let other = check(vec![Widget::cases(0, 0, "rule"), Widget::number(0, 4, "steps")]).unwrap_err();
    assert!(other.contains("a number for the same parameter"), "{other}");
    for bind in ["steps", "loose"] {
        let error = check(vec![Widget::cases(0, 0, bind), Widget::number(0, 4, bind)]).unwrap_err();
        assert!(error.contains("from 0 to 255"), "{bind}: {error}");
    }
}

/// Rows for the registry tests: none.
fn no_rows(_: &[u32]) -> RowsState {
    RowsState::default()
}

/// A rows face of `words` that counts by `steps` and reads `reads`.
fn rows_face(words: usize, steps: &'static str, reads: &'static [&'static str]) -> Result<(), String> {
    let face: &'static FaceSpec = Box::leak(Box::new(FaceSpec {
        kind: FaceKind::Rows,
        handles: &[],
        reads,
        mode: None,
        draws: FaceDraw::Rows(RowsDraw {
            words,
            rows: no_rows,
            step: "step",
            steps,
            band: 3,
        }),
    }));
    // The squares stand in the band, and the number under the face.
    check(vec![
        Widget::cases(0, 0, "rule"),
        Widget::face(0, 0, 16, 13, face),
        Widget::number(0, 13, "rule"),
    ])
}

/// A rows face passes when it reads its step and counts by a whole number
/// no longer than a row; each thing it lacks is refused.
#[test]
fn a_rows_face_reads_its_step_and_counts_by_a_whole_number() {
    assert_eq!(rows_face(13, "steps", &["step"]), Ok(()));
    for words in [0, MAX_READOUT + 1] {
        let error = rows_face(words, "steps", &["step"]).unwrap_err();
        assert!(error.contains("words"), "{words}: {error}");
    }
    let blind = rows_face(13, "steps", &[]).unwrap_err();
    assert!(blind.contains("so it must read it"), "{blind}");
    for steps in ["loose", "long", "nothing"] {
        let error = rows_face(13, steps, &["step"]).unwrap_err();
        assert!(error.contains("no whole-number parameter"), "{steps}: {error}");
    }
}
