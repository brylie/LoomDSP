//! The level set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::level;
/// The level set's part of [`super::STEADY`].
pub(super) const STEADY: &[(OutputKey, &str)] = &[(output!(level::CONSTANT, "out"), "a constant, 1 as it comes")];
