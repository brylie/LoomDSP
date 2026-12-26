//! The phase set's entries in the lists of `tests.rs`.

use super::AnyKey;
use crate::phase;
use kudelma_core::{ParamKey, display, param};
/// The phase set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[param!(phase::COUPLED, "seed")];

/// The phase set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(phase::WRAP, "mode"),
    param!(phase::WARP, "shape"),
    param!(phase::SPAN, "mode"),
];

/// The phase set's part of [`super::KEYS_NOT_FROM_LABELS`].
pub(super) const KEYS_NOT_FROM_LABELS: &[AnyKey] = &[
    // Named for the phase they move; the labels give the number.
    AnyKey::Display(display!(phase::WARP, "quarter")),
    AnyKey::Display(display!(phase::WARP, "three_quarters")),
];

/// The phase set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &phase::coupled::COUPLED_STREAMS,
];
