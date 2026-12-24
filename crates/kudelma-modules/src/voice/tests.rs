//! Unit tests for the voice modules: value conversions, shared parameter
//! specs, and the assigner's port builders.

use super::Assign;
use kudelma_core::{input, param};

/// `unison` becomes a voice count from 1 to 4 for any value, including the
/// non-finite ones a direct `set_param` can send. The harness clamps a
/// parameter before `set_param`, so only a direct call reaches this.
#[test]
fn unison_becomes_a_count_from_one_to_four() {
    assert_eq!(Assign::unison_from(f32::NAN), 1);
    assert_eq!(Assign::unison_from(f32::NEG_INFINITY), 1);
    assert_eq!(Assign::unison_from(f32::INFINITY), 4);
    assert_eq!(Assign::unison_from(2.6), 3);
    assert_eq!(Assign::unison_from(0.0), 1);
}

/// `mode` becomes a stored choice from 0 to 3, and NaN gives the default,
/// Legato.
#[test]
fn mode_becomes_a_choice_with_nan_at_the_default() {
    assert_eq!(Assign::mode_from(f32::NAN), 2);
    assert_eq!(Assign::mode_from(f32::NEG_INFINITY), 0);
    assert_eq!(Assign::mode_from(f32::INFINITY), 3);
    assert_eq!(Assign::mode_from(1.4), 1);
}

/// Note input and Voice assigner build `voices` and `mode` from one shared
/// definition, so the two note sources cannot drift. Called here at run
/// time, the shared builders are also measured by coverage: in a `static`
/// they only run at compile time.
#[test]
fn note_input_and_voice_assigner_share_voices_and_mode() {
    use crate::midi::NOTE_IN;
    for (spec, note, assign) in [
        (
            super::voices_param(1.0),
            param!(NOTE_IN, "voices"),
            param!(super::ASSIGN, "voices"),
        ),
        (
            super::mode_param(super::LEGATO),
            param!(NOTE_IN, "mode"),
            param!(super::ASSIGN, "mode"),
        ),
    ] {
        let (name, note, assign) = (spec.name, *note.spec(), *assign.spec());
        for other in [note, assign] {
            assert_eq!(other.name, spec.name);
            assert_eq!(
                (other.min, other.max, other.default),
                (spec.min, spec.max, spec.default)
            );
            assert_eq!(other.options.choices, spec.options.choices, "{name}");
            assert_eq!(other.options.shapes_graph, spec.options.shapes_graph, "{name}");
            assert_eq!(
                other.options.count_choices.is_some(),
                spec.options.count_choices.is_some(),
                "{name}"
            );
        }
    }
}

/// Every Voice assigner port is a bundle, the port builder makes one, and
/// each note input's declared default is the value its notes start from.
#[test]
fn voice_assigners_ports_are_bundles_with_their_defaults() {
    use kudelma_core::{Channels, PortDefault};
    let assign = &super::ASSIGN;
    for port in assign.inputs.iter().chain(assign.outputs) {
        assert_eq!(port.channels, Channels::Voices, "{}", port.name);
    }
    let built = super::assign_port(
        "pitch",
        "Pitch",
        "A test port.",
        kudelma_core::SignalType::Pitch,
        0.25,
        kudelma_core::PortRange::Signal,
    );
    assert_eq!(built.channels, Channels::Voices);
    assert!(matches!(built.default, PortDefault::Value(v) if v == 0.25));
    for (key, value) in [
        (input!(super::ASSIGN, "pitch"), Assign::DEFAULTS.pitch),
        (input!(super::ASSIGN, "velocity"), Assign::DEFAULTS.velocity),
        (input!(super::ASSIGN, "pressure"), Assign::DEFAULTS.pressure),
        (input!(super::ASSIGN, "timbre"), Assign::DEFAULTS.timbre),
    ] {
        let (index, name) = (key.index(), key.name());
        let PortDefault::Value(declared) = assign.inputs[index].default else {
            panic!("{name} has a fixed-value default");
        };
        assert_eq!(value, declared, "{name}");
        assert_eq!(Assign::port_default(index), declared, "{name}");
    }
}
