//! Registry checks for a toggle a cable drives (panel-widgets.md, A toggle a
//! cable drives).

use crate::descriptor::fixtures::*;
use crate::descriptor::*;

/// The state now, as a level.
static SHOWN: [DisplaySpec; 1] = [shown(DisplayKind::Level)];

/// The state now, as a trigger, which is latched and never shows a fall.
static LATCHED: [DisplaySpec; 1] = [shown(DisplayKind::Trigger)];

/// The display value `shown`, of `kind`.
const fn shown(kind: DisplayKind) -> DisplaySpec {
    DisplaySpec {
        name: "shown",
        label: "Shown",
        description: "The state now.",
        kind,
        range: DisplayRange {
            min: 0.0,
            max: 1.0,
            unit: "",
            format: crate::DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    }
}

/// The checks of a module whose one widget is `widget`, with `displays`.
fn check(widget: &'static [Widget], displays: &'static [DisplaySpec]) -> Result<(), String> {
    static SWITCH: [ParamSpec; 1] = [param("switch", 0.0, 1.0, 0.0, "").integer()];
    ModuleDescriptor {
        params: &SWITCH,
        displays,
        panel: Panel::new(3, 3, widget),
        ..NAMED
    }
    .check_panel()
}

/// A toggle driven by an input that shows a level passes.
#[test]
fn a_toggle_driven_by_an_input_passes() {
    static TOGGLE: [Widget; 1] = [Widget::toggle(0, 0, "switch").driven_by("in", "shown")];
    assert_eq!(check(&TOGGLE, &SHOWN), Ok(()));
}

/// Another kind of widget, an unknown input, an unknown display value, and
/// one that is not a level are each refused.
#[test]
fn a_wrong_driven_toggle_is_refused() {
    static KNOB: [Widget; 1] = [Widget::knob(0, 0, "switch").driven_by("in", "shown")];
    static NO_INPUT: [Widget; 1] = [Widget::toggle(0, 0, "switch").driven_by("none", "shown")];
    static NO_DISPLAY: [Widget; 1] = [Widget::toggle(0, 0, "switch").driven_by("in", "none")];
    static TOGGLE: [Widget; 1] = [Widget::toggle(0, 0, "switch").driven_by("in", "shown")];
    for (widget, displays, says) in [
        (&KNOB, &SHOWN, "only a toggle"),
        (&NO_INPUT, &SHOWN, "no such input"),
        (&NO_DISPLAY, &SHOWN, "not a level"),
        (&TOGGLE, &LATCHED, "not a level"),
    ] {
        let error = check(widget, displays).unwrap_err();
        assert!(error.contains(says), "{error}");
    }
}
