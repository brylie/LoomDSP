//! The io set's entries in the lists of `tests.rs`.

use crate::io;
use kudelma_core::{ParamKey, param};
/// The io set's part of [`super::INSPECTOR_ONLY`]: Audio Out's Level, as its
/// tile is one row with a meter in it (output-safety.md, rule 12).
pub(super) const INSPECTOR_ONLY: &[ParamKey] = &[param!(io::AUDIO_OUT, "level")];

/// The io set's part of [`super::NON_KNOB`].
pub(super) const NON_KNOB: &[ParamKey] = &[param!(io::AUDIO_IN, "pair"), param!(io::AUDIO_IN, "mute")];

/// The io set's part of [`super::TRIMS_IN_DB`].
pub(super) const TRIMS_IN_DB: &[ParamKey] = &[param!(io::AUDIO_IN, "gain"), param!(io::AUDIO_OUT, "level")];

/// The io set's part of [`super::SWITCHES`].
pub(super) const SWITCHES: &[ParamKey] = &[param!(io::AUDIO_IN, "mute")];
