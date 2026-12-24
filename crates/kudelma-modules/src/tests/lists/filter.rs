//! The filter set's entries in the lists of `tests.rs`.

use crate::filter;
use kudelma_core::{ParamKey, param};
/// The filter set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(filter::LADDER, "slope"),
    param!(filter::CROSSOVER, "bands"),
    param!(filter::slope::SLOPE, "response"),
    param!(filter::slope::SLOPE, "slope"),
    param!(filter::comb::COMB, "form"),
    param!(filter::low_pass_gate::LOW_PASS_GATE, "mode"),
    param!(filter::all_pass_stage::ALL_PASS_STAGE, "order"),
    param!(filter::bank::BANK, "tuning"),
];
