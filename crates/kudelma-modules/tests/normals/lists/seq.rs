//! The sequencer set's entries in the lists of `normals.rs`.

use kudelma_core::{InputKey, input};
use kudelma_modules::seq;

/// The sequencer set's part of [`super::SWITCHED`].
pub(super) const SWITCHED: &[(InputKey, &str)] = &[(
    input!(seq::LANES, "phase"),
    "Clock and Select modes read their own input while unplugged",
)];
