//! The math set's entries in the lists of `tests.rs`.

use crate::math;
use kudelma_core::{ParamKey, param};
/// The math set's part of [`super::INSPECTOR_ONLY`]: a Constant's unit is
/// set once, when it is placed.
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[param!(math::CONSTANT, "unit")];

/// The math set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[param!(math::FUNCTION, "function")];

/// The math set's part of [`super::NUMBERS_OF_DB`].
pub(super) const NUMBERS_OF_DB: &[ParamKey] = &[param!(math::CONSTANT, "level")];
