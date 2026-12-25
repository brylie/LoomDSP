//! The time set's entries in the lists of `tests.rs`.

use crate::time;
use kudelma_core::{ParamKey, param};
/// The time set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(time::DELAY, "time_mode"),
    param!(time::DELAY, "note"),
    param!(time::DELAY, "quality"),
    param!(time::ALLPASS, "quality"),
];
