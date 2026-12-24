//! The chaos set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::{input, param};
use kudelma_modules::chaos;

/// The chaos set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(chaos::ATTRACTOR, "reset"), RESTARTS),
    (input!(chaos::ITERATED_MAP, "reset"), RESTARTS),
    (input!(chaos::CHAOTIC_SOURCE, "pitch"), CHAOS_PITCH),
    (input!(chaos::CHAOTIC_SOURCE, "sync"), CHAOS_SYNC),
];

/// The chaos set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[AllInputException {
    module: chaos::CHAOTIC_SOURCE.id,
    inputs: Inputs::Busy,
    settings: &[(param!(chaos::CHAOTIC_SOURCE, "system"), 2.0)],
    reason: CHAOS_RUNS_ON,
}];

/// Why the Chaotic source differs after a huge pitch.
const CHAOS_PITCH: &str = "A huge pitch runs the own phase at its fastest for a while, and the system with it, so a \
                           chaotic system runs on from another state and never meets the clean render again.";

/// Why the Chaotic source differs after a huge sync.
const CHAOS_SYNC: &str = "A huge phase is a real jump of more than half a cycle, so the master wraps and the phase \
                          and the system really restart.";

/// Why the Chaotic source differs after huge values on every input at once.
const CHAOS_RUNS_ON: &str = "With busy inputs, huge values move the phase cable, so Lorenz takes steps the clean \
                             render does not, and a chaotic flow never meets the clean render again. It stays \
                             bounded. The maps at the default Chaos are in a cycle of 2, which comes back in step.";
