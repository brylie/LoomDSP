//! Snapping a pitch to the nearest note of a scale.
//!
//! A note is a class of the tuning in an octave, where an octave is one
//! period. Every comparison is made in cents, in `f64`: a pitch in LoomDSP's
//! units becomes cents as `f64::from(pitch) × 12000`, which is exact, since
//! a 24-bit mantissa times 12000 fits in an `f64`. A note's pitch comes only
//! from [`Tuning::pitch_of`], so every module that snaps gets the same bits
//! (p2-modules.md, Pitch quantiser, Numbers; Chord, rule 2).
//!
//! The nearest note of `x` lies between the highest note at or below `x`
//! and the lowest note above it. Within one octave, the search also looks
//! at the highest note of the octave below and the lowest of the octave
//! above, so a pitch just under a period finds the next octave's first note.
//! An exact tie picks the lower note. The octave of `x` is
//! `floor(x / period)`, so a pitch below class 0 is in the octave below.
//! Octaves saturate at the ends of `i32`, as [`Scale::step`] does, so no
//! input panics.

use crate::scale::Scale;
use crate::tuning::Tuning;

/// Cents in one unit of LoomDSP pitch: 0.1 is an octave of 1,200 cents.
pub const CENTS_PER_PITCH: f64 = 12_000.0;

/// How far above a pitch a scale note may be and still be its anchor in
/// [`steps_from`], in cents. A note's pitch is an `f32` from
/// [`Tuning::pitch_of`], so its cents can land a little under the note
/// itself: up to about 4e-4 cent within five octaves of middle C. 0.01 cent
/// is far above that rounding and far below any musical interval. (A tuning
/// read from a Scala file can still hold two classes closer than this.)
pub const ANCHOR_TOLERANCE: f64 = 0.01;

/// A pitch in LoomDSP's units as cents from pitch 0.0, exactly.
#[inline]
pub fn cents_of_pitch(pitch: f32) -> f64 {
    f64::from(pitch) * CENTS_PER_PITCH
}

/// One note: a class of a tuning in an octave, an octave being one period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    /// The class, from 0 to the tuning's count less 1.
    pub class: usize,
    /// The octave, counted from the octave of pitch 0.0.
    pub octave: i32,
}

impl Note {
    /// The note's cents from pitch 0.0 in `tuning`.
    #[inline]
    pub fn cents(self, tuning: &Tuning) -> f64 {
        tuning.cents_of(self.class, self.octave)
    }

    /// The note's pitch in `tuning`, from [`Tuning::pitch_of`].
    #[inline]
    pub fn pitch(self, tuning: &Tuning) -> f32 {
        tuning.pitch_of(self.class, self.octave)
    }
}

/// The note of `scale` nearest to `cents` in `tuning`, the lower one on an
/// exact tie. `None` when the scale has no class of the tuning in, or
/// `cents` is not finite. The scale is fitted to the tuning first, so a cell
/// past the tuning's last class never counts.
#[inline]
pub fn nearest(tuning: &Tuning, scale: Scale, cents: f64) -> Option<Note> {
    let scale = scale.fit(tuning.count());
    if scale.bits() == 0 || !cents.is_finite() {
        return None;
    }
    // `as` saturates, so a huge `cents` gives the last octave.
    let octave = (cents / tuning.period_cents()).floor() as i32;
    // With a class in, each search finds a note: in its octave or, failing
    // that, the next one.
    let lower = highest_at_or_below(tuning, scale, octave, cents)?;
    let upper = lowest_above(tuning, scale, octave, cents)?;
    Some(if cents - lower.cents(tuning) <= upper.cents(tuning) - cents {
        lower
    } else {
        upper
    })
}

/// The highest note of `scale` at or below `cents` in `tuning`: step 0 when
/// a module counts scale steps upward from a frequency (scale-and-tuning.md,
/// Counting scale steps). `None` when the scale has no class of the tuning
/// in, or `cents` is not finite.
#[inline]
pub fn at_or_below(tuning: &Tuning, scale: Scale, cents: f64) -> Option<Note> {
    let scale = scale.fit(tuning.count());
    if scale.bits() == 0 || !cents.is_finite() {
        return None;
    }
    let octave = (cents / tuning.period_cents()).floor() as i32;
    highest_at_or_below(tuning, scale, octave, cents)
}

/// The next note of `scale` below `note`, in the same octave or the one
/// below. `None` when the scale has no class of the tuning in. With one
/// class in, it is that class an octave down.
#[inline]
pub fn below(tuning: &Tuning, scale: Scale, note: Note) -> Option<Note> {
    let count = tuning.count();
    let scale = scale.fit(count);
    (0..note.class.min(count))
        .rev()
        .find(|&class| scale.contains(class))
        .map(|class| Note {
            class,
            octave: note.octave,
        })
        .or_else(|| highest_in(scale, count, note.octave.saturating_sub(1)))
}

/// The next note of `scale` above `note`, in the same octave or the one
/// above. `None` when the scale has no class of the tuning in. With one
/// class in, it is that class an octave up.
#[inline]
pub fn above(tuning: &Tuning, scale: Scale, note: Note) -> Option<Note> {
    let count = tuning.count();
    let scale = scale.fit(count);
    (note.class.saturating_add(1)..count)
        .find(|&class| scale.contains(class))
        .map(|class| Note {
            class,
            octave: note.octave,
        })
        .or_else(|| lowest_in(scale, count, note.octave.saturating_add(1)))
}

/// True when `note`'s class is in `scale` over `tuning`.
#[inline]
pub fn contains(tuning: &Tuning, scale: Scale, note: Note) -> bool {
    note.class < tuning.count() && scale.fit(tuning.count()).contains(note.class)
}

/// `cents` moved `steps` notes along `scale` in `tuning`, keeping its
/// distance from its anchor, in cents (note-effects.md, Moving a pitch by
/// scale steps).
///
/// The anchor is the scale note at or below `cents`, or the next one up
/// when that is up to [`ANCHOR_TOLERANCE`] above `cents` and nearer, so a
/// note's own `f32` pitch anchors on that note and a scale note anchors on
/// itself. This is the rule Chord uses to
/// count scale steps from a root that is not in the scale (p2-modules.md,
/// Resolving a chord, item 3). It moves `steps` notes, up for a positive
/// count and down for a negative one, on into the next or the last period,
/// and the result keeps `cents`' distance above it, so a bent note stays as
/// bent and a scale note lands on a scale note. A scale with no class of the
/// tuning in counts as chromatic. `steps` of 0, and a `cents` that is not
/// finite, return `cents` unchanged. The cost does not grow with the number
/// of steps: a few passes over the tuning's classes.
#[inline]
pub fn steps_from(tuning: &Tuning, scale: Scale, cents: f64, steps: i32) -> f64 {
    if steps == 0 || !cents.is_finite() {
        return cents;
    }
    let count = tuning.count();
    let fitted = scale.fit(count);
    let scale = if fitted.bits() == 0 {
        Scale::CHROMATIC.fit(count)
    } else {
        fitted
    };
    let octave = (cents / tuning.period_cents()).floor() as i32;
    let Some(below) = highest_at_or_below(tuning, scale, octave, cents) else {
        return cents;
    };
    // The next scale note up is the anchor instead only when it is within
    // the tolerance above and nearer than the note below: so a scale note
    // anchors on itself, and a pitch a hair under a note on that note.
    let anchor = match above(tuning, scale, below) {
        Some(up)
            if up.cents(tuning) - cents <= ANCHOR_TOLERANCE
                && up.cents(tuning) - cents < cents - below.cents(tuning) =>
        {
            up
        }
        _ => below,
    };
    // The anchor's place among the scale's classes, lowest first.
    let notes = scale.notes(count) as i32;
    let place = (0..anchor.class).filter(|&class| scale.contains(class)).count() as i32;
    let moved = place.saturating_add(steps);
    let wanted = moved.rem_euclid(notes);
    let Some(class) = (0..count).filter(|&class| scale.contains(class)).nth(wanted as usize) else {
        return cents;
    };
    let target = Note {
        class,
        octave: anchor.octave.saturating_add(moved.div_euclid(notes)),
    };
    target.cents(tuning) + (cents - anchor.cents(tuning))
}

/// The highest note of `scale` in `octave` at or below `cents`, or the
/// highest of the octave below.
fn highest_at_or_below(tuning: &Tuning, scale: Scale, octave: i32, cents: f64) -> Option<Note> {
    let count = tuning.count();
    (0..count)
        .rev()
        .filter(|&class| scale.contains(class))
        .map(|class| Note { class, octave })
        .find(|note| note.cents(tuning) <= cents)
        .or_else(|| highest_in(scale, count, octave.saturating_sub(1)))
}

/// The lowest note of `scale` in `octave` above `cents`, or the lowest of
/// the octave above.
fn lowest_above(tuning: &Tuning, scale: Scale, octave: i32, cents: f64) -> Option<Note> {
    let count = tuning.count();
    (0..count)
        .filter(|&class| scale.contains(class))
        .map(|class| Note { class, octave })
        .find(|note| note.cents(tuning) > cents)
        .or_else(|| lowest_in(scale, count, octave.saturating_add(1)))
}

/// The highest class of `scale` in `octave`.
fn highest_in(scale: Scale, count: usize, octave: i32) -> Option<Note> {
    (0..count)
        .rev()
        .find(|&class| scale.contains(class))
        .map(|class| Note { class, octave })
}

/// The lowest class of `scale` in `octave`.
fn lowest_in(scale: Scale, count: usize, octave: i32) -> Option<Note> {
    (0..count)
        .find(|&class| scale.contains(class))
        .map(|class| Note { class, octave })
}

#[cfg(test)]
mod tests;
