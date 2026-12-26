//! The route set's entries in the lists of `tests.rs`.

use crate::route;
use kudelma_core::{ParamKey, param};
/// The route set's part of [`super::INSPECTOR_ONLY`].
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[
    param!(route::SELECTOR, "seed"),
    param!(route::SELECTOR, "allow_repeats"),
    param!(route::DISTRIBUTOR, "seed"),
    param!(route::DISTRIBUTOR, "allow_repeats"),
    param!(route::MATRIX, "fade"),
];

/// The route set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(route::SELECTOR, "mode"),
    param!(route::DISTRIBUTOR, "mode"),
    param!(route::MUTE, "mute"),
    param!(route::MATRIX, "mute_in1_to_out1"),
    param!(route::MATRIX, "mute_in1_to_out2"),
    param!(route::MATRIX, "mute_in1_to_out3"),
    param!(route::MATRIX, "mute_in1_to_out4"),
    param!(route::MATRIX, "mute_in2_to_out1"),
    param!(route::MATRIX, "mute_in2_to_out2"),
    param!(route::MATRIX, "mute_in2_to_out3"),
    param!(route::MATRIX, "mute_in2_to_out4"),
    param!(route::MATRIX, "mute_in3_to_out1"),
    param!(route::MATRIX, "mute_in3_to_out2"),
    param!(route::MATRIX, "mute_in3_to_out3"),
    param!(route::MATRIX, "mute_in3_to_out4"),
    param!(route::MATRIX, "mute_in4_to_out1"),
    param!(route::MATRIX, "mute_in4_to_out2"),
    param!(route::MATRIX, "mute_in4_to_out3"),
    param!(route::MATRIX, "mute_in4_to_out4"),
];

/// The route set's part of [`super::TIMES_FROM_0`].
pub(super) const TIMES_FROM_0: &[ParamKey] = &[
    param!(route::SELECTOR, "fade"),
    param!(route::DISTRIBUTOR, "fade"),
    param!(route::MUTE, "fade_out"),
    param!(route::MUTE, "fade_in"),
    param!(route::MATRIX, "fade"),
];

/// The route set's part of [`super::STREAMS`].
#[rustfmt::skip]
pub(super) const STREAMS: &[&crate::rand::Streams] = &[
    &route::SELECTOR_STREAMS,
    &route::DISTRIBUTOR_STREAMS,
];
