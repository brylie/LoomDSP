//! The env set's entries in the lists of `tests.rs`.

use crate::env;
use kudelma_core::{ParamKey, param};
/// The env set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(env::ENVELOPE, "mode"),
    param!(env::ENVELOPE, "loop"),
    param!(env::ENVELOPE_FOLLOWER, "detect"),
    param!(env::ENVELOPE_FOLLOWER, "filter"),
    param!(env::FUNCTION_GENERATOR, "time_mode"),
    param!(env::FUNCTION_GENERATOR, "rise_note"),
    param!(env::FUNCTION_GENERATOR, "fall_note"),
    param!(env::FUNCTION_GENERATOR, "after"),
    param!(env::FUNCTION_GENERATOR, "loop"),
    param!(env::SEGMENT_ENVELOPE, "time_mode"),
    param!(env::SEGMENT_ENVELOPE, "length_note"),
];

/// The env set's part of [`super::TIMES_FROM_0`].
pub(super) const TIMES_FROM_0: &[ParamKey] = &[param!(env::SLOPE, "smoothing")];

/// The env set's part of [`super::MULTIPLES`]: the Slope Detector's
/// threshold, a rate over five decades, is heard as a multiple.
pub(super) const MULTIPLES: &[ParamKey] = &[param!(env::SLOPE, "threshold")];

/// The env set's part of [`super::TRIMS_IN_DB`].
pub(super) const TRIMS_IN_DB: &[ParamKey] = &[param!(env::ENVELOPE_FOLLOWER, "gain")];
