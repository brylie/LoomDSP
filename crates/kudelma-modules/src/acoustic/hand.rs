//! A player's hand: no two strokes land alike. Each stroke is a little harder
//! or softer, and a little nearer or farther, than the one before, drawn from
//! a seeded stream so the same seed repeats the same performance.
//!
//! The sizes are our own round numbers, chosen to be heard as a player and
//! not as a fault: at full Variation, about 1.5 dB of loudness, 5% of the
//! place, and 10% of the stick's hardness. Measured recordings of one stroke
//! played twice at one strength differ by about 2 to 4 dB per third of an
//! octave (VCSL and Karoryfer, CC0), which these moves give.

use kudelma_dsp::random::Rng;

/// The most a stroke's strength moves at full Variation, as a share of it.
const STRENGTH: f32 = 0.18;

/// The most a stroke's place moves at full Variation, as a share of the knob.
const PLACE: f32 = 0.05;

/// The most a stroke's hardness moves at full Variation, as a share of the
/// knob: the stick or beater lands a little flatter or sharper.
const HARDNESS: f32 = 0.1;

/// One stroke as the hand plays it: each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stroke {
    /// How hard.
    pub(super) velocity: f32,
    /// Where.
    pub(super) place: f32,
    /// With how hard a stick.
    pub(super) hardness: f32,
}

/// The seeded hand of one voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hand {
    rng: Rng,
}

impl Hand {
    /// A hand that draws from `word`.
    pub(super) fn new(word: u32) -> Self {
        Self { rng: Rng::new(word) }
    }

    /// A draw from -1 to 1, most often near 0: the sum of two even draws.
    fn spread(&mut self) -> f32 {
        self.rng.draw() + self.rng.draw() - 1.0
    }

    /// The next stroke, moved from `aimed` by `amount` from 0 to 1. At 0
    /// nothing moves. The draws are made at any amount, so the stream stays in
    /// step when the amount changes.
    pub(super) fn stroke(&mut self, amount: f32, aimed: Stroke) -> Stroke {
        let (loud, near, hard) = (self.spread(), self.spread(), self.spread());
        if amount <= 0.0 {
            return aimed;
        }
        Stroke {
            velocity: (aimed.velocity * (1.0 + STRENGTH * amount * loud)).clamp(0.0, 1.0),
            place: (aimed.place + PLACE * amount * near).clamp(0.0, 1.0),
            hardness: (aimed.hardness + HARDNESS * amount * hard).clamp(0.0, 1.0),
        }
    }
}
