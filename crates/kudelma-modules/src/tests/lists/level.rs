//! The level set's entries in the lists of `tests.rs`.

use crate::level;
use kudelma_core::{ParamKey, param};
/// The level set's part of [`super::TRIMS_IN_DB`].
pub(super) const TRIMS_IN_DB: &[ParamKey] = &[param!(level::AMP, "gain")];
