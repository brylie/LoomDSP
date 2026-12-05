//! A chord in words, as a step grid's hover text gives it
//! (panel-widgets.md, Step grid, Hover text): the root, the shape, then the
//! inversion and the spread. A written name prints as it is written ("Bb").

use loom_core::{Chord, ChordEntry, ChordRoot, ChordShape};

/// The words for one entry of a chord lane: a chord's words, or "Rest".
pub(crate) fn entry_words(entry: &ChordEntry) -> String {
    match entry {
        ChordEntry::Chord(chord) => chord_words(chord),
        ChordEntry::Rest => REST.to_owned(),
    }
}

/// What a Rest says (p2-modules.md, The chord picker).
pub(crate) const REST: &str = "Rest";

/// The words for `chord`: "C major", "Bb dominant 7, first inversion",
/// "degree 5, chord of 4 scale notes, spread 2 octaves". A root or a shape
/// this build does not know gives "unknown chord": the step plays as a
/// Continue step.
pub(crate) fn chord_words(chord: &Chord) -> String {
    let root = match chord.root {
        ChordRoot::Name(name) => name.to_string(),
        ChordRoot::Degree(degree) => format!("degree {degree}"),
        ChordRoot::Unknown(_) => return UNKNOWN.to_owned(),
    };
    let Some(shape) = shape_words(chord.shape) else {
        return UNKNOWN.to_owned();
    };
    // A note name reads with its shape as one name ("C major"); a degree
    // or a scale shape is a list ("degree 5, major").
    let named = matches!(chord.root, ChordRoot::Name(_)) && !chord.shape.semitones().is_empty();
    let mut words = if named {
        format!("{root} {shape}")
    } else {
        format!("{root}, {shape}")
    };
    // Root position is the chord as its shape gives it, so an inversion of
    // 0 says nothing, as a spread of 0 does: "C major" stays "C major".
    if let Some(inversion) = chord.inversion.filter(|&inversion| inversion > 0) {
        words.push_str(", ");
        words.push_str(inversion_words(inversion).as_ref());
    }
    if let Some(spread) = chord.octave_spread.filter(|&spread| spread > 0) {
        let octaves = if spread == 1 { "octave" } else { "octaves" };
        words.push_str(&format!(", spread {spread} {octaves}"));
    }
    words
}

/// What a chord this build cannot play says.
pub(crate) const UNKNOWN: &str = "unknown chord";

/// A shape's words, or `None` for one this build does not know.
fn shape_words(shape: ChordShape) -> Option<&'static str> {
    Some(match shape {
        ChordShape::Major => "major",
        ChordShape::Minor => "minor",
        ChordShape::Dim => "diminished",
        ChordShape::Aug => "augmented",
        ChordShape::Sus2 => "suspended 2",
        ChordShape::Sus4 => "suspended 4",
        ChordShape::Seventh => "dominant 7",
        ChordShape::Maj7 => "major 7",
        ChordShape::Min7 => "minor 7",
        ChordShape::Dim7 => "diminished 7",
        ChordShape::Min7b5 => "minor 7 flat 5",
        ChordShape::Sixth => "major 6",
        ChordShape::Scale3 => "chord of 3 scale notes",
        ChordShape::Scale7 => "chord of 4 scale notes",
        ChordShape::Unknown(_) => return None,
    })
}

/// An inversion's words, as music theory names them: how many of the
/// lowest notes moved up an octave. Never 0, which says nothing.
fn inversion_words(inversion: u8) -> std::borrow::Cow<'static, str> {
    match inversion {
        1 => "first inversion".into(),
        2 => "second inversion".into(),
        3 => "third inversion".into(),
        n => format!("inversion {n}").into(),
    }
}

#[cfg(test)]
mod tests;
