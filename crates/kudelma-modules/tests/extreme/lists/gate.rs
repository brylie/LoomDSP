//! The gate set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::{input, param};
use kudelma_modules::gate;

/// Why Melody Chain's line differs after a huge input: the step is real.
const MARKOV_STEPS: &str = "A huge clock, phase, or reset is a real step or a real start again, so Melody Chain takes a pick from its stream early and its line runs on from another note for good: the note it is on is memory, as a sequencer's step is. With Learn on, a huge gate on Played is a real rising edge too, and the huge pitch it reads is not learned, so what it learned differs as well. Its pitch stays in its register.";

/// The gate set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(gate::MARKOV, "phase"), MARKOV_STEPS),
    (input!(gate::MARKOV, "reset"), MARKOV_STEPS),
];

/// The gate set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: gate::REPEATER.id,
        inputs: Inputs::Any,
        settings: &[(param!(gate::REPEATER, "mode"), 1.0)],
        reason: "In Burst mode, a huge gate is a real rising edge, and a burst fires its Count of repeats whatever the input does after it, so it plays on past the hold. On busy inputs the gate is high when the hold ends, so no new edge restarts the burst on the clean render's frame.",
    },
    AllInputException {
        module: gate::MARKOV.id,
        inputs: Inputs::Busy,
        settings: &[],
        reason: MARKOV_STEPS,
    },
    AllInputException {
        module: gate::MARKOV.id,
        inputs: Inputs::DefaultPlaying,
        settings: &[],
        reason: MARKOV_STEPS,
    },
];
