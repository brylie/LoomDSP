//! The module lists that the extreme-value checks in `extreme.rs` read, joined
//! from one part per module set in `lists/`. A new module adds its entries to
//! its own set's file, and its set to a list's parts here if the set has none
//! yet (CONTRIBUTING.md, Lists Git can merge).

use super::*;
use kudelma_test::lists::{count, join};

mod acoustic;
mod chaos;
mod clock;
mod distort;
mod dynamics;
mod env;
mod eq;
mod field;
mod filter;
mod fx;
mod gate;
mod lfo;
mod logic;
mod note;
mod osc;
mod pattern;
mod phase;
mod phys;
mod pitch;
mod rand;
mod voice;

/// The entries of [`EXCEPTIONS`]'s sets.
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] =
    &join::<_, { count(EXCEPTIONS_PARTS) }>(EXCEPTIONS_PARTS);

/// The sets' parts of [`EXCEPTIONS`], one line each.
const EXCEPTIONS_PARTS: &[&[(kudelma_core::InputKey, &str)]] = &[
    // keep-sorted start
    acoustic::EXCEPTIONS,
    chaos::EXCEPTIONS,
    clock::EXCEPTIONS,
    distort::EXCEPTIONS,
    dynamics::EXCEPTIONS,
    env::EXCEPTIONS,
    field::EXCEPTIONS,
    filter::EXCEPTIONS,
    fx::EXCEPTIONS,
    gate::EXCEPTIONS,
    lfo::EXCEPTIONS,
    logic::EXCEPTIONS,
    note::EXCEPTIONS,
    osc::EXCEPTIONS,
    phase::EXCEPTIONS,
    phys::EXCEPTIONS,
    rand::EXCEPTIONS,
    voice::EXCEPTIONS,
    // keep-sorted end
];

/// Note sources that only have to stay finite with every input huge at once,
/// in the runs of the shared check each entry names (`None`: every run;
/// `Some(busy)`: only runs on busy or on default inputs), and recover in a
/// longer one ([`every_note_source_recovers_after_clean_notes`]). Each reads a note's values at its rise (note effects, rules
/// for sources, rule 3), and a released voice holds them until its next note
/// (polyphony spec, rule 24). With up to 8 voices taken in turn, the voice of
/// the huge note may not be taken again before the check ends; the
/// Arpeggiator keeps a key's values while it is down, and the busy gate holds
/// it past the check on default inputs, whose gate stays high; Note Repeat's
/// copies of the huge note go on for a second at the defaults. So neither
/// recovery nor the next edge bounds them.
pub(super) const NOTE_SOURCES_HOLD: &[(&str, Option<bool>)] =
    &join::<_, { count(NOTE_SOURCES_HOLD_PARTS) }>(NOTE_SOURCES_HOLD_PARTS);

/// The sets' parts of [`NOTE_SOURCES_HOLD`], one line each.
const NOTE_SOURCES_HOLD_PARTS: &[&[(&str, Option<bool>)]] = &[
    // keep-sorted start
    note::NOTE_SOURCES_HOLD,
    // keep-sorted end
];

/// Inputs that only have to stay finite, one at a time, in the shared check's
/// runs on busy inputs, and recover in a longer one
/// ([`every_note_source_recovers_after_clean_notes`]), each with its reason:
/// Note Repeat reads them at a note's rise, and the copies of a note that took
/// the huge value go on past the next edge (a second at the defaults).
pub(super) const FINITE_INPUTS: &[(kudelma_core::InputKey, &str)] =
    &join::<_, { count(FINITE_INPUTS_PARTS) }>(FINITE_INPUTS_PARTS);

/// The sets' parts of [`FINITE_INPUTS`], one line each.
const FINITE_INPUTS_PARTS: &[&[(kudelma_core::InputKey, &str)]] = &[
    // keep-sorted start
    note::FINITE_INPUTS,
    // keep-sorted end
];

/// Inputs where a huge value rightly leaves a module large for longer than
/// the harness's recovery window, so their runs only have to stay finite:
/// `(input, reason)`. The harness checks each input of the module in
/// turn, so an entry names a module with that one input. Each module here
/// has its own test that it does come back (see the reason), and
/// `every_finite_only_entry_is_needed` keeps the list honest.
pub(super) const FINITE_ONLY: &[(kudelma_core::InputKey, &str)] =
    &join::<_, { count(FINITE_ONLY_PARTS) }>(FINITE_ONLY_PARTS);

/// The sets' parts of [`FINITE_ONLY`], one line each.
const FINITE_ONLY_PARTS: &[&[(kudelma_core::InputKey, &str)]] = &[
    // keep-sorted start
    env::FINITE_ONLY,
    // keep-sorted end
];

/// Where every input being huge at once rightly leaves a module different from a
/// clean render, and why. The module must still stay finite and return to a
/// normal size. An entry names the inputs and the setting it is about, so a bug
/// in another mode, or with other inputs, still fails. Every run it excuses must
/// fail the full check ([`every_all_input_exception_is_needed`]).
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] =
    &join::<_, { count(ALL_INPUT_EXCEPTIONS_PARTS) }>(ALL_INPUT_EXCEPTIONS_PARTS);

/// The sets' parts of [`ALL_INPUT_EXCEPTIONS`], one line each.
const ALL_INPUT_EXCEPTIONS_PARTS: &[&[AllInputException]] = &[
    // keep-sorted start
    acoustic::ALL_INPUT_EXCEPTIONS,
    chaos::ALL_INPUT_EXCEPTIONS,
    distort::ALL_INPUT_EXCEPTIONS,
    dynamics::ALL_INPUT_EXCEPTIONS,
    env::ALL_INPUT_EXCEPTIONS,
    eq::ALL_INPUT_EXCEPTIONS,
    field::ALL_INPUT_EXCEPTIONS,
    filter::ALL_INPUT_EXCEPTIONS,
    fx::ALL_INPUT_EXCEPTIONS,
    gate::ALL_INPUT_EXCEPTIONS,
    lfo::ALL_INPUT_EXCEPTIONS,
    logic::ALL_INPUT_EXCEPTIONS,
    note::ALL_INPUT_EXCEPTIONS,
    osc::ALL_INPUT_EXCEPTIONS,
    pattern::ALL_INPUT_EXCEPTIONS,
    phase::ALL_INPUT_EXCEPTIONS,
    phys::ALL_INPUT_EXCEPTIONS,
    pitch::ALL_INPUT_EXCEPTIONS,
    rand::ALL_INPUT_EXCEPTIONS,
    // keep-sorted end
];

/// Modules that keep the huge value with no later
/// input to replace it. On port defaults, a trigger rises once, as the hold
/// starts, and never again, so Sample and Hold rightly holds what it took, and
/// Voice assigner's released voice holds its note's pitch (polyphony spec, rule
/// 24). The Pitch quantiser in On trigger mode holds the note it snapped. On
/// busy inputs the next trigger or note replaces it, so it stays bounded there.
/// Each entry names the setting it is about, as in [`AllInputException`];
/// `None` is any setting.
pub(super) const HOLDS_UNTIL_NEXT_TRIGGER: &[(&str, Option<(kudelma_core::ParamKey, f32)>)] =
    &join::<_, { count(HOLDS_UNTIL_NEXT_TRIGGER_PARTS) }>(HOLDS_UNTIL_NEXT_TRIGGER_PARTS);

/// One entry of [`HOLDS_UNTIL_NEXT_TRIGGER`].
type HoldsUntilNextTriggerEntry = (&'static str, Option<(kudelma_core::ParamKey, f32)>);

/// The sets' parts of [`HOLDS_UNTIL_NEXT_TRIGGER`], one line each.
const HOLDS_UNTIL_NEXT_TRIGGER_PARTS: &[&[HoldsUntilNextTriggerEntry]] = &[
    // keep-sorted start
    pitch::HOLDS_UNTIL_NEXT_TRIGGER,
    rand::HOLDS_UNTIL_NEXT_TRIGGER,
    voice::HOLDS_UNTIL_NEXT_TRIGGER,
    // keep-sorted end
];
