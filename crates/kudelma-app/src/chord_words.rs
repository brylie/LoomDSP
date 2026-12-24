//! The chord picker's words (p2-modules.md, The chord picker): one table
//! feeds the picker's lists, a cell's hover text, and what a screen reader
//! hears, so the three never name a chord two ways. Each word has a written
//! form, which the lists and the hover text show, and a spoken form, which
//! the screen reader says: a written name prints as it is written ("Bb") and
//! is heard spoken ("B flat"), since a reader may say "Bb" as one word or as
//! two letters, and "sus2" and "6" are heard as "suspended 2" and "major 6".

use kudelma_core::{Chord, ChordEntry, ChordRoot, ChordShape, Pattern};
use std::borrow::Cow;

/// Which form of a word: the lists and the hover text show the written one,
/// and a screen reader says the spoken one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    /// As the lists and the hover text show it: "Bb", "sus2".
    Written,
    /// As a screen reader says it: "B flat", "suspended 2".
    Spoken,
}

/// A word in its two forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Word {
    /// As the lists and the hover text show it.
    pub(crate) written: &'static str,
    /// As a screen reader says it.
    pub(crate) spoken: &'static str,
}

impl Word {
    /// A word said as it is written.
    const fn same(word: &'static str) -> Self {
        Self {
            written: word,
            spoken: word,
        }
    }

    /// The word in `form`.
    pub(crate) fn get(self, form: Form) -> &'static str {
        match form {
            Form::Written => self.written,
            Form::Spoken => self.spoken,
        }
    }
}

/// Every shape this build knows, in the Shape list's order, with its words.
pub(crate) const SHAPES: [(ChordShape, Word); 14] = [
    (ChordShape::Major, Word::same("major")),
    (ChordShape::Minor, Word::same("minor")),
    (ChordShape::Dim, Word::same("diminished")),
    (ChordShape::Aug, Word::same("augmented")),
    (
        ChordShape::Sus2,
        Word {
            written: "sus2",
            spoken: "suspended 2",
        },
    ),
    (
        ChordShape::Sus4,
        Word {
            written: "sus4",
            spoken: "suspended 4",
        },
    ),
    (ChordShape::Seventh, Word::same("dominant 7")),
    (ChordShape::Maj7, Word::same("major 7")),
    (ChordShape::Min7, Word::same("minor 7")),
    (ChordShape::Dim7, Word::same("diminished 7")),
    (ChordShape::Min7b5, Word::same("minor 7 flat 5")),
    (
        ChordShape::Sixth,
        Word {
            written: "6",
            spoken: "major 6",
        },
    ),
    (ChordShape::Scale3, Word::same("scale triad")),
    (ChordShape::Scale7, Word::same("scale seventh")),
];

/// The Root list's names, one spelling for each pitch class, from C.
pub(crate) const ROOT_NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

/// The Root list's choice that clears a cell, so it goes on with the entry
/// before it.
pub(crate) const CONTINUE: &str = "Continue";

/// A Rest: the Root list's choice, and what a Rest cell says.
pub(crate) const REST: Word = Word {
    written: "Rest",
    spoken: "rest",
};

/// What a degree root is called, before its number.
const SCALE_STEP: &str = "scale step";

/// The Inversion list's choice that leaves the field out, so the module's
/// `inversion` number decides.
pub(crate) const MODULE_SETTING: &str = "module setting";

/// An inversion of 0: the chord as its shape gives it.
pub(crate) const ROOT_POSITION: &str = "root position";

/// What a chord this build cannot play says: the step plays as a Continue
/// step.
pub(crate) const UNKNOWN: &str = "unknown chord";

/// A shape's word in `form`, or `None` for one this build does not know.
pub(crate) fn shape_word(shape: ChordShape, form: Form) -> Option<&'static str> {
    SHAPES
        .iter()
        .find(|(known, _)| *known == shape)
        .map(|(_, word)| word.get(form))
}

/// A root's words in `form`: a name as written ("Bb") or spoken ("B
/// flat"), or "scale step 4". `None` for a name this build does not know.
pub(crate) fn root_word(root: ChordRoot, form: Form) -> Option<String> {
    match root {
        ChordRoot::Name(name) => Some(match form {
            Form::Written => name.to_string(),
            Form::Spoken => spoken_name(name),
        }),
        ChordRoot::Degree(degree) => Some(format!("{SCALE_STEP} {degree}")),
        ChordRoot::Unknown(_) => None,
    }
}

/// A shape's short symbol, as a cell shows it after a note name: none for
/// major ("C"), "m" ("Am"), "dim", "aug", "sus2", "sus4", "7", "maj7",
/// "m7", "dim7", "m7b5", and "6", in plain letters, so every font has them.
/// `None` for a scale shape, which no short symbol names, and for a shape
/// this build does not know.
fn shape_symbol(shape: ChordShape) -> Option<&'static str> {
    Some(match shape {
        ChordShape::Major => "",
        ChordShape::Minor => "m",
        ChordShape::Dim => "dim",
        ChordShape::Aug => "aug",
        ChordShape::Sus2 => "sus2",
        ChordShape::Sus4 => "sus4",
        ChordShape::Seventh => "7",
        ChordShape::Maj7 => "maj7",
        ChordShape::Min7 => "m7",
        ChordShape::Dim7 => "dim7",
        ChordShape::Min7b5 => "m7b5",
        ChordShape::Sixth => "6",
        ChordShape::Scale3 | ChordShape::Scale7 | ChordShape::Unknown(_) => return None,
    })
}

/// What a chord's cell shows: its short symbol ("Am", "G 7", "Fmaj7") and
/// its root alone ("A", "G", "F"), which shows where the symbol does not
/// fit. A degree shows its number ("4") either way, and a scale shape on a
/// name shows the name alone ("D"), since no short symbol names it. A
/// screen reader hears the cell's line instead ([`cell_words`]). `None`
/// for a chord this build does not know.
pub(crate) fn cell_symbol(chord: &Chord) -> Option<(String, String)> {
    match chord.root {
        ChordRoot::Degree(degree) if !chord.is_unknown() => Some((degree.to_string(), degree.to_string())),
        ChordRoot::Name(name) if !chord.is_unknown() => {
            let root = name.to_string();
            // A symbol that starts with a figure is set apart, as the
            // lists write "C 6": "C6" and "G7" read as notes in this app.
            let symbol = match shape_symbol(chord.shape) {
                None => root.clone(),
                Some(shape) if shape.starts_with(|c: char| c.is_ascii_digit()) => format!("{root} {shape}"),
                Some(shape) => format!("{root}{shape}"),
            };
            Some((symbol, root))
        }
        _ => None,
    }
}

/// A note's name as it is said: the letter, then "sharp" or "flat".
pub(crate) fn spoken_name(name: impl std::fmt::Display) -> String {
    let written = name.to_string();
    let mut letters = written.chars();
    let letter = letters.next().map(String::from).unwrap_or_default();
    match letters.as_str() {
        "#" => format!("{letter} sharp"),
        "b" => format!("{letter} flat"),
        _ => letter,
    }
}

/// An inversion's words, the same written and spoken: "module setting" when
/// the chord leaves it to the knob, "root position" for 0, then as music
/// theory names them, by how many of the lowest notes moved up an octave.
pub(crate) fn inversion_word(inversion: Option<u8>) -> Cow<'static, str> {
    match inversion {
        None => MODULE_SETTING.into(),
        Some(0) => ROOT_POSITION.into(),
        Some(1) => "first inversion".into(),
        Some(2) => "second inversion".into(),
        Some(3) => "third inversion".into(),
        Some(n) => format!("inversion {n}").into(),
    }
}

/// The Root list's choices, as written: Continue, Rest, the twelve names,
/// then "Scale step 1" up to "Scale step `scale_notes`".
pub(crate) fn root_choices(scale_notes: usize) -> Vec<String> {
    let degrees = (1..=scale_notes.min(usize::from(ChordRoot::MAX_DEGREE))).map(|degree| {
        let word = root_word(ChordRoot::Degree(degree as u8), Form::Written).unwrap_or_default();
        capitalised(&word)
    });
    [CONTINUE.to_owned(), REST.written.to_owned()]
        .into_iter()
        .chain(ROOT_NAMES.iter().map(|&name| name.to_owned()))
        .chain(degrees)
        .collect()
}

/// The Shape list's choices, as written in sentence case ("Major",
/// "Sus2", "6"), in [`SHAPES`]' order.
pub(crate) fn shape_choices() -> impl Iterator<Item = String> {
    SHAPES.iter().map(|(_, word)| capitalised(word.written))
}

/// The Inversion list's choices, in sentence case: Module setting, Root
/// position, then each inversion up to one less than `shape`'s notes. A
/// shape this build does not know offers Module setting and Root position.
pub(crate) fn inversion_choices(shape: ChordShape) -> Vec<String> {
    let highest = shape.notes().map_or(0, |notes| notes.saturating_sub(1));
    std::iter::once(None)
        .chain((0..=highest).map(|inversion| Some(inversion as u8)))
        .map(|inversion| capitalised(&inversion_word(inversion)))
        .collect()
}

/// `text` with its first letter in capitals: every word choice in a list is
/// in sentence case, so the three lists side by side match. A joined cell
/// line keeps the table's words as they are ("C major, module setting").
pub(crate) fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// A chord's root and shape: "A minor", "D scale seventh", or "scale step 4,
/// scale triad". A name reads with its shape as one name, and a degree is a
/// list. `None` when the root or the shape is a name this build does not
/// know.
fn named(chord: &Chord, form: Form) -> Option<String> {
    let root = root_word(chord.root, form)?;
    let shape = shape_word(chord.shape, form)?;
    Some(match chord.root {
        ChordRoot::Degree(_) => format!("{root}, {shape}"),
        _ => format!("{root} {shape}"),
    })
}

/// A chord's line, as the three lists show it: the root and the shape, then
/// the inversion, then the spread when the chord sets one above 0. "A minor,
/// first inversion", "C dominant 7, module setting", "scale step 4, scale
/// triad, root position". A chord this build does not know says "unknown
/// chord".
pub(crate) fn chord_words(chord: &Chord, form: Form) -> String {
    let Some(named) = named(chord, form) else {
        return UNKNOWN.to_owned();
    };
    let mut words = format!("{named}, {}", inversion_word(chord.inversion));
    if let Some(spread) = chord.octave_spread.filter(|&spread| spread > 0) {
        let octaves = if spread == 1 { "octave" } else { "octaves" };
        words.push_str(&format!(", spread {spread} {octaves}"));
    }
    words
}

/// An entry's line: a chord's [`chord_words`], or "Rest".
pub(crate) fn entry_words(entry: &ChordEntry, form: Form) -> String {
    match entry {
        ChordEntry::Chord(chord) => chord_words(chord, form),
        ChordEntry::Rest => REST.get(form).to_owned(),
    }
}

/// What step `step` of chord lane `lane` says, in a lane of `steps` steps:
/// its own entry's line, or, for an empty cell, what it plays by
/// [`Pattern::chord_entry_at`]: "continues A minor" after a chord, "plays
/// nothing, after a rest" after a Rest, and "plays nothing, no chord before
/// it" when the lane has no entry. `steps` is the base `steps` value, so
/// while a modulation moves it the words may name another entry than the one
/// playing (p2-modules.md, The chord picker).
pub(crate) fn cell_words(pattern: &Pattern, lane: usize, step: usize, steps: usize, form: Form) -> String {
    let before = || pattern.chord_entry_at(lane, step, steps);
    match pattern.chord(lane, step) {
        // A cell past the length plays nothing: it says what it holds.
        Some(entry) if step >= steps && !entry.is_unknown() => entry_words(&entry, form),
        _ if step >= steps => "empty".to_owned(),
        // A chord this build does not know plays as a Continue step, so it
        // says what plays.
        Some(entry) if entry.is_unknown() => match before() {
            Some(ChordEntry::Chord(chord)) => format!("{UNKNOWN}, {}", continues(&chord, form)),
            _ => format!("{UNKNOWN}, plays nothing"),
        },
        Some(entry) => entry_words(&entry, form),
        None => match before() {
            Some(ChordEntry::Chord(chord)) => continues(&chord, form),
            Some(ChordEntry::Rest) => "plays nothing, after a rest".to_owned(),
            None => "plays nothing, no chord before it".to_owned(),
        },
    }
}

/// "continues A minor": the root and the shape of the chord a cell goes on
/// with. [`Pattern::chord_entry_at`] passes over a chord this build does
/// not know, so `chord` is one it knows.
fn continues(chord: &Chord, form: Form) -> String {
    format!("continues {}", named(chord, form).unwrap_or_else(|| UNKNOWN.to_owned()))
}

/// What a pick says when a smaller shape lowered the cell's inversion:
/// "Inversion lowered to second inversion". `None` when the inversion is
/// the same.
pub(crate) fn lowered(before: &Chord, after: &Chord) -> Option<String> {
    (before.inversion != after.inversion && after.inversion < before.inversion)
        .then(|| format!("Inversion lowered to {}", inversion_word(after.inversion)))
}

#[cfg(test)]
mod tests;
