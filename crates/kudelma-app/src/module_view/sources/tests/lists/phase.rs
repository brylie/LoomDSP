//! The phase set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::phase;

/// The phase set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] = &[
    (output!(phase::SPAN, "trigger"), "a span of 4 bars outlasts the run"),
    (output!(phase::SPAN, "end"), "a span of 4 bars outlasts the run"),
    (output!(phase::SPLIT, "phase5"), "the cycle has four parts"),
    (output!(phase::SPLIT, "phase6"), "the cycle has four parts"),
    (output!(phase::SPLIT, "phase7"), "the cycle has four parts"),
    (output!(phase::SPLIT, "phase8"), "the cycle has four parts"),
];
