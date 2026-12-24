//! The route set's entries in the lists of `normals.rs`.

use kudelma_core::{InputKey, input};
use kudelma_modules::route;

/// The route set's part of [`super::SWITCHED`].
pub(super) const SWITCHED: &[(InputKey, &str)] = &[(
    input!(route::MUTE, "gate"),
    "a cable takes over from the Mute button only while connected",
)];
