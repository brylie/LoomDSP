//! The lfo set's entries in the lists of `normals.rs`.

use kudelma_core::{InputKey, input};
use kudelma_modules::lfo;
/// The lfo set's part of [`super::SWITCHED`].
pub(super) const SWITCHED: &[(InputKey, &str)] = &[(
    input!(lfo::LFO, "phase"),
    "Rate mode sets its own phase while unplugged",
)];
