//! The route set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::route;

/// The route set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] = &[
    (output!(route::DISTRIBUTOR, "out5"), "it picks between four outputs"),
    (output!(route::DISTRIBUTOR, "out6"), "it picks between four outputs"),
    (output!(route::DISTRIBUTOR, "out7"), "it picks between four outputs"),
    (output!(route::DISTRIBUTOR, "out8"), "it picks between four outputs"),
    (
        output!(route::RECEIVE, "out"),
        "a Receive alone has no Send, so it plays its normal, 0",
    ),
];
