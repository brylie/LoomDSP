//! Cymbals: thin metal plates that are struck. The first is the hi-hat, two
//! plates on a stand that a pedal closes.
//!
//! - **The plates** ring as many modes of a thin plate (modal synthesis: J.
//!   M. Adrien, 1991). A thin plate's modes grow closer as they rise: their
//!   number in each octave doubles (N. H. Fletcher and T. D. Rossing, *The
//!   Physics of Musical Instruments*, 1998, on plates): as many lie in each
//!   hertz at any pitch. Here 192 modes run from a few hundred hertz to 21
//!   kHz, as a flat plate's up to 4 kHz. They stand at irregular gaps of the
//!   plate's own, with many close pairs: a nearly round plate's modes come
//!   in split pairs (R. Perrin, G. M. Swallowe, S. A. Zietlow and T. R.
//!   Moore, *The normal modes of cymbals*, Proceedings of the Institute of
//!   Acoustics 30(2), 2008). Their levels rise by 3 dB an octave above 1 kHz
//!   and spread by a few dB, more below 4 kHz, so a few partials carry each
//!   band there. Open, each mode above 1 kHz rings as many cycles as any
//!   other, as a plate's loss does not change much with pitch, so a higher
//!   mode dies sooner. Above about 8 kHz the ear
//!   hears neighbouring modes as one band of sound (its critical bands, E.
//!   Zwicker, 1961), so there fewer modes and the wash carry the sound. The
//!   spacing and the spread are our own fit.
//! - **Where the stick lands** decides how much each mode takes, through the
//!   shape of the mode across the plate: a high mode has many rings of
//!   motion, so a small move of the stick changes it a lot. No two strokes
//!   sound quite alike.
//! - **The stick's contact** is a click and a short hiss. Under the stick the
//!   plate moves with the force, and the air it pushes with how fast the
//!   force changes, so the click is that change. The hiss sounds up to about
//!   the touch's own frequency, one over how long it lasts, and dies in 15 ms.
//!   A soft stick stays on longer, as the fifth root of its speed (Hertz's
//!   contact: K. L. Johnson, *Contact Mechanics*, 1985), so it wakes the top
//!   modes less, and its click and hiss are lower.
//! - **The wash** is noise in a few bands that follows how loud the plates
//!   ring. Above 5 kHz it fills between the partials, as the ear hears them
//!   there. Lower, a quiet band stands for the many weak modes and the
//!   plates' touches below what each partial carries, so the partials stand
//!   only 10 to 20 dB above it, as recorded. Open, the wash fades as the high
//!   modes fall from the most they rang, so it dies with the partials it
//!   fills between.
//! - **A hard stroke grows brighter after it lands.** A plate that swings far
//!   passes energy from its low modes to its high ones (S. A. Van Duyne and
//!   J. R. Pierce, a meeting abstract of the Acoustical Society of America,
//!   1995, on passive energy transfer in gongs and cymbals). Here the low
//!   modes lose energy in proportion to the square of how far they swing, and
//!   it drives the high modes as a random push. The method is our own.
//! - **The pedal** sets the gap between the plates. Closed, the plates press
//!   on each other and every mode dies fast. Half-way, they touch only when
//!   they swing more than the gap, and each touch is a random push on the
//!   high modes: the sizzle.
//! - **Pressed plates hiss.** Their rims rub and shake the many modes above
//!   those computed, so the wash grows on closed plates, as the cube of how
//!   pressed they are, and leans brighter for a harder stroke. The wash is a
//!   stand-in for those modes, chosen for cost: we do not compute them.
//! - **Closing the pedal claps the plates together: the chick.** The whole
//!   rim meets at once: a wide knock of the modes and a short hiss of
//!   contact. It also stops what rings.

use core::f32::consts::TAU;

use crate::decibels::db_to_gain;
use crate::exact;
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
    /// How long a mode rings with the plates apart: its loss. Above
    /// [`KNEE`], the seconds to fall 60 dB times the mode's hertz, so a mode
    /// rings as many cycles as any other (a loss factor that does not change
    /// with pitch). Below [`KNEE`], the time falls with the pitch, as the
    /// plate's rim and stand take more of a slow swing.
    open_cycles: f32,
    /// How much the open times stray, mode to mode: the widest over the
    /// shortest.
    open_spread: f32,
    /// How long a mode rings with the plates closed, in seconds for 60 dB: at
    /// the lowest mode, at [`MIDDLE`], and at the highest.
    closed: [f32; 3],
    /// How loud each third of an octave sounds after a usual stroke, in dB
    /// against the loudest: pairs of hertz and level, rising in hertz. The
    /// modes' levels are worked out from it.
    spectrum: &'static [(f32, f32)],
    /// The wash's bands: each one's centre in hertz and how loud it sounds
    /// against the modes.
    wash: [(f32, f32); WASH],
    /// The stick's contact: its centre in cycles of the touch (so a longer
    /// touch sounds lower), its level, and seconds to fall by 60 dB.
    contact: [f32; 3],
    /// How loud the stick's click is: the sound of the plate's air pushed as
    /// fast as the force changes.
    click: f32,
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

/// The pitch, in hertz, where the middle ring time of [`Kind::closed`] holds.
const MIDDLE: f32 = 4000.0;

/// The pitch, in hertz, below which an open mode rings shorter than its
/// loss factor gives, in proportion to its pitch.
const KNEE: f32 = 1000.0;

/// How much the modes' level rises for each octave, in dB, about
/// [`TILT_CENTRE`] and flat below [`KNEE`]. The plate's density counts more
/// modes per octave as they rise; this is what each one's level must rise
/// besides, for the level of each band to follow the kind's spectrum. Our own
/// fit, from 1 to 8 kHz, in both recorded hats.
const TILT_DB: f32 = 3.0;
const TILT_CENTRE: f32 = 4000.0;

/// A pair of 14-inch plates. Our own fit to VCSL Hi-Hat Cymbal (CC0, 2026):
/// open, distinct partials from about 400 Hz to 16 kHz, each 11 to 18 dB
/// above its neighbours; most energy from 4 to 16 kHz; closed, about 150 to
/// 200 dB a second in every octave. Open, a mode at 1 kHz falls 60 dB in
/// about 14 s and one at 8 kHz in about 1.7 s, each spread over a factor of 4.
///
/// Up to 4 kHz the modes lie as a flat plate's do, as many in each hertz at
/// any pitch: sqrt(3) S / (c h) a hertz, for a plate of area S, thickness h
/// and speed of sound c (L. Cremer, M. Heckl and B. A. T. Petersson,
/// *Structure-Borne Sound*, 2005; R. H. Lyon and R. G. DeJong, *Theory and
/// Application of Statistical Energy Analysis*, 1995). The ring outside the
/// bell, S = 0.088 m^2, in bronze, c = 3700 m/s, with h = 1.4 mm, gives 0.03
/// modes a hertz. The thickness is an assumption, not a sourced figure: from
/// 1.0 to 1.6 mm the density is 0.041 to 0.026. Above 4 kHz lie the rest of
/// the modes, most of them below 8 kHz, as above it the wash stands for most.
const HI_HAT: Kind = Kind {
    modes: &[
        (380.0, 0.0),
        (500.0, 3.6),
        (1000.0, 18.6),
        (2000.0, 48.6),
        (4000.0, 108.6),
        (8000.0, 156.6),
        (16_000.0, 187.0),
        (21_000.0, 192.0),
    ],
    // Fits of 192 modes to the second hat's open strokes give a 1/e time
    // times hertz of 2,500 to 3,000 above 1 kHz, spread x2 to x5 in each
    // octave. This is 2,000 (13,820 for 60 dB), chosen by ear in a blind
    // listen.
    open_cycles: 13_820.0,
    open_spread: 4.0,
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
    contact: [0.8, 3.5, 0.015],
    click: 6.0,
    touch: [0.0001, 0.00016],
    // 0.6 for a swing that was not divided by LOW_REACH: the same passing.
    passes: 0.096,
    rings_across: 25.0,
};

/// The salt of the plate's own gaps between modes, and how much they
/// cluster: 1 gives random places, more gives more close pairs and wide
/// gaps. In both recordings, the gaps between neighbouring partials spread
/// by 1.1 to 1.6 times their mean; these give about 1.1. Our own pick: the
/// salt picks one plate among many alike, whose partials carry each band as
/// the recordings' do.
const GAPS: u32 = 12;
const GAPS_CLUSTER: f32 = 1.6;

/// A mode's turn in one sample with no loss, its cosine and its sine, as
/// [`turn`] gives it, but the same bits on every machine; nothing above what
/// `rate` carries, as there.
fn exact_turn(hz: f32, rate: f32) -> (f32, f32) {
    if turn(hz, f32::INFINITY, rate).is_none() {
        return (0.0, 0.0);
    }
    let (sin, cos) = exact::sin_cos(f64::from(TAU * hz / rate));
    (cos as f32, sin as f32)
}

/// `base` to the power `power`, the same bits on every machine.
fn pow(base: f32, power: f32) -> f32 {
    exact::exp2_wide(f64::from(power) * exact::log2(f64::from(base)))
}

/// The natural logarithm and the logarithm to base 2, the same bits on every
/// machine.
fn ln(x: f32) -> f32 {
    exact::ln(f64::from(x)) as f32
}
fn log2(x: f32) -> f32 {
    exact::log2(f64::from(x)) as f32
}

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

    /// The pitch of every mode, in hertz, rising. The gaps between
    /// neighbours are drawn from the plate's own irregularity, more spread
    /// than random places would give: many modes nearly meet and others
    /// stand far apart, rather than an even comb. A plate's modes come in
    /// several families that interleave with no order, and a plate that is
    /// nearly round splits each mode with a turned twin into two close ones.
    /// They are then laid along [`modes`](Self::modes), so each octave holds
    /// the table's number of modes.
    fn naturals(&self) -> [f32; MODES] {
        let mut gaps = [0.0; MODES];
        let mut total = 0.0;
        for (k, gap) in gaps.iter_mut().enumerate() {
            *gap = 0.02 + pow(-ln(1.0 - 0.98 * own(k, GAPS)), GAPS_CLUSTER);
            total += *gap;
        }
        let mut hz = [0.0; MODES];
        let mut below = 0.0;
        for (k, gap) in gaps.iter().enumerate() {
            hz[k] = self.along((below + 0.5 * gap) / total * MODES as f32);
            below += gap;
        }
        hz
    }

    /// The pitch at `x` modes up the table of [`modes`](Self::modes), in
    /// hertz: straight between its points.
    fn along(&self, x: f32) -> f32 {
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
        let x = ln(hz / lowest) / ln(MIDDLE / lowest);
        times[0] + (times[1] - times[0]) * x
    } else {
        let x = ln(hz / MIDDLE) / ln(highest / MIDDLE);
        times[1] + (times[2] - times[1]) * x
    };
    t * (0.8 + 0.4 * own(k, 2))
}

/// How long mode `k` at `hz` rings with the plates apart, in seconds for 60
/// dB: from the kind's loss, moved by the plate's own irregularity across
/// [`Kind::open_spread`], evenly in its logarithm.
fn open_time(kind: &Kind, hz: f32, k: usize) -> f32 {
    let t = kind.open_cycles / KNEE * (hz / KNEE).min(KNEE / hz);
    t * pow(kind.open_spread, own(k, 2) - 0.5)
}

/// How strongly mode `k` is struck at `place`: the shape of the mode across
/// the plate, as a wave with more rings the higher the mode. Near the edge the
/// low modes take a little more.
fn takes(kind: &Kind, k: usize, hz: f32, place: f32) -> f32 {
    let across = kind.rings_across * (hz / kind.highest()).sqrt();
    let phase = TAU * (own(k, 3) + across * place);
    let up = k as f32 / (MODES - 1) as f32;
    exact::cos(f64::from(phase)) as f32 * (0.6 + 0.4 * (place * (1.0 - up) + (1.0 - place) * up))
}

/// How far, in dB, the plate's own irregularity spreads the modes' levels
/// at `hz`: [`ROUGH_LOW`] below [`ROUGH_FROM`], falling to [`ROUGH_HIGH`] an
/// octave above it.
fn rough_db(hz: f32) -> f32 {
    let up = log2(hz / ROUGH_FROM).clamp(0.0, 1.0);
    ROUGH_LOW + (ROUGH_HIGH - ROUGH_LOW) * up
}

/// A number of mode `k` alone, spread about 0 with a deviation near 1: the
/// sum of three of its own numbers, near a bell curve.
fn spread(k: usize) -> f32 {
    (own(k, 4) + own(k, 5) + own(k, 6) - 1.5) * 2.0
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
            let x = ln(hz / a_hz) / ln(b_hz / a_hz);
            return a_db + (b_db - a_db) * x;
        }
    }
    points.last().map_or(0.0, |&(_, db)| db)
}

/// The loudness each stroke is brought to at full strength.
const LOUD: f32 = 0.16;

/// Samples between two looks at the pedal and the swing.
const LOOK: u32 = 32;

/// The rate the click's level is set at, in hertz. The click is brought to
/// it, so it is as loud at any rate.
const CLICK_RATE: f32 = 48_000.0;

/// The stick's click. Under the stick the plate moves with the force, and the
/// air it pushes with how fast the force changes, so the click is the change
/// of the stick's push from one sample to the next. The push is a share of
/// the stroke in each sample, so its change is brought to [`CLICK_RATE`]
/// twice, and the click is the same sound at any rate.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Click {
    /// The push in the last sample, and what its change is multiplied by.
    last: f32,
    gain: f32,
}

impl Click {
    /// No click.
    const fn new() -> Self {
        Self { last: 0.0, gain: 0.0 }
    }

    /// A stroke whose push, `strength` in all, clicks as loud as `height`.
    fn strike(&mut self, height: f32, strength: f32, rate: f32) {
        let scale = rate / CLICK_RATE;
        self.gain = height * scale * scale / strength.max(1e-12);
    }

    /// No click for the pushes from now on.
    fn quiet(&mut self) {
        self.gain = 0.0;
    }

    /// The click for the push in the next sample.
    #[inline]
    fn tick(&mut self, push: f32) -> f32 {
        let out = self.gain * (push - self.last);
        self.last = push;
        out
    }
}

/// How long the wash remembers how loud the high modes rang at most, in
/// seconds. The open wash fades as the high modes fall from that, so it
/// dies with the partials it fills between, and not after them.
const WASH_HOLD: f32 = 2.08;

/// Where the plates start to touch, as a share of the pedal's travel. Below
/// it, the gap is wider than any swing.
const TOUCHING: f32 = 0.35;

/// The pedal above which the plates are pressed together.
const PRESSED: f32 = 0.9;

/// How far a full swing must be from the gap for the plates to hit, as a
/// share of the gap of an open pair.
const GAP: f32 = 0.15;

/// How far the low modes swing for a stroke, against the plates [`GAP`],
/// [`SIZZLE_PUSH`] and the swing were set for. Their levels now rise with
/// pitch, and they stop near 1.8 kHz, so a stroke swings them 0.38 to 0.42 as
/// far as before; the swing is divided by it, so the plates meet at the same
/// pedal and stroke. Measured, from soft to hard, half open.
const LOW_REACH: f32 = 0.4;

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

/// How far, in dB, the plate's own irregularity spreads the levels of the
/// modes below [`ROUGH_FROM`] hertz, and an octave above it. In both
/// recordings, from 2 to 4 kHz the strongest partial stands 7 to 12 dB above
/// the tenth strongest; higher up they are more even. A wider spread hides
/// more partials under their neighbours, so fewer stand out, and a narrower
/// one leaves the band too even: 4 dB keeps the strong partials in the
/// recordings' range with the most partials. Our own fit.
const ROUGH_LOW: f32 = 4.0;
const ROUGH_HIGH: f32 = 2.0;
const ROUGH_FROM: f32 = 4000.0;

/// How much louder the wash grows on pressed plates, at a stroke of full
/// strength, for each band of [`WASH`]: their contact hisses. It stands for
/// the many modes above those computed, which the touching rims shake.
/// Our own fit to both recordings: closed, they are a hiss with few clear
/// partials.
const PRESSED_HISS: f32 = 1.5;
const PRESSED_HISS_BANDS: [f32; WASH] = [0.5, 0.5, 1.0, 0.6, 0.25];

/// How the pressed hiss leans with the stroke's strength, for each band: a
/// soft stroke hisses lower, a hard one higher, as in both recordings, where
/// the closed ring is brighter for a harder stroke.
const PRESSED_HISS_LEANS: [f32; WASH] = [0.6, 0.7, 1.0, 1.3, 1.5];

/// The chick: how wide its knock is against a stick's touch, how hard it
/// knocks the modes, and how loud its tick of contact hiss is against a
/// stick's. Our own numbers: in blind listens a chick that swells, as the
/// recordings' do, sounds less real than this knock.
const CHICK_TOUCH: f32 = 2.0;
const CHICK_KNOCK: f32 = 0.35;
const CHICK_HISS: f32 = 0.2;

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

    /// The next sample, with `keep` of the level kept. It draws its noise
    /// number whether it sounds or not, so a level that rounds across the
    /// silent edge never moves the noise of what follows.
    #[inline]
    fn tick(&mut self, keep: f32, seed: &mut u32) -> f32 {
        let white = next_white(seed);
        self.level = flushed(self.level * self.keeps * keep);
        if self.level < 1e-7 || self.gain == 0.0 {
            self.level = 0.0;
            return 0.0;
        }
        let one = self.stages[0].tick(white * self.gain, self.filter).band;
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
    /// How much louder each band of the wash grows on fully pressed plates,
    /// for the last stroke, and how much of it the pedal lets through.
    hiss: [f32; WASH],
    hissing: f32,
    /// How loud the high modes ring, followed as the plates are, the most it
    /// was lately, and what that keeps at each look.
    high_ring: f32,
    high_most: f32,
    high_keeps: f32,
    /// The high modes now against the most they were lately, from the last
    /// look, and how open the plates are: the open wash fades by it.
    fading: f32,
    openness: f32,
    /// The stick's click. The chick has none: the rims meet over
    /// milliseconds.
    click: Click,
    wait: u32,
}

impl Cymbal {
    /// A cymbal at rest, at a sample rate above 0. `seed`, which is not 0,
    /// picks its hiss.
    #[inline]
    #[must_use]
    pub fn new(rate: f32, seed: u32) -> Self {
        debug_assert!(rate > 0.0 && seed != 0);
        let mut hat = Self {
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
            foot_follows: 1.0 - exact::exp(-(LOOK as f32) / (QUICK_FOOT * rate)),
            swing: 0.0,
            highest: 0.0,
            swing_keeps: pow(0.97, 48_000.0 / rate),
            sizzle: 0.0,
            sizzle_rises: per_sample(0.002, rate),
            sizzle_falls: per_sample(0.02, rate),
            passing: 0.0,
            hiss: [0.0; WASH],
            hissing: 0.0,
            high_ring: 0.0,
            high_most: 0.0,
            high_keeps: exact::exp(-(LOOK as f32) / (WASH_HOLD * rate)),
            fading: 1.0,
            openness: 1.0,
            click: Click::new(),
            wait: 0,
        };
        // A stroke tunes the contact to its touch. Until the first stroke it
        // stands as for a hard one at the top, so a chick before any stroke
        // still ticks with hiss.
        let kind = hat.instrument.kind();
        tune_band(&mut hat.contact, kind.contact[0] / kind.touch[0], 0.9, rate);
        hat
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

    /// How long the longest modes take to fall by 60 dB with this pedal, in
    /// seconds: those at 1 kHz, at the middle of their spread.
    #[inline]
    #[must_use]
    pub fn rings(settings: &Settings) -> f32 {
        let kind = settings.instrument.kind();
        let open = kind.open_cycles / KNEE;
        seconds(open * settings.ring, kind.closed[0], pressed(settings.pedal))
    }

    /// Mode `k`'s gain before the stroke's evening, from the kind's spectrum.
    /// A third of an octave holds as many modes as its width in hertz times
    /// their density, so each mode's share falls as the square root of that;
    /// and the usual stick wakes the high modes less, which is made up.
    fn level_of(kind: &Kind, k: usize, hz: f32) -> f32 {
        let db = drawn(kind.spectrum, hz);
        // The plate's own irregularity: where the stick meets each mode's
        // shape, so a few modes carry each band low down.
        let rough = db_to_gain(rough_db(hz) * spread(k));
        let woken = wakes(hz, kind.touch[0]).max(0.05);
        let crowd = kind.density(hz) * hz / (kind.density(kind.lowest()) * kind.lowest());
        rough * db_to_gain(db) / crowd.sqrt() / woken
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
            let naturals = kind.naturals();
            for (k, &natural) in naturals.iter().enumerate() {
                let hz = settings.tune * natural;
                let open = open_time(kind, natural, k);
                let closed = ring_time(kind.closed, lowest, highest, natural, k);
                let tilt = log2(natural.max(KNEE) / TILT_CENTRE) * TILT_DB;
                let level = Self::level_of(kind, k, natural) * db_to_gain(tilt);
                self.hz[k] = hz;
                // A mode that never dies turns without shrinking. Above what
                // the sample rate carries there is no turn, and it is silent.
                self.turns[k] = exact_turn(hz, self.rate);
                self.losses[k] = [LN_1000 / (open * self.rate), LN_1000 / (closed * self.rate)];
                if k < LOW {
                    self.low.set(k, hz, open, level);
                } else {
                    self.high.set(k - LOW, hz, open, level);
                }
            }
            self.contact.keeps = keeps(kind.contact[2], self.rate);
            for (band, (centre, level)) in self.wash.iter_mut().zip(kind.wash) {
                tune_band(band, centre * settings.tune, 1.0, self.rate);
                band.gain *= level;
                band.keeps = 1.0;
            }
            self.even = self.evens();
        }
        let press = pressed(settings.pedal);
        self.openness = 1.0 - press;
        // Only plates nearly closed press hard enough to hiss.
        self.hissing = press * press * press;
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
        self.low.rest_wide();
        self.high.rest_wide();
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
            let heard = height * heard(self.hz[k]);
            loud += heard * heard;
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
            let below = (log2(PRESSED_BELOW / natural) / 1.5).clamp(0.0, 1.0);
            let pressed = db_to_gain(-PRESSED_DB * press * press * press * below);
            self.take(k, pressed * takes(kind, k, natural, place));
        }
    }

    /// The stick lands with `velocity` from 0 to 1.
    fn strike(&mut self, place: f32, velocity: f32) {
        let kind = self.instrument.kind();
        // A slower stick stays on longer, as the fifth root of its speed
        // (Hertz's contact), so a soft stroke wakes the top modes less.
        let touch = (kind.touch[0] + (kind.touch[1] - kind.touch[0]) * place) * pow(velocity.max(0.05), -0.2);
        let strength = velocity * self.even;
        self.mallet.strike(touch, strength, self.rate);
        self.click.strike(kind.click * LOUD * velocity, strength, self.rate);
        // The contact sounds up to about the touch's own frequency.
        tune_band(&mut self.contact, kind.contact[0] / touch, 0.9, self.rate);
        let press = self.damped.map_or(1.0, |[_, press]| press);
        self.aim(place, press);
        // The tip's contact ticks, brighter for a hard stroke and on the top.
        self.contact.level += kind.contact[1] * LOUD * velocity * velocity.sqrt() * (1.0 - 0.6 * place);
        let lean = 4.0 * velocity - 2.4;
        for ((hiss, band), leans) in self.hiss.iter_mut().zip(PRESSED_HISS_BANDS).zip(PRESSED_HISS_LEANS) {
            *hiss = PRESSED_HISS * (0.5 + velocity) * band * pow(leans, lean);
        }
    }

    /// The plates clap together as the pedal closes, `speed` from 0 to 1.
    fn chick(&mut self, speed: f32) {
        let kind = self.instrument.kind();
        // The whole rim meets at once: a wider push than a stick's, so the
        // low modes take more of it, with no click.
        let touch = CHICK_TOUCH * kind.touch[0];
        let strength = CHICK_KNOCK * speed * self.even;
        self.mallet.strike(touch, strength, self.rate);
        self.click.quiet();
        // The plates clap as they come to be pressed, so the knock is aimed
        // as at pressed plates.
        self.aim(1.0, 1.0);
        self.contact.level += CHICK_HISS * kind.contact[1] * LOUD * speed;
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
    exact::exp(-LN_1000 / (seconds * rate))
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
            self.high_most = flushed(self.high_ring.max(self.high_most * self.high_keeps));
            self.fading = if self.high_most > 1e-12 {
                (self.high_ring / self.high_most).min(1.0)
            } else {
                1.0
            };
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
        let click = self.click.tick(push);
        let low = self.low.tick_wide(push, keep);
        // Half-open plates hit each other whenever they swing past the gap.
        let gap = GAP * LOUD * (1.0 - self.pedal) / (1.0 - TOUCHING);
        let touching = self.pedal > TOUCHING && self.pedal < PRESSED;
        let swung = low.abs() / LOW_REACH;
        let over = if touching { (swung - gap).max(0.0) } else { 0.0 };
        let share = if over > self.sizzle {
            self.sizzle_rises
        } else {
            self.sizzle_falls
        };
        self.sizzle = flushed(self.sizzle + share * (over - self.sizzle));
        // What the low modes lose, and every touch of the plates, shakes the
        // high modes at random.
        let shaken = PASSED_PUSH * self.passing * low.abs() * self.rate + SIZZLE_PUSH * self.sizzle;
        // The number is drawn at every sample, used or not: a strength that
        // rounds across the edge must not move the noise of what follows,
        // or two machines would play two waveforms.
        let white = next_white(&mut self.seed);
        let random = if shaken > 1e-9 { shaken * white * self.even } else { 0.0 };
        let high = self.high.tick_wide(push + random, keep);
        let plates = low + high;
        // The swing is the low modes': they move the plates furthest, and so
        // what the high modes gain never feeds back into what they are given.
        self.highest = self.highest.max(swung);
        // The wash follows the plates' loudness, a little behind.
        self.ringing = flushed(self.ringing + self.ringing_follows * (plates.abs() - self.ringing));
        self.high_ring = flushed(self.high_ring + self.ringing_follows * (high.abs() - self.high_ring));
        let mut out = plates + self.contact.tick(keep, &mut self.seed) + click;
        if self.ringing > 1e-7 {
            let level = self.ringing;
            // Open, the ring's part of the wash fades as the high modes fall
            // from the most they rang, so it dies with them.
            let ring = 1.0 - self.openness * (1.0 - self.fading);
            for (band, hiss) in self.wash.iter_mut().zip(self.hiss) {
                band.level = level * (ring + self.hissing * hiss);
                out += band.tick(1.0, &mut self.seed);
            }
        } else {
            // The same numbers are drawn while the wash is silent, for the
            // same reason as the push's.
            for _ in 0..WASH {
                next_white(&mut self.seed);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
