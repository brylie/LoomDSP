//! Bowed strings: violin, viola, cello, double bass, viola da gamba, and erhu. One
//! string on its body, and the arm that draws the bow. They share the code and
//! differ in numbers. [`section`] has players by the dozen.
//!
//! - **The string.** Two travelling waves run between the bow and each end (M.
//!   E. McIntyre, R. T. Schumacher, and J. Woodhouse, *JASA* 74(5), 1983; J. O.
//!   Smith, *ICMC*, 1986).
//! - **The friction** between hair and string falls as they slide faster. The
//!   curve is K. Guettler's, "On the creation of the Helmholtz motion in bowed
//!   strings", *Acta Acustica* 88, 2002. It needs a little sliding to change,
//!   and a little rest to come back, as dry friction does (E. Rabinowicz, 1958;
//!   A. Ruina, 1983). So no slip is a sudden step. The string also twists under
//!   the bow, which takes some of the push and calms the motion (L. Cremer,
//!   *Physik der Geige*, 1981).
//! - **The hair is rough**, so its friction varies at random while it slides. The
//!   noise then comes in pulses, one for each slip (C. Chafe, "Pulsed noise in
//!   self-sustained oscillations of musical instruments", *ICASSP*, 1990).
//! - **The weight** of the bow is a share of the most the string can bear before
//!   it scratches (J. C. Schelleng, *JASA* 53(1), 1973). That limit goes with
//!   the bow's speed and its place, so the hand follows both by itself. It also
//!   goes with how heavy the string is, which then makes no difference: a thick
//!   string takes more weight and needs more to move.
//! - **The start.** A bow that gathers speed too fast or too slowly for its
//!   weight gives a rough start. Guettler (2002) says how fast is clean, and the
//!   arm moves so.
//! - **The bow has a length.** Drawing it uses it up, and at its end it turns.
//!   How much is used is a phase, from 0 to 1.
//! - **A technique** is a small curve of the bow's speed and weight (M.
//!   Demoucron, *Proc. Second Vienna Talk*, 2010), or another way to start the
//!   string. It is picked up at the next note.
//! - **The body** is a tone filter after the string, then a network of many
//!   small resonances, which `grain` describes.

use crate::exact::{exp, exp2, ln};
use crate::filter::flushed;
use crate::random::Rng;
use crate::ring::heard;
use crate::share::{Parting, per_sample, sin_cos};
use crate::string::{Loss, Make, reading_loss, weights};
use arm::Arm;
use grain::Grain;
use hand::Hand;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;
use wood::{Body, Wood};

mod arm;
mod grain;
mod hand;
pub mod section;
mod wood;

/// Which instrument is bowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    /// The smallest of its family, usually played from G3 to C7.
    Violin,
    /// A fifth below the violin: C3 to A5.
    Viola,
    /// An octave below the viola: C2 to A5.
    Cello,
    /// The lowest: E1 to G4.
    DoubleBass,
    /// A bass viola da gamba with gut strings: D2 to A4. Its body is our own
    /// numbers.
    ViolaDaGamba,
    /// The erhu (二胡), whose sound box has a skin: D4 to D7. Its body is our own
    /// numbers.
    Erhu,
}

impl Instrument {
    /// Every instrument, in the order of a list.
    pub const ALL: [Self; 6] = [
        Self::Violin,
        Self::Viola,
        Self::Cello,
        Self::DoubleBass,
        Self::ViolaDaGamba,
        Self::Erhu,
    ];

    /// Its numbers.
    const fn kind(self) -> &'static Kind {
        match self {
            Self::Violin => &VIOLIN,
            Self::Viola => &VIOLA,
            Self::Cello => &CELLO,
            Self::DoubleBass => &BASS,
            Self::ViolaDaGamba => &GAMBA,
            Self::Erhu => &ERHU,
        }
    }

    /// What each note is multiplied with to be as loud as the others, worked out
    /// once, the first time an instrument is made.
    fn evens(self) -> &'static [f32; NOTES] {
        static ALL: [OnceLock<[f32; NOTES]>; 6] = [const { OnceLock::new() }; 6];
        ALL[self as usize].get_or_init(|| evened(self.kind()))
    }

    /// How long one bow lasts when it is drawn at `speed` metres a second, in
    /// seconds. Without end at 0.
    #[inline]
    #[must_use]
    pub fn bow_for(self, speed: f32) -> f32 {
        self.kind().bow / speed.abs()
    }

    /// How long a plucked string rings, in seconds.
    #[inline]
    #[must_use]
    pub const fn rings_for(self) -> f32 {
        FINGERED * self.kind().rings[0]
    }
}

/// What the player and the instrument are told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Which instrument plays. A new one plays at once.
    pub instrument: Instrument,
    /// How a note is played. It is picked up when a note starts.
    pub technique: Technique,
    /// How fast the bow moves, in metres a second, from -1 to 1. Below 0 it goes
    /// the other way, and at 0 it is still.
    pub speed: f32,
    /// How hard the bow presses, as a share of the most the string bears, above
    /// 0. Past 1 it growls.
    pub weight: f32,
    /// Where the bow is, as a share of the string from the bridge, above 0 and
    /// below half.
    pub place: f32,
    /// Whether the bow turns at its end. Otherwise it has none.
    pub turns: bool,
    /// From the string alone, 0, to its body alone, 1.
    pub body: f32,
    /// How much of a mute is on the bridge, from 0 to 1.
    pub mute: f32,
    /// How rough the hair of the bow is, from 0 to 1.
    pub hair: f32,
    /// How far the hand swings the pitch either way, in cents: its vibrato. The
    /// swing begins a little after each note, and drifts as a player's does. At
    /// 0 the hand is still. A harmonic has none, as the finger only touches.
    pub vibrato: f32,
}

impl Settings {
    /// `instrument` as it is usually bowed.
    #[inline]
    #[must_use]
    pub const fn usual(instrument: Instrument) -> Self {
        Self {
            instrument,
            technique: Technique::Detache,
            speed: 0.2,
            weight: 0.4,
            place: 0.1,
            turns: true,
            body: USUAL_BODY,
            mute: 0.0,
            hair: 0.4,
            vibrato: 0.0,
        }
    }
}

/// What the player does in one sample.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Play {
    /// The note, in hertz. It is followed at once.
    pub hz: f32,
    /// Whether the note is held.
    pub gate: bool,
    /// A note that starts now, and how far it is pulled when it is plucked, from
    /// 0 to 1.
    pub strike: Option<f32>,
    /// Where the arm is, from -1 to 1, which is the length of the bow. Moving it
    /// bows, with no note held.
    pub arm: f32,
}

/// What sets one instrument of the family apart.
#[derive(Debug)]
struct Kind {
    /// What its body does to the sound.
    body: Body,
    /// How large its body is against a violin's, for its many small resonances,
    /// and how much of them is heard, from 0 to 1.
    grain: [f32; 2],
    /// How long its bow is, in metres of hair that can be used.
    bow: f32,
    /// How long a string rings by itself: the lowest partials, and those near
    /// 900 Hz, in seconds.
    rings: [f32; 2],
}

// The lengths of the bows and how long the strings ring are our own round
// numbers. So is the size of each body against a violin's, for its small
// resonances: how much lower its first peak is than the violin's 275 Hz. The
// erhu's skin is not a wooden box, so it has none of them.

/// The violin.
const VIOLIN: Kind = Kind {
    body: wood::VIOLIN,
    grain: [1.0, 1.0],
    bow: 0.65,
    rings: [1.2, 0.5],
};

/// The viola.
const VIOLA: Kind = Kind {
    body: wood::VIOLA,
    grain: [275.0 / 245.0, 1.0],
    bow: 0.65,
    rings: [1.5, 0.5],
};

/// The cello.
const CELLO: Kind = Kind {
    body: wood::CELLO,
    grain: [275.0 / 102.0, 1.0],
    bow: 0.6,
    rings: [2.5, 0.6],
};

/// The double bass.
const BASS: Kind = Kind {
    body: wood::BASS,
    grain: [275.0 / 65.0, 1.0],
    bow: 0.55,
    rings: [4.0, 0.7],
};

/// The viola da gamba. Gut rings shorter than wound steel.
const GAMBA: Kind = Kind {
    body: wood::GAMBA,
    grain: [275.0 / 123.0, 1.0],
    bow: 0.6,
    rings: [1.5, 0.3],
};

/// The erhu. Its bow is longer than a violin's.
const ERHU: Kind = Kind {
    body: wood::ERHU,
    grain: [1.0, 0.0],
    bow: 0.75,
    rings: [1.0, 0.4],
};

/// Friction as a share of the bow's weight: while they stick, at high speed, and
/// the sliding speed, in m/s, at which half of the difference is gone (Guettler,
/// 2002).
const STICKING: f32 = 1.0;
const SLIDING: f32 = 0.5;
const HALVED_AT: f32 = 0.1;

/// How far the hair slides, in metres, while the friction changes by two
/// thirds. Our own number, as the next is.
const WEARS: f32 = 2e-5;
/// How long it takes, in seconds, to come back when the hair is at rest.
const HEALS: f32 = 1e-4;

/// How late the friction's lag makes a bowed string, in seconds: at no weight,
/// and what each hertz of the pitch takes off again.
const LATE: [f32; 2] = [5.1e-6, 1.4e-9];
/// What the square of the weight adds: at any pitch, in seconds, and as a share
/// of the period. These four are a least-squares fit to what the model does from
/// 41 to 1,900 Hz, at weights from 15% to 55% and two sample rates. It leaves 1
/// cent (root mean square).
const LATER: [f32; 2] = [65.5e-6, 5.1e-3];

/// How hard the string is to twist compared with how hard it is to push aside. Between
/// 2 and 4 on real strings.
const TWIST: f32 = 3.0;

/// How much of a twist comes back from the ends of the string, and how soon, in
/// periods of the note. A twist runs several times as fast as the wave, and dies
/// much sooner. One filter stands for all its ways back.
const UNTWISTS: f32 = 0.95;
const TWIST_PERIODS: f32 = 0.1;

/// Where in the clean range the bow gathers speed: 1 is the least.
const START: f32 = 1.3;

/// How long a martelé and a spiccato stroke last, in seconds. The numbers of the
/// techniques are our own round ones.
const HAMMERED: f32 = 0.16;
const BOUNCED: f32 = 0.09;

/// How long a staccato stroke draws at least, and how long the bow then takes
/// to slow down and come to rest on the string, in seconds.
const STACCATO: f32 = 0.12;
/// The least number of waves in a staccato stroke. A low string needs longer to
/// speak, and a player gives it longer. Our own number.
const STACCATO_WAVES: f32 = 9.0;
const STOPS: f32 = 0.2;

/// How long the bow goes on after a legato note, in seconds, so the next one
/// can take it over.
const JOINED: f32 = 0.08;

/// How loud a high harmonic is, as a share of other notes. Our own number.
const SOFT: f32 = 0.4;

/// How often a tremolo bow goes there and back in a second.
const TREMBLES: f32 = 6.5;

/// The weight of a tremolo bow, as a share of the plain one: a tremolo is played
/// lightly, near the tip. Our own number: the tone between two turns is steadier
/// than at the plain weight.
const TREMOLO_WEIGHT: f32 = 0.7;

/// How much of the bow a new stroke needs ahead of it to go the other way, as a
/// share of the bow's length. With less, the stroke would start into the end of
/// the bow and turn at once, and the note would start with that turn: measured
/// on the double bass, 8 dB quieter over its first 300 ms. A player near the end
/// of the bow draws it back the way it has room. Our own number.
const ROOM: f32 = 0.1;

/// The least a tremolo bow changes its speed by, in m/s². A low string would
/// like a gentler start than there is time for.
const HURRIES: f32 = 30.0;

/// How long a finger rests on the string before it plucks, in seconds. It takes
/// half of each wave that passes, so plucks do not pile up.
const TOUCHES: f32 = 0.006;

/// How far a finger pulls the string, as the speed of the wave it lets go, in
/// m/s, how long it takes to slip off, and how soon the string is back at its
/// place, in seconds.
const PLUCKED: f32 = 1.6;
const SLIPS_OFF: f32 = 0.0008;
const COMES_BACK: f32 = 0.3;

/// Where the hand plucks, as a multiple of where the bow would be: over the
/// fingerboard, nearer the middle of the string (K. Guettler, "Onset-transient
/// times").
const PLUCKS_AT: f32 = 2.5;

/// How long a plucked string rings, as a share of a bowed one. The finger that
/// stops it is soft, and takes most of the sound away. Our own number.
const FINGERED: f32 = 0.4;

/// A bow may be asked to press harder than the string bears. The string then gets
/// no more than lets it keep a pitch: past the first share of what it bears, the
/// weight comes ever nearer to a highest one. Near the bridge that is less.
/// Our own numbers, from how much of one wave the next repeats.
const EASES_AT: f32 = 0.7;
const BEARS_AT_MOST: f32 = 0.96;
const BEARS_LESS_NEAR: f32 = 0.007;

/// Where a mute begins to take the sound away, in hertz. It is a weight on the
/// bridge, and a weight moves less the faster it is pushed.
const MUTED: f32 = 900.0;

/// The nearest the bow comes to the bridge, in samples of the wave's way there
/// and back.
const NEAREST: f32 = 4.0;

/// How much the friction varies with the roughest hair, as a share of itself, at
/// 48 kHz. Noise spread over a wider band needs more to be as strong.
const ROUGHEST: f32 = 0.25;

/// The pitch, in hertz, at which the friction's lag has halved what a string
/// bears. It is fitted to the notes the model holds.
const BEARS_LESS: f32 = 2800.0;

/// Samples between two looks at what has changed.
const LOOK: u32 = 32;

/// The lowest pitch a string is made for, in hertz, which sets the length of its
/// lines, and the highest. A note beyond them plays at them. The highest is a tenth
/// of 44.1 kHz at every sample rate, so a note is the same at each.
const LOWEST_HZ: f32 = 30.0;
const HIGHEST_HZ: f32 = 4_410.0;

/// How much of the sound is the body's when the notes are made equally loud.
const USUAL_BODY: f32 = 0.8;

/// The swing at the bridge that the face shows as a full one: twice a usual
/// note's.
const FULL_SWING: f32 = 2.0;

/// How long the face's swing takes to fall by 1/e, in seconds.
const SWING_FALLS: f32 = 0.1;

/// The age, in seconds, of a note that is over, or of one that never was. Every
/// short stroke is over by then, so a note is never counted as older.
const LONG_AGO: f32 = 1.0;

/// The speed, in m/s, at which a bow has a direction.
const GOES: f32 = 1e-3;

/// The shortest time, in seconds, between two strokes that an arm alone starts, as
/// [`Bowed::starts`] counts them. An arm that shakes starts no new stroke each time.
const STROKES_APART: f32 = 0.05;

/// The notes whose loudness is worked out ahead: semitones from [`LOWEST_HZ`].
const NOTES: usize = 84;

/// The level a usual note is brought to.
const LOUD: f32 = 0.125;

/// The speed of the wave's fall at the bridge for a usual note: the bow's speed
/// over its place.
const USUAL: f32 = 2.0;

/// The fastest a delay may move, in samples at each sample, to have its weights
/// worked out only now and then.
const SLOW: f32 = 0.002;

/// How far a slow delay may move, in samples, before its weights are worked out
/// again.
const STALE: f32 = 4.0 * SLOW;

/// How near a delay must come to where it is going, in samples. The sum of many
/// small steps is not exact.
const THERE: f32 = 0.002;

/// Half of a string: the wave that runs from the bow to one end and back.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Half {
    write: usize,
    delay: f32,
    /// What the delay moves by in each sample until the next look.
    step: f32,
    /// Where the delay is going.
    to: f32,
    whole: usize,
    weights: [f32; 6],
    /// The delay the weights were worked out for.
    pointed: f32,
}

impl Half {
    /// A still half.
    fn new() -> Self {
        Self {
            write: 0,
            delay: 4.0,
            step: 0.0,
            to: 4.0,
            whole: 4,
            weights: weights(0.0),
            pointed: 4.0,
        }
    }

    /// Moves to `delay` samples, `longest` at most, over the next look or at once.
    fn aim(&mut self, delay: f32, longest: f32, now: bool) {
        let delay = delay.clamp(3.0, longest);
        self.to = delay;
        if now {
            self.delay = delay;
            self.step = 0.0;
            self.point();
        } else {
            self.step = (delay - self.delay) / LOOK as f32;
            if self.step.abs() < 1e-7 {
                self.step = 0.0;
            }
        }
    }

    /// Stops where it was going, or goes on if a strike made this look early and
    /// it is still on its way.
    fn arrive(&mut self, longest: f32) {
        if (self.to - self.delay).abs() < THERE {
            self.step = 0.0;
            // A delay that stopped between two of its slow updates reads exactly.
            if self.pointed != self.delay {
                self.point();
            }
        } else {
            self.aim(self.to, longest, false);
        }
    }

    /// Works out the weights of the six samples around the delay.
    #[inline]
    fn point(&mut self) {
        self.point_at(self.delay);
    }

    /// Works out the weights for a delay of `at` samples, at the delay now.
    #[inline]
    fn point_at(&mut self, at: f32) {
        self.whole = at as usize;
        self.weights = weights(at - self.whole as f32);
        self.pointed = self.delay;
    }

    /// The wave that comes back in this sample on its `line`.
    #[inline]
    fn read(&mut self, line: &[f32]) -> f32 {
        if self.step != 0.0 {
            self.delay += self.step;
            // A slow movement needs new weights only once it has gone as far as
            // four times the fastest step that still counts as slow. A vibrato
            // moves the delay slowly all the time, and the weights cost the most
            // of a sample. They are for halfway to the next update, so the delay
            // read is off by as much ahead as behind, and the pitch by nothing on
            // average.
            if self.step.abs() > SLOW {
                self.point();
            } else if (self.delay - self.pointed).abs() >= STALE {
                self.point_at(self.delay + 0.5 * STALE.copysign(self.step));
            }
        }
        let mask = line.len() - 1;
        let from = self.write.wrapping_sub(self.whole).wrapping_add(2);
        (0..6)
            .map(|i| self.weights[i] * line[from.wrapping_sub(i) & mask])
            .sum()
    }

    /// Sends a wave out on its `line`.
    #[inline]
    fn write(&mut self, line: &mut [f32], wave: f32) {
        line[self.write] = flushed(wave);
        self.write = (self.write + 1) & (line.len() - 1);
    }
}

/// A way to play a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Technique {
    /// One stroke for as long as the note is held.
    Detache,
    /// The bow goes on from note to note.
    Legato,
    /// A heavy start that lets go at once, and a short stroke.
    Martele,
    /// A short stroke, stopped by the bow, which stays on the string.
    Staccato,
    /// The bow falls on the string and springs off, and the string rings.
    Spiccato,
    /// Fast small strokes, there and back.
    Tremolo,
    /// A finger touches the middle of the string, and it sounds an octave up.
    Harmonic,
    /// A finger touches a quarter of the string, under a light bow, and it sounds
    /// two octaves up.
    HighHarmonic,
    /// A finger plucks, in place of the bow.
    Pizzicato,
}

/// What a technique makes of a stroke at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stroke {
    /// The bow's speed and weight, as shares of the controls' values.
    speed: f32,
    weight: f32,
    /// Whether the bow is on the string.
    down: bool,
}

impl Stroke {
    /// No stroke: the plain weight, for an arm that moves by itself.
    const NONE: Self = Self {
        speed: 1.0,
        weight: 1.0,
        down: false,
    };
}

impl Technique {
    /// Every technique, in the order of a list.
    pub const ALL: [Self; 9] = [
        Self::Detache,
        Self::Legato,
        Self::Martele,
        Self::Staccato,
        Self::Spiccato,
        Self::Tremolo,
        Self::Harmonic,
        Self::HighHarmonic,
        Self::Pizzicato,
    ];

    /// The stroke `age` seconds after the note began and `over` seconds after
    /// it was let go, which is 0 while it is held. A short stroke is played to
    /// its end in any case, and after it an arm that still moves has the plain
    /// weight. `tremble` is where a tremolo bow is in its way there and back, from
    /// 0 to 1. `draws` is how long a staccato bow draws, in seconds.
    #[inline]
    fn stroke(self, age: f32, tremble: f32, gate: bool, over: f32, draws: f32) -> Stroke {
        let held = Stroke {
            speed: 1.0,
            weight: 1.0,
            down: gate,
        };
        match self {
            Self::Detache => held,
            Self::Legato => Stroke {
                down: gate || over < JOINED,
                ..held
            },
            Self::Martele if age < HAMMERED => {
                let way = age / HAMMERED;
                Stroke {
                    speed: 1.6 * (1.0 - way * way),
                    weight: 1.6 - 1.1 * (3.0 * way).min(1.0),
                    down: true,
                }
            }
            Self::Spiccato if age < BOUNCED => Stroke {
                speed: 1.6,
                weight: 1.2 * sin_cos(PI * age / BOUNCED).0,
                down: true,
            },
            // A firm start, then a bow that rests ever lighter.
            Self::Staccato if age < draws => Stroke {
                speed: 1.0,
                weight: 1.5 - 0.5 * age / draws,
                down: true,
            },
            // The bow slows down and eases off, so the note fades and does not
            // stop dead. By the end it weighs nothing, and lets the string go
            // without a pluck.
            Self::Staccato if age < draws + STOPS => {
                let rest = 1.0 - (age - draws) / STOPS;
                Stroke {
                    speed: rest * rest,
                    weight: rest.max(0.02),
                    down: true,
                }
            }
            Self::Martele | Self::Staccato | Self::Spiccato => Stroke { down: false, ..held },
            Self::Tremolo => Stroke {
                speed: if tremble < 0.5 { 1.0 } else { -1.0 },
                weight: TREMOLO_WEIGHT,
                ..held
            },
            Self::Harmonic => Stroke { weight: 0.7, ..held },
            Self::HighHarmonic => Stroke { weight: 0.5, ..held },
            Self::Pizzicato => Stroke { down: false, ..held },
        }
    }
}

/// How a bow goes in the middle of a note: what someone who joins in has to know.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bowing {
    technique: Technique,
    tremble: f32,
    begun: bool,
    used: f32,
    way: f32,
}

/// Everything about one bowed string but the waves on it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct State {
    instrument: Instrument,
    /// How large the body is, as a multiple of the usual one.
    size: f32,
    seed: u32,
    rate: f32,
    /// How long a sample lasts, in seconds.
    beat: f32,
    rings: [f32; 2],
    arm: Arm,
    nut: Half,
    bridge: Half,
    loss: Loss,
    keep: f32,
    lost: [f32; 2],
    /// The pitch now, and how fast it follows the note.
    hz: f32,
    glide: f32,
    /// What the strings are made for: the pitch, the place, and the weight.
    made: [f32; 3],
    /// The same for the loss filter, and how many looks ago it was made.
    lossy: [f32; 3],
    looks: u32,
    /// How many samples the loss delays the note the hand rocks round.
    late: f32,
    /// How much the friction varies, and its random numbers.
    rough: f32,
    roughest: f32,
    hair: Rng,
    /// The hand on the string, and its vibrato.
    hand: Hand,
    /// The friction now, as a share of the bow's weight.
    grip: f32,
    /// The twist that comes back to the bow from each side, and how fast it follows.
    twist: f32,
    untwist: f32,
    technique: Technique,
    /// Seconds since the note began, and since it was let go, up to [`LONG_AGO`].
    age: f32,
    over: f32,
    /// How long this note's bow draws when it is staccato, in seconds. Set as the
    /// note starts, so a pitch that falls later never wakes a stroke that is over.
    draws: f32,
    /// Where a tremolo bow is in its way there and back, from 0 to 1.
    tremble: f32,
    /// How fast this player trembles, as a multiple of [`TREMBLES`].
    pace: f32,
    /// Whether a note was bowed before, so that the next one turns the bow.
    begun: bool,
    /// The stroke in the last sample.
    stroke: Stroke,
    /// The wave that a finger has let go, and the rest of its way to slip off.
    pulled: f32,
    /// How far it is pulled, from 0 to 1.
    pull: f32,
    slipping: f32,
    /// Seconds the finger still rests on the string.
    touching: f32,
    home: f32,
    back: f32,
    /// The most the speed may change now, in m/s².
    most: f32,
    /// The weight now, as [`most_weight`] gives it.
    force: f32,
    level: f32,
    /// How fast the level rises.
    settle: f32,
    wood: Wood,
    /// The body's many small resonances.
    grain: Grain,
    /// Whether the memory of those resonances must be cleared before the next
    /// sample.
    clear: bool,
    /// The sound through a bridge with a mute on it.
    muted: f32,
    heavier: f32,
    parting: Parting,
    wait: u32,
    /// The longest a half can be, in samples.
    longest: f32,
    /// Which way the bow goes, 1 or -1, or 0 before it first moved, and whether it
    /// turned in this sample.
    goes: f32,
    turned: bool,
    /// Whether the bow moved in the last sample, whether the arm alone started a
    /// stroke in it, and the seconds since the arm last did, up to [`LONG_AGO`].
    moves: bool,
    starts: bool,
    since: f32,
    /// How wide the string swings, for the face.
    swing: f32,
    swing_keeps: f32,
    /// The widest swing since the last look.
    highest: f32,
}

/// What a string that `rings` so long loses at `hz`.
fn make(hz: f32, [ring, middle_ring]: [f32; 2]) -> Make {
    Make {
        hz,
        ring,
        middle_ring,
        high_ring: 0.12,
        middle_hz: 900.0,
        high_hz: 4000.0,
        stiffness: 0.0,
    }
}

/// The most weight a string bears at a bow's `speed` and `place` (Schelleng, with
/// the curve's sliding speed). It is in m/s: newtons over the string's wave
/// impedance.
fn most_weight(speed: f32, place: f32) -> f32 {
    2.0 * (speed + place * HALVED_AT) / ((STICKING - SLIDING) * place)
}

/// How hard a bow really presses at `place` when `weight` is asked of it, both as
/// shares of what the string bears.
#[inline]
fn eased(weight: f32, place: f32) -> f32 {
    let over = weight - EASES_AT;
    if over <= 0.0 {
        return weight;
    }
    let room = (BEARS_AT_MOST - BEARS_LESS_NEAR / place - EASES_AT).max(0.01);
    EASES_AT + over * room / (over + room)
}

/// The least a bow of weight `force` must gain speed for a clean start, in m/s²
/// (Guettler, 2002).
fn least_start(hz: f32, force: f32, place: f32) -> f32 {
    let root = (2.0 * STICKING * STICKING - STICKING * SLIDING).sqrt();
    place * (1.0 - place) * force * (3.0 * STICKING - SLIDING - 2.0 * root) * hz
}

impl State {
    /// A still viola, its body `size` times as large, on lines of `length`
    /// samples.
    fn new(rate: f32, seed: u32, size: f32, length: usize) -> Self {
        let instrument = Instrument::Viola;
        let kind = instrument.kind();
        let (loss, keep) = make(220.0, kind.rings).losses(rate, &|_| 0.0);
        Self {
            instrument,
            size,
            seed,
            rate,
            beat: rate.recip(),
            rings: kind.rings,
            arm: Arm::new(kind.bow, rate),
            nut: Half::new(),
            bridge: Half::new(),
            loss,
            keep,
            lost: [0.0; 2],
            hz: 0.0,
            glide: 1.0 - exp(-(LOOK as f32) / (0.005 * rate)),
            made: [0.0; 3],
            lossy: [f32::MIN_POSITIVE, 0.0, 0.0],
            looks: 0,
            late: 0.0,
            rough: 0.0,
            roughest: ROUGHEST * (rate / 48_000.0).sqrt(),
            hair: Rng::new(seed),
            hand: Hand::new(seed),
            grip: STICKING,
            twist: 0.0,
            untwist: 0.0,
            technique: Technique::Detache,
            age: LONG_AGO,
            draws: STACCATO,
            over: LONG_AGO,
            tremble: 0.0,
            pace: 1.0,
            begun: false,
            stroke: Stroke::NONE,
            pulled: 0.0,
            pull: 1.0,
            slipping: 0.0,
            touching: 0.0,
            home: exp(-4.0 / (TOUCHES * rate)),
            back: exp(-1.0 / (COMES_BACK * rate)),
            most: 1.0,
            force: 0.0,
            level: 0.0,
            settle: 1.0 - exp(-(LOOK as f32) / (0.03 * rate)),
            wood: Wood::new(&wood::sized(&kind.body, size), rate),
            grain: grained(kind, size, rate),
            clear: false,
            muted: 0.0,
            heavier: 1.0 - exp(-TAU * MUTED / rate),
            parting: Parting::new(rate),
            wait: 0,
            longest: length as f32 - 4.0,
            goes: 0.0,
            turned: false,
            moves: false,
            starts: false,
            since: LONG_AGO,
            swing: 0.0,
            swing_keeps: exp(-(LOOK as f32) / (SWING_FALLS * rate)),
            highest: 0.0,
        }
    }

    /// Turns into `instrument`, in the same hands. What rang fades away.
    fn become_one(&mut self, instrument: Instrument) {
        self.instrument = instrument;
        let kind = instrument.kind();
        self.parting.cut();
        self.wood = Wood::new(&wood::sized(&kind.body, self.size), self.rate);
        self.grain = grained(kind, self.size, self.rate);
        self.clear = true;
        self.muted = 0.0;
        self.rings = kind.rings;
        self.arm.take(kind.bow);
        self.made = [0.0; 3];
        self.lossy = [f32::MIN_POSITIVE, 0.0, 0.0];
        self.wait = 0;
    }

    /// Follows the note, the place, and the weight, once in a while. The note
    /// `hz` is what the hand has `swung` it to.
    fn look(&mut self, [hz, swung]: [f32; 2], speed: f32, weight: f32, place: f32, [playing, bowed]: [bool; 2]) {
        // The note the hand rocks round.
        let note = hz / swung;
        let new = self.hz == 0.0;
        self.hz = if new { hz } else { self.hz + self.glide * (hz - self.hz) };
        if (self.hz / hz - 1.0).abs() < 1e-5 {
            self.hz = hz;
        }
        let hz = self.hz;
        // The bow cannot come nearer than the few samples a wave is read from, so a
        // very high note is bowed a little farther out, and weighted for it.
        let place = place.max(NEAREST * hz / self.rate);
        // The friction's lag is a larger part of a short period, so a high note
        // bears less.
        let weight = weight / (1.0 + (hz / BEARS_LESS).powi(2));
        // A string that rings by itself is not late.
        let heavy = weight;
        let weight = eased(weight, place);
        let held = if bowed { weight } else { -1.0 };
        let asked = [hz, place, held];
        let rings = if self.technique == Technique::Pizzicato {
            self.rings.map(|ring| FINGERED * ring)
        } else {
            self.rings
        };
        if self.made != asked || self.lossy != [if swung == 1.0 { hz } else { note }, place, held] {
            self.made = asked;
            let late = if bowed {
                (LATE[0] - LATE[1] * hz + held * held * (LATER[0] + LATER[1] / hz)) * self.rate
            } else {
                0.0
            };
            let period = self.rate / hz - late;
            let late_at = |loss: &Loss, at: f32| loss.does(TAU * at / self.rate).1;
            let split = |late: f32| {
                let near = (period * place - late).max(3.0);
                (near, period - late - near)
            };
            // The loss costs the most to work out. While things move a little it
            // gets a new one at every eighth look. The pitch is right at each. It is
            // made for the note the hand rocks round, so a vibrato alone never
            // asks for a new one: across its few cents the loss hardly changes.
            self.looks += 1;
            let centre = if swung == 1.0 { hz } else { note };
            let rocked = [centre, place, held];
            let jumped = (centre / self.lossy[0] - 1.0).abs() > 0.01;
            // Rocked round the same note, and the weight that follows the pitch
            // within a percent: kept.
            let kept = swung != 1.0
                && (centre / self.lossy[0] - 1.0).abs() < 2e-3
                && (place / self.lossy[1] - 1.0).abs() < 1e-2
                && (held - self.lossy[2]).abs() <= 1e-2 * self.lossy[2].abs();
            if (self.looks >= 8 && !kept) || jumped {
                (self.looks, self.lossy) = (0, rocked);
                self.untwist = per_sample(TWIST_PERIODS / centre, self.rate);
                // The loss depends on where the waves are read, and that on the
                // loss. After a jump the last one says little, so it goes twice.
                for _ in 0..if jumped { 2 } else { 1 } {
                    let (near, far) = split(late_at(&self.loss, hz));
                    let (near, far) = (weights(near.fract()), weights(far.fract()));
                    let read = |turn: f32| reading_loss(&near, turn) + reading_loss(&far, turn);
                    (self.loss, self.keep) = make(centre, rings).losses(self.rate, &read);
                }
                self.late = late_at(&self.loss, centre);
            }
            // While the hand rocks, the loss delays every swing as it does the
            // note. On E6 the pitch differs by a fifth of a cent at most at 12
            // cents, and by a cent and a half, 3% of the swing, at 50.
            let late = if swung == 1.0 {
                late_at(&self.loss, hz)
            } else {
                self.late
            };
            let (near, far) = split(late);
            self.bridge.aim(near, self.longest, new);
            self.nut.aim(far, self.longest, new);
        } else {
            self.bridge.arrive(self.longest);
            self.nut.arrive(self.longest);
        }
        let speed = speed.abs();
        self.force = weight * most_weight(speed, place);
        // A bow that is asked to press harder starts as fast as that needs.
        self.most = (START * least_start(hz, heavy * most_weight(speed, place), place)).max(0.5);
        if !playing {
            // A string that rings on after the bow keeps its level.
            return;
        }
        // Half of the loudness that a faster or nearer bow gives is evened out.
        let semitone = (12.0 * core::f32::consts::LOG2_E * ln(f64::from(hz / swung / LOWEST_HZ)) as f32)
            .clamp(0.0, NOTES as f32 - 1.001);
        let below = semitone as usize;
        let way = semitone - below as f32;
        let evens = self.instrument.evens();
        let even = evens[below] + way * (evens[below + 1] - evens[below]);
        let fall = (speed / place / USUAL).max(0.2);
        let soft = if self.technique == Technique::HighHarmonic {
            SOFT
        } else {
            1.0
        };
        let level = soft * even / (USUAL * fall.sqrt());
        // It falls at once, so a sudden stroke is never too loud.
        let share = if new || level < self.level { 1.0 } else { self.settle };
        self.level += share * (level - self.level);
    }

    /// What a finger adds to the string, where the wave would be `free`. It rests
    /// there, pulls, and lets go: a step, as a pulled string springs back, which
    /// is round as the finger is.
    #[inline]
    fn finger(&mut self, free: f32) -> f32 {
        if self.touching > 0.0 {
            self.touching -= self.beat;
            // The string comes back to the finger, from the last pluck's place.
            self.pulled = flushed(self.pulled * self.home);
            return self.pulled - 0.5 * free;
        }
        if self.slipping > 0.0 {
            let before = self.slipping;
            self.slipping = (self.slipping - self.beat / SLIPS_OFF).max(0.0);
            let round = |x: f32| 0.5 - 0.5 * sin_cos(PI * x).1;
            self.pulled += PLUCKED * self.pull * (round(before) - round(self.slipping));
        } else {
            self.pulled = flushed(self.pulled * self.back);
        }
        self.pulled
    }

    /// What a bow at speed `bow`, weighted with `force`, adds to the speed of the
    /// string, when the arriving waves alone would move it at `free`.
    #[inline]
    fn under_bow(&mut self, bow: f32, force: f32, free: f32) -> f32 {
        // Pushing the string moves it aside and twists it.
        let both = TWIST / (1.0 + TWIST);
        // The twist comes back from both sides.
        let skin = free + 2.0 * self.twist;
        let gap = (bow - skin).abs();
        // The friction holds up to its grip. Past that the hair slides.
        let push = 0.5 * force / both;
        // Hair that rests on the string is quiet.
        let slip = gap - gap.min(push * self.grip);
        let to = SLIDING + (STICKING - SLIDING) / (1.0 + slip * (1.0 / HALVED_AT));
        // The grip goes to what this speed leaves, as the hair slides or rests.
        let worn = (slip * (1.0 / WEARS) + 1.0 / HEALS) * self.beat;
        self.grip += worn / (1.0 + worn) * (to - self.grip);
        // The grip of this sample, not of the last one, holds the string.
        // The hair is rough, but quiet while it rests on the string.
        let slides = (STICKING - self.grip) * (1.0 / (STICKING - SLIDING));
        let rough = 1.0 + slides * self.rough * (2.0 * self.hair.draw() - 1.0);
        let given = gap.min(push * self.grip * rough);
        let shares = (bow - skin).signum() * both;
        let given = given * shares;
        let away = self.twist + given * (1.0 / TWIST);
        self.twist += self.untwist * (-UNTWISTS * away - self.twist);
        given
    }

    /// Starts a note at `hz`, pulled by `pull` when it is plucked.
    #[inline]
    fn start(&mut self, settings: &Settings, pull: f32, hz: f32) {
        if (self.technique == Technique::Pizzicato) != (settings.technique == Technique::Pizzicato) {
            // The string rings for another time, from now on.
            self.lossy = [f32::MIN_POSITIVE, 0.0, 0.0];
        }
        self.technique = settings.technique;
        self.age = 0.0;
        self.draws = STACCATO.max(STACCATO_WAVES / hz.max(LOWEST_HZ));
        self.tremble = 0.0;
        if self.technique != Technique::Pizzicato {
            // A new note is a new stroke, the other way, after a rest too: as
            // long as the bow has room that way.
            if settings.turns && self.begun && self.technique != Technique::Legato {
                let other = -self.arm.way;
                let up = other * settings.speed >= 0.0;
                let room = if up { 1.0 - self.arm.used } else { self.arm.used };
                if room >= ROOM {
                    self.arm.way = other;
                }
            }
            self.begun = true;
        }
        if self.technique == Technique::Pizzicato {
            self.slipping = 1.0;
            self.touching = TOUCHES;
            self.pull = pull;
        } else {
            // The bow takes the finger's place.
            self.slipping = 0.0;
            self.touching = 0.0;
        }
        self.wait = 0;
    }

    /// The next sample, with the waves on `lines`.
    #[inline]
    fn tick(&mut self, [nut, bridge, memory]: &mut [Box<[f32]>; 3], settings: &Settings, play: Play) -> f32 {
        let &Settings { speed, place, .. } = settings;
        if self.instrument != settings.instrument {
            self.become_one(settings.instrument);
        }
        if self.clear {
            memory.fill(0.0);
            self.clear = false;
        }
        self.rough = settings.hair * self.roughest;
        if let Some(pull) = play.strike {
            self.start(settings, pull, play.hz);
            self.hand.lands();
        }
        self.over = if play.gate {
            0.0
        } else {
            (self.over + self.beat).min(LONG_AGO)
        };
        let stroke = self
            .technique
            .stroke(self.age, self.tremble, play.gate, self.over, self.draws);
        self.age = (self.age + self.beat).min(LONG_AGO);
        self.tremble += TREMBLES * self.pace * self.beat;
        if self.tremble >= 1.0 {
            self.tremble -= 1.0;
        }
        if self.stroke.down && !stroke.down {
            // The weight goes on from what the stroke left, and from there to the
            // plain one if the arm moves.
            self.arm.on *= (self.stroke.weight / stroke.weight).min(1.0);
            self.wait = 0;
        }
        self.stroke = stroke;
        if self.wait == 0 {
            self.wait = LOOK;
            self.arm.rest();
            self.twist = flushed(self.twist);
            self.grain.rest();
            self.swing = flushed(self.highest.max(self.swing * self.swing_keeps));
            self.highest = 0.0;
            let moved = self.arm.moved.abs();
            let plucked = self.technique == Technique::Pizzicato && play.gate;
            let playing = stroke.down || plucked || moved > 1e-3;
            let fastest = if plucked {
                // At the place of the control, not at the one 2.5 times as far in
                // where the hand plucks. So a pluck is up to 4 dB louder than its
                // pull alone, which makes up for its shorter ring.
                USUAL * place
            } else if stroke.down {
                speed.abs()
            } else {
                0.0
            };
            let fastest = fastest.max(moved).max(self.arm.speed.abs());
            let vibrato = match self.technique {
                Technique::Harmonic | Technique::HighHarmonic => 0.0,
                _ => settings.vibrato,
            };
            let octave = match self.technique {
                Technique::Harmonic => 2.0,
                Technique::HighHarmonic => 4.0,
                _ => 1.0,
            };
            let place = if self.technique == Technique::Pizzicato {
                (PLUCKS_AT * place).min(0.45)
            } else {
                place
            };
            let hz = (octave * play.hz.max(LOWEST_HZ)).min(HIGHEST_HZ.min(0.1 * self.rate));
            let bowed = stroke.down || moved > 1e-3;
            // A hand that plucks does not press, so nothing growls.
            let weight = if self.technique == Technique::Pizzicato {
                settings.weight.min(1.0)
            } else {
                settings.weight * stroke.weight
            };
            // The table that evens the notes is read at the note, not at the swing.
            let swung = self.hand.moves(vibrato, LOOK as f32 / self.rate);
            let hz = (hz * swung).min(HIGHEST_HZ.min(0.1 * self.rate));
            self.look([hz, swung], fastest, weight, place, [playing, bowed]);
        }
        self.wait -= 1;
        let most = match self.technique {
            Technique::Tremolo if stroke.down => self.most.max(HURRIES),
            // Only while the bow stops the string. An arm that moves later starts
            // as gently as it does after any stroke.
            Technique::Staccato if stroke.down && self.age >= self.draws => self.most.max(HURRIES),
            _ => self.most,
        };
        let bows = self.technique != Technique::Pizzicato;
        let drawn = speed * stroke.speed;
        let bow = self.arm.tick(drawn, play.arm, stroke.down, settings.turns, most, bows);
        self.turned = false;
        if bow.abs() > GOES && bow.signum() != self.goes {
            self.turned = self.goes != 0.0;
            self.goes = bow.signum();
        }
        let moves = bow.abs() > GOES;
        self.since = (self.since + self.beat).min(LONG_AGO);
        self.starts = moves && (self.turned || !self.moves) && !play.gate && self.since >= STROKES_APART;
        self.moves = moves;
        if self.starts {
            self.since = 0.0;
        }
        let from_nut = -self.nut.read(nut);
        let at_bridge = self.bridge.read(bridge);
        let from_bridge = -self.loss.tick(at_bridge * self.keep, &mut self.lost);
        let free = from_nut + from_bridge;
        let adds = self.under_bow(bow, self.force * self.arm.on, free) + self.finger(free);
        self.nut.write(nut, from_bridge + adds);
        self.bridge.write(bridge, from_nut + adds);
        self.highest = self.highest.max(at_bridge.abs());
        let sound = self.wood.mixed(at_bridge * self.level, settings.body);
        let sound = self.grain.tick(memory, sound, settings.body);
        // A heavy bridge passes less of what is fast.
        self.muted = flushed(self.muted + self.heavier * (sound - self.muted));
        self.parting.tick(sound + settings.mute * (self.muted - sound))
    }
}

/// The small resonances of `kind`'s body, `size` times as large as usual.
fn grained(kind: &Kind, size: f32, rate: f32) -> Grain {
    let [larger, heard] = kind.grain;
    Grain::new(rate, larger * size, heard)
}

/// How loud a usual note at `hz` is, as the ear hears it: the partials of a saw
/// through the body.
fn loudness(kind: &Kind, hz: f32) -> f32 {
    let body = &kind.body;
    let grain = grained(kind, 1.0, 96_000.0);
    let mut sum = 0.0;
    for n in 1..=60 {
        let at = hz * n as f32;
        if at > 14_000.0 {
            break;
        }
        // The corner of the wave is round, so high partials are weaker.
        let height = 2.0 / (n as f32 * PI) / (1.0 + (at / 4000.0).powi(2));
        // The small resonances, as the notes within a semitone of this one meet
        // them on average: the table is read between semitones too.
        let grained = (0..5)
            .map(|k| {
                grain
                    .exact(at * exp2((k as f32 - 2.0) / 60.0), USUAL_BODY, 96_000.0)
                    .powi(2)
            })
            .sum::<f32>()
            / 5.0;
        let answer = wood::answer(body, at, USUAL_BODY);
        sum += (height * answer * heard(at)).powi(2) * grained;
    }
    (0.5 * sum).sqrt().max(1e-3)
}

/// What each note of `body` is multiplied with to be as loud as the others, from
/// [`LOWEST_HZ`] up by semitones.
fn evened(kind: &Kind) -> [f32; NOTES] {
    let loud: [f32; NOTES] = std::array::from_fn(|k| loudness(kind, LOWEST_HZ * exp2(k as f32 / 12.0)));
    std::array::from_fn(|k| {
        let (below, above) = (loud[k.saturating_sub(1)], loud[(k + 1).min(NOTES - 1)]);
        LOUD / (0.25 * below + 0.5 * loud[k] + 0.25 * above)
    })
}

/// One bowed string, its body, and the arm that plays it.
///
/// ```
/// use kudelma_dsp::bowed::{Bowed, Instrument, Play, Settings};
///
/// let mut viola = Bowed::new(48_000.0, 1);
/// let settings = Settings::usual(Instrument::Viola);
/// let start = Play { hz: 220.0, gate: true, strike: Some(1.0), arm: 0.0 };
/// let _ = viola.tick(&settings, start);
/// let held = Play { strike: None, ..start };
/// let loudest = (0..48_000).map(|_| viola.tick(&settings, held).abs()).fold(0.0, f32::max);
/// assert!(loudest > 0.05);
/// // A bow at 0.2 m/s has used about a third of its 0.65 m in a second.
/// assert!((viola.used() - 0.3).abs() < 0.02);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Bowed {
    state: State,
    /// The waves between the bow and the nut, and between it and the bridge, and
    /// the memory of the body's small resonances.
    lines: [Box<[f32]>; 3],
}

impl Bowed {
    /// A still viola, at a sample rate above 0. `seed` picks the noise of the
    /// hair. Allocates. The first one of a program also works out how loud each
    /// instrument is, which takes some milliseconds.
    #[inline]
    #[must_use]
    pub fn new(rate: f32, seed: u32) -> Self {
        Self::sized(rate, seed, 1.0)
    }

    /// The same, on a body `size` times as large.
    fn sized(rate: f32, seed: u32, size: f32) -> Self {
        debug_assert!(rate > 0.0);
        for instrument in Instrument::ALL {
            instrument.evens();
        }
        // One period of the lowest note.
        let length = ((1.05 / LOWEST_HZ * rate) as usize + 8).next_power_of_two();
        Self {
            state: State::new(rate, seed, size, length),
            lines: [
                vec![0.0; length].into(),
                vec![0.0; length].into(),
                vec![0.0; grain::capacity(rate)].into(),
            ],
        }
    }

    /// Back to the state of [`new`](Self::new) with `seed`, with no allocation.
    #[inline]
    pub fn reset(&mut self, seed: u32) {
        let size = self.state.size;
        self.renew(seed, size);
    }

    /// The same, on a body `size` times as large.
    fn renew(&mut self, seed: u32, size: f32) {
        self.still();
        self.state = State::new(self.state.rate, seed, size, self.lines[0].len());
    }

    /// Draws the noise of the hair from `seed` on. What sounds goes on.
    #[inline]
    pub fn reseed(&mut self, seed: u32) {
        self.state.seed = seed;
        self.state.hair = Rng::new(seed);
        self.state.hand.reseed(seed);
    }

    /// Takes over `other`'s state, with no allocation. False, with nothing
    /// changed, when the two were made for other sample rates.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        if self.state.rate != other.state.rate {
            return false;
        }
        self.state = other.state;
        for (line, from) in self.lines.iter_mut().zip(&other.lines) {
            line.copy_from_slice(from);
        }
        true
    }

    /// Trembles `pace` times as fast as usual from now on, above 0. No two players
    /// of a section tremble alike.
    fn pace(&mut self, pace: f32) {
        debug_assert!(pace > 0.0);
        self.state.pace = pace;
    }

    /// How the bow goes now, for someone who joins in.
    #[inline]
    fn bowing(&self) -> Bowing {
        let State {
            technique,
            tremble,
            begun,
            arm: Arm { used, way, .. },
            ..
        } = self.state;
        Bowing {
            technique,
            tremble,
            begun,
            used,
            way,
        }
    }

    /// Sits down in the middle of a note that others play as `first` does: a still
    /// string, with the bow about to land where theirs is and go the same way.
    fn sit(&mut self, first: Bowing) {
        self.still();
        let state = &mut self.state;
        state.technique = first.technique;
        state.tremble = first.tremble;
        state.begun = first.begun;
        state.arm.used = first.used;
        state.arm.way = first.way;
        state.stroke = Stroke::NONE;
        (state.age, state.over) = (LONG_AGO, LONG_AGO);
        (state.slipping, state.touching, state.pulled) = (0.0, 0.0, 0.0);
        state.arm.on = 0.0;
        state.arm.speed = 0.0;
        state.wait = 0;
    }

    /// Makes the body `size` times as large as the usual one. What sounds goes on
    /// without a click.
    fn size(&mut self, size: f32) {
        let state = &mut self.state;
        if state.size == size {
            return;
        }
        state.size = size;
        state.parting.cut();
        state.wood = Wood::after(
            &wood::sized(&state.instrument.kind().body, size),
            state.rate,
            &state.wood,
        );
        state.grain = grained(state.instrument.kind(), size, state.rate);
        state.clear = true;
        state.muted = 0.0;
    }

    /// Takes the waves off the string.
    fn still(&mut self) {
        self.lines.iter_mut().for_each(|line| line.fill(0.0));
    }

    /// How much of the bow is used, from 0 to 1.
    #[inline]
    #[must_use]
    pub fn used(&self) -> f32 {
        self.state.arm.used
    }

    /// Whether the bow began to go the other way in the last sample: at its end,
    /// with a new stroke, or as the arm or the speed asks.
    #[inline]
    #[must_use]
    pub fn turned(&self) -> bool {
        self.state.turned
    }

    /// Whether the arm alone, with no note held, started a stroke in the last sample:
    /// from rest, or as it turned. At most 20 times a second.
    #[inline]
    #[must_use]
    pub fn starts(&self) -> bool {
        self.state.starts
    }

    /// Whether the bow goes the way it first does, for which it is used up from 0
    /// to 1.
    #[inline]
    #[must_use]
    pub fn goes_on(&self) -> bool {
        self.state.goes >= 0.0
    }

    /// How much of the bow's weight is on the string, from 0 in the air to 1.
    #[inline]
    #[must_use]
    pub fn on_string(&self) -> f32 {
        self.state.arm.on
    }

    /// How wide the string swings, from 0 at rest. A usual note is near 0.5, and
    /// hard ones go past 1.
    #[inline]
    #[must_use]
    pub fn swing(&self) -> f32 {
        self.state.swing / FULL_SWING
    }

    /// The bytes that it holds on the heap.
    #[inline]
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        self.lines.iter().map(|line| size_of_val(&**line)).sum()
    }

    /// The next sample.
    ///
    /// The note, the weight, and the place are read every 32 samples, and the
    /// string gets there smoothly. The bow gathers speed no faster than gives a
    /// clean start. The body, the mute, and the hair act at once.
    #[inline]
    pub fn tick(&mut self, settings: &Settings, play: Play) -> f32 {
        debug_assert!(settings.weight > 0.0 && settings.place > 0.0 && settings.place < 0.5);
        self.state.tick(&mut self.lines, settings, play)
    }
}

#[cfg(test)]
mod tests;
