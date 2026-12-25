//! The midi set's entries in the lists of `tests.rs`.

use crate::midi;
use kudelma_core::{ParamKey, param};
/// The midi set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    param!(midi::NOTE_IN, "channel"),
    param!(midi::NOTE_IN, "bend_range"),
    param!(midi::NOTE_IN, "sustain"),
];

/// The midi set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[param!(midi::NOTE_IN, "mode"), param!(midi::CONTROLLER_IN, "source")];

/// The midi set's part of [`super::TIMES_FROM_0`].
pub(super) const TIMES_FROM_0: &[ParamKey] = &[param!(midi::CONTROLLER_IN, "smoothing")];
