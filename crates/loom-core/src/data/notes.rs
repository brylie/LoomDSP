//! Note data: a clip of notes, and which of them start and end on a frame
//! (`docs/design/module-data.md`, Notes).

use super::Cut;

mod player;
pub use player::{NoteEvent, NotePlayer, Playing};

/// One note of a clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    /// 0.1 per octave, as on a cable, from -[`Note::MAX_PITCH`] to it.
    pub pitch: f32,
    /// In beats from the start of the loop, 0 or more.
    pub start: f32,
    /// In beats, 0 or more.
    pub length: f32,
    /// From 0 to 1.
    pub velocity: f32,
    /// How likely the note plays, from 0 to 1.
    pub chance: f32,
}

impl Note {
    /// The furthest pitch from middle C, the same limit that samples have.
    pub const MAX_PITCH: f32 = 1000.0;

    /// The chance of a note that gives none.
    pub const DEFAULT_CHANCE: f32 = 1.0;

    /// The note with every number in its range.
    fn limited(self, cut: &mut Cut) -> Self {
        Self {
            pitch: cut.limit(self.pitch, -Self::MAX_PITCH, Self::MAX_PITCH),
            start: cut.limit(self.start, 0.0, f32::MAX),
            length: cut.limit(self.length, 0.0, f32::MAX),
            velocity: cut.limit(self.velocity, 0.0, 1.0),
            chance: cut.limit(self.chance, 0.0, 1.0),
        }
    }
}

/// A clip of notes. It has at most [`Notes::MAX_NOTES`] of them, and all their
/// numbers are in range, so a module can read it without a check.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Notes {
    /// In the order the player stored them.
    notes: Vec<Note>,
}

impl Notes {
    /// Most notes in a clip.
    pub const MAX_NOTES: usize = 1024;

    /// A clip with no notes.
    pub const fn empty() -> Self {
        Self { notes: Vec::new() }
    }

    /// The clip of `notes`, cut to fit, with what that changed. Control thread
    /// only, as it allocates.
    pub fn new(mut notes: Vec<Note>) -> (Self, Cut) {
        let mut cut = Cut {
            notes: notes.len().saturating_sub(Self::MAX_NOTES),
            ..Cut::default()
        };
        notes.truncate(Self::MAX_NOTES);
        for note in &mut notes {
            *note = note.limited(&mut cut);
        }
        (Self { notes }, cut)
    }

    /// The notes, in the order they are stored.
    #[inline]
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }
}

#[cfg(test)]
mod tests;
