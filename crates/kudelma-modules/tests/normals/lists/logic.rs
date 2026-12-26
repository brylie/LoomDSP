//! The logic set's entries in the lists of `normals.rs`.

use kudelma_core::{InputKey, input};
use kudelma_modules::logic;
/// The logic set's part of [`super::SWITCHED`].
pub(super) const SWITCHED: &[(InputKey, &str)] = &[
    (input!(logic::LOGIC, "a"), "an unconnected input does not vote"),
    (input!(logic::LOGIC, "b"), "an unconnected input does not vote"),
];
