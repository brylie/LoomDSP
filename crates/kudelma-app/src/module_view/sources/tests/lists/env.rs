//! The env set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::env;
/// The env set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] = &[
    (
        output!(env::ENVELOPE, "end"),
        "the clock gates it again before the 0.3 s release ends",
    ),
    (
        output!(env::FUNCTION_GENERATOR, "end"),
        "the clock triggers again before the 0.2 s fall ends",
    ),
    (
        output!(env::SEGMENT_ENVELOPE, "end"),
        "the clock gates it again before the 1 s curve reaches its end",
    ),
];

/// The env set's part of [`super::STEADY`].
pub(super) const STEADY: &[(OutputKey, &str)] = &[(
    output!(env::ENVELOPE_FOLLOWER, "gate"),
    "the driven noise stays above the -30 dB threshold",
)];
