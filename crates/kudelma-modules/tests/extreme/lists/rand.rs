//! The rand set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::{input, param};
use kudelma_modules::rand;

/// The rand set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (
        input!(rand::RANDOM, "trigger"),
        "A huge trigger is a real rising edge, so it takes a value from the stream early.",
    ),
    (input!(rand::FRACTAL_NOISE, "reset"), RESTARTS),
    (
        input!(rand::SAMPLE_HOLD, "in"),
        "A trigger during the huge value captures it, and holds it until the next trigger.",
    ),
    (
        input!(rand::SAMPLE_HOLD, "trigger"),
        "A huge trigger is a real rising edge, so it takes a value at another moment.",
    ),
];

/// The rand set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: rand::CHANCE.id,
        inputs: Inputs::Default,
        settings: &[(param!(rand::CHANCE, "latch"), 1.0)],
        reason: "With Latch on, a huge trigger is a real rising edge, so it makes a choice, and the lane holds that choice until its next edge.",
    },
    AllInputException {
        module: rand::RANDOM.id,
        inputs: Inputs::Default,
        settings: &[],
        reason: "A huge trigger is a real rising edge, so it takes a value from the stream early. Busy inputs recover only because the trigger and the reset get the same wave.",
    },
    // On default inputs it only has to stay finite (`HOLDS_UNTIL_NEXT_TRIGGER`).
    AllInputException {
        module: rand::SAMPLE_HOLD.id,
        inputs: Inputs::Busy,
        settings: &[(param!(rand::SAMPLE_HOLD, "mode"), 0.0)],
        reason: "In Sample mode, a huge trigger captures the huge input, and holds it until the next trigger.",
    },
    AllInputException {
        module: rand::FRACTAL_NOISE.id,
        inputs: Inputs::Any,
        settings: &[],
        reason: RESTARTS,
    },
];

/// The rand set's part of [`super::HOLDS_UNTIL_NEXT_TRIGGER`].
pub(super) const HOLDS_UNTIL_NEXT_TRIGGER: &[(&str, Option<(kudelma_core::ParamKey, f32)>)] =
    &[(rand::SAMPLE_HOLD.id, None)];
