//! The clock set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::input;
use kudelma_modules::clock;

/// The clock set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(clock::QUANTISE, "trigger"), QUANTISE_ORDER),
    (input!(clock::QUANTISE, "reset"), QUANTISE_ORDER),
];
