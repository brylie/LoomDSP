//! The dynamics set's entries in the lists of `normals.rs`.

use kudelma_core::{InputKey, input};
use kudelma_modules::dynamics;
/// The dynamics set's part of [`super::SWITCHED`].
pub(super) const SWITCHED: &[(InputKey, &str)] = &[(
    input!(dynamics::DYNAMICS, "sidechain"),
    "keys from the module's own input",
)];
