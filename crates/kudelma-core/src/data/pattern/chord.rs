//! Chord symbols. A module turns them into pitches when the patch plays
//! (`docs/design/module-data.md`, Chords; `docs/learn/notes-and-chords.md`).

use crate::data::Cut;
use kudelma_theory::chord::{Root, Shape, intervals};

/// A chord as it is written: a root, a shape, and a voicing. It holds no text,
/// so the audio thread can copy it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    /// The note the shape starts from.
    pub root: ChordRoot,
    /// Which notes it has.
    pub shape: ChordShape,
    /// How many of the lowest notes are moved up an octave. `None` follows the
    /// module's own setting.
    pub inversion: Option<u8>,
    /// Over how many more octaves the notes are spread. `None` follows the
    /// module's own setting.
    pub octave_spread: Option<u8>,
}

/// What one step of a chord lane holds. An empty step, `None` in the lane,
/// goes on with the entry before it (`docs/design/module-data.md`, Chords).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordEntry {
    /// A chord.
    Chord(Chord),
    /// Silence until the next entry.
    Rest,
}

impl ChordEntry {
    /// The chord, or `None` for a Rest.
    pub fn chord(self) -> Option<Chord> {
        match self {
            Self::Chord(chord) => Some(chord),
            Self::Rest => None,
        }
    }

    /// True when it holds a root or a shape this build does not know, so it
    /// plays as a Continue step.
    pub fn is_unknown(self) -> bool {
        self.chord().is_some_and(Chord::is_unknown)
    }

    /// The entry with every number in its range.
    pub(super) fn limited(self, cut: &mut Cut) -> Self {
        match self {
            Self::Chord(chord) => Self::Chord(chord.limited(cut)),
            Self::Rest => Self::Rest,
        }
    }

    /// The numbers of the names it holds that this build does not know.
    pub(super) fn unknown_names(&mut self) -> impl Iterator<Item = &mut u16> {
        let chord = match self {
            Self::Chord(chord) => Some(chord),
            Self::Rest => None,
        };
        chord.into_iter().flat_map(Chord::unknown_names)
    }
}

impl From<Chord> for ChordEntry {
    fn from(chord: Chord) -> Self {
        Self::Chord(chord)
    }
}

/// The root of a [`Chord`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordRoot {
    /// A note, in any octave.
    Name(NoteName),
    /// A step of the patch scale, from 1 to [`ChordRoot::MAX_DEGREE`].
    Degree(u8),
    /// A name this build does not know: [`Pattern::name`](super::Pattern::name).
    /// The step plays as a Continue step: the entry before it goes on.
    Unknown(u16),
}

impl ChordRoot {
    /// The highest step of a scale: a tuning has at most 64 classes.
    pub const MAX_DEGREE: u8 = 64;

    /// The root as music theory resolves it. `None` for a name this build
    /// does not know.
    pub fn theory(self) -> Option<Root> {
        match self {
            Self::Name(name) => Some(Root::Name { semitone: name.class() }),
            Self::Degree(degree) => Some(Root::Degree(degree)),
            Self::Unknown(_) => None,
        }
    }
}

/// A note's name as the player wrote it: Bb stays Bb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteName {
    /// 0 for A to 6 for G.
    letter: u8,
    /// 1 for a sharp, -1 for a flat.
    accidental: i8,
}

impl NoteName {
    /// The pitch class of each letter from A, in semitones above C.
    const CLASSES: [i8; 7] = [9, 11, 0, 2, 4, 5, 7];

    /// The name that `text` is: a letter from A to G, alone or with `#` or `b`.
    pub fn parse(text: &str) -> Option<Self> {
        let (letter, accidental) = match *text.as_bytes() {
            [letter] => (letter, 0),
            [letter, b'#'] => (letter, 1),
            [letter, b'b'] => (letter, -1),
            _ => return None,
        };
        (b'A'..=b'G').contains(&letter).then(|| Self {
            letter: letter - b'A',
            accidental,
        })
    }

    /// The pitch class in semitones above C, from 0 to 11.
    pub fn class(self) -> u8 {
        (Self::CLASSES[usize::from(self.letter)] + self.accidental).rem_euclid(12) as u8
    }
}

/// The name as it is written.
impl std::fmt::Display for NoteName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let accidental = match self.accidental {
            1 => "#",
            -1 => "b",
            _ => "",
        };
        write!(f, "{}{accidental}", char::from(b'A' + self.letter))
    }
}

/// Which notes a [`Chord`] has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordShape {
    /// Semitones 0 4 7.
    Major,
    /// Semitones 0 3 7.
    Minor,
    /// Semitones 0 3 6.
    Dim,
    /// Semitones 0 4 8.
    Aug,
    /// Semitones 0 2 7.
    Sus2,
    /// Semitones 0 5 7.
    Sus4,
    /// Semitones 0 4 7 10.
    Seventh,
    /// Semitones 0 4 7 11.
    Maj7,
    /// Semitones 0 3 7 10.
    Min7,
    /// Semitones 0 3 6 9.
    Dim7,
    /// Semitones 0 3 6 10.
    Min7b5,
    /// Semitones 0 4 7 9.
    Sixth,
    /// Three notes of the patch scale, every other one from the root.
    Scale3,
    /// Four notes of the patch scale, every other one from the root.
    Scale7,
    /// A name this build does not know: [`Pattern::name`](super::Pattern::name).
    /// The step plays as a Continue step: the entry before it goes on.
    Unknown(u16),
}

impl ChordShape {
    /// Every shape this build knows, with its name in a patch, and its
    /// semitones above the root. Scale shapes have none: the patch scale gives
    /// their notes.
    const KNOWN: [(Self, &str, &[u8]); 14] = [
        (Self::Major, "major", intervals::MAJOR),
        (Self::Minor, "minor", intervals::MINOR),
        (Self::Dim, "dim", intervals::DIM),
        (Self::Aug, "aug", intervals::AUG),
        (Self::Sus2, "sus2", intervals::SUS2),
        (Self::Sus4, "sus4", intervals::SUS4),
        (Self::Seventh, "7", intervals::SEVENTH),
        (Self::Maj7, "maj7", intervals::MAJ7),
        (Self::Min7, "min7", intervals::MIN7),
        (Self::Dim7, "dim7", intervals::DIM7),
        (Self::Min7b5, "min7b5", intervals::MIN7B5),
        (Self::Sixth, "6", intervals::SIXTH),
        (Self::Scale3, "scale3", &[]),
        (Self::Scale7, "scale7", &[]),
    ];

    /// The shape with this name in a patch.
    pub fn parse(name: &str) -> Option<Self> {
        let found = Self::KNOWN.iter().find(|(_, known, _)| *known == name);
        found.map(|&(shape, ..)| shape)
    }

    /// The shape's entry in [`Self::KNOWN`].
    fn known(self) -> Option<&'static (Self, &'static str, &'static [u8])> {
        Self::KNOWN.iter().find(|(shape, ..)| *shape == self)
    }

    /// Its name in a patch. `None` for a name this build does not know.
    pub fn name(self) -> Option<&'static str> {
        self.known().map(|&(_, name, _)| name)
    }

    /// Its notes in semitones above the root. Empty for a shape that follows
    /// the scale, and for one this build does not know.
    pub fn semitones(self) -> &'static [u8] {
        self.known().map_or(&[], |&(.., semitones)| semitones)
    }

    /// The shape as music theory resolves it. `None` for a name this build
    /// does not know.
    pub fn theory(self) -> Option<Shape> {
        match self {
            Self::Scale3 => Some(Shape::ScaleStack { notes: 3 }),
            Self::Scale7 => Some(Shape::ScaleStack { notes: 4 }),
            Self::Unknown(_) => None,
            known => Some(Shape::Intervals(known.semitones())),
        }
    }

    /// How many notes it has. `None` for a name this build does not know.
    pub fn notes(self) -> Option<usize> {
        match self {
            Self::Scale3 => Some(3),
            Self::Scale7 => Some(4),
            Self::Unknown(_) => None,
            known => Some(known.semitones().len()),
        }
    }
}

impl Chord {
    /// Most octaves a chord is spread over.
    pub const MAX_SPREAD: u8 = 3;

    /// True when its root or its shape is a name this build does not know.
    pub fn is_unknown(self) -> bool {
        matches!(self.root, ChordRoot::Unknown(_)) || matches!(self.shape, ChordShape::Unknown(_))
    }

    /// The chord with `shape`, and its inversion lowered to the shape's top
    /// when the new shape has fewer notes (second inversion for a triad). A
    /// larger shape keeps the inversion, and does not bring back one an
    /// earlier pick lowered (p2-modules.md, The chord picker).
    pub fn with_shape(self, shape: ChordShape) -> Self {
        Self {
            shape,
            inversion: match (self.inversion, shape.notes()) {
                (Some(inversion), Some(notes)) => Some(inversion.min(notes.saturating_sub(1) as u8)),
                (inversion, _) => inversion,
            },
            ..self
        }
    }

    /// The chord with every number in its range. The inversion of a shape this
    /// build does not know is kept as it is.
    pub(super) fn limited(self, cut: &mut Cut) -> Self {
        let mut limit = |value: u8, min: u8, max: u8| cut.limit(value.into(), min.into(), max.into()) as u8;
        Self {
            root: match self.root {
                ChordRoot::Degree(degree) => ChordRoot::Degree(limit(degree, 1, ChordRoot::MAX_DEGREE)),
                other => other,
            },
            shape: self.shape,
            inversion: self.inversion.map(|inversion| match self.shape.notes() {
                Some(notes) => limit(inversion, 0, notes as u8 - 1),
                None => inversion,
            }),
            octave_spread: self.octave_spread.map(|spread| limit(spread, 0, Self::MAX_SPREAD)),
        }
    }

    /// The numbers of the names it holds that this build does not know.
    pub(super) fn unknown_names(&mut self) -> impl Iterator<Item = &mut u16> {
        let root = match &mut self.root {
            ChordRoot::Unknown(number) => Some(number),
            _ => None,
        };
        let shape = match &mut self.shape {
            ChordShape::Unknown(number) => Some(number),
            _ => None,
        };
        root.into_iter().chain(shape)
    }
}

#[cfg(test)]
mod tests;
