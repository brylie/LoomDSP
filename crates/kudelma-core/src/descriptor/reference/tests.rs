//! Tests for a module's reference and the example's finder (help-pages.md,
//! rule 8; #451).

use super::{ExampleError, example_in};

/// The marked block is the example, even with a plain RON block before it.
#[test]
fn an_earlier_plain_ron_block_is_not_the_example() {
    let notes = "Intro.\n\n```ron\nPatch(a: 1)\n```\n\n## Example patch\n\n```ron example\nPatch(b: 2)\n```\n";
    assert_eq!(example_in(notes), Ok(Some("Patch(b: 2)\n")));
}

/// Notes with no RON block have no example, and that is no error.
#[test]
fn notes_with_no_ron_have_no_example() {
    assert_eq!(example_in("Just words.\n\n```text\nnot ron\n```\n"), Ok(None));
    assert_eq!(example_in(""), Ok(None));
}

/// A RON block with no marked example beside it is an example written
/// without its marker.
#[test]
fn an_unmarked_ron_block_alone_is_an_error() {
    assert_eq!(example_in("```ron\nPatch()\n```\n"), Err(ExampleError::Unmarked));
}

/// Two marked blocks, or a fence that never closes, are errors.
#[test]
fn two_examples_or_an_open_fence_are_errors() {
    let two = "```ron example\nPatch()\n```\n\n```ron example\nPatch()\n```\n";
    assert_eq!(example_in(two), Err(ExampleError::Two));
    assert_eq!(example_in("```ron example\nPatch()\n"), Err(ExampleError::Unclosed));
}

/// A line of backticks inside the body with text after it does not close
/// the block; a longer fence needs as many backticks to close; Windows line
/// endings are read.
#[test]
fn only_a_whole_fence_line_closes_the_block() {
    let notes = "````ron example\nPatch()\n// ``` not a close\n```\n````\n";
    assert_eq!(example_in(notes), Ok(Some("Patch()\n// ``` not a close\n```\n")));
    assert_eq!(
        example_in("```ron example\r\nPatch()\r\n```\r\n"),
        Ok(Some("Patch()\r\n"))
    );
}

/// Another word after `ron example`, or `example` alone, is no marker.
#[test]
fn only_the_exact_info_string_marks_the_example() {
    assert_eq!(
        example_in("```ron example extra\nPatch()\n```\n"),
        Err(ExampleError::Unmarked)
    );
    assert_eq!(example_in("```example\nPatch()\n```\n"), Ok(None));
}

/// An input that handles both sides of a pair.
static INPUTS: [crate::PortSpec; 1] = [crate::PortSpec {
    name: "in",
    label: "In",
    signal: crate::SignalType::Audio,
    description: "The sound.",
    default: crate::PortDefault::Value(0.0),
    range: crate::PortRange::Signal,
    channels: crate::Channels::Stereo,
}];

/// A module with that input and one parameter.
static ONE: crate::ModuleDescriptor = crate::ModuleDescriptor {
    id: "test.reference",
    version: 1,
    name: "Reference",
    category: "Test",
    family: crate::Family::Interface,
    description: "",
    inputs: &INPUTS,
    outputs: &[],
    params: &[crate::ParamSpec {
        name: "gain",
        label: "Gain",
        description: "How loud.",
        min: 0.0,
        max: 2.0,
        default: 1.0,
        unit: "",
        options: crate::ParamOptions::DEFAULT,
    }],
    role: crate::ModuleRole::UnitDelay,
    panel: crate::Panel::new(4, 4, &[]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The reference reads every port and parameter from the descriptor, in
/// order, with the same words the pages show.
#[test]
fn the_reference_reads_the_descriptor() {
    let reference = ONE.reference();
    let input = &reference.inputs[0];
    assert_eq!(
        (input.name, input.label.as_str(), input.description),
        ("in", "In", "The sound.")
    );
    assert_eq!(input.signal_text(), "audio, stereo");
    assert_eq!(input.unconnected, INPUTS[0].default.text());
    assert_eq!(input.polarity_text(), "bipolar");
    assert!(reference.outputs.is_empty());
    let gain = &reference.params[0];
    assert_eq!((gain.name, gain.label, gain.description), ("gain", "Gain", "How loud."));
    assert_eq!(gain.range, ONE.range_text_at_defaults(0).unwrap());
    assert_eq!(gain.default, ONE.params[0].default_text());
}
