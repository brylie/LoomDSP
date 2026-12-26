//! The display set's entries in the lists of `tests.rs`.

use super::AnyKey;
use crate::display;
use kudelma_core::{ParamKey, param};
/// The display set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    param!(display::SCOPE, "edge"),
    param!(display::METER, "history"),
    param!(display::METER, "window"),
    param!(display::SPECTRUM, "tilt"),
    param!(display::SPECTRUM, "peak_hold"),
    param!(display::NOTE_MONITOR, "channel"),
];

/// The display set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(display::XY, "range"),
    param!(display::XY, "rotate"),
    param!(display::NUMBER, "show"),
];

/// The display set's part of [`super::SWITCHES`].
pub(super) const SWITCHES: &[ParamKey] = &[param!(display::SCOPE, "auto"), param!(display::XY, "rotate")];

/// The display set's part of [`super::KEYS_NOT_FROM_LABELS`].
pub(super) const KEYS_NOT_FROM_LABELS: &[AnyKey] = &[AnyKey::Param(param!(display::NUMBER, "show"))];
