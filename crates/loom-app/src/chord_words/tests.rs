use super::*;
use loom_core::NoteName;

/// A chord on root `root` with no voicing of its own.
fn chord(root: ChordRoot, shape: ChordShape) -> Chord {
    Chord {
        root,
        shape,
        inversion: None,
        octave_spread: None,
    }
}

/// The note `name`, as a root.
fn named(name: &str) -> ChordRoot {
    ChordRoot::Name(NoteName::parse(name).unwrap())
}

/// A named root and a named shape read as one name, and a written name
/// prints as it is written.
#[test]
fn a_named_chord_reads_as_one_name() {
    assert_eq!(chord_words(&chord(named("C"), ChordShape::Major)), "C major");
    assert_eq!(chord_words(&chord(named("Bb"), ChordShape::Seventh)), "Bb dominant 7");
    assert_eq!(
        chord_words(&chord(named("F#"), ChordShape::Min7b5)),
        "F# minor 7 flat 5"
    );
}

/// A degree or a scale shape is a list.
#[test]
fn a_degree_or_a_scale_shape_is_a_list() {
    assert_eq!(
        chord_words(&chord(ChordRoot::Degree(5), ChordShape::Scale7)),
        "degree 5, chord of 4 scale notes"
    );
    assert_eq!(
        chord_words(&chord(ChordRoot::Degree(2), ChordShape::Minor)),
        "degree 2, minor"
    );
    assert_eq!(
        chord_words(&chord(named("D"), ChordShape::Scale3)),
        "D, chord of 3 scale notes"
    );
}

/// The inversion and the spread come after the shape, and an inversion
/// or a spread of none says nothing: root position is the chord as its
/// shape gives it.
#[test]
fn the_voicing_comes_last() {
    let mut voiced = chord(named("A"), ChordShape::Minor);
    voiced.inversion = Some(1);
    voiced.octave_spread = Some(2);
    assert_eq!(chord_words(&voiced), "A minor, first inversion, spread 2 octaves");
    voiced.inversion = Some(0);
    voiced.octave_spread = Some(1);
    assert_eq!(chord_words(&voiced), "A minor, spread 1 octave");
    voiced.octave_spread = Some(0);
    assert_eq!(chord_words(&voiced), "A minor");
}

/// A name this build does not know says so: the step plays as a Continue step.
#[test]
fn an_unknown_chord_says_so() {
    assert_eq!(chord_words(&chord(ChordRoot::Unknown(3), ChordShape::Major)), UNKNOWN);
    assert_eq!(chord_words(&chord(named("C"), ChordShape::Unknown(1))), UNKNOWN);
}

/// A screen reader hears the root's sign as a word, and the rest as the
/// hover text gives it.
#[test]
fn a_spoken_chord_says_its_sign_as_a_word() {
    assert_eq!(
        spoken_chord_words(&chord(named("Bb"), ChordShape::Seventh)),
        "B flat dominant 7"
    );
    assert_eq!(
        spoken_chord_words(&chord(named("F#"), ChordShape::Minor)),
        "F sharp minor"
    );
    assert_eq!(spoken_chord_words(&chord(named("C"), ChordShape::Major)), "C major");
    assert_eq!(
        spoken_chord_words(&chord(named("Eb"), ChordShape::Scale3)),
        "E flat, chord of 3 scale notes"
    );
    assert_eq!(
        spoken_chord_words(&chord(ChordRoot::Degree(5), ChordShape::Major)),
        "degree 5, major"
    );
    assert_eq!(
        spoken_chord_words(&chord(ChordRoot::Unknown(3), ChordShape::Major)),
        UNKNOWN
    );
}

/// A Rest says "Rest", and a chord entry says its chord's words, written
/// for the hover and spoken for a screen reader.
#[test]
fn an_entry_reads_as_its_chord_or_rest() {
    assert_eq!(entry_words(&ChordEntry::Rest), "Rest");
    let c = chord(named("C"), ChordShape::Major);
    assert_eq!(entry_words(&ChordEntry::Chord(c)), chord_words(&c));
    assert_eq!(spoken_entry_words(&ChordEntry::Rest), "Rest");
    let b_flat = chord(named("Bb"), ChordShape::Major);
    assert_eq!(spoken_entry_words(&ChordEntry::Chord(b_flat)), "B flat major");
}
