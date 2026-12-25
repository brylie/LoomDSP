//! The voice set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::voice;
/// The voice set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] = &[
    (output!(voice::PARTS, "part2"), "one note comes in, on Bass"),
    (output!(voice::PARTS, "part2_gate"), "one note comes in, on Bass"),
    (output!(voice::PARTS, "part3"), "one note comes in, on Bass"),
    (output!(voice::PARTS, "part3_gate"), "one note comes in, on Bass"),
    (output!(voice::PARTS, "part4"), "one note comes in, on Bass"),
    (output!(voice::PARTS, "part4_gate"), "one note comes in, on Bass"),
    (output!(voice::SPLIT, "out2"), "one voice comes in"),
    (output!(voice::SPLIT, "out3"), "one voice comes in"),
    (output!(voice::SPLIT, "out4"), "one voice comes in"),
    (output!(voice::SPLIT, "out5"), "one voice comes in"),
    (output!(voice::SPLIT, "out6"), "one voice comes in"),
    (output!(voice::SPLIT, "out7"), "one voice comes in"),
    (output!(voice::SPLIT, "out8"), "one voice comes in"),
];
