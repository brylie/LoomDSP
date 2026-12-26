//! Tests for the registry's rules on fixed-width outputs (polyphony.md,
//! rules 3, 4, 5, and 12).

use super::{param, port};
use crate::{Channels, ModuleDescriptor, ModuleRole, Registry, SignalType};

/// A test module with these ports and parameters.
const fn module(
    inputs: &'static [crate::PortSpec],
    outputs: &'static [crate::PortSpec],
    params: &'static [crate::ParamSpec],
) -> ModuleDescriptor {
    ModuleDescriptor {
        id: "test.fixed",
        version: 1,
        name: "Fixed",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs,
        outputs,
        params,
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    }
}

/// The registry's answer for `descriptor`: `None` when it registers, else
/// its reason.
fn refused(descriptor: &'static ModuleDescriptor) -> Option<String> {
    Registry::new()
        .register(descriptor)
        .err()
        .map(|error| error.to_string())
}

/// An output four voices wide, from one pitch.
const FOUR: crate::PortSpec = port("out", SignalType::Pitch).with_channels(Channels::FixedVoices(4));
/// A control input that reads one value.
const ROOT: crate::PortSpec = port("root", SignalType::Pitch).with_channels(Channels::Downmix);

/// A module with a fixed-width output, `Downmix` and `Voices` inputs, and
/// no `voices` parameter registers.
#[test]
fn a_fixed_width_output_with_downmix_inputs_registers() {
    static GOOD: ModuleDescriptor = module(
        &[ROOT, port("gate", SignalType::Gate).with_channels(Channels::Voices)],
        &[
            FOUR,
            port("gate", SignalType::Gate).with_channels(Channels::FixedVoices(16)),
        ],
        &[],
    );
    assert_eq!(refused(&GOOD), None);
}

/// The registry refuses a fixed width on an input, a width outside 1 to 16,
/// a `voices` parameter beside a fixed width, and an input that would make
/// the module run per voice.
#[test]
fn the_registry_refuses_what_a_fixed_width_cannot_mean() {
    static ON_INPUT: ModuleDescriptor = module(
        &[port("in", SignalType::Pitch).with_channels(Channels::FixedVoices(4))],
        &[],
        &[],
    );
    static NONE: ModuleDescriptor = module(
        &[],
        &[port("out", SignalType::Pitch).with_channels(Channels::FixedVoices(0))],
        &[],
    );
    static TOO_MANY: ModuleDescriptor = module(
        &[],
        &[port("out", SignalType::Pitch).with_channels(Channels::FixedVoices(17))],
        &[],
    );
    static WITH_VOICES: ModuleDescriptor = module(
        &[],
        &[FOUR],
        &[param("voices", 1.0, 16.0, 4.0, "").integer().shapes_graph()],
    );
    static PER_CHANNEL: ModuleDescriptor = module(&[port("in", SignalType::Pitch)], &[FOUR], &[]);
    for (descriptor, words) in [
        (&ON_INPUT, "an input cannot be FixedVoices"),
        (&NONE, "a FixedVoices output has 1 to 16 voices"),
        (&TOO_MANY, "a FixedVoices output has 1 to 16 voices"),
        (&WITH_VOICES, "it has no voices parameter"),
        (&PER_CHANNEL, "needs Voices or Downmix inputs"),
    ] {
        let reason = refused(descriptor);
        assert!(
            reason.as_deref().is_some_and(|reason| reason.contains(words)),
            "{}: {reason:?}, not {words:?}",
            descriptor.outputs.first().map_or("no output", |port| port.name),
        );
    }
}

/// A module that is not a DSP module cannot have a fixed-width output, as
/// it cannot have a `Voices` port.
#[test]
fn only_dsp_modules_have_fixed_width_outputs() {
    static UNIT_DELAY: ModuleDescriptor = ModuleDescriptor {
        role: ModuleRole::UnitDelay,
        ..module(&[ROOT], &[FOUR], &[])
    };
    let reason = refused(&UNIT_DELAY);
    assert!(
        reason
            .as_deref()
            .is_some_and(|reason| reason.contains("only DSP modules can own Voices ports")),
        "{reason:?}"
    );
}
