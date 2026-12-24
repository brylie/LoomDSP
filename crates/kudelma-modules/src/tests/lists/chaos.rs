//! The chaos set's entries in the lists of `tests.rs`.

use crate::chaos;
use kudelma_core::{ParamKey, param};

/// The chaos set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(chaos::ATTRACTOR, "system"),
    param!(chaos::CHAOTIC_SOURCE, "system"),
];

/// The chaos set's part of [`super::INSPECTOR_ONLY`]: a seed, as Noise's,
/// is set once and kept off the panel.
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[param!(chaos::CHAOTIC_SOURCE, "seed")];

/// The chaos set's part of [`super::STREAMS`].
pub(super) const STREAMS: &[&crate::rand::Streams] = &[&chaos::CHAOTIC_SOURCE_STREAMS];
