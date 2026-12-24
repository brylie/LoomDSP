//! The transport set's entries in the lists of `tests.rs`.

use crate::transport;
use kudelma_core::{ParamKey, param};
/// The transport set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(transport::TRANSPORT, "run"),
    param!(transport::TRANSPORT, "beat_unit"),
];

/// The transport set's part of [`super::SWITCHES`].
pub(super) const SWITCHES: &[ParamKey] = &[param!(transport::TRANSPORT, "run")];
