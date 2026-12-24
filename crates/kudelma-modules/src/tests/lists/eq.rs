//! The eq set's entries in the lists of `tests.rs`.

use crate::eq;
use kudelma_core::{ParamKey, param};
/// The eq set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[param!(eq::EQ, "low_slope"), param!(eq::EQ, "high_slope")];

/// The eq set's part of [`super::MULTIPLES`].
pub(super) const MULTIPLES: &[ParamKey] = &[param!(eq::EQ, "mid_q")];

/// The eq set's part of [`super::NUMBERS_OF_DB`].
pub(super) const NUMBERS_OF_DB: &[ParamKey] = &[
    param!(eq::EQ, "low_gain"),
    param!(eq::EQ, "mid_gain"),
    param!(eq::EQ, "high_gain"),
];
