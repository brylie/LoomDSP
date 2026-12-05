//! Unit tests for Chord: the entry a step plays, whole-number parameters,
//! and the voice count it starts at.

use super::{CHORD, ChordPlayer};
use loom_core::{Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern};

/// The chord of root `root` and shape `shape`.
fn named(root: &str, shape: &str) -> ChordEntry {
    ChordEntry::Chord(Chord {
        root: ChordRoot::Name(NoteName::parse(root).unwrap()),
        shape: ChordShape::parse(shape).unwrap(),
        inversion: None,
        octave_spread: None,
    })
}

/// A chord lane of these steps.
fn pattern(steps: &[Option<ChordEntry>]) -> Pattern {
    Pattern::new(vec![Lane::Chords(steps.to_vec())], vec!["future".to_string()]).0
}

/// A step plays its own entry, or the last one at or before it, wrapping
/// round the lane's steps; a chord this build does not know is passed over,
/// an entry past the lane's steps is not in the lane, and a lane with no
/// entry plays nothing.
#[test]
fn a_step_plays_the_entry_at_or_before_it() {
    let f = named("F", "major");
    let g = named("G", "major");
    let unknown = ChordEntry::Chord(Chord {
        shape: ChordShape::Unknown(0),
        ..f.chord().unwrap()
    });
    let lane = pattern(&[None, Some(f), Some(unknown), Some(g), None, Some(ChordEntry::Rest)]);
    assert_eq!(
        ChordPlayer::entry_at(&lane, 0, 4),
        Some(g),
        "step 0 wraps round to step 3"
    );
    assert_eq!(ChordPlayer::entry_at(&lane, 1, 4), Some(f));
    assert_eq!(
        ChordPlayer::entry_at(&lane, 2, 4),
        Some(f),
        "the unknown chord continues F"
    );
    assert_eq!(ChordPlayer::entry_at(&lane, 4, 6), Some(g));
    assert_eq!(
        ChordPlayer::entry_at(&lane, 0, 6),
        Some(ChordEntry::Rest),
        "a Rest is an entry"
    );
    assert_eq!(
        ChordPlayer::entry_at(&lane, 9, 4),
        Some(g),
        "a step past the lane is its last"
    );
    assert_eq!(ChordPlayer::entry_at(&lane, 0, 1), None, "step 1 alone is empty");
    assert_eq!(ChordPlayer::entry_at(&pattern(&[]), 0, 64), None);
}

/// A whole-number parameter is rounded into its range, and NaN reads its
/// default.
#[test]
fn whole_numbers_are_rounded_into_their_range() {
    let steps = CHORD.param_index("steps").unwrap();
    let octave = CHORD.param_index("octave").unwrap();
    assert_eq!(ChordPlayer::whole(steps, f32::NAN), 4);
    assert_eq!(ChordPlayer::whole(steps, 0.0), 1);
    assert_eq!(ChordPlayer::whole(steps, 99.0), 64);
    assert_eq!(ChordPlayer::whole(octave, -3.6), -4);
    assert_eq!(ChordPlayer::whole(octave, f32::INFINITY), 4);
}

/// Every note source starts at one voice in Legato, except Chord, which
/// starts at 8 voices in Oldest (polyphony, rule 12).
#[test]
fn every_source_but_chord_starts_at_one_voice() {
    for descriptor in crate::ALL {
        let Some(voices) = descriptor.param_index("voices") else {
            continue;
        };
        let mode = descriptor.param_index("mode").map(|m| descriptor.params[m].default);
        let voices = descriptor.params[voices].default;
        if descriptor.id == CHORD.id {
            assert_eq!((voices, mode), (8.0, Some(crate::voice::OLDEST)));
        } else {
            assert_eq!(voices, 1.0, "{}", descriptor.id);
        }
    }
}

/// The descriptor's helpers, run here as well as when the descriptor is
/// built: `input` makes a `Downmix` input, `whole` a whole-number
/// parameter, and `port_default` reads an input's fixed default.
#[test]
fn the_descriptor_helpers_build_what_chord_declares() {
    use loom_core::{PortDefault, PortRange, SignalType};
    let velocity = super::input(
        "velocity",
        "Velocity",
        "The velocity of each new note, read when it starts.",
        SignalType::Modulation,
        PortDefault::Value(1.0),
        PortRange::Span(0.0, 1.0),
    );
    let declared = &CHORD.inputs[ChordPlayer::VELOCITY_IN];
    assert_eq!(format!("{velocity:?}"), format!("{declared:?}"));
    let steps = super::whole("steps", "Steps", "How many steps the lane plays.", 1.0, 64.0, 4.0);
    assert_eq!(steps, CHORD.params[ChordPlayer::STEPS]);
    assert_eq!(ChordPlayer::port_default(ChordPlayer::VELOCITY_IN), 1.0);
    assert_eq!(ChordPlayer::port_default(ChordPlayer::SELECT_IN), 0.0);
}

/// Chord's outputs are Voice assigner's, port for port, and its pressure and
/// timbre say they are always 0.
#[test]
fn the_outputs_match_voice_assigner_and_say_what_chord_sends() {
    let assigner = &crate::voice::ASSIGN;
    let names = |d: &loom_core::ModuleDescriptor| d.outputs.iter().map(|o| (o.name, o.label)).collect::<Vec<_>>();
    assert_eq!(names(&CHORD), names(assigner));
    for (chord, theirs) in CHORD.outputs.iter().zip(assigner.outputs).take(3) {
        assert_eq!(chord.description, theirs.description);
    }
    assert_eq!(CHORD.outputs[3].description, "Always 0. Chord does not send pressure.");
    assert_eq!(CHORD.outputs[4].description, "Always 0. Chord does not send timbre.");
}
