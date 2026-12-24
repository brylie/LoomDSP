//! The mix set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::mix;

/// The mix set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] =
    &[(output!(mix::MID_SIDE_SPLIT, "side"), "a mono cable has no side part")];
