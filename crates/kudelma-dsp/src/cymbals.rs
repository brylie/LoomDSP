//! Cymbals: thin metal plates that are struck. The first is the hi-hat, two
//! plates on a stand that a pedal closes.
//!
//! - **The plates** ring as many modes of a thin plate (modal synthesis: J.
//!   M. Adrien, 1991). A thin plate's modes grow closer as they rise: their
//!   number in each octave doubles (N. H. Fletcher and T. D. Rossing, *The
//!   Physics of Musical Instruments*, 1998, on plates). Here 192 modes run
//!   from a few hundred hertz to 21 kHz, with a fixed jitter of their own.
//!   Each is only a little louder than its neighbours, so they blend into the
//!   shimmer of metal rather than a chord. Above about 8 kHz the ear hears
//!   neighbouring modes as one band of sound (its critical bands, E. Zwicker,
//!   1961), so there fewer modes, a little louder, and the wash carry the
//!   sound. The modes saved go between 1 and 8 kHz, where the ear hears each
//!   partial of a recorded hi-hat. The spacing is our own fit.
//! - **Where the stick lands** decides how much each mode takes, through the
//!   shape of the mode across the plate: a high mode has many rings of
//!   motion, so a small move of the stick changes it a lot. No two strokes
//!   sound quite alike.
//! - **The stick's contact** is a short tick of hiss at the top of the
//!   spectrum, gone in a few hundredths of a second.
//! - **The wash** is noise in a few bands that follows how loud the plates
//!   ring. Above 5 kHz it fills between the partials, as the ear hears them
//!   there. Lower, a quiet band stands for the many weak modes and the
//!   plates' touches below what each partial carries, so the partials stand
//!   only 10 to 20 dB above it, as recorded.
//! - **A hard stroke grows brighter after it lands.** A plate that swings far
//!   passes energy from its low modes to its high ones (S. A. Van Duyne and
//!   J. R. Pierce, a meeting abstract of the Acoustical Society of America,
//!   1995, on passive energy transfer in gongs and cymbals). Here the low
//!   modes lose energy in proportion to the square of how far they swing, and
//!   it drives the high modes as a random push. The method is our own.
//! - **The pedal** sets the gap between the plates. Closed, the plates press
//!   on each other and every mode dies fast. Half-way, they touch only when
//!   they swing more than the gap, and each touch is a random push on the
//!   high modes: the sizzle. Closing the pedal claps the plates together: the
//!   chick. It also stops what rings.

use crate::filter::{flushed, svf};
use crate::noise::next_white;
use crate::ring::{LN_1000, Mallet, Ring, heard, turn, wakes};
use crate::share::per_sample;

/// Which cymbal is struck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    /// Two plates on a stand that a pedal closes.
    HiHat,
}

impl Instrument {
    /// Every cymbal, in the order of a list.
    pub const ALL: [Self; 1] = [Self::HiHat];

    /// Its numbers.
    const fn kind(self) -> &'static Kind {
        match self {
            Self::HiHat => &HI_HAT,
        }
    }
}

/// What a cymbal is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Which cymbal the next stroke plays.
    pub instrument: Instrument,
    /// How much higher than its usual size it sounds, as a ratio above 0: 2 is
    /// one octave up.
    pub tune: f32,
    /// Where it is struck, from 0 on the flat top near the middle to 1 on the
    /// edge with the side of the stick.
    pub place: f32,
    /// The foot, from 0 (up: the plates apart) to 1 (down: closed).
    pub pedal: f32,
    /// How long an open cymbal rings, as a multiple of its usual time.
    pub ring: f32,
}

impl Settings {
    /// The usual stroke: on the top, closed, ringing its usual time.
    #[inline]
    #[must_use]
    pub const fn usual(instrument: Instrument) -> Self {
        Self {
            instrument,
            tune: 1.0,
            place: 0.3,
            pedal: 1.0,
            ring: 1.0,
        }
    }
}

/// How many modes ring below the upward passing, and how many above it. Each
/// is a whole number of sixteens, the width of [`Ring::tick_wide`]'s sums.
const LOW: usize = 48;
const HIGH: usize = 144;

/// Every mode.
const MODES: usize = LOW + HIGH;

/// The numbers of one cymbal.
#[derive(Debug)]
struct Kind {
    /// Where the modes lie: pairs of hertz and how many modes lie below it,
    /// rising, from 0 at the lowest mode to [`MODES`] at the highest. Between
    /// two points the modes are an even step apart.
    modes: &'static [(f32, f32)],
    /// How long a mode rings with the plates apart, in seconds for 60 dB: at
    /// the lowest mode, at [`MIDDLE`], and at the highest.
    open: [f32; 3],
    /// The same with the plates closed.
    closed: [f32; 3],
    /// How loud each third of an octave sounds after a usual stroke, in dB
    /// against the loudest: pairs of hertz and level, rising in hertz. The
    /// modes' levels are worked out from it.
    spectrum: &'static [(f32, f32)],
    /// The wash's bands: each one's centre in hertz and how loud it sounds
    /// against the modes.
    wash: [(f32, f32); WASH],
    /// The stick's contact: centre in hertz, level, and seconds to fall by 60
    /// dB.
    contact: [f32; 3],
    /// How long the stick touches, in seconds: the tip on the top, and the
    /// side of the stick on the edge.
    touch: [f32; 2],
    /// How much of the low modes' level goes to the high ones for each unit of
    /// swing.
    passes: f32,
    /// How many rings of motion the highest mode has across the plate.
    rings_across: f32,
}

/// How many bands of noise make the wash.
const WASH: usize = 5;

/// The pitch, in hertz, where the middle ring time of [`Kind::open`] holds.
const MIDDLE: f32 = 4000.0;

/// A pair of 14-inch plates. Our own fit to VCSL Hi-Hat Cymbal (CC0, 2026):
/// open, distinct partials from about 400 Hz to 16 kHz, 8 in the octave above
/// 500 Hz, 15 in the next, and about 25 in each from 2 to 8 kHz, each 11 to 18
/// dB above its neighbours; most energy from 4 to 16 kHz; every octave falls
/// about 25 dB a second; closed, about 150 to 200 dB a second in every octave.
const HI_HAT: Kind = Kind {
    modes: &[
        (380.0, 0.0),
        (500.0, 3.0),
        (1000.0, 13.0),
        (2000.0, 33.0),
        (4000.0, 71.0),
        (8000.0, 129.0),
        (16_000.0, 185.0),
        (21_000.0, 192.0),
    ],
    open: [2.6, 2.6, 2.2],
    closed: [0.35, 0.33, 0.28],
    spectrum: &[
        (380.0, -12.9),
        (400.0, -13.6),
        (500.0, -11.7),
        (630.0, -11.4),
        (800.0, -27.0),
        (1000.0, -17.8),
        (1250.0, -15.3),
        (1600.0, -9.7),
        (2000.0, -8.6),
        (2500.0, -12.3),
        (3150.0, -8.0),
        (4000.0, -4.3),
        (5000.0, -1.0),
        (6300.0, -1.2),
        (8000.0, -1.7),
        (10_000.0, -1.2),
        (12_500.0, 0.0),
        (16_000.0, -0.4),
        (20_000.0, -7.5),
        (21_000.0, -8.0),
    ],
    wash: [
        (520.0, 0.35),
        (2500.0, 0.55),
        (6000.0, 1.0),
        (11_000.0, 1.2),
        (16_500.0, 1.2),
    ],
    contact: [16_000.0, 2.5, 0.12],
    touch: [0.0001, 0.00016],
    passes: 0.6,
    rings_across: 25.0,
};

/// A number from 0 to 1 that belongs to mode `k` and `salt` alone: the plate's
/// own irregularity, the same every time.
fn own(k: usize, salt: u32) -> f32 {
    let mut x = (k as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

impl Kind {
    /// The lowest mode, in hertz.
    fn lowest(&self) -> f32 {
        self.modes.first().map_or(0.0, |&(hz, _)| hz)
    }

    /// The highest mode, in hertz.
    fn highest(&self) -> f32 {
        self.modes.last().map_or(0.0, |&(hz, _)| hz)
    }

    /// The pitch of mode `k`, in hertz: an even step between two points of
    /// [`modes`](Self::modes), moved by up to 0.4 of a step by the plate's own
    /// irregularity.
    fn natural(&self, k: usize) -> f32 {
        let x = k as f32 + 0.5 + 0.8 * (own(k, 1) - 0.5);
        for pair in self.modes.windows(2) {
            let [(a_hz, a_n), (b_hz, b_n)] = [pair[0], pair[1]];
            if x <= b_n {
                return a_hz + (b_hz - a_hz) * (x - a_n) / (b_n - a_n);
            }
        }
        self.highest()
    }

    /// How many modes lie in each hertz near `hz`.
    fn density(&self, hz: f32) -> f32 {
        for pair in self.modes.windows(2) {
            let [(a_hz, a_n), (b_hz, b_n)] = [pair[0], pair[1]];
            if hz <= b_hz {
                return (b_n - a_n) / (b_hz - a_hz);
            }
        }
        1.0
    }
}

/// How long mode `k` at `hz` rings, from the three times of a kind, moved by
/// up to a fifth either way by the plate's own irregularity.
fn ring_time(times: [f32; 3], lowest: f32, highest: f32, hz: f32, k: usize) -> f32 {
    let t = if hz < MIDDLE {
        let x = (hz / lowest).ln() / (MIDDLE / lowest).ln();
        times[0] + (times[1] - times[0]) * x
    } else {
        let x = (hz / MIDDLE).ln() / (highest / MIDDLE).ln();
        times[1] + (times[2] - times[1]) * x
    };
    t * (0.8 + 0.4 * own(k, 2))
}

/// How strongly mode `k` is struck at `place`: the shape of the mode across
/// the plate, as a wave with more rings the higher the mode. Near the edge the
/// low modes take a little more.
fn takes(kind: &Kind, k: usize, hz: f32, place: f32) -> f32 {
    let across = kind.rings_across * (hz / kind.highest()).sqrt();
    let phase = core::f32::consts::TAU * (own(k, 3) + across * place);
    let up = k as f32 / (MODES - 1) as f32;
    phase.cos() * (0.6 + 0.4 * (place * (1.0 - up) + (1.0 - place) * up))
}

/// The level in dB of a drawn spectrum at `hz`, straight between its points
/// on a scale of octaves.
fn drawn(points: &[(f32, f32)], hz: f32) -> f32 {
    let Some(&(first_hz, first_db)) = points.first() else {
        return 0.0;
    };
    if hz <= first_hz {
        return first_db;
    }
    for pair in points.windows(2) {
        let [(a_hz, a_db), (b_hz, b_db)] = [pair[0], pair[1]];
        if hz <= b_hz {
            let x = (hz / a_hz).ln() / (b_hz / a_hz).ln();
            return a_db + (b_db - a_db) * x;
        }
    }
    points.last().map_or(0.0, |&(_, db)| db)
}

/// The loudness each stroke is brought to at full strength.
const LOUD: f32 = 0.16;

/// Samples between two looks at the pedal and the swing.
const LOOK: u32 = 32;

/// Where the plates start to touch, as a share of the pedal's travel. Below
/// it, the gap is wider than any swing.
const TOUCHING: f32 = 0.35;

/// The pedal above which the plates are pressed together.
const PRESSED: f32 = 0.9;

/// How far a full swing must be from the gap for the plates to hit, as a
/// share of the gap of an open pair.
const GAP: f32 = 0.15;

/// How far behind the pedal the foot is followed, in seconds. A close that
/// takes about this long or less, from the plates' first touch to pressed,
/// claps them as hard as it can; a close ten times slower claps about a tenth
/// as hard. A drummer's quick close takes about 10 to 20 ms; our own number.
const QUICK_FOOT: f32 = 0.015;

/// Below this pitch, in hertz, a stroke on pressed plates wakes the modes
/// less, and a pitch an octave and a half below it or lower by the whole of
/// [`PRESSED_DB`]. Our own fit to VCSL Hi-Hat Cymbal: closed, the octaves from
/// 250 Hz to 4 kHz stand 5 to 10 dB lower against the top than open.
const PRESSED_BELOW: f32 = 5000.0;

/// How many dB less a stroke on pressed plates wakes the modes well below
/// [`PRESSED_BELOW`].
const PRESSED_DB: f32 = 7.0;

/// How hard the plates' touches push the high modes, for each unit of sizzle.
const SIZZLE_PUSH: f32 = 0.02;

/// How hard the passed energy pushes the high modes, for each unit passed.
const PASSED_PUSH: f32 = 1.0;

/// A tick of hiss through two band-pass filters.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Band {
    filter: svf::Coefficients,
    stages: [svf::Svf; 2],
    gain: f32,
    level: f32,
    keeps: f32,
}

impl Band {
    /// A silent band.
    fn new() -> Self {
        Self {
            filter: svf::Coefficients::from_gain(0.0, 1.0),
            stages: [svf::Svf::new(); 2],
            gain: 0.0,
            level: 0.0,
            keeps: 0.0,
        }
    }

    /// The next sample, with `keep` of the level kept.
    #[inline]
    fn tick(&mut self, keep: f32, seed: &mut u32) -> f32 {
        self.level = flushed(self.level * self.keeps * keep);
        if self.level < 1e-7 || self.gain == 0.0 {
            self.level = 0.0;
            return 0.0;
        }
        let one = self.stages[0].tick(next_white(seed) * self.gain, self.filter).band;
        self.stages[1].tick(one, self.filter).band * self.level
    }
}

/// One cymbal.
///
/// ```
/// use kudelma_dsp::cymbals::{Cymbal, Instrument, Settings};
///
/// let mut hat = Cymbal::new(48_000.0, 1);
/// let closed = Settings::usual(Instrument::HiHat);
/// assert!(hat.tick(&closed, Some(1.0)).is_finite());
/// assert!((0..480).any(|_| hat.tick(&closed, None) != 0.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cymbal {
    instrument: Instrument,
    rate: f32,
    /// The modes below the upward passing, and above it.
    low: Ring<LOW>,
    high: Ring<HIGH>,
    hz: [f32; MODES],
    /// Each mode's turn in a sample with no loss, and what it loses in a
    /// sample with the plates apart and with them closed. A move of the pedal
    /// or of the ring mixes the losses again, which is much cheaper than
    /// tuning the modes again.
    turns: [(f32, f32); MODES],
    losses: [[f32; 2]; MODES],
    contact: Band,
    /// The wash: noise that follows how loud the plates ring, for the
    /// continuum between their partials.
    wash: [Band; WASH],
    /// How loud the plates ring, followed slowly.
    ringing: f32,
    ringing_follows: f32,
    mallet: Mallet,
    seed: u32,
    /// The size the modes are tuned for, and the ring and the press the high
    /// modes are damped for.
    made: Option<f32>,
    damped: Option<[f32; 2]>,
    /// What one full stroke is multiplied by.
    even: f32,
    /// The pedal at the last look, and the swing of the plates.
    pedal: f32,
    /// The pedal, followed [`QUICK_FOOT`] behind, and how much of the way it
    /// moves in each look. How far the pedal is ahead of it tells how fast
    /// the foot came down.
    foot: f32,
    foot_follows: f32,
    swing: f32,
    highest: f32,
    swing_keeps: f32,
    /// How hard the plates touch each other, and how fast it follows the swing.
    sizzle: f32,
    sizzle_rises: f32,
    sizzle_falls: f32,
    /// What the high modes take from the low ones in each sample, from the
    /// last look.
    passing: f32,
    wait: u32,
}

impl Cymbal {
    /// A cymbal at rest, at a sample rate above 0. `seed`, which is not 0,
    /// picks its hiss.
    #[inline]
    #[must_use]
    pub fn new(rate: f32, seed: u32) -> Self {
        debug_assert!(rate > 0.0 && seed != 0);
        Self {
            instrument: Instrument::HiHat,
            rate,
            low: Ring::new(rate),
            high: Ring::new(rate),
            hz: [0.0; MODES],
            turns: [(0.0, 0.0); MODES],
            losses: [[0.0; 2]; MODES],
            contact: Band::new(),
            wash: [Band::new(); WASH],
            ringing: 0.0,
            ringing_follows: per_sample(0.01, rate),
            mallet: Mallet::new(),
            seed,
            made: None,
            damped: None,
            even: 0.0,
            pedal: 1.0,
            foot: 1.0,
            foot_follows: 1.0 - (-(LOOK as f32) / (QUICK_FOOT * rate)).exp(),
            swing: 0.0,
            highest: 0.0,
            swing_keeps: 0.97f32.powf(48_000.0 / rate),
            sizzle: 0.0,
            sizzle_rises: per_sample(0.002, rate),
            sizzle_falls: per_sample(0.02, rate),
            passing: 0.0,
            wait: 0,
        }
    }

    /// Back to the state of [`new`](Self::new) with `seed`.
    #[inline]
    pub fn reset(&mut self, seed: u32) {
        *self = Self::new(self.rate, seed);
    }

    /// Starts the hiss again from `seed`, which is not 0. What rings goes on.
    #[inline]
    pub fn reseed(&mut self, seed: u32) {
        debug_assert!(seed != 0);
        self.seed = seed;
    }

    /// How far the plates swing now, near 1 after a hard stroke.
    #[inline]
    #[must_use]
    pub const fn swing(&self) -> f32 {
        self.swing
    }

    /// How hard the plates touch each other now, from 0.
    #[inline]
    #[must_use]
    pub fn sizzles(&self) -> f32 {
        (self.sizzle / LOUD).min(1.0)
    }

    /// How long the lowest mode takes to fall by 60 dB with this pedal, in
    /// seconds.
    #[inline]
    #[must_use]
    pub fn rings(settings: &Settings) -> f32 {
        let kind = settings.instrument.kind();
        seconds(kind.open[0] * settings.ring, kind.closed[0], pressed(settings.pedal))
    }

    /// Mode `k`'s gain before the stroke's evening, from the kind's spectrum.
    /// A third of an octave holds as many modes as its width in hertz times
    /// their density, so each mode's share falls as the square root of that;
    /// and the usual stick wakes the high modes less, which is made up.
    fn level_of(kind: &Kind, k: usize, hz: f32) -> f32 {
        let db = drawn(kind.spectrum, hz);
        // The plate's own irregularity: up to 3 dB either way.
        let rough = 0.7 + 0.6 * own(k, 4);
        let woken = wakes(hz, kind.touch[0]).max(0.05);
        let crowd = kind.density(hz) * hz / (kind.density(kind.lowest()) * kind.lowest());
        rough * 10f32.powf(db / 20.0) / crowd.sqrt() / woken
    }

    /// Tunes the modes to the size, when nothing is tuned yet or a stick
    /// lands (`struck`), and damps them for the pedal and the ring. The low
    /// modes are damped at every look, since what they pass upward changes
    /// with their swing.
    fn look(&mut self, settings: &Settings, struck: bool) {
        let kind = self.instrument.kind();
        if self.made.is_none() || (struck && self.made != Some(settings.tune)) {
            self.made = Some(settings.tune);
            self.damped = None;
            let (lowest, highest) = (kind.lowest(), kind.highest());
            for k in 0..MODES {
                let natural = kind.natural(k);
                let hz = settings.tune * natural;
                let open = ring_time(kind.open, lowest, highest, natural, k);
                let closed = ring_time(kind.closed, lowest, highest, natural, k);
                let level = Self::level_of(kind, k, natural);
                self.hz[k] = hz;
                // A mode that never dies turns without shrinking. Above what
                // the sample rate carries there is no turn, and it is silent.
                self.turns[k] = turn(hz, f32::INFINITY, self.rate).unwrap_or((0.0, 0.0));
                self.losses[k] = [LN_1000 / (open * self.rate), LN_1000 / (closed * self.rate)];
                if k < LOW {
                    self.low.set(k, hz, open, level);
                } else {
                    self.high.set(k - LOW, hz, open, level);
                }
            }
            let [centre, _, _] = kind.contact;
            tune_band(&mut self.contact, centre * settings.tune, 0.9, self.rate);
            self.contact.keeps = keeps(kind.contact[2], self.rate);
            for (band, (centre, level)) in self.wash.iter_mut().zip(kind.wash) {
                tune_band(band, centre * settings.tune, 1.0, self.rate);
                band.gain *= level;
                band.keeps = 1.0;
            }
            self.even = self.evens();
        }
        let press = pressed(settings.pedal);
        let wanted = Some([settings.ring, press]);
        if self.damped != wanted {
            self.damped = wanted;
            for k in LOW..MODES {
                let turned = self.damp(k, settings.ring, press, 0.0);
                self.high.set_turn(k - LOW, turned);
            }
        }
        for k in 0..LOW {
            let turned = self.damp(k, settings.ring, press, self.passing);
            self.low.set_turn(k, turned);
        }
        self.low.rest();
        self.high.rest();
    }

    /// Mode `k`'s turn in a sample, with the plates `press`ed, the open ring
    /// times stretched by `ring`, and `passing` more lost in each sample.
    /// Losses add, so the open and the closed loss mix by how pressed. Each
    /// loss is far below 1, so two terms of the series give the shrink well
    /// within what a float carries.
    fn damp(&self, k: usize, ring: f32, press: f32, passing: f32) -> (f32, f32) {
        let [open, closed] = self.losses[k];
        let lost = (1.0 - press) * open / ring + press * closed + passing;
        let shrink = 1.0 - lost + 0.5 * lost * lost;
        let (cos, sin) = self.turns[k];
        (shrink * cos, shrink * sin)
    }

    /// The gain of mode `k`.
    fn gain(&self, k: usize) -> f32 {
        if k < LOW {
            self.low.gain(k)
        } else {
            self.high.gain(k - LOW)
        }
    }

    /// Lets mode `k` take `share` of every push.
    fn take(&mut self, k: usize, share: f32) {
        if k < LOW {
            self.low.take(k, share);
        } else {
            self.high.take(k - LOW, share);
        }
    }

    /// What brings a usual stroke to [`LOUD`].
    fn evens(&self) -> f32 {
        let kind = self.instrument.kind();
        let touch = kind.touch[0];
        let mut loud = 0.0;
        for k in 0..MODES {
            let height = self.gain(k) * takes(kind, k, self.hz[k], 0.3).abs() * wakes(self.hz[k], touch);
            loud += (height * heard(self.hz[k])).powi(2);
        }
        let loud = loud.sqrt();
        if loud > 0.0 { LOUD / loud } else { 0.0 }
    }

    /// Sets every mode's share of the push for a stroke at `place`. Plates
    /// pressed together are stiffer, and a stroke bends them less, so it
    /// wakes their modes below [`PRESSED_BELOW`] less, by up to
    /// [`PRESSED_DB`]. It grows as the cube of how pressed, so plates that only
    /// touch are struck as open ones.
    fn aim(&mut self, place: f32, press: f32) {
        let kind = self.instrument.kind();
        let tune = self.made.unwrap_or(1.0);
        for k in 0..MODES {
            let natural = self.hz[k] / tune;
            let below = ((PRESSED_BELOW / natural).log2() / 1.5).clamp(0.0, 1.0);
            let pressed = 10f32.powf(-PRESSED_DB * press.powi(3) * below / 20.0);
            self.take(k, pressed * takes(kind, k, natural, place));
        }
    }

    /// The stick lands with `velocity` from 0 to 1.
    fn strike(&mut self, place: f32, velocity: f32) {
        let kind = self.instrument.kind();
        let touch = kind.touch[0] + (kind.touch[1] - kind.touch[0]) * place;
        let strength = velocity * self.even;
        self.mallet.strike(touch, strength, self.rate);
        let press = self.damped.map_or(1.0, |[_, press]| press);
        self.aim(place, press);
        // The tip's contact ticks, brighter for a hard stroke and on the top.
        self.contact.level += kind.contact[1] * LOUD * velocity * velocity.sqrt() * (1.0 - 0.6 * place);
    }

    /// The plates clap together as the pedal closes, `speed` from 0 to 1.
    fn chick(&mut self, speed: f32) {
        let kind = self.instrument.kind();
        // The whole rim meets at once: a softer, wider push than a stick, so
        // the low modes take more of it.
        let touch = 2.0 * kind.touch[0];
        let strength = 0.35 * speed * self.even;
        self.mallet.strike(touch, strength, self.rate);
        // The plates clap as they come to be pressed, so the stroke is aimed
        // as at pressed plates.
        self.aim(1.0, 1.0);
        self.contact.level += 0.2 * kind.contact[1] * LOUD * speed;
    }
}

/// How far the plates press together for a pedal from 0 to 1: nothing until
/// they touch, then more and more until they are closed.
fn pressed(pedal: f32) -> f32 {
    let p = ((pedal - TOUCHING) / (PRESSED - TOUCHING)).clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

/// Seconds for 60 dB between the open and the closed time, by how pressed.
fn seconds(open: f32, closed: f32, press: f32) -> f32 {
    // Losses add, so rates mix and times do not.
    1.0 / ((1.0 - press) / open + press / closed)
}

/// What a level keeps in each sample to fall by 60 dB in `seconds`.
fn keeps(seconds: f32, rate: f32) -> f32 {
    (-LN_1000 / (seconds * rate)).exp()
}

/// Tunes a band to `hz`, or silences it above what `rate` can carry.
fn tune_band(band: &mut Band, hz: f32, damping: f32, rate: f32) {
    let hz = hz.min(0.4 * rate);
    band.filter = svf::Coefficients::new(hz, damping, rate);
    // The share of white noise power in a band grows as hz / rate.
    band.gain = (rate / hz).sqrt() * 0.5;
}

impl Cymbal {
    /// The next sample. `strike` is the strength of a stick that lands now,
    /// from 0 to 1.
    ///
    /// The cymbal, the size and the place act at the next stroke. The pedal
    /// and the ring act at once.
    #[inline]
    pub fn tick(&mut self, settings: &Settings, strike: Option<f32>) -> f32 {
        debug_assert!(settings.tune > 0.0 && settings.ring > 0.0);
        debug_assert!(strike.is_none_or(|v| (0.0..=1.0).contains(&v)));
        if let Some(velocity) = strike {
            if self.instrument != settings.instrument {
                self.instrument = settings.instrument;
                self.low.stop();
                self.high.stop();
                self.made = None;
            }
            self.look(settings, true);
            self.strike(settings.place, velocity);
            self.wait = 0;
        }
        if self.wait == 0 {
            self.wait = LOOK;
            self.look(settings, false);
            let pedal = settings.pedal.clamp(0.0, 1.0);
            // A pedal that goes from touching to pressed quickly claps; a slow
            // one hardly does.
            if pedal >= PRESSED && self.pedal < PRESSED {
                // How far the pedal is ahead of the followed foot, against the
                // whole way from touching to pressed: a quick, long close is
                // far ahead, and a slow one or a nudge hardly.
                let ahead = (pedal.min(PRESSED) - self.foot.max(TOUCHING)) / (PRESSED - TOUCHING);
                self.chick(ahead.clamp(0.0, 1.0));
            }
            self.foot = flushed(self.foot + self.foot_follows * (pedal - self.foot));
            self.pedal = pedal;
            self.swing = flushed((self.highest / LOUD / 2.0).max(self.swing * self.swing_keeps));
            self.highest = 0.0;
            // The plates pass energy upward in proportion to how far they swing.
            self.passing = self.instrument.kind().passes * self.swing * self.swing / self.rate;
        }
        self.wait -= 1;
        let (push, keep) = self.mallet.tick();
        let low = self.low.tick_wide(push, keep);
        // Half-open plates hit each other whenever they swing past the gap.
        let gap = GAP * LOUD * (1.0 - self.pedal) / (1.0 - TOUCHING);
        let touching = self.pedal > TOUCHING && self.pedal < PRESSED;
        let over = if touching { (low.abs() - gap).max(0.0) } else { 0.0 };
        let share = if over > self.sizzle {
            self.sizzle_rises
        } else {
            self.sizzle_falls
        };
        self.sizzle = flushed(self.sizzle + share * (over - self.sizzle));
        // What the low modes lose, and every touch of the plates, shakes the
        // high modes at random.
        let shaken = PASSED_PUSH * self.passing * low.abs() * self.rate + SIZZLE_PUSH * self.sizzle;
        let random = if shaken > 1e-9 {
            shaken * next_white(&mut self.seed) * self.even
        } else {
            0.0
        };
        let high = self.high.tick_wide(push + random, keep);
        let plates = low + high;
        // The swing is the low modes': they move the plates furthest, and so
        // what the high modes gain never feeds back into what they are given.
        self.highest = self.highest.max(low.abs());
        // The wash follows the plates' loudness, a little behind.
        self.ringing = flushed(self.ringing + self.ringing_follows * (plates.abs() - self.ringing));
        let mut out = plates + self.contact.tick(keep, &mut self.seed);
        if self.ringing > 1e-7 {
            let level = self.ringing;
            for band in &mut self.wash {
                band.level = level;
                out += band.tick(1.0, &mut self.seed);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
