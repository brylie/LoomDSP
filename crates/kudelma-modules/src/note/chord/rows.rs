//! The lane's voice-leading rows, kept between step entries, so an entry
//! voices only the steps no entry has voiced yet (`docs/design/p2-modules.md`,
//! Chord Sequencer, Voice leading, the cost).
//!
//! A step's voicing depends only on the lane up to it, the module's octave
//! and inversion, the tuning and the scale, so the row before each step can
//! be kept. Spread is left out: the row is measured on close voicings,
//! before spread.

use super::MAX_STEPS;
use kudelma_core::scale::{Scale, Tuning};
use kudelma_core::{ChordEntry, Pattern};
use kudelma_theory::chord::Voicing;
use kudelma_theory::chord::lead::Leading;

/// What every kept row was voiced with. A change of any part voices the
/// lane again from the anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Key {
    /// The module's `octave`, a whole number.
    octave: i8,
    /// The module's `inversion`, a whole number, which the anchor uses when
    /// its step has none.
    inversion: u8,
    /// The tuning. Compared only at a step entry, never per frame.
    tuning: Tuning,
    /// The scale, its root and classes.
    scale: Scale,
}

/// The rows before each step of the lane, filled as steps are entered.
/// Fixed in size and made on the control thread, so the audio thread only
/// copies it.
#[derive(Clone, Debug)]
pub(super) struct Rows {
    /// What the rows were voiced with; `None` before the first entry.
    key: Option<Key>,
    /// `rows[at]` is the row before step `at`: `rows[0]` has no chord yet.
    rows: [Leading; MAX_STEPS + 1],
    /// The entry each voiced step had when it was voiced.
    seen: [Option<ChordEntry>; MAX_STEPS],
    /// How many steps are voiced: `rows[..=voiced]` hold.
    voiced: usize,
}

impl Rows {
    /// No step voiced yet.
    pub(super) const fn new() -> Self {
        Self {
            key: None,
            rows: [Leading::new(); MAX_STEPS + 1],
            seen: [None; MAX_STEPS],
            voiced: 0,
        }
    }

    /// The row before step `own` of `pattern`: the lane's chords from the
    /// anchor up to the one before `own`, voiced with `voicing`, `tuning` and
    /// `scale`. A change of the octave, the inversion, the tuning or the
    /// scale voices again from the anchor; an edit of step `k` voices again
    /// from `k`. Only the steps not yet voiced are voiced, so no entry does
    /// more than one from the anchor would. Never allocates.
    pub(super) fn before(
        &mut self,
        pattern: &Pattern,
        own: usize,
        voicing: Voicing,
        tuning: &Tuning,
        scale: Scale,
    ) -> Leading {
        let own = own.min(MAX_STEPS - 1);
        let key = Key {
            octave: voicing.octave,
            inversion: voicing.inversion,
            tuning: *tuning,
            scale,
        };
        if self.key != Some(key) {
            self.key = Some(key);
            self.voiced = 0;
        }
        // An edit sets the rows back to the first step that changed.
        if let Some(changed) = (0..self.voiced.min(own)).find(|&at| pattern.chord(0, at) != self.seen[at]) {
            self.voiced = changed;
        }
        while self.voiced < own {
            let at = self.voiced;
            let entry = pattern.chord(0, at);
            let mut row = self.rows[at];
            // As the lane is voiced from the anchor: rests, empty steps, and
            // chords this build does not know are passed over.
            if let Some(chord) = entry.filter(|entry| !entry.is_unknown()).and_then(ChordEntry::chord)
                && let (Some(root), Some(shape)) = (chord.root.theory(), chord.shape.theory())
            {
                // Spread opens only the pitches the step plays, never the
                // row, so the module's spread stands in for every step's.
                let _ = row.next(root, shape, voicing, chord.inversion, tuning, scale);
            }
            self.seen[at] = entry;
            self.rows[at + 1] = row;
            self.voiced += 1;
        }
        self.rows[own]
    }
}

#[cfg(test)]
mod tests;
