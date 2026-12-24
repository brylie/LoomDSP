//! Shaken instruments: maracas, shaker, tambourine, and sleigh bells. Many
//! small hits, each waking a few short modes.
//!
//! - **Loose parts.** The peas of the maracas, the jingles of the tambourine,
//!   and the sleigh bells are each followed on their own, as they fly and
//!   bounce, in `shaken/loose.rs`. The grains of the shaker are too many and too fine
//!   for that, and are shaken as below.
//!
//! - **Shaken.** Nobody follows the grains of the shaker one by one. They hold some energy,
//!   which dies away, and each hit comes at a random moment and is as strong as
//!   the energy left (P. R. Cook, "Physically Informed Sonic Modeling",
//!   *Computer Music Journal* 21(3), 1997, and as told in P. R. Cook and
//!   S. Lakatos, *Proc. WASPAA*, 2003). The waits between hits are drawn in
//!   seconds, not as a chance for each sample, so the same hits come at any
//!   sample rate. Cook shapes a burst of noise for the hits. Here each hit is one
//!   push on the modes, and thousands of them make the noise.
//!   For Shaker a few grains lead the rush. The arrival curve, mode
//!   settings and filter are our own fit to VCSL 1.2.2-RC, LShaker
//!   Shake1D rr2 and Shake1U rr1 (2026).
//! - **The hand.** Moving it shakes the instrument, by how sharply it turns.
//!   A gate does the same by itself. Its start is one stroke, and its end is the
//!   lighter one back.

use crate::filter::svf;
use crate::noise::next_white;
use crate::ring::{LN_1000, Mallet, Ring};
use crate::share::{Parting, per_sample, through};

mod loose;

use loose::{Loose, Rattle};

/// Which instrument is shaken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    /// A gourd with some tens of peas, each of which flies and lands.
    Maracas,
    /// A metal tube with steel shot.
    Shaker,
    /// Pairs of small plates, loose on pins in a frame with a skin.
    Tambourine,
    /// A dozen round bells on a strap, with a pellet in each.
    SleighBells,
}

impl Instrument {
    /// Every instrument, in the order of a list.
    pub const ALL: [Self; 4] = [Self::Maracas, Self::Shaker, Self::Tambourine, Self::SleighBells];

    /// Its numbers.
    const fn kind(self) -> &'static Kind {
        match self {
            Self::Maracas => &MARACAS,
            Self::Shaker => &SHAKER,
            Self::Tambourine => &TAMBOURINE,
            Self::SleighBells => &SLEIGH_BELLS,
        }
    }

    /// How many beads it usually has, from 0, the fewest, to 1, the most.
    #[inline]
    #[must_use]
    pub const fn usual_beads(self) -> f32 {
        self.kind().beads
    }

    /// How many beads a knob from 0 to 1 gives, where half is the usual number.
    #[inline]
    #[must_use]
    pub fn beads_at(self, knob: f32) -> f32 {
        through([0.0, self.usual_beads(), 1.0], knob)
    }

    /// How long the beads take to settle by 60 dB, in seconds, for a `settling`
    /// of 1 as usual.
    #[inline]
    #[must_use]
    pub fn settles_for(self, settling: f32) -> f32 {
        self.kind().settle * settling
    }
}

/// What the instrument and its player are told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Which instrument plays. A new one plays at once, at rest.
    pub instrument: Instrument,
    /// How many beads, from 0 to 1.
    pub beads: f32,
    /// How long they go on, as a multiple of the usual time, above 0.
    pub settling: f32,
    /// How large it is, as a multiple of the usual one, above 0. A bigger one is lower.
    pub size: f32,
    /// How long each hit rings, as a multiple of the usual time, above 0.
    pub ring: f32,
    /// How hard the beads are, from 0, the dullest, to 1, the brightest.
    /// 0.5 is the instrument's usual one.
    pub hardness: f32,
}

impl Settings {
    /// `instrument` as it is usually played.
    #[inline]
    #[must_use]
    pub const fn usual(instrument: Instrument) -> Self {
        Self {
            instrument,
            beads: instrument.usual_beads(),
            settling: 1.0,
            size: 1.0,
            ring: 1.0,
            hardness: 0.5,
        }
    }
}

/// What the player does in one sample.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Play {
    /// Where the hand is, from -1 to 1.
    pub hand: f32,
    /// Whether the gate is on.
    pub gate: bool,
    /// A stroke that starts now, and how hard it is, from 0 to 1.
    pub strike: Option<f32>,
}

/// One mode: its pitch in hertz, its time to fall 60 dB in seconds, and its
/// level.
type Mode = (f32, f32, f32);

/// How many modes an instrument can have, and how many the ones with few have.
const MODES: usize = 16;
const FEW: usize = 4;

/// The numbers of one instrument.
#[derive(Debug)]
struct Kind {
    modes: &'static [Mode],
    /// Whether each hit wakes one mode, as a bell among many, or all of them,
    /// as a shell.
    one_each: bool,
    /// Hits in a second for the fewest and the most beads.
    hits: [f32; 2],
    /// How many beads it usually has, from 0 to 1.
    beads: f32,
    /// How long the beads take to settle by 60 dB at a middle setting, in
    /// seconds.
    settle: f32,
    /// How long one stroke takes to throw the beads, in seconds.
    throw: f32,
    /// A hand that also strikes the frame or the skin.
    thump: f32,
    /// The stroke back, as a share of the first.
    back: f32,
    /// The level of the whole instrument.
    level: f32,
    /// Its loose parts, when each is a thing of its own with its own tones. The
    /// modes above are then what the hand strikes.
    loose: Option<&'static Rattle>,
}

// No measured table was found for the modes below, except where one is named.
// They are our own round numbers for the regions the sources name.

/// A gourd with seeds, which are its loose parts.
const MARACAS: Kind = Kind {
    modes: &[],
    one_each: false,
    hits: [150.0, 7000.0],
    beads: 0.5,
    settle: 0.14,
    throw: 0.006,
    thump: 0.0,
    back: 0.6,
    level: 0.038,
    loose: Some(&loose::PEAS),
};

/// A cloud of shot arriving at the end of the tube. The count of
/// individual grains is large. Keep the energy of the group in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flight {
    age: f32,
    step: f32,
    hand: f32,
    high: [svf::Svf; 2],
    corner: svf::Coefficients,
}

impl Flight {
    /// An empty throw. The high pass stands for the weak low modes
    /// of the steel wall. Our own fit to VCSL LShaker Shake1D rr2.
    fn new(rate: f32) -> Self {
        Self {
            age: 0.,
            step: 0.,
            hand: 0.,
            high: [svf::Svf::new(); 2],
            corner: svf::Coefficients::new(1930f32.min(rate * 0.28), 1.38, rate),
        }
    }

    /// The first grains arrive on the beat. A stronger throw puts
    /// more of them there. The way back gives a wider spread.
    fn start(&mut self, rate: f32, velocity: f32, back: bool, beads: &mut Beads) {
        let t = if back { 0.0365 } else { 0.019 + 0.013 * (1. - velocity) };
        self.step = 1. / (rate * t);
        self.age = if back { -0.58 } else { -0.65 };
        let first = velocity * (0.0045 + 0.031 * velocity * velocity);
        beads.thrown = (beads.thrown + velocity - first).min(1.0);
        beads.energy += first;
    }

    /// For an elapsed time x in flight units, the part left is
    /// exp(−x) (1+x+x²/2). Its rate of loss as a share of what is
    /// left is x²/(2+2x+x²). No loop over grains is needed.
    #[inline]
    fn land(&mut self, hand: f32, beads: &mut Beads) -> f32 {
        self.hand += hand;
        let given = beads.throw * self.hand;
        self.hand = settled(self.hand - given);
        let x = self.age.max(0.);
        self.age = (self.age + self.step).min(32.);
        let share = self.step * x * x / (2. + 2. * x + x * x);
        let hit = beads.thrown * share;
        beads.thrown = settled(beads.thrown - hit);
        hit + given
    }

    /// Let the bright modes of the tube radiate most strongly.
    #[inline]
    fn tick(&mut self, wave: f32) -> f32 {
        let first = self.high[0].tick(wave, self.corner).high;
        let out = self.high[1].tick(first, self.corner).high;
        self.high[0].flush();
        self.high[1].flush();
        out
    }
}

/// A metal tube with steel shot. Most of its sound is above 3 kHz.
const SHAKER: Kind = Kind {
    modes: &[
        (4270.0, 0.0032, 1.0),
        (5920.0, 0.0032, 1.17),
        (8600.0, 0.0024, 0.89),
        (11_400.0, 0.0014, 0.52),
    ],
    one_each: false,
    hits: [1500.0, 20_000.0],
    beads: 0.6,
    settle: 0.235,
    throw: 0.02,
    thump: 0.0,
    back: 0.6,
    level: 0.102,
    loose: None,
};

/// Pairs of small plates in a frame with a skin.
const TAMBOURINE: Kind = Kind {
    modes: &[
        // The skin and the wooden rim, which only the palm wakes. The jingles
        // are its loose parts.
        (210.0, 0.16, 1.0),
        (395.0, 0.09, 0.5),
        (930.0, 0.03, 0.45),
    ],
    one_each: true,
    hits: [60.0, 500.0],
    beads: 0.6,
    settle: 0.32,
    throw: 0.004,
    // The level of the whole is for the jingles. This keeps the skin as loud as it was.
    thump: 4.6,
    back: 0.7,
    level: 0.03,
    loose: Some(&loose::JINGLES),
};

/// Bells on a strap, no two alike, with a pellet in each: its loose parts.
const SLEIGH_BELLS: Kind = Kind {
    modes: &[],
    one_each: true,
    hits: [40.0, 400.0],
    beads: 0.6,
    settle: 0.45,
    throw: 0.01,
    thump: 0.0,
    back: 0.6,
    level: 0.026,
    loose: Some(&loose::BELLS),
};

/// Where the modes of the skin and the rim end in [`TAMBOURINE`].
const SKIN: usize = 3;

/// Where the softest hits begin to lose the high modes, in hertz. A bead that hits
/// slowly wakes less of what is high, as if it touched for longer. This is our own
/// assumption, and our own number.
const SLOW_HZ: f32 = 6000.0;

/// How many more hits there are while the beads of a full stroke land, as they come
/// against the wall together. Our own number.
const LANDS: f32 = 8.0;

/// How a palm's blow grows with the stroke, as a power. A light stroke is a shake in
/// the air, and a full one meets the palm. Our own number.
const SMACKS: i32 = 3;

/// Samples between two looks at what has changed.
const LOOK: u32 = 32;

/// How fast the hand's speed is followed: its time constant, in seconds.
const HAND: f32 = 0.004;

/// The change of speed that throws the beads as hard as a full note, in ranges
/// a second: half a turn of a shake at 4 Hz over half the range.
const FULL_SHAKE: f32 = 25.0;

/// The most energy the beads can hold. A full stroke gives 1.
const MOST_ENERGY: f32 = 1.0;

/// Energy too small to hear, where the hits stop.
const STILL: f32 = 1e-4;

/// The most hits in one sample.
const MOST_HITS: usize = 8;

/// How long a hand touches the skin of the tambourine, in seconds.
const TOUCH: f32 = 0.002;

/// How much of the difference in loudness is taken away when there are more hits,
/// as a power of how many. Random hits add up as the root of how many ring at once, so
/// 0.5 would take away all of it.
const EVENED: f32 = 0.25;

/// `value`, or 0 when it is far too small to matter, so that nothing fades into
/// numbers the processor is slow with.
#[inline]
fn settled(value: f32) -> f32 {
    if value.abs() < 1e-12 { 0.0 } else { value }
}

/// Where soft beads begin to lose the high modes, and hard ones the low modes, in
/// hertz. Our own numbers.
const SOFT_HZ: f32 = 3000.0;
const HARD_HZ: f32 = 6000.0;

/// How loud a mode at `hz` is for beads of `hardness`, compared with the usual ones. Soft
/// beads touch for longer, and wake less of what is high. The numbers of a kind are
/// for its usual beads, so harder ones take away what is low instead.
fn colours(hardness: f32, hz: f32) -> f32 {
    if hardness <= 0.5 {
        1.0 / (1.0 + (1.0 - 2.0 * hardness) * (hz / SOFT_HZ).powi(2))
    } else {
        let high = (hz / HARD_HZ).powi(2);
        1.0 - (2.0 * hardness - 1.0) / (1.0 + high)
    }
}

/// How loud each hit is when `often` come in a second, where `usual` is the
/// usual number, and the modes ring `ring` times as long. Longer ones add up, and all of
/// that is taken away. Shorter ones are not made louder, as each is as high as it was.
fn evens(usual: f32, often: f32, ring: f32) -> f32 {
    (usual / often.max(1.0)).powf(EVENED) / ring.max(1.0).sqrt()
}

/// One shaken instrument and the hand that plays it.
///
/// ```
/// use kudelma_dsp::shaken::{Instrument, Play, Settings, Shaken};
///
/// let mut maracas = Shaken::new(48_000.0, 1);
/// let settings = Settings::usual(Instrument::Maracas);
/// // A still hand is silent.
/// assert_eq!(maracas.tick(&settings, Play::default()), 0.0);
/// let stroke = Play { gate: true, strike: Some(1.0), ..Play::default() };
/// let _ = maracas.tick(&settings, stroke);
/// let held = Play { gate: true, ..Play::default() };
/// assert!((0..480).any(|_| maracas.tick(&settings, held) != 0.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shaken {
    instrument: Instrument,
    rate: f32,
    seed: u32,
    ring: Ring<MODES>,
    /// The size, ring, and hardness the modes are tuned to.
    tuned: Option<[f32; 3]>,
    wait: u32,
    hand: Hand,
    gate: bool,
    velocity: f32,
    beads: Beads,
    flight: Flight,
    loose: Loose,
    /// What strikes the skin of the tambourine.
    thump: Mallet,
    parting: Parting,
}

/// How the hand moves: its speed, from where it is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hand {
    /// Where it was. `None` before the first sample, so that a hand which starts
    /// off the middle has not jumped there.
    last: Option<f32>,
    speed: f32,
    share: f32,
    rate: f32,
}

impl Hand {
    /// A hand at rest.
    fn new(rate: f32) -> Self {
        Self {
            last: None,
            speed: 0.0,
            share: per_sample(HAND, rate),
            rate,
        }
    }

    /// The hand's speed now, in ranges a second, and how much it changed in
    /// this sample, from its place, from -1 to 1.
    #[inline]
    fn tick(&mut self, place: f32) -> (f32, f32) {
        let moved = (place - self.last.unwrap_or(place)) * self.rate;
        self.last = Some(place);
        let change = self.share * (moved - self.speed);
        self.speed = settled(self.speed + change);
        (self.speed, change)
    }
}

/// The beads of a shaken instrument.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Beads {
    /// What a stroke still has to give them.
    thrown: f32,
    /// How much of that they take in each sample.
    throw: f32,
    energy: f32,
    /// Hits in a second, and how loud each is, for the settings they were worked
    /// out from.
    often: f32,
    even: f32,
    made: Option<[f32; 2]>,
    /// Seconds until the next hit.
    next: f32,
    /// What a hit as hard as the energy gives wakes of each mode.
    wakes: [f32; MODES],
}

impl Beads {
    /// Beads of `kind` that lie still.
    fn new(kind: &Kind, rate: f32) -> Self {
        Self {
            thrown: 0.0,
            throw: per_sample(kind.throw, rate),
            energy: 0.0,
            often: 0.0,
            even: 1.0,
            made: None,
            next: 0.0,
            wakes: [1.0; MODES],
        }
    }
}

impl Shaken {
    /// Maracas at rest, at a sample rate above 0. `seed`, which is not 0, picks
    /// the hits.
    #[inline]
    #[must_use]
    pub fn new(rate: f32, seed: u32) -> Self {
        debug_assert!(rate > 0.0 && seed != 0);
        let instrument = Instrument::Maracas;
        Self {
            instrument,
            rate,
            seed,
            ring: Ring::new(rate),
            tuned: None,
            wait: 0,
            hand: Hand::new(rate),
            gate: false,
            velocity: 0.0,
            beads: Beads::new(instrument.kind(), rate),
            flight: Flight::new(rate),
            loose: Loose::new(instrument.kind().loose.unwrap_or(&loose::JINGLES), rate),
            thump: Mallet::new(),
            parting: Parting::new(rate),
        }
    }

    /// Back to the state of [`new`](Self::new) with `seed`.
    #[inline]
    pub fn reset(&mut self, seed: u32) {
        *self = Self::new(self.rate, seed);
    }

    /// Draws the hits from `seed` on, which is not 0. What rings goes on.
    #[inline]
    pub fn reseed(&mut self, seed: u32) {
        debug_assert!(seed != 0);
        self.seed = seed;
    }

    /// How hard it plays now, from 0 at rest to 1: the energy of the beads.
    #[inline]
    #[must_use]
    pub fn swing(&self) -> f32 {
        self.beads.energy
    }

    /// Where the hand is, from 0 at the left to 1 at the right.
    #[inline]
    #[must_use]
    pub fn place(&self) -> f32 {
        0.5 + 0.5 * self.hand.last.unwrap_or(0.0)
    }

    /// Turns into `instrument`, at rest, in the same hand.
    fn become_one(&mut self, instrument: Instrument) {
        self.instrument = instrument;
        self.parting.cut();
        self.ring = Ring::new(self.rate);
        self.tuned = None;
        self.wait = 0;
        self.beads = Beads::new(instrument.kind(), self.rate);
        self.flight = Flight::new(self.rate);
        if let Some(rattle) = instrument.kind().loose {
            self.loose = Loose::new(rattle, self.rate);
        }
        self.thump = Mallet::new();
    }

    /// Tunes the modes now and then, when a setting is new. A bigger one is
    /// lower, and a hard one is brighter.
    #[inline]
    fn look(&mut self, wanted: [f32; 3]) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        self.wait = LOOK - 1;
        self.ring.rest();
        // Beads that are still being thrown already go as fast as they will.
        let slow = 1.0 - (self.beads.energy + self.beads.thrown).min(1.0).sqrt();
        let size = wanted[0] * SLOW_HZ;
        for (wake, &(hz, ..)) in self.beads.wakes.iter_mut().zip(self.instrument.kind().modes) {
            *wake = 1.0 / (1.0 + slow * (hz / size).powi(2));
        }
        let kind = self.instrument.kind();
        if let Some(rattle) = kind.loose {
            self.loose.look(rattle, wanted, kind.level, colours);
        }
        if self.tuned == Some(wanted) {
            return;
        }
        self.tuned = Some(wanted);
        let [size, ring, hardness] = wanted;
        // What strikes the skin of a tambourine is the hand, and not the jingles.
        let skin = if kind.thump > 0.0 { SKIN } else { 0 };
        let (mut before, mut after) = (0.0, 0.0);
        for &(hz, _, level) in &kind.modes[skin..] {
            before += level * level;
            after += (level * colours(hardness, hz / size)).powi(2);
        }
        // As loud as the usual ones, so that Hardness changes the colour alone.
        let even = if after > 0.0 { (before / after).sqrt() } else { 1.0 };
        for (k, &(hz, seconds, level)) in kind.modes.iter().enumerate() {
            let hz = hz / size;
            let coloured = if k < skin { 1.0 } else { even * colours(hardness, hz) };
            self.ring.set(k, hz, seconds * ring, level * coloured * kind.level);
        }
    }

    /// The next sample.
    ///
    /// The size, the ring, and the hardness are read every 32 samples. Every
    /// other setting acts at once.
    #[inline]
    pub fn tick(&mut self, settings: &Settings, play: Play) -> f32 {
        debug_assert!(settings.size > 0.0 && settings.ring > 0.0);
        if self.instrument != settings.instrument {
            self.become_one(settings.instrument);
        }
        self.look([settings.size, settings.ring, settings.hardness]);
        let mut loose = 0.0;
        if let Some(rattle) = self.instrument.kind().loose {
            loose = self.rattle(rattle, settings, play);
        } else {
            self.shake(settings, play);
        }
        self.gate = play.gate;
        let sound = if self.instrument.kind().modes.len() > FEW {
            self.ring.tick_first::<MODES>(0.0, 1.0)
        } else {
            self.ring.tick_first::<FEW>(0.0, 1.0)
        };
        let sound = if self.instrument == Instrument::Shaker {
            self.flight.tick(sound)
        } else {
            sound
        };
        self.parting.tick(sound + loose)
    }

    /// Gives the beads the energy of a stroke, of the stroke back, and of a
    /// hand that turns, and lets it die away. Strikes the skin, where there is
    /// one. Gives how much the hand's speed changed, in ranges a second.
    #[inline]
    fn throw(&mut self, settings: &Settings, play: Play) -> f32 {
        let kind = self.instrument.kind();
        if let Some(velocity) = play.strike {
            self.velocity = velocity;
            if self.instrument == Instrument::Shaker {
                self.flight.start(self.rate, velocity, false, &mut self.beads);
            } else {
                self.beads.thrown += velocity;
            }
            self.wait = 0;
            if kind.thump > 0.0 {
                self.thump.strike(TOUCH, kind.thump * velocity.powi(SMACKS), self.rate);
            }
        } else if self.gate && !play.gate {
            if self.instrument == Instrument::Shaker {
                self.flight
                    .start(self.rate, kind.back * self.velocity, true, &mut self.beads);
            } else {
                self.beads.thrown += kind.back * self.velocity;
            }
        }
        let (_, shaken) = self.hand.tick(play.hand);
        let beads = &mut self.beads;
        let gives = if self.instrument == Instrument::Shaker {
            self.flight.land(shaken.abs() / FULL_SHAKE, beads)
        } else {
            beads.thrown += shaken.abs() / FULL_SHAKE;
            let gives = beads.throw * beads.thrown;
            beads.thrown = settled(beads.thrown - gives);
            gives
        };
        beads.energy += gives;
        beads.energy -= beads.energy * LN_1000 / (kind.settle * settings.settling * self.rate);
        beads.energy = settled(beads.energy.min(MOST_ENERGY));
        shaken
    }

    /// Throws the beads, and lets them hit.
    #[inline]
    fn shake(&mut self, settings: &Settings, play: Play) {
        let kind = self.instrument.kind();
        let _ = self.throw(settings, play);
        let beads = &mut self.beads;
        if beads.energy > STILL {
            if beads.made != Some([settings.beads, settings.ring]) {
                beads.made = Some([settings.beads, settings.ring]);
                let [few, many] = kind.hits;
                let hits = |beads: f32| few * (many / few).powf(beads);
                beads.often = hits(settings.beads);
                beads.even = evens(hits(kind.beads), beads.often, settings.ring);
            }
            beads.next -= (1.0 + LANDS * (beads.thrown.min(1.0) - beads.energy).max(0.0) * 0.27) / self.rate;
            // Several hits can fall in one sample, but never without end.
            for _ in 0..MOST_HITS {
                if self.beads.next > 0.0 {
                    break;
                }
                self.hit();
                let chance = (next_white(&mut self.seed) * 0.5 + 0.5).max(1e-6);
                self.beads.next -= chance.ln() / self.beads.often;
            }
        }
        if kind.thump > 0.0 {
            let (push, _) = self.thump.tick();
            (0..SKIN).for_each(|k| self.ring.hit(k, push));
        }
    }

    /// Moves the frame, and lets its loose parts fly and bounce. Gives their
    /// sound.
    #[inline]
    fn rattle(&mut self, rattle: &Rattle, settings: &Settings, play: Play) -> f32 {
        let kind = self.instrument.kind();
        let count = rattle.parts(settings.beads);
        if let Some(velocity) = play.strike {
            self.loose.stroke(velocity, count);
        } else if self.gate && !play.gate {
            self.loose.stroke(kind.back * self.velocity, count);
        }
        // The energy is what the face shows, as for beads.
        let _ = self.throw(settings, play);
        // More parts, and tones that ring for longer, add up. That is taken
        // away as it is for beads, and fewer parts are each a little louder.
        if self.beads.made != Some([settings.beads, settings.ring]) {
            self.beads.made = Some([settings.beads, settings.ring]);
            self.beads.even = evens(rattle.parts(kind.beads) as f32, count as f32, settings.ring);
        }
        let speed = self.hand.speed * loose::REACH;
        let shape = [settings.settling, self.beads.even];
        let sound = self.loose.tick(rattle, speed, count, shape, &mut self.seed);
        if kind.thump > 0.0 {
            let (push, _) = self.thump.tick();
            (0..SKIN).for_each(|k| self.ring.hit(k, push));
        }
        sound
    }

    /// One bead hits.
    #[inline]
    fn hit(&mut self) {
        let kind = self.instrument.kind();
        let strength = self.beads.energy * self.beads.even * next_white(&mut self.seed);
        if kind.one_each {
            let first = if kind.thump > 0.0 { SKIN } else { 0 };
            let place = next_white(&mut self.seed) * 0.5 + 0.5;
            let bells = kind.modes.len() - first;
            let k = first + ((place * bells as f32) as usize).min(bells - 1);
            self.ring.hit(k, strength * self.beads.wakes[k]);
        } else {
            (0..kind.modes.len()).for_each(|k| self.ring.hit(k, strength * self.beads.wakes[k]));
        }
    }
}

#[cfg(test)]
mod tests;
