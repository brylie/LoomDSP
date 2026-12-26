//! Unit tests for Chord: whole-number parameters and the voice count it
//! starts at. The entry a step plays is `Pattern::chord_entry_at`'s, tested
//! in kudelma-core.

use super::{CHORD_SEQUENCER, ChordPlayer};
use crate::{note, voice};
use kudelma_core::param_index;

/// A whole-number parameter is rounded into its range, and NaN reads its
/// default.
#[test]
fn whole_numbers_are_rounded_into_their_range() {
    let steps = param_index!(CHORD_SEQUENCER, "steps");
    let octave = param_index!(CHORD_SEQUENCER, "octave");
    assert_eq!(ChordPlayer::whole(steps, f32::NAN), 4);
    assert_eq!(ChordPlayer::whole(steps, 0.0), 1);
    assert_eq!(ChordPlayer::whole(steps, 99.0), 64);
    assert_eq!(ChordPlayer::whole(octave, -3.6), -4);
    assert_eq!(ChordPlayer::whole(octave, f32::INFINITY), 4);
}

/// Every note source starts at one voice in Legato, except Chord and the
/// note effects that play several notes at once, which start at 8 voices in
/// Oldest (polyphony, rule 12; note effects, Rules for sources, rule 5).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads every module's voice count and mode by their shared names (ADR-0080)"
)]
fn every_source_starts_at_its_rule_12_voice_count() {
    const EIGHT: [&str; 4] = [note::CHORD_SEQUENCER.id, note::STRUM.id, note::HOLD.id, note::REPEAT.id];
    for descriptor in crate::ALL {
        let Some(voices) = descriptor.param_index(kudelma_core::shared_names::VOICES) else {
            continue;
        };
        let mode = descriptor.param_index("mode").map(|m| descriptor.params[m].default);
        let voices = descriptor.params[voices].default;
        if EIGHT.contains(&descriptor.id) {
            assert_eq!((voices, mode), (8.0, Some(voice::OLDEST)), "{}", descriptor.id);
        } else {
            assert_eq!(voices, 1.0, "{}", descriptor.id);
        }
    }
    assert_eq!(CHORD_SEQUENCER.id, EIGHT[0]);
}

/// The descriptor's helpers, run here as well as when the descriptor is
/// built: `input` makes a `Downmix` input, `whole` a whole-number
/// parameter, and `port_default` reads an input's fixed default.
#[test]
fn the_descriptor_helpers_build_what_chord_declares() {
    use kudelma_core::{PortDefault, PortRange, SignalType};
    let velocity = super::input(
        "velocity",
        "Velocity",
        "The velocity of each new note, read when it starts.",
        SignalType::Modulation,
        PortDefault::Value(1.0),
        PortRange::Span(0.0, 1.0),
    );
    let declared = &CHORD_SEQUENCER.inputs[ChordPlayer::VELOCITY_IN];
    assert_eq!(format!("{velocity:?}"), format!("{declared:?}"));
    let steps = super::whole("steps", "Steps", "How many steps the lane plays.", 1.0, 64.0, 4.0);
    assert_eq!(steps, CHORD_SEQUENCER.params[ChordPlayer::STEPS]);
    assert_eq!(ChordPlayer::port_default(ChordPlayer::VELOCITY_IN), 1.0);
    assert_eq!(ChordPlayer::port_default(ChordPlayer::SELECT_IN), 0.0);
}

/// Chord's outputs are Voice assigner's, port for port, and its pressure and
/// timbre say they are always 0.
#[test]
fn the_outputs_match_voice_assigner_and_say_what_chord_sends() {
    let assigner = &voice::ASSIGN;
    let names = |d: &kudelma_core::ModuleDescriptor| d.outputs.iter().map(|o| (o.name, o.label)).collect::<Vec<_>>();
    assert_eq!(names(&CHORD_SEQUENCER), names(assigner));
    for (chord, theirs) in CHORD_SEQUENCER.outputs.iter().zip(assigner.outputs).take(3) {
        assert_eq!(chord.description, theirs.description);
    }
    assert_eq!(
        CHORD_SEQUENCER.outputs[3].description,
        "Always 0. Chord Sequencer does not send pressure."
    );
    assert_eq!(
        CHORD_SEQUENCER.outputs[4].description,
        "Always 0. Chord Sequencer does not send timbre."
    );
}
