//! The osc set's entries in the lists of `tests.rs`.

use crate::osc;
use kudelma_core::{ParamKey, param};
/// The osc set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[param!(osc::NOISE, "seed"), param!(osc::ADDITIVE, "seed")];

/// The osc set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(osc::OSCILLATOR, "shape"),
    param!(osc::NOISE, "colour"),
    param!(osc::SWEEP, "curve"),
    param!(osc::SWEEP, "repeat"),
    param!(osc::MODAL, "body"),
];

/// The osc set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &osc::NOISE_STREAMS,
    &osc::additive::STREAMS,
];
