//! The hand that stops the string, which is never quite still.
//!
//! A player rocks the finger on the string a few times a second, and the pitch
//! swings with it: the vibrato. String players swing by 0.2 to 0.35 of a semitone
//! from top to bottom (J. Meyer, "Zur Klangwirkung des Streicher-Vibratos",
//! *Acustica* 76, 1992). In the pieces of the CNSM violin dataset (H. Pauget
//! Ballesteros, Zenodo, CC BY 4.0) the hand rocks 5.4 to 6.1 times a second,
//! 5.8 on the median. The swing does not start with the note: the finger lands,
//! and then begins to rock. It is never regular either. Its speed and its width
//! drift, and the pitch between the swings wanders by a few cents, as it does in
//! the CNSM scales, which their players kept free of vibrato (bowed-string.md).
//!
//! Without this, a held note is one steady pitch, and its partials stand still
//! on the body's resonances (C. E. Gough, "Measurement, modelling and synthesis
//! of violin vibrato sounds", *Acta Acustica united with Acustica* 91, 2005).

use crate::random::Rng;
use std::f32::consts::{FRAC_PI_2, LN_2, PI};

/// How many times a second the hand rocks, on the median of the CNSM pieces.
const RATE: f32 = 5.8;

/// How much one hand's own pace differs from [`RATE`], at most, either way. Each
/// seed has its own.
const PACES: f32 = 0.05;

/// How long after a note starts the finger begins to rock, and how long the
/// swing then takes to reach its width, in seconds.
const WAITS: f32 = 0.08;
const RISES: f32 = 0.25;

/// How long each drift of the pace, the width and the pitch lasts, in seconds.
const DRIFTS: f32 = 0.45;

/// How far the pace and the width drift, at most, either way, as shares.
const PACE_DRIFTS: f32 = 0.04;
const WIDTH_DRIFTS: f32 = 0.2;

/// How far the pitch wanders between the swings, at most, as a share of the
/// width. At the usual 12 cents it is 1.6 cents, as in the CNSM scales, whose
/// pitch spreads by 1.3 to 4.3 cents.
const WANDERS: f32 = 0.13;

/// A hand that rocks on the string.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hand {
    /// Its own random numbers, apart from the hair's.
    random: Rng,
    /// Where in a rock it is, in turns, and its own pace, in rocks a second.
    phase: f32,
    pace: f32,
    /// How long ago the note started, in seconds.
    since: f32,
    /// Where the drifts of the pace, the width and the pitch come from and go to,
    /// each from -1 to 1, and how far along the way they are, from 0 to 1.
    from: [f32; 3],
    to: [f32; 3],
    way: f32,
}

impl Hand {
    /// A still hand, whose drifts come from `seed`.
    pub(super) fn new(seed: u32) -> Self {
        // A word apart from the hair's, so the hair's noise is the same with or
        // without the hand.
        let mut random = Rng::new(seed ^ 0x5EED_4A2D);
        let pace = RATE * (1.0 + PACES * (2.0 * random.draw() - 1.0));
        let phase = random.draw();
        let from = core::array::from_fn(|_| 2.0 * random.draw() - 1.0);
        let to = core::array::from_fn(|_| 2.0 * random.draw() - 1.0);
        Self {
            random,
            phase,
            pace,
            since: WAITS + RISES,
            from,
            to,
            way: 0.0,
        }
    }

    /// Takes the pace of `seed`, and draws the drifts from `seed` on, as a new
    /// hand of that seed would. The rocking goes on where it is, so the pitch
    /// does not jump.
    pub(super) fn reseed(&mut self, seed: u32) {
        let fresh = Self::new(seed);
        self.random = fresh.random;
        self.pace = fresh.pace;
    }

    /// A new note: the finger lands, and begins to rock a little later.
    pub(super) fn lands(&mut self) {
        self.since = 0.0;
    }

    /// What the pitch is multiplied with, `seconds` after the last time, for a
    /// swing of `cents` either way. At 0 cents it is exactly 1.
    pub(super) fn moves(&mut self, cents: f32, seconds: f32) -> f32 {
        self.since = (self.since + seconds).min(WAITS + RISES);
        self.way += seconds / DRIFTS;
        if self.way >= 1.0 {
            self.way = (self.way - 1.0).min(1.0);
            self.from = self.to;
            for to in &mut self.to {
                *to = 2.0 * self.random.draw() - 1.0;
            }
        }
        // A smooth step from one drift to the next.
        let smooth = self.way * self.way * (3.0 - 2.0 * self.way);
        let [pace, width, wander] = core::array::from_fn(|k| self.from[k] + smooth * (self.to[k] - self.from[k]));
        self.phase += self.pace * (1.0 + PACE_DRIFTS * pace) * seconds;
        self.phase -= self.phase.floor();
        if cents <= 0.0 {
            return 1.0;
        }
        // The swing grows in with a smooth step.
        let grown = ((self.since - WAITS) / RISES).clamp(0.0, 1.0);
        let grown = grown * grown * (3.0 - 2.0 * grown);
        let swing = cents * (1.0 + WIDTH_DRIFTS * width) * grown * wave(self.phase);
        rise((swing + WANDERS * cents * wander) / 1200.0)
    }
}

/// The sine of `turn` turns, within 0.0002. A voice asks for it at every look,
/// so it is a short polynomial and not the exact sine.
#[inline]
fn wave(turn: f32) -> f32 {
    // From -π to π, where the sine is the negative of the turn's.
    let mut x = PI - 2.0 * PI * (turn - turn.floor());
    if x > FRAC_PI_2 {
        x = PI - x;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
    }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0)))
}

/// `2^x` for the few hundredths of an octave a hand swings, within one part in
/// ten million: the first four terms of its series.
#[inline]
fn rise(x: f32) -> f32 {
    let y = x * LN_2;
    1.0 + y * (1.0 + y / 2.0 * (1.0 + y / 3.0))
}

#[cfg(test)]
mod tests;
