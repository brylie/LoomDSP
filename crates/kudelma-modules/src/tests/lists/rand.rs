//! The rand set's entries in the lists of `tests.rs`.

use crate::rand;
use kudelma_core::{ParamKey, param};
/// The rand set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    param!(rand::CHANCE, "seed"),
    param!(rand::RANDOM, "seed"),
    param!(rand::FRACTAL_NOISE, "seed"),
];

/// The rand set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(rand::SAMPLE_HOLD, "mode"),
    param!(rand::RANDOM, "mode"),
    param!(rand::RANDOM, "distribution"),
    param!(rand::CHANCE, "latch"),
];

/// The rand set's part of [`super::TIMES_FROM_0`].
pub(super) const TIMES_FROM_0: &[ParamKey] = &[param!(rand::RANDOM, "glide")];

/// The rand set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &rand::RANDOM_STREAMS,
    &rand::CHANCE_STREAMS,
    &rand::fractal_noise::FRACTAL_NOISE_STREAMS,
];
