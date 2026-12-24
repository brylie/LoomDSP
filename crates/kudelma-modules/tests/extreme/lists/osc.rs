//! The osc set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::input;
use kudelma_modules::osc;

/// The osc set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(osc::ADDITIVE, "phase"), ADDITIVE_DRIFTS),
    (input!(osc::ADDITIVE, "pitch"), OWN_PHASE_PITCH),
    (input!(osc::ADDITIVE, "sync"), SYNC_RESTARTS),
    (input!(osc::PULSE, "pitch"), OWN_PHASE_PITCH),
    (input!(osc::PULSE, "sync"), SYNC_RESTARTS),
    (input!(osc::SAW, "pitch"), OWN_PHASE_PITCH),
    (input!(osc::SAW, "sync"), SYNC_RESTARTS),
    (input!(osc::SINE, "pitch"), OWN_PHASE_PITCH),
    (input!(osc::SINE, "sync"), SYNC_RESTARTS),
    (input!(osc::TRIANGLE, "pitch"), OWN_PHASE_PITCH),
    (input!(osc::TRIANGLE, "sync"), SYNC_RESTARTS),
    (input!(osc::WAVETABLE, "pitch"), OWN_PHASE_PITCH),
    (input!(osc::SWEEP, "trigger"), SWEEP_RESTARTS),
    (input!(osc::SWEEP, "phase"), SWEEP_MOVES),
    (input!(osc::MODAL, "in"), MODAL_RINGS),
    (input!(osc::MODAL, "strike"), MODAL_RINGS),
];

/// The osc set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: osc::ADDITIVE.id,
        inputs: Inputs::Busy,
        settings: &[],
        reason: ADDITIVE_DRIFTS,
    },
    AllInputException {
        module: osc::SWEEP.id,
        inputs: Inputs::Busy,
        settings: &[],
        reason: SWEEP_MOVES,
    },
    AllInputException {
        module: osc::MODAL.id,
        inputs: Inputs::Default,
        settings: &[],
        reason: MODAL_RINGS,
    },
];

/// Why a huge trigger leaves the Swept Sine different from a clean render.
const SWEEP_RESTARTS: &str = "A huge trigger is a real rising edge, so the sweep really starts again from Start, \
                              and runs on from another moment than the clean render.";

/// Why a huge phase leaves the Swept Sine's wave at another point in its cycle.
const SWEEP_MOVES: &str = "A huge phase sets the position, so the sine plays another frequency for those frames, \
                           and its wave, which never jumps (sound-sources.md, Swept sine, rule 3), comes back at \
                           another point in its cycle, as an oscillator does after a huge pitch.";

/// Why a huge phase leaves the Additive's partials a little moved.
const ADDITIVE_DRIFTS: &str = "A huge phase is a real jump of the phase. With Drift on, as it is by default, each \
                               partial's offset moves by its own share of every step, so after the jumps the \
                               partials sit a little apart from where a clean render has them (sound-sources.md, \
                               Additive oscillator, rules 4 and 6).";

/// Why a huge `in` or `strike` leaves the Modal Resonator ringing.
const MODAL_RINGS: &str = "A huge strike is a real rising edge, and a huge input, held at the filters' ringing \
                           limit, really excites the modes, so the body rings for its decay time, 1.5 s by default \
                           (sound-sources.md, Modal resonator, rules 1 and 8).";

/// Why a huge value on `sync` leaves the wave different from a clean render.
const SYNC_RESTARTS: &str =
    "A huge phase is a real jump of more than half a cycle, so the master wraps and the own phase really restarts.";
