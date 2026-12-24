//! The filter set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::{input, param};
use kudelma_modules::filter;

/// The filter set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(filter::comb::COMB, "in"), COMB_RINGS),
    (input!(filter::hilbert::HILBERT, "in"), HILBERT_RINGS),
];

/// The filter set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: filter::comb::COMB.id,
        inputs: Inputs::Default,
        settings: &[(param!(filter::comb::COMB, "form"), 0.0)],
        reason: COMB_RINGS,
    },
    AllInputException {
        module: filter::hilbert::HILBERT.id,
        inputs: Inputs::Any,
        settings: &[],
        reason: HILBERT_RINGS,
    },
    AllInputException {
        module: filter::low_pass_gate::LOW_PASS_GATE.id,
        inputs: Inputs::Any,
        settings: &[(param!(filter::low_pass_gate::LOW_PASS_GATE, "mode"), 1.0)],
        reason: "In Filter only the level stays at 1. A huge positive Open opens the filter; when every input flips to a huge negative value, and then back to the default Open 0, the filter closes to 20 Hz, where the 300 dB peak in its state rings down as about e^(-126 t), too slow for the settling time. In Both and Amplifier only the closed amplifier silences that tail.",
    },
];
