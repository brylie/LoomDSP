//! The mix set's entries in the lists of `tests.rs`.

use crate::mix;
use kudelma_core::{ParamKey, param};
/// The mix set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[
    param!(mix::CROSSFADE, "curve"),
    param!(mix::MIXER, "mute1"),
    param!(mix::MIXER, "mute2"),
    param!(mix::MIXER, "mute3"),
    param!(mix::MIXER, "mute4"),
    param!(mix::STEREO_MIXER, "mute1"),
    param!(mix::STEREO_MIXER, "mute2"),
    param!(mix::STEREO_MIXER, "mute3"),
    param!(mix::STEREO_MIXER, "mute4"),
    param!(mix::MIXER, "solo1"),
    param!(mix::MIXER, "solo2"),
    param!(mix::MIXER, "solo3"),
    param!(mix::MIXER, "solo4"),
    param!(mix::STEREO_MIXER, "solo1"),
    param!(mix::STEREO_MIXER, "solo2"),
    param!(mix::STEREO_MIXER, "solo3"),
    param!(mix::STEREO_MIXER, "solo4"),
];

/// The mix set's part of [`super::SWITCHES`].
pub(super) const SWITCHES: &[ParamKey] = &[
    param!(mix::MIXER, "mute1"),
    param!(mix::MIXER, "mute2"),
    param!(mix::MIXER, "mute3"),
    param!(mix::MIXER, "mute4"),
    param!(mix::STEREO_MIXER, "mute1"),
    param!(mix::STEREO_MIXER, "mute2"),
    param!(mix::STEREO_MIXER, "mute3"),
    param!(mix::STEREO_MIXER, "mute4"),
    param!(mix::MIXER, "solo1"),
    param!(mix::MIXER, "solo2"),
    param!(mix::MIXER, "solo3"),
    param!(mix::MIXER, "solo4"),
    param!(mix::STEREO_MIXER, "solo1"),
    param!(mix::STEREO_MIXER, "solo2"),
    param!(mix::STEREO_MIXER, "solo3"),
    param!(mix::STEREO_MIXER, "solo4"),
];
