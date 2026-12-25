//! The env set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::{input, param};
use kudelma_modules::env;

/// The env set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(env::ENVELOPE_FOLLOWER, "in"), FOLLOWER_RELEASE),
    (input!(env::FUNCTION_GENERATOR, "in"), FUNCTION_SLEW),
    (
        input!(env::ENVELOPE, "gate"),
        "A huge gate is a real rising edge, so the envelope really plays.",
    ),
    (
        input!(env::SEGMENT_ENVELOPE, "gate"),
        "A huge gate is a real rising edge, so the curve really plays, over its 1 s length.",
    ),
];

/// The env set's part of [`super::FINITE_ONLY`].
pub(super) const FINITE_ONLY: &[(kudelma_core::InputKey, &str)] = &[(
    input!(env::SLOPE, "in"),
    "A step that overflows is a real slope, held at the largest finite value (ADR-0037). It decays through Smoothing, which takes about 85 time constants from f32::MAX, longer than the recovery window. `env::slope_tests::an_overflowing_slope_comes_back` checks that it does.",
)];

/// The env set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: env::ENVELOPE_FOLLOWER.id,
        inputs: Inputs::Any,
        settings: &[],
        reason: FOLLOWER_RELEASE,
    },
    AllInputException {
        module: env::FUNCTION_GENERATOR.id,
        inputs: Inputs::Default,
        settings: &[(param!(env::FUNCTION_GENERATOR, "after"), 1.0)],
        reason: "In Hold, the huge trigger's rise rightly holds at 1 until the next trigger, which default inputs never send.",
    },
    AllInputException {
        module: env::FUNCTION_GENERATOR.id,
        inputs: Inputs::Default,
        settings: &[(param!(env::FUNCTION_GENERATOR, "loop"), 1.0)],
        reason: "With Loop on, a huge trigger starts a rise at another time than the clean render's loop, so the cycle comes back at another point. Each cycle still runs between the input and 1.",
    },
    AllInputException {
        module: env::FUNCTION_GENERATOR.id,
        inputs: Inputs::Default,
        settings: &[(param!(env::FUNCTION_GENERATOR, "time_mode"), 1.0)],
        reason: "In Notes the fall takes a 1/4 note, 0.5 s at 120 BPM, longer than the settling time, after the huge trigger's rise.",
    },
    AllInputException {
        module: env::SEGMENT_ENVELOPE.id,
        inputs: Inputs::Any,
        settings: &[],
        reason: "Its one input is the gate: a huge gate is a real rising edge, so the curve really plays, over its 1 s length.",
    },
    AllInputException {
        module: env::ENVELOPE.id,
        inputs: Inputs::Default,
        settings: &[(param!(env::ENVELOPE, "mode"), 0.0)],
        reason: "In ADSR mode, a huge gate is a real rising edge, so the envelope really plays. On busy inputs it recovers at the default curve, 0.5.",
    },
    AllInputException {
        module: env::ENVELOPE.id,
        inputs: Inputs::Busy,
        settings: &[(param!(env::ENVELOPE, "loop"), 1.0)],
        reason: "With Loop on, a huge gate is a real rising edge, and the loop keeps the envelope cycling from it, so on busy inputs it stays a little out of step with the clean render.",
    },
    AllInputException {
        module: env::ENVELOPE.id,
        inputs: Inputs::Default,
        settings: &[(param!(env::ENVELOPE, "mode"), 2.0)],
        reason: "In AR mode, as in ADSR, a huge gate is a real rising edge, so the envelope really plays; a busy gate releases it again.",
    },
];
