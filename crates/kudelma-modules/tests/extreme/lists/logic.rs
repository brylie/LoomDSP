//! The logic set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::{input, param};
use kudelma_modules::logic;

/// The logic set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (
        input!(logic::VALUE_STACK, "push"),
        "A huge push is a real rising edge, so the store really keeps a value.",
    ),
    (
        input!(logic::VALUE_STACK, "pop"),
        "A huge pop is a real rising edge, so a value really leaves the store.",
    ),
    (
        input!(logic::VALUE_STACK, "clear"),
        "A huge clear is a real rising edge, so the store really empties.",
    ),
    (
        input!(logic::MEMORY, "a"),
        "A huge input is a real gate, and the module's job is to remember it.",
    ),
    (
        input!(logic::MEMORY, "b"),
        "A huge input is a real gate, and the module's job is to remember it.",
    ),
    (
        input!(logic::SHIFT_REGISTER, "trigger"),
        "A huge clock is a real gate, so it adds or drops a rising edge of the busy clock, and the stages keep that extra or missing step.",
    ),
    (
        input!(logic::SHIFT_REGISTER, "reset"),
        "A huge negative reset is low, so it drops the reset the busy wave gives during the hold, and the stages keep the steps since.",
    ),
    (
        input!(logic::STATE_MACHINE, "event1"),
        "A huge event is a real gate, so it adds or drops a rising edge of the busy event, and the machine keeps that extra or missing move.",
    ),
    (
        input!(logic::STATE_MACHINE, "reset"),
        "A huge negative reset is low, so it drops the reset the busy wave gives during the hold, and the machine keeps the moves since.",
    ),
];

/// The logic set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: logic::VALUE_STACK.id,
        inputs: Inputs::Default,
        settings: &[],
        reason: "A huge push is a real rising edge, so the store keeps a value and is no longer empty, and the module's job is to keep it. Busy inputs recover only because the pop, the push, and the clear get the same wave.",
    },
    AllInputException {
        module: logic::MEMORY.id,
        inputs: Inputs::Default,
        settings: &[(param!(logic::MEMORY, "mode"), 2.0)],
        reason: "In Data mode, a huge clock remembers a huge input, and the module's job is to keep it. Busy inputs recover only because A and the clock get the same wave.",
    },
    // Event 1 from State 1 to a state in use: 2 (the default), 3, or 4.
    AllInputException {
        module: logic::STATE_MACHINE.id,
        inputs: Inputs::Default,
        settings: &[(param!(logic::STATE_MACHINE, "state1_event1"), 2.0)],
        reason: STATE_MACHINE_MOVES,
    },
    AllInputException {
        module: logic::STATE_MACHINE.id,
        inputs: Inputs::Default,
        settings: &[(param!(logic::STATE_MACHINE, "state1_event1"), 3.0)],
        reason: STATE_MACHINE_MOVES,
    },
    AllInputException {
        module: logic::STATE_MACHINE.id,
        inputs: Inputs::Default,
        settings: &[(param!(logic::STATE_MACHINE, "state1_event1"), 4.0)],
        reason: STATE_MACHINE_MOVES,
    },
    AllInputException {
        module: logic::SHIFT_REGISTER.id,
        inputs: Inputs::Default,
        settings: &[],
        reason: "A huge clock is a real rising edge, after the reset on its frame, so the stages really shift once and keep that step with no later clock. Busy inputs recover only because the clock and the reset get the same wave.",
    },
];
