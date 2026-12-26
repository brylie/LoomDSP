//! The clock set's entries in the lists of `tests.rs`.

use super::AnyKey;
use crate::clock;
use kudelma_core::{ParamKey, display, param};
/// The clock set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[param!(clock::QUANTISE, "note"), param!(clock::QUANTISE, "source")];

/// The clock set's part of [`super::TIMES_FROM_0`].
pub(super) const TIMES_FROM_0: &[ParamKey] = &[param!(clock::START_RESET, "delay")];

/// The clock set's part of [`super::KEYS_NOT_FROM_LABELS`].
pub(super) const KEYS_NOT_FROM_LABELS: &[AnyKey] = &[
    // Lights named for their event, captioned with the event's verb.
    AnyKey::Display(display!(clock::START_RESET, "started")),
    AnyKey::Display(display!(clock::START_RESET, "stopped")),
];
