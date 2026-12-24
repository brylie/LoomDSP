//! The phys set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::input;
use kudelma_modules::phys;

/// The phys set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(phys::BROWNIAN, "reset"), RESTARTS),
    (input!(phys::BOUNCE, "drop"), BOUNCE_DROPS),
    (input!(phys::PENDULUM, "release"), PENDULUM_RELEASES),
];

/// The phys set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: phys::BROWNIAN.id,
        inputs: Inputs::Any,
        settings: &[],
        reason: RESTARTS,
    },
    AllInputException {
        module: phys::BOUNCE.id,
        inputs: Inputs::Any,
        settings: &[],
        reason: BOUNCE_DROPS,
    },
    AllInputException {
        module: phys::PENDULUM.id,
        inputs: Inputs::Any,
        settings: &[],
        reason: PENDULUM_RELEASES,
    },
];
