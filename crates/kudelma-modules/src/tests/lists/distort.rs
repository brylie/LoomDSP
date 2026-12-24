//! The distort set's entries in the lists of `tests.rs`.

use crate::distort;
use kudelma_core::{ParamKey, param};
/// The distort set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(distort::shaper::SHAPER, "curve"),
    param!(distort::shaper::SHAPER, "match"),
    param!(distort::reducer::REDUCER, "dither"),
    param!(distort::drive::DRIVE, "mode"),
    param!(distort::drive::DRIVE, "match"),
    param!(distort::reducer::REDUCER, "smooth"),
];
