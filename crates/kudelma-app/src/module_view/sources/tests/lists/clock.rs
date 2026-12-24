//! The clock set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::clock;
/// The clock set's part of [`super::STEADY`].
pub(super) const STEADY: &[(OutputKey, &str)] = &[(
    output!(clock::QUANTISE, "gate"),
    "a rise comes in every grid step, so the gate holds high",
)];
