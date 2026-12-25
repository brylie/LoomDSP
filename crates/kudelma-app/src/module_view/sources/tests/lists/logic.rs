//! The logic set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::logic;

/// The logic set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] = &[
    (
        output!(logic::VALUE_STACK, "full"),
        "the pops keep the store below its size of 8",
    ),
    (output!(logic::STEP_SELECT, "gate5"), "the cycle has four steps"),
    (output!(logic::STEP_SELECT, "gate6"), "the cycle has four steps"),
    (output!(logic::STEP_SELECT, "gate7"), "the cycle has four steps"),
    (output!(logic::STEP_SELECT, "gate8"), "the cycle has four steps"),
    (output!(logic::STATE_MACHINE, "state5"), "the machine has four states"),
    (output!(logic::STATE_MACHINE, "state6"), "the machine has four states"),
    (output!(logic::STATE_MACHINE, "state7"), "the machine has four states"),
    (output!(logic::STATE_MACHINE, "state8"), "the machine has four states"),
];
