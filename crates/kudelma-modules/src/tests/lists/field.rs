//! The field set's entries in the lists of `tests.rs`.

use crate::field;
use kudelma_core::{ParamKey, param};

/// The field set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[param!(field::VORONOI, "seed")];

/// The field set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &field::VORONOI_STREAMS,
];
