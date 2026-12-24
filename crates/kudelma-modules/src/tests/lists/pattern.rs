//! The pattern set's entries in the lists of `tests.rs`.

use crate::pattern;
use kudelma_core::{ParamKey, param};

/// The pattern set's part of [`super::INSPECTOR_ONLY`]: Escape-Time
/// Fractal's view and Julia constant (living-systems.md, Escape-Time
/// Fractal).
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    param!(pattern::ESCAPE_TIME, "centre_x"),
    param!(pattern::ESCAPE_TIME, "centre_y"),
    param!(pattern::ESCAPE_TIME, "julia_x"),
    param!(pattern::ESCAPE_TIME, "julia_y"),
];

/// The pattern set's part of [`super::MULTIPLES`]: a zoom is heard and seen
/// as a multiple.
pub(super) const MULTIPLES: &[ParamKey] = &[param!(pattern::ESCAPE_TIME, "zoom")];

/// The pattern set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[param!(pattern::ESCAPE_TIME, "set")];
