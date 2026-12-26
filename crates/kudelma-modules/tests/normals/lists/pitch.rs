//! The pitch set's entries in the lists of `normals.rs`.

use kudelma_core::{InputKey, input};
use kudelma_modules::pitch;

/// The pitch set's part of [`super::SWITCHED`].
pub(super) const SWITCHED: &[(InputKey, &str)] = &[(
    input!(pitch::CHORD, "root"),
    "Note and Octave set the root while unplugged",
)];
