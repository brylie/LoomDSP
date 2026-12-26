//! The voice set's entries in the lists of `tests.rs`.

use crate::voice;
use kudelma_core::{ParamKey, param};
/// The voice set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[param!(voice::SPREAD, "seed")];

/// The voice set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(voice::ASSIGN, "mode"),
    param!(voice::MERGE, "mode"),
    param!(voice::MERGE, "retrigger"),
    param!(voice::SPREAD, "mode"),
];

/// The voice set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &voice::SPREAD_STREAMS,
];
