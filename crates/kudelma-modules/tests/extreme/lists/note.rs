//! The note set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::input;
use kudelma_modules::note;

/// The note set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(note::ARPEGGIATOR, "gate"), NOTE_HOLDS),
    (input!(note::ARPEGGIATOR, "pitch"), NOTE_HOLDS),
    (input!(note::ARPEGGIATOR, "velocity"), NOTE_HOLDS),
    (input!(note::HOLD, "gate"), NOTE_HOLDS),
    (input!(note::REPEAT, "gate"), NOTE_HOLDS),
    (input!(note::STRUM, "gate"), NOTE_HOLDS),
    // Its Velocity is above 0 by default, so each note has a level of its own.
    (input!(note::VARIATION, "gate"), NOTE_HOLDS),
];

/// The note set's part of [`super::NOTE_SOURCES_HOLD`].
pub(super) const NOTE_SOURCES_HOLD: &[(&str, Option<bool>)] = &[
    (note::ARPEGGIATOR.id, Some(false)),
    (note::HOLD.id, None),
    (note::REPEAT.id, None),
    (note::STRUM.id, None),
];

/// The note set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[AllInputException {
    module: note::VARIATION.id,
    inputs: Inputs::Default,
    settings: &[],
    reason: "A huge gate is a real rising edge, so a note really plays, softened by its own draw since Velocity is above 0 by default, and its velocity stays until the next note.",
}];

/// The note set's part of [`super::FINITE_INPUTS`].
pub(super) const FINITE_INPUTS: &[(InputKey, &str)] = &[
    (input!(note::REPEAT, "pitch"), REPEAT_COPIES),
    (input!(note::REPEAT, "pressure"), REPEAT_COPIES),
    (input!(note::REPEAT, "timbre"), REPEAT_COPIES),
    (input!(note::REPEAT, "velocity"), REPEAT_COPIES),
];
