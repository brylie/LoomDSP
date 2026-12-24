//! The dynamics set's entries in the lists of `tests.rs`.

use crate::dynamics;
use kudelma_core::{ParamKey, param};
/// The dynamics set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(dynamics::DYNAMICS, "mode"),
    param!(dynamics::DYNAMICS, "detect"),
    param!(dynamics::DYNAMICS, "make_up"),
];

/// The dynamics set's part of [`super::MULTIPLES`].
pub(super) const MULTIPLES: &[ParamKey] = &[param!(dynamics::DYNAMICS, "ratio")];
