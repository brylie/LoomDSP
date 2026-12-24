//! The eq set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::param;
use kudelma_modules::eq;

/// The eq set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[AllInputException {
    module: eq::EQ.id,
    inputs: Inputs::Any,
    settings: &[(param!(eq::EQ, "low_slope"), 2.0)],
    reason: "A 300 dB peak rings down through the 24 dB low cut. At the 40 Hz default its slowest pole falls 96 per second, too slow for the settling time.",
}];
