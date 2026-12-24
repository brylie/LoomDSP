//! The acoustic set's entries in the lists of `normals.rs`.

use kudelma_core::{InputKey, input};
use kudelma_modules::acoustic;

/// The acoustic set's part of [`super::SWITCHED`].
pub(super) const SWITCHED: &[(InputKey, &str)] = &[
    (
        input!(acoustic::CYMBAL, "pedal"),
        "with no cable the Pedal knob is the foot, so a moved knob opens the plates (cymbal.md, Ports)",
    ),
    (
        input!(acoustic::DRUM, "pitch"),
        "each drum has a size of its own, so with no cable it plays its usual note (drum.md, Ports)",
    ),
];
