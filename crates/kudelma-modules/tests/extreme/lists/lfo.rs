//! The lfo set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::input;
use kudelma_modules::lfo;

/// Why the wave differs after a reset that falls on a huge phase: the reset
/// takes the start of the cycle from the phase on its frame, so a huge one
/// starts it at another place, and the wave runs on from there at the right
/// speed. That it moves at all after a huge phase has its own test,
/// `a_reset_on_a_huge_phase_recovers`.
const STARTS_ELSEWHERE: &str = "A reset takes the cycle's start from the phase on its frame, so one that falls on a huge phase starts the wave at another place in the cycle, at the same speed.";

/// The lfo set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(lfo::LFO, "phase"), STARTS_ELSEWHERE),
    (
        input!(lfo::LFO, "reset"),
        "A huge gate is a real rising edge, so the wave really restarts from phase 0.",
    ),
];

/// The lfo set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[AllInputException {
    module: lfo::LFO.id,
    inputs: Inputs::Busy,
    settings: &[],
    reason: STARTS_ELSEWHERE,
}];
