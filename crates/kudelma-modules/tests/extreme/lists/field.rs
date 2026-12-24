//! The field set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::input;
use kudelma_modules::field;

/// The field set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[(input!(field::VORONOI, "reset"), RESTARTS)];

/// The field set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[AllInputException {
    module: field::VORONOI.id,
    inputs: Inputs::Busy,
    settings: &[],
    reason: RESTARTS,
}];
