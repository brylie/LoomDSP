//! The midi set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::midi;
/// The midi set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] = &[
    (
        output!(midi::NOTE_IN, "pressure"),
        "no key pressure in the test message",
    ),
    (
        output!(midi::NOTE_IN, "timbre"),
        "no timbre message in the test message",
    ),
];

/// The midi set's part of [`super::STEADY`].
pub(super) const STEADY: &[(OutputKey, &str)] = &[
    (output!(midi::CONTROLLER_IN, "out"), "one control change, held"),
    (output!(midi::KEY_STATE, "any"), "one note, held"),
    (output!(midi::KEY_STATE, "count"), "one note, held"),
    (output!(midi::KEY_STATE, "held"), "one note, held"),
    (output!(midi::NOTE_IN, "gate"), "one note, held"),
    (output!(midi::NOTE_IN, "pitch"), "one note, held"),
    (output!(midi::NOTE_IN, "velocity"), "one note, held"),
];
