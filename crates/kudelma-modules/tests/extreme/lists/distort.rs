//! The distort set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::input;
use kudelma_modules::distort;

/// The distort set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] =
    &[(input!(distort::drive::DRIVE, "in"), DRIVE_LOW_CUT)];

/// The distort set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[AllInputException {
    module: distort::drive::DRIVE.id,
    inputs: Inputs::Any,
    settings: &[],
    reason: DRIVE_LOW_CUT,
}];
