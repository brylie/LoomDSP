//! The dynamics set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::{input, param};
use kudelma_modules::dynamics;

/// The dynamics set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (
        input!(dynamics::DYNAMICS, "in"),
        "A huge input is a real peak, read at the detector's +24 dB ceiling. Its release from there takes longer than the settling time.",
    ),
    (
        input!(dynamics::DYNAMICS, "sidechain"),
        "A huge key is a real peak, read at the detector's +24 dB ceiling. Its release from there takes longer than the settling time.",
    ),
];

/// The dynamics set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: dynamics::DYNAMICS.id,
        inputs: Inputs::Default,
        settings: &[],
        reason: DYNAMICS_RELEASE,
    },
    // Expand, Gate, and Duck recover in time on busy inputs.
    AllInputException {
        module: dynamics::DYNAMICS.id,
        inputs: Inputs::Busy,
        settings: &[(param!(dynamics::DYNAMICS, "mode"), 0.0)],
        reason: DYNAMICS_RELEASE,
    },
    AllInputException {
        module: dynamics::DYNAMICS.id,
        inputs: Inputs::Busy,
        settings: &[(param!(dynamics::DYNAMICS, "mode"), 1.0)],
        reason: DYNAMICS_RELEASE,
    },
];
