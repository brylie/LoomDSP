//! The note set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::note;

/// The note set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] = &[
    (
        output!(note::NOTE_VALUES, "a"),
        "the driven pitch never lands on this note name",
    ),
    (
        output!(note::NOTE_VALUES, "b"),
        "the driven pitch never lands on this note name",
    ),
    (
        output!(note::NOTE_VALUES, "c_sharp"),
        "the driven pitch never lands on this note name",
    ),
    (
        output!(note::NOTE_VALUES, "d"),
        "the driven pitch never lands on this note name",
    ),
    (
        output!(note::NOTE_VALUES, "e"),
        "the driven pitch never lands on this note name",
    ),
    (
        output!(note::NOTE_VALUES, "f"),
        "the driven pitch never lands on this note name",
    ),
    (
        output!(note::NOTE_VALUES, "g"),
        "the driven pitch never lands on this note name",
    ),
    (
        output!(note::CHORD_SEQUENCER, "pressure"),
        "the Chord Sequencer sends no key pressure",
    ),
    (
        output!(note::CHORD_SEQUENCER, "timbre"),
        "the Chord Sequencer sends no timbre",
    ),
    (
        output!(note::ARPEGGIATOR, "pressure"),
        "the Arpeggiator sends no key pressure",
    ),
    (output!(note::ARPEGGIATOR, "timbre"), "the Arpeggiator sends no timbre"),
];

/// The note set's part of [`super::STEADY`].
pub(super) const STEADY: &[(OutputKey, &str)] = &[(
    output!(note::CHORD_SEQUENCER, "velocity"),
    "its velocity input keeps its default of 1",
)];
