//! The pattern set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::param;
use kudelma_modules::pattern;

/// Why Escape-Time differs after a huge value on both inputs with Rabbit or
/// Dendrite: the point lands far outside the set, so the orbit running then
/// escapes at its first step and the next one starts early, and every later
/// orbit starts at other frames than in the clean render. With these two
/// sets the shift shows in the outputs at the default point; with the
/// others it happens not to, and the table excuses only the runs that fail.
const ORBITS_START_EARLY: &str = "A huge point escapes at the first step, so the orbit ends early and every later orbit starts and escapes at other frames than the clean render's.";

/// The pattern set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: pattern::ESCAPE_TIME.id,
        inputs: Inputs::Default,
        settings: &[(param!(pattern::ESCAPE_TIME, "set"), 1.0)],
        reason: ORBITS_START_EARLY,
    },
    AllInputException {
        module: pattern::ESCAPE_TIME.id,
        inputs: Inputs::Default,
        settings: &[(param!(pattern::ESCAPE_TIME, "set"), 2.0)],
        reason: ORBITS_START_EARLY,
    },
];
