//! The phys set's entries in the lists of `tests.rs`.

use crate::phys;
use kudelma_core::{ParamKey, param};
/// The phys set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[param!(phys::BROWNIAN, "seed")];

/// The phys set's part of [`super::MULTIPLES`].
pub(super) const MULTIPLES: &[ParamKey] = &[param!(phys::BROWNIAN, "speed")];

/// The phys set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &phys::BROWNIAN_STREAMS,
];
