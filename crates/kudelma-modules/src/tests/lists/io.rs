//! The io set's entries in the lists of `tests.rs`.

use crate::io;
use kudelma_core::{ParamKey, param};
/// The io set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[param!(io::AUDIO_IN, "pair"), param!(io::AUDIO_IN, "mute")];

/// The io set's part of [`super::TRIMS_IN_DB`].
pub(super) const TRIMS_IN_DB: &[ParamKey] = &[param!(io::AUDIO_IN, "gain")];

/// The io set's part of [`super::SWITCHES`].
pub(super) const SWITCHES: &[ParamKey] = &[param!(io::AUDIO_IN, "mute")];
