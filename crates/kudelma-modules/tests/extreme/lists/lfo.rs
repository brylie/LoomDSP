//! The lfo set's entries in the lists of `extreme.rs`.

use kudelma_core::input;
use kudelma_modules::lfo;
/// The lfo set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[(
    input!(lfo::LFO, "reset"),
    "A huge gate is a real rising edge, so the free wave really restarts from phase 0.",
)];
