//! The pitch set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::param;
use kudelma_modules::pitch;

/// The pitch set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    // On default inputs it only has to stay finite (`HOLDS_UNTIL_NEXT_TRIGGER`).
    AllInputException {
        module: pitch::QUANTISE.id,
        inputs: Inputs::Busy,
        settings: &[(param!(pitch::QUANTISE, "mode"), 1.0)],
        reason: "In On trigger mode, a huge trigger captures the huge input as a note, and holds it until the next trigger (sample and hold).",
    },
];

/// The pitch set's part of [`super::HOLDS_UNTIL_NEXT_TRIGGER`].
pub(super) const HOLDS_UNTIL_NEXT_TRIGGER: &[(&str, Option<(kudelma_core::ParamKey, f32)>)] =
    &[(pitch::QUANTISE.id, Some((param!(pitch::QUANTISE, "mode"), 1.0)))];
