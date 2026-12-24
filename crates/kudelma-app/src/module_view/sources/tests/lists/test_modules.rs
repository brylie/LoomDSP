//! The test_modules set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::test_modules;

/// The test_modules set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] = &[
    (
        output!(test_modules::LINEAR, "out"),
        "a mirror of its parameter, 0 as it comes",
    ),
    (
        output!(test_modules::PANEL, "bi"),
        "it has an output for its polarity alone",
    ),
    (
        output!(test_modules::PANEL, "uni"),
        "it has an output for its polarity alone",
    ),
    (output!(test_modules::RINGS, "out"), "its pattern holds no gates"),
    (output!(test_modules::SEQUENCE, "chord"), "its pattern holds no chord"),
    (output!(test_modules::SEQUENCE, "notes"), "its clip holds no notes"),
    (
        output!(test_modules::SHAPE, "out"),
        "it has an output for its colour alone",
    ),
    (
        output!(test_modules::SMOOTH, "out"),
        "a mirror of its parameter, 0 as it comes",
    ),
    (
        output!(test_modules::STEPS, "out"),
        "a mirror of its parameter, 0 as it comes",
    ),
];

/// The test_modules set's part of [`super::STEADY`].
pub(super) const STEADY: &[(OutputKey, &str)] = &[
    (
        output!(test_modules::FOLLOW, "notes"),
        "no Scale and Tuning module: 12 notes throughout",
    ),
    (output!(test_modules::LOG, "out"), "a mirror of its parameter"),
    (
        output!(test_modules::MODULATOR, "out"),
        "its level, at rate 0 by default",
    ),
];
