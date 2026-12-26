//! Tests for the labels an input has for each choice of a mode
//! (port-and-parameter-text.md, A label that follows a mode).

use super::{param, port};
use crate::{InputLabels, ModuleDescriptor, ModuleRole, Registry};

/// The inputs of the test module: `a` is Set at the default mode.
const INPUTS: &[crate::PortSpec] = &[
    crate::PortSpec {
        label: "Set",
        ..port("a", crate::SignalType::Gate)
    },
    crate::PortSpec {
        label: "Plain",
        ..port("b", crate::SignalType::Gate)
    },
];

/// A mode with three choices.
const MODE: crate::ParamSpec = param("mode", 0.0, 2.0, 0.0, "")
    .integer()
    .choices(&["Set/Reset", "Toggle", "Data"]);

/// A descriptor with [`INPUTS`] and these parameters.
macro_rules! with {
    ($params:expr) => {{
        static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
            id: "test.input-labels",
            version: 1,
            name: "Input labels",
            category: "Test",
            family: crate::Family::Interface,
            description: "",
            inputs: INPUTS,
            outputs: &[],
            params: $params,
            role: ModuleRole::Dsp(|_| unreachable!("never created")),
            panel: crate::Panel::EMPTY,
            displays: &[],
            data: &[],
            roles: &[],
        };
        &DESCRIPTOR
    }};
}

/// An input's label follows the stored choice, and an input that no mode
/// names keeps its own. The help reference lists every label once.
#[test]
fn an_input_label_follows_the_choice() {
    let descriptor = with!(&[MODE.input_labels(&[InputLabels {
        input: "a",
        labels: &["Set", "Toggle", "Toggle"],
    }])]);
    assert_eq!(Registry::new().register(descriptor).map_err(|e| e.to_string()), Ok(()));
    for (values, label) in [
        (&[][..], "Set"),
        (&[0.0], "Set"),
        (&[1.0], "Toggle"),
        (&[2.0], "Toggle"),
        (&[9.0], "Toggle"),
    ] {
        assert_eq!(descriptor.input_label(0, values), label, "{values:?}");
        assert_eq!(descriptor.input_label(1, values), "Plain", "{values:?}");
    }
    assert_eq!(descriptor.input_label(2, &[]), "", "no such input");
    let labels: Vec<String> = descriptor.reference().inputs.into_iter().map(|p| p.label).collect();
    assert_eq!(labels, ["Set or Toggle", "Plain"]);
}

/// The registry refuses labels that would show a wrong or an empty word.
#[test]
fn wrong_input_labels_are_refused() {
    const fn on(input: &'static str, labels: &'static [&'static str]) -> InputLabels {
        InputLabels { input, labels }
    }
    const GOOD: InputLabels = on("a", &["Set", "Toggle", "Data"]);
    let refused = [
        (
            with!(&[MODE.input_labels(&[on("nope", &["Set", "Toggle", "Data"])])]),
            "no such input",
        ),
        (
            with!(&[param("plain", 0.0, 1.0, 0.0, "").input_labels(&[on("a", &["Set"])])]),
            "needs a parameter with choice names",
        ),
        (
            with!(&[MODE.input_labels(&[on("a", &["Set", "Toggle"])])]),
            "needs one label for each choice name",
        ),
        (
            with!(&[MODE.input_labels(&[on("a", &["Set", " ", "Data"])])]),
            "a label is empty",
        ),
        (
            with!(&[MODE.input_labels(&[on("a", &["Start", "Toggle", "Data"])])]),
            "the default choice's label is not the input's own",
        ),
        (
            with!(&[MODE.input_labels(&[GOOD, GOOD])]),
            "the input has its labels already",
        ),
    ];
    for (descriptor, reason) in refused {
        let error = Registry::new().register(descriptor).unwrap_err().to_string();
        assert!(error.contains(reason), "{error} should say {reason}");
    }
}
