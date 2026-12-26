//! Chords: turning a root, a shape, and a voicing into the pitches a chord
//! plays (TH-CHORD-02 resolution, TH-CHORD-04 inversions, TH-CHORD-06
//! voicings; ADR-0067).
//!
//! The rules are those of the Chord module's specification
//! (`docs/design/p2-modules.md`, Chord, Resolving a chord), in this order:
//!
//! 1. **The root.** A name is a 12-note pitch, moved to its nearest class of
//!    the tuning. A degree is a step of the scale, counted by
//!    [`Scale::step`], the rule every module that counts scale steps shares.
//! 2. **The shape.** Interval shapes add 100 cents per semitone to the root's
//!    12-note cents for a name, or to its class's cents for a degree, and each
//!    note then moves to its nearest class. Scale stacks take every other
//!    note of the scale, counted from the root, or from the scale note below
//!    it when it is not in, and the root keeps its own note.
//! 3. **`octave`** moves every note by whole periods of the tuning.
//! 4. **Inversion** moves the lowest notes up one period.
//! 5. **Spread** moves note `i` of `n`, lowest first, up
//!    `(i mod 2) + floor(i × (s − 1) / (n − 1))` periods.
//! 6. **The fold** moves a note above pitch 0.5 down, and one below −0.5 up,
//!    by whole periods, computed with no loop.
//! 7. **Merge** equal pitches, then order them from the highest.
//!
//! [`lead`] chooses steps 3 and 4 from the chord before, for a row of chords.
//!
//! Chord qualities and inversion follow the common practice of tonal harmony:
//! S. Kostka, D. Payne, B. Almén, *Tonal Harmony*, 8th edition (McGraw-Hill,
//! 2018), chapter 3, "Introduction to Triads and Seventh Chords"; and E.
//! Aldwell, C. Schachter, A. Cadwallader, *Harmony and Voice Leading*, 5th
//! edition (Cengage, 2019), on triads, seventh chords, inversion, and close
//! and open position. The snap in tunings without 12 notes, the count from the
//! scale note below a root that is not in, the spread formula, the fold, and
//! the merge are the specification's own.

use crate::scale::Scale;
use crate::snap::{self, Note};
use crate::tuning::Tuning;

/// The most notes a chord has: a seventh chord's four.
pub const MAX_NOTES: usize = 4;

/// Cents of one 12-note semitone.
const SEMITONE_CENTS: f64 = 100.0;

/// The highest pitch a chord note is folded to, in cents: pitch 0.5, the top
/// of the span that port ranges declare for pitch.
const FOLD_CENTS: f64 = 6_000.0;

/// How many periods from pitch 0 a cabled root may be before it is taken to
/// its place in one period: far past the pitch range, and far inside what an
/// `i32` octave count holds.
const FAR_PERIODS: f64 = 1.0e6;

/// The interval shapes, in semitones above the root (module-data.md, Chords).
pub mod intervals {
    /// A major triad.
    pub const MAJOR: &[u8] = &[0, 4, 7];
    /// A minor triad.
    pub const MINOR: &[u8] = &[0, 3, 7];
    /// A diminished triad.
    pub const DIM: &[u8] = &[0, 3, 6];
    /// An augmented triad.
    pub const AUG: &[u8] = &[0, 4, 8];
    /// A suspended second.
    pub const SUS2: &[u8] = &[0, 2, 7];
    /// A suspended fourth.
    pub const SUS4: &[u8] = &[0, 5, 7];
    /// A dominant seventh.
    pub const SEVENTH: &[u8] = &[0, 4, 7, 10];
    /// A major seventh.
    pub const MAJ7: &[u8] = &[0, 4, 7, 11];
    /// A minor seventh.
    pub const MIN7: &[u8] = &[0, 3, 7, 10];
    /// A diminished seventh.
    pub const DIM7: &[u8] = &[0, 3, 6, 9];
    /// A half-diminished seventh: minor seventh flat five.
    pub const MIN7B5: &[u8] = &[0, 3, 6, 10];
    /// A major sixth.
    pub const SIXTH: &[u8] = &[0, 4, 7, 9];

    /// Every interval shape.
    pub const ALL: [&[u8]; 12] = [
        MAJOR,
        MINOR,
        DIM,
        AUG,
        SUS2,
        SUS4,
        SEVENTH,
        MAJ7,
        MIN7,
        DIM7,
        MIN7B5,
        SIXTH,
    ];
}

/// The root of a chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Root {
    /// A 12-note pitch: `semitone` steps of 100 cents above class 0.
    Name {
        /// Semitones above C, 0 to 11.
        semitone: u8,
    },
    /// Step `n` of the scale, the scale's root being 1.
    Degree(u8),
}

/// Which notes a chord has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Fixed intervals in semitones above the root, such as
    /// [`intervals::MAJOR`]. Past [`MAX_NOTES`] intervals, the rest are left
    /// out.
    Intervals(&'static [u8]),
    /// Every other note of the scale from the root: 3 notes make a triad, 4 a
    /// seventh chord. At most [`MAX_NOTES`].
    ScaleStack {
        /// How many notes.
        notes: u8,
    },
}

/// How a chord's notes are placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Voicing {
    /// Periods every note moves, up or down.
    pub octave: i8,
    /// How many of the lowest notes move up one period, at most one less than
    /// the notes.
    pub inversion: u8,
    /// How far the notes open over the periods, 0 for close position.
    pub spread: u8,
    /// Which notes drop one period after inversion, counted from the top.
    pub drop: Drop,
}

/// A drop voicing: notes of the close voicing, counted from the top, that
/// move down one period. It opens a close chord as an arranger does for four
/// voices, and keeps the top note (p2-modules.md, Chord, The voicing).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drop {
    /// No note moves.
    #[default]
    None,
    /// The second note from the top, on a chord of 3 or 4 notes.
    Two,
    /// The third note from the top, on a chord of 4 notes.
    Three,
    /// The second and the fourth notes from the top, on a chord of 4 notes.
    TwoAndFour,
}

impl Drop {
    /// The drops in the order the `drop` list offers them.
    pub const ALL: [Self; 4] = [Self::None, Self::Two, Self::Three, Self::TwoAndFour];

    /// The fewest notes a shape needs for this drop to move a note.
    #[must_use]
    #[inline]
    pub const fn needs(self) -> usize {
        match self {
            Self::None => 0,
            Self::Two => 3,
            Self::Three | Self::TwoAndFour => 4,
        }
    }

    /// The places from the top this drop moves, 1 being the top note.
    const fn places_from_top(self) -> &'static [usize] {
        match self {
            Self::None => &[],
            Self::Two => &[2],
            Self::Three => &[3],
            Self::TwoAndFour => &[2, 4],
        }
    }
}

/// The pitches of a resolved chord, from the highest, with no two equal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pitches {
    /// The pitches; only the first `len` are used.
    pitches: [f32; MAX_NOTES],
    /// How many are used.
    len: usize,
}

impl Pitches {
    /// The pitches, from the highest, in Kudelma's units.
    #[inline]
    pub fn as_slice(&self) -> &[f32] {
        &self.pitches[..self.len]
    }

    /// True when `pitch` is one of them, compared by its bits.
    #[inline]
    pub fn contains(&self, pitch: f32) -> bool {
        self.as_slice().iter().any(|p| p.to_bits() == pitch.to_bits())
    }
}

/// The pitches of the chord of `root` and `shape` with `voicing`, in `tuning`
/// and `scale`. A scale with no class in counts as chromatic. Never panics
/// and never allocates.
#[must_use]
#[inline]
pub fn resolve(root: Root, shape: Shape, voicing: Voicing, tuning: &Tuning, scale: Scale) -> Pitches {
    let Some(mut close) = Close::of(root, shape, voicing.octave, tuning, scale) else {
        return Pitches::default();
    };
    close.invert(voicing.inversion, tuning);
    close.drop(voicing.drop, tuning);
    close.finish(voicing.spread, tuning)
}

/// The chord of `shape` with `voicing` on a root at any `pitch`, in
/// `tuning`, with no scale (p2-modules.md, Chord, The root). The chord is
/// built on the class nearest to `pitch`, the lower one on an exact tie, as on
/// a scale step, then moved by `pitch`'s distance from that class, so a root
/// that glides moves every note smoothly. `voicing.octave` moves it too.
/// Empty for a pitch that is not finite. Never panics and never allocates.
#[must_use]
#[inline]
pub fn resolve_from_pitch(pitch: f32, shape: Shape, voicing: Voicing, tuning: &Tuning) -> Pitches {
    let cents = snap::cents_of_pitch(pitch);
    // Every note folds into the pitch range by whole periods, so a root past
    // any octave an `i32` counts gives the chord of its place in one period.
    // Take that place first, so no octave count saturates.
    let period = tuning.period_cents();
    let cents = if cents.abs() > FAR_PERIODS * period {
        cents.rem_euclid(period)
    } else {
        cents
    };
    let Some(root) = snap::nearest(tuning, Scale::CHROMATIC, cents) else {
        return Pitches::default();
    };
    let base = root.cents(tuning);
    let mut notes = [Note { class: 0, octave: 0 }; MAX_NOTES];
    let Some(len) = shape_notes(root, base, shape, tuning, Scale::CHROMATIC, &mut notes) else {
        return Pitches::default();
    };
    let mut close = Close { notes, len };
    close.shift(voicing.octave.into());
    sort_up(close.used(), tuning);
    close.invert(voicing.inversion, tuning);
    close.drop(voicing.drop, tuning);
    close.finish_at(voicing.spread, cents - base, tuning)
}

/// A chord's notes in close position, from the lowest: the steps of
/// [`resolve`] before spread, which voice leading chooses among
/// ([`lead`]).
#[derive(Clone, Copy, Debug)]
struct Close {
    /// The notes; only the first `len` are used.
    notes: [Note; MAX_NOTES],
    /// How many notes.
    len: usize,
}

impl Close {
    /// The notes of `root` and `shape`, moved `octave` periods, in root
    /// position. `None` when the tuning has no class to snap to.
    fn of(root: Root, shape: Shape, octave: i8, tuning: &Tuning, scale: Scale) -> Option<Self> {
        let count = tuning.count();
        let scale = if scale.fit(count).bits() == 0 {
            Scale::new(scale.root() as u8, u64::MAX)
        } else {
            scale
        };
        let mut notes = [Note { class: 0, octave: 0 }; MAX_NOTES];
        let len = notes_of(root, shape, tuning, scale, &mut notes)?;
        let mut close = Self { notes, len };
        close.shift(octave.into());
        sort_up(close.used(), tuning);
        Some(close)
    }

    /// The notes in use.
    fn used(&mut self) -> &mut [Note] {
        &mut self.notes[..self.len]
    }

    /// Moves every note by `periods` whole periods.
    fn shift(&mut self, periods: i32) {
        for note in self.used() {
            note.octave = note.octave.saturating_add(periods);
        }
    }

    /// Moves the lowest `inversion` notes up one period, at most one less
    /// than the notes, and sorts them again.
    fn invert(&mut self, inversion: u8, tuning: &Tuning) {
        let inversion = usize::from(inversion).min(self.len.saturating_sub(1));
        for note in &mut self.notes[..inversion] {
            note.octave = note.octave.saturating_add(1);
        }
        sort_up(self.used(), tuning);
    }

    /// Moves the notes `drop` names down one period, and sorts them again.
    /// A chord with fewer notes than the drop needs keeps its notes.
    fn drop(&mut self, drop: Drop, tuning: &Tuning) {
        if self.len < drop.needs() {
            return;
        }
        let len = self.len;
        for &place in drop.places_from_top() {
            if let Some(note) = self.notes[..len].get_mut(len.wrapping_sub(place)) {
                note.octave = note.octave.saturating_sub(1);
            }
        }
        sort_up(self.used(), tuning);
    }

    /// The notes' cents, from the lowest.
    fn cents(&self, tuning: &Tuning) -> [f64; MAX_NOTES] {
        let mut cents = [0.0; MAX_NOTES];
        for (cent, note) in cents.iter_mut().zip(&self.notes[..self.len]) {
            *cent = note.cents(tuning);
        }
        cents
    }

    /// Spread, the fold and the merge: the last steps of [`resolve`].
    fn finish(self, spread: u8, tuning: &Tuning) -> Pitches {
        self.finish_at(spread, 0.0, tuning)
    }

    /// As [`Self::finish`], with every note moved `offset` cents before the
    /// fold. An offset of 0 gives [`Self::finish`]'s pitches bit for bit.
    fn finish_at(mut self, spread: u8, offset: f64, tuning: &Tuning) -> Pitches {
        let len = self.len;
        let notes = self.used();
        if spread > 0 && len > 1 {
            let s = usize::from(spread) - 1;
            for (i, note) in notes.iter_mut().enumerate() {
                let periods = i % 2 + i * s / (len - 1);
                note.octave = note.octave.saturating_add(periods as i32);
            }
        }
        for note in notes.iter_mut() {
            fold_by(note, offset, tuning);
        }
        let mut pitches = Pitches::default();
        for note in notes.iter() {
            let pitch = if offset == 0.0 {
                note.pitch(tuning)
            } else {
                crate::tuning::pitch_of_cents(note.cents(tuning) + offset)
            };
            if !pitches.contains(pitch) {
                pitches.pitches[pitches.len] = pitch;
                pitches.len += 1;
            }
        }
        pitches.pitches[..pitches.len].sort_unstable_by(|a, b| b.total_cmp(a));
        pitches
    }
}

/// The notes of the shape on the root, before the voicing, into `notes`.
/// Returns how many, or `None` when the tuning has no class to snap to.
fn notes_of(root: Root, shape: Shape, tuning: &Tuning, scale: Scale, notes: &mut [Note; MAX_NOTES]) -> Option<usize> {
    let count = tuning.count();
    // The root's note, and the cents an interval shape counts from.
    let (root_note, base) = match root {
        Root::Name { semitone } => {
            let cents = f64::from(semitone) * SEMITONE_CENTS;
            (snap::nearest(tuning, Scale::CHROMATIC, cents)?, cents)
        }
        Root::Degree(n) => {
            let (class, octave) = scale.step(i32::from(n) - 1, count)?;
            let note = Note { class, octave };
            (note, note.cents(tuning))
        }
    };
    shape_notes(root_note, base, shape, tuning, scale, notes)
}

/// The notes of `shape` on `root_note`, into `notes`, an interval shape
/// counting from `base` cents. Returns how many, or `None` when the tuning
/// has no class to snap to.
fn shape_notes(
    root_note: Note,
    base: f64,
    shape: Shape,
    tuning: &Tuning,
    scale: Scale,
    notes: &mut [Note; MAX_NOTES],
) -> Option<usize> {
    match shape {
        Shape::Intervals(semitones) => {
            let semitones = &semitones[..semitones.len().min(MAX_NOTES)];
            for (note, &semitone) in notes.iter_mut().zip(semitones) {
                let cents = base + f64::from(semitone) * SEMITONE_CENTS;
                *note = snap::nearest(tuning, Scale::CHROMATIC, cents)?;
            }
            Some(semitones.len())
        }
        Shape::ScaleStack { notes: wanted } => {
            let wanted = usize::from(wanted).min(MAX_NOTES);
            // Counted from the root, or from the scale note below it.
            let mut counted = if snap::contains(tuning, scale, root_note) {
                root_note
            } else {
                snap::below(tuning, scale, root_note)?
            };
            for (i, note) in notes.iter_mut().take(wanted).enumerate() {
                if i == 0 {
                    // The root keeps its own note.
                    *note = root_note;
                    continue;
                }
                // Every other scale note: two steps up from the last.
                for _ in 0..2 {
                    counted = snap::above(tuning, scale, counted)?;
                }
                *note = counted;
            }
            Some(wanted)
        }
    }
}

/// Sorts `notes` from the lowest, by cents.
fn sort_up(notes: &mut [Note], tuning: &Tuning) {
    notes.sort_unstable_by(|a, b| a.cents(tuning).total_cmp(&b.cents(tuning)));
}

/// Moves `note` by whole periods into −0.5 to 0.5 of pitch, compared in
/// cents, with no loop. A period wider than that span (above 12,000 cents)
/// cannot always land inside it: then the note takes the whole-period place
/// nearest the span, moving the fewer periods on a tie. The note counts as
/// moved `offset` cents: the note's pitch plus the offset is what the span
/// holds (0 for a named root).
fn fold_by(note: &mut Note, offset: f64, tuning: &Tuning) {
    let period = tuning.period_cents();
    let cents = note.cents(tuning) + offset;
    // How far a place is outside the span, 0 inside it.
    let outside = |periods: f64| ((cents + periods * period).abs() - FOLD_CENTS).max(0.0);
    let periods = if cents > FOLD_CENTS {
        // The fewest moves down that reach the top of the span, or one fewer.
        let past = -((cents - FOLD_CENTS) / period).ceil();
        if outside(past + 1.0) <= outside(past) {
            past + 1.0
        } else {
            past
        }
    } else if cents < -FOLD_CENTS {
        let past = ((-FOLD_CENTS - cents) / period).ceil();
        if outside(past - 1.0) <= outside(past) {
            past - 1.0
        } else {
            past
        }
    } else {
        0.0
    };
    // `as` saturates, so no period count can panic.
    note.octave = note.octave.saturating_add(periods as i32);
}

pub mod lead;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod voicing_tests;
