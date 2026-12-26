//! The note set's entries in the lists of `tests.rs`.

use super::AnyKey;
use crate::note;
use kudelma_core::{ParamKey, output, param};
/// The note set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    // The Chord Sequencer's scale setting, root and spread are in the
    // inspector (p2-modules.md, Chord Sequencer, Panel).
    param!(note::CHORD_SEQUENCER, "scale"),
    param!(note::CHORD_SEQUENCER, "root"),
    param!(note::CHORD_SEQUENCER, "spread"),
    param!(note::VARIATION, "scale"),
    param!(note::REPEAT, "scale"),
];

/// The note set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(note::CHORD_SEQUENCER, "read"),
    // The Chord Sequencer's step reader, shared, so it keeps its key.
    param!(note::ARPEGGIATOR, "read"),
    param!(note::CHORD_SEQUENCER, "mode"),
    // A switch (p2-modules.md, Chord Sequencer, Panel).
    param!(note::CHORD_SEQUENCER, "voice_leading"),
    param!(note::STRUM, "direction"),
    param!(note::STRUM, "mode"),
    param!(note::HOLD, "length_mode"),
    param!(note::HOLD, "note"),
    param!(note::HOLD, "latch"),
    param!(note::HOLD, "mode"),
    param!(note::ARPEGGIATOR, "read"),
    param!(note::ARPEGGIATOR, "pattern"),
    param!(note::ARPEGGIATOR, "mode"),
    param!(note::REPEAT, "pattern"),
    param!(note::REPEAT, "time_mode"),
    param!(note::REPEAT, "note"),
    param!(note::REPEAT, "mode"),
];

/// The note set's part of [`super::TIMES_FROM_0`].
pub(super) const TIMES_FROM_0: &[ParamKey] = &[param!(note::STRUM, "time"), param!(note::VARIATION, "delay")];

/// The note set's part of [`super::KEYS_NOT_FROM_LABELS`].
pub(super) const KEYS_NOT_FROM_LABELS: &[AnyKey] = &[
    // Left as they are by the audit's ruling (ADR-0076, Q9).
    AnyKey::Param(param!(note::CHORD_SEQUENCER, "read")),
    // The Chord Sequencer's step reader, shared, so it keeps its key.
    AnyKey::Param(param!(note::ARPEGGIATOR, "read")),
    // Labelled "Invert", not "Inversion", so it does not share a name with
    // the step's own Inversion list; the key stays, as patch files hold it.
    AnyKey::Param(param!(note::CHORD_SEQUENCER, "inversion")),
    // A sharp note name: the label writes `#`, which a key cannot hold.
    AnyKey::Output(output!(note::NOTE_VALUES, "c_sharp")),
    AnyKey::Output(output!(note::NOTE_VALUES, "d_sharp")),
    AnyKey::Output(output!(note::NOTE_VALUES, "f_sharp")),
    AnyKey::Output(output!(note::NOTE_VALUES, "g_sharp")),
    AnyKey::Output(output!(note::NOTE_VALUES, "a_sharp")),
];

/// The note set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &note::variation::VARIATION_STREAMS,
    &note::strum::STRUM_STREAMS,
    &note::arpeggiator::ARPEGGIATOR_STREAMS,
];
