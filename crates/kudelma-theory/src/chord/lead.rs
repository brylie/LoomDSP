//! Voice leading: each chord of a row is voiced from the chord before it, so
//! its notes move as little as they can (`docs/design/p2-modules.md`, Chord
//! Sequencer, Voice leading; ADR-0082).
//!
//! The rules, from first principles:
//!
//! 1. **The first chord is the anchor.** It keeps its own inversion. The mean
//!    of its close-position notes, in cents, is the centre of the window.
//! 2. **The candidates** for a later chord are its inversions in close
//!    position, root position up to one less than its notes, or only its
//!    own inversion when the step gives one.
//! 3. **The window.** Each candidate moves by whole periods until the mean of
//!    its notes lies from half a period below the anchor's mean to half a
//!    period above it, the top end left out. So each inversion has one place,
//!    and a long row cannot walk up or down the keyboard.
//! 4. **Movement** is the sum, over the new notes, of each note's distance to
//!    the nearest note of the chord before, plus the same sum the other way
//!    round. A note the two chords share costs 0, so shared notes stay, and
//!    chords of different sizes compare fairly.
//! 5. **The least movement wins,** the lower inversion on a tie.
//!
//! Spread, the fold and the merge then apply as in [`resolve`](super::resolve).
//! Movement is measured before spread, so spread opens every chord alike.
//!
//! Keeping common tones and moving the other voices by the smallest steps is
//! the voice leading that tonal harmony teaches. The window and the measure
//! of movement are this module's own.

use super::{Close, MAX_NOTES, Pitches, Root, Shape, Voicing};
use crate::scale::Scale;
use crate::tuning::Tuning;

/// The state of a row of chords: the anchor's mean and the chord before, in
/// close position. Fixed-size, so the audio thread may keep and copy it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leading {
    /// The mean of the anchor's notes, in cents. `None` before the first
    /// chord.
    anchor: Option<f64>,
    /// The chord before, in cents from the lowest; only the first `len` are
    /// used.
    before: [f64; MAX_NOTES],
    /// How many notes the chord before has.
    len: usize,
}

impl Leading {
    /// A row with no chord yet: the next chord is the anchor.
    #[must_use]
    #[inline]
    pub const fn new() -> Self {
        Self {
            anchor: None,
            before: [0.0; MAX_NOTES],
            len: 0,
        }
    }

    /// The pitches of the next chord of the row, voiced from the chord
    /// before. `inversion` is the step's own inversion, if it has one, and
    /// `voicing.inversion` the module's, which only the anchor uses when the
    /// step has none. A chord that resolves to nothing leaves the row as it
    /// was. Never panics and never allocates.
    #[must_use]
    #[inline]
    pub fn next(
        &mut self,
        root: Root,
        shape: Shape,
        voicing: Voicing,
        inversion: Option<u8>,
        tuning: &Tuning,
        scale: Scale,
    ) -> Pitches {
        let Some(close) = Close::of(root, shape, voicing.octave, tuning, scale) else {
            return Pitches::default();
        };
        let chosen = match self.anchor {
            None => {
                let mut anchor = close;
                anchor.invert(inversion.unwrap_or(voicing.inversion), tuning);
                self.anchor = Some(mean(&anchor.cents(tuning)[..anchor.len]));
                anchor
            }
            Some(centre) => {
                let (first, last) = match inversion {
                    Some(own) => {
                        let own = usize::from(own).min(close.len.saturating_sub(1));
                        (own, own)
                    }
                    None => (0, close.len.saturating_sub(1)),
                };
                let mut best: Option<(f64, Close)> = None;
                for k in first..=last {
                    let mut candidate = close;
                    candidate.invert(k as u8, tuning);
                    place(&mut candidate, centre, tuning);
                    let cost = self.movement(&candidate.cents(tuning)[..candidate.len]);
                    // Strictly less, so the lower inversion wins a tie.
                    if best.is_none_or(|(least, _)| cost < least) {
                        best = Some((cost, candidate));
                    }
                }
                match best {
                    Some((_, candidate)) => candidate,
                    None => close,
                }
            }
        };
        self.before = chosen.cents(tuning);
        self.len = chosen.len;
        chosen.finish(voicing.spread, tuning)
    }

    /// The movement from the chord before to `notes`: each note's distance
    /// to the nearest note on the other side, summed both ways.
    fn movement(&self, notes: &[f64]) -> f64 {
        let before = &self.before[..self.len];
        let nearest = |cents: f64, others: &[f64]| {
            others
                .iter()
                .map(|other| (cents - other).abs())
                .fold(f64::INFINITY, f64::min)
        };
        let there: f64 = notes.iter().map(|&cents| nearest(cents, before)).sum();
        let back: f64 = before.iter().map(|&cents| nearest(cents, notes)).sum();
        there + back
    }
}

/// The mean of `cents`, 0 for none.
fn mean(cents: &[f64]) -> f64 {
    if cents.is_empty() {
        0.0
    } else {
        cents.iter().sum::<f64>() / cents.len() as f64
    }
}

/// Moves `close` by whole periods until its mean lies from half a period
/// below `centre` to half a period above it, the top end left out.
fn place(close: &mut Close, centre: f64, tuning: &Tuning) {
    let period = tuning.period_cents();
    let low = centre - period / 2.0;
    let periods = ((low - mean(&close.cents(tuning)[..close.len])) / period).ceil();
    // `as` saturates, so no period count can panic.
    close.shift(periods as i32);
}

#[cfg(test)]
mod tests;
