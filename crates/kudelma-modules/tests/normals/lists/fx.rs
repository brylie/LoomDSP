//! The fx set's entries in the lists of `normals.rs`.

use kudelma_core::{InputKey, input};
use kudelma_modules::fx;
/// The fx set's part of [`super::SWITCHED`]. Frequency sets what
/// `modulator` plays unplugged (ADR-0078).
pub(super) const SWITCHED: &[(InputKey, &str)] = &[(
    input!(fx::ring::RING, "modulator"),
    "plays the module's own sine at Frequency",
)];
