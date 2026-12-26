//! Chord Parts' read-out: what each part holds, for its face
//! (module-faces.md, The part cells; telemetry.md, Module read-outs).

use super::PARTS_COUNT;
use kudelma_core::{PartCells, PartsDraw, VoiceCell};

/// The words before the parts: how many notes are held in all.
const HEAD: usize = 1;
/// The words of one part: its pitch, then its count of starts, times two,
/// plus one while it holds a note.
const EACH: usize = 2;
/// How many words the read-out has.
const PART_WORDS: usize = HEAD + EACH * PARTS_COUNT;

/// Chord Parts' face, read from a [`PartRows`]. The top part's pitch is
/// the first output.
pub(crate) const DRAW: PartsDraw = PartsDraw {
    words: PART_WORDS,
    read,
    first: 0,
};

/// What each part holds, as the audio thread keeps it: a fixed size, so
/// nothing here allocates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PartRows {
    /// How many notes are held in all on the last frame.
    notes: usize,
    /// Whether each part holds a note on the last frame, Bass first.
    held: [bool; PARTS_COUNT],
    /// How many notes each part took. The screen reads some 30 times a
    /// second, so a short note can start and end between two reads: its
    /// count moves all the same.
    starts: [u32; PARTS_COUNT],
    /// Each part's pitch: the note it holds, or the last one.
    pitches: [f32; PARTS_COUNT],
    /// Moves on with every change, and never goes back.
    version: u32,
}

impl PartRows {
    /// Parts that have held no note, each at `start`, the pitch its output
    /// holds before its first note.
    pub(crate) const fn new(start: f32) -> Self {
        Self {
            notes: 0,
            held: [false; PARTS_COUNT],
            starts: [0; PARTS_COUNT],
            pitches: [start; PARTS_COUNT],
            version: 0,
        }
    }

    /// The parts with no note and no starts, as [`Self::new`] makes them,
    /// with the version moved on, never back, so the screen reads them.
    pub(crate) const fn cleared(self, start: f32) -> Self {
        Self {
            version: self.version.wrapping_add(1),
            ..Self::new(start)
        }
    }

    /// Takes one frame: `notes` held in all, and for each part, Bass first,
    /// the pitch of the note it holds, if any. A part takes a new note when
    /// it had none or its pitch moved; it keeps its last pitch when it has
    /// none.
    pub(crate) fn frame(&mut self, notes: usize, parts: [Option<f32>; PARTS_COUNT]) {
        let mut moved = notes != self.notes;
        self.notes = notes;
        for (part, note) in parts.into_iter().enumerate() {
            let held = note.is_some();
            if let Some(pitch) = note
                && (!self.held[part] || pitch.to_bits() != self.pitches[part].to_bits())
            {
                self.starts[part] = self.starts[part].wrapping_add(1);
                self.pitches[part] = pitch;
                moved = true;
            }
            moved |= held != self.held[part];
            self.held[part] = held;
        }
        if moved {
            self.version = self.version.wrapping_add(1);
        }
    }

    /// What `Module::readout_version` gives.
    pub(crate) fn version(&self) -> u32 {
        self.version
    }

    /// Writes the parts into `words`, [`PART_WORDS`] of them.
    pub(crate) fn write(&self, words: &mut [u32]) {
        let Some((head, rows)) = words.split_first_mut() else {
            return;
        };
        *head = self.notes as u32;
        for (part, word) in rows.as_chunks_mut::<EACH>().0.iter_mut().take(PARTS_COUNT).enumerate() {
            word[0] = self.pitches[part].to_bits();
            word[1] = self.starts[part] << 1 | u32::from(self.held[part]);
        }
    }
}

/// The parts in `words`, which [`PartRows::write`] wrote. Words that are
/// too few, or all 0 before the module has run, give parts with no note.
pub(crate) fn read(words: &[u32]) -> PartCells {
    let Some((&notes, rows)) = words.split_first() else {
        return PartCells::default();
    };
    let mut read = PartCells {
        notes: notes as usize,
        ..PartCells::default()
    };
    for (cell, word) in read.parts.iter_mut().zip(rows.as_chunks::<EACH>().0) {
        let starts = word[1] >> 1;
        *cell = VoiceCell {
            held: word[1] & 1 == 1,
            starts,
            pitch: Some(f32::from_bits(word[0])).filter(|pitch| starts > 0 && pitch.is_finite()),
        };
    }
    read
}
