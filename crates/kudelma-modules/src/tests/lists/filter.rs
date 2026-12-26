//! The filter set's entries in the lists of `tests.rs`.

use super::AnyKey;
use crate::filter;
use kudelma_core::{ParamKey, output, param};

/// The filter set's part of [`super::INSPECTOR_ONLY`]: how far Key track
/// follows, which few players change (filters.md, Key track).
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    param!(filter::SVF, "key_track_amount"),
    param!(filter::ONEPOLE, "key_track_amount"),
    param!(filter::LADDER, "key_track_amount"),
    param!(filter::slope::SLOPE, "key_track_amount"),
];

/// The filter set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(filter::SVF, "key_track"),
    param!(filter::ONEPOLE, "key_track"),
    param!(filter::LADDER, "key_track"),
    param!(filter::slope::SLOPE, "key_track"),
    param!(filter::LADDER, "slope"),
    param!(filter::CROSSOVER, "bands"),
    param!(filter::slope::SLOPE, "response"),
    param!(filter::slope::SLOPE, "slope"),
    param!(filter::comb::COMB, "form"),
    param!(filter::low_pass_gate::LOW_PASS_GATE, "mode"),
    param!(filter::all_pass_stage::ALL_PASS_STAGE, "order"),
    param!(filter::bank::BANK, "tuning"),
];

/// The filter set's part of [`super::SWITCHES`].
pub(super) const SWITCHES: &[ParamKey] = &[
    param!(filter::SVF, "key_track"),
    param!(filter::ONEPOLE, "key_track"),
    param!(filter::LADDER, "key_track"),
    param!(filter::slope::SLOPE, "key_track"),
];

/// The filter set's part of [`super::KEYS_NOT_FROM_LABELS`].
pub(super) const KEYS_NOT_FROM_LABELS: &[AnyKey] = &[
    // The labels are "0°" and "90°", and a key cannot start with a digit.
    AnyKey::Output(output!(filter::hilbert::HILBERT, "out0")),
    AnyKey::Output(output!(filter::hilbert::HILBERT, "out90")),
];
