//! The loose parts of a rattle: pairs of jingles on their pins, bells on a
//! strap, or peas in a gourd, each a thing of its own.
//!
//! - **Parts that fly.** A loose part keeps its speed while the frame's speed
//!   changes, so it crosses its gap, meets a wall, and bounces with a share of
//!   its speed. Below a least speed it rests. Its weight pulls it to one wall.
//!   This is a ball that bounces on a moving table (P. J. Holmes, "The dynamics
//!   of repeated impacts with a sinusoidally vibrating table", *Journal of Sound
//!   and Vibration* 84(2), 1982), with a second wall. Grains in a shaken box
//!   cross and land in the same way (A. Sack and others, *Physical Review
//!   Letters* 111, 2013).
//! - **Tones of its own.** Each bounce wakes the tones of that part alone, as
//!   hard as it was fast (modal synthesis, as in [`ring`](crate::ring); a solid
//!   that is hit rings in its modes: K. van den Doel and D. K. Pai, "The sounds
//!   of physical shapes", *Presence* 7(4), 1998). A slow bounce touches for
//!   longer, and wakes less of what is high. Peas have no tones of their own:
//!   they all wake the one shell they are in.
//! - **A jingle is a small plate.** Its tones stand in the ratios of a thin round
//!   plate with a free edge (A. W. Leissa, *Vibration of Plates*, 1969), which no
//!   two of are in tune.
//! - **A strap bends.** A bell on a strap follows the hand late, each by its own
//!   time, so one stroke is many bounces spread over a moment.
//! - **A stroke lands on the beat.** The parts need a moment to cross their
//!   gaps, and a player starts early by that much. So a stroke of the gate is a
//!   hand that stopped a moment ago: every part is where it would then be now,
//!   and the first of them lands at once.
//!
//! Where the tones lie, and how long they ring, follows recordings of full-size
//! instruments that are free to use: three tambourines (University of Iowa
//! Electronic Music Studios, Musical Instrument Samples), and sleigh bells and
//! maracas (Wikimedia Commons, "Sleigh bells.wav" and "Maracas.ogg"). The
//! research note of 2026-12-18 has the measurements.
//!
//! The parts move in every sample, with sums, products, square roots, and
//! comparisons alone, and a stroke adds an exponential from [`exact`]. So the
//! same strokes give the same bounces at any block size and on any machine.
//! How high and how long each tone is comes from the platform's own functions,
//! as in [`ring`](crate::ring), so the sound may differ in its last bits from
//! one machine to the next, and the bounces do not.

use crate::exact;
use crate::noise::next_white;
use crate::ring::turn;
use crate::share::per_sample;

/// How many loose parts a rattle can have.
pub(super) const PARTS: usize = 70;

/// How many of them can have tones of their own.
pub(super) const SETS: usize = 18;

/// How many tones each can have.
pub(super) const TONES: usize = 16;

/// The tones of a thin round plate with a free edge, as ratios to the lowest,
/// for a Poisson's ratio of 1/3. Solved from the condition of a free edge; the
/// five that Leissa's tables 2.5 and 2.6 print are within 0.1%.
const PLATE: [f32; 22] = [
    1.0,
    1.73,
    2.33,
    3.91,
    4.09,
    6.29,
    6.71,
    7.33,
    8.90,
    10.08,
    11.40,
    11.93,
    13.97,
    15.37,
    16.07,
    16.72,
    18.37,
    19.22,
    21.31,
    22.66,
    23.27,
    23.48,
];

/// The first of a plate's tones that a jingle sounds. The lower ones are too
/// low for so small a disc to send out.
const PLATE_FROM: usize = 4;

/// One tone: its pitch in hertz, its time to fall 60 dB in seconds, and its
/// level.
type Tone = (f32, f32, f32);

/// What rings in a rattle.
#[derive(Debug)]
pub(super) enum Tones {
    /// Two round plates on each part. The lowest tone of a plate in hertz, how
    /// much the plates differ, and how long a tone at [`PLATE_LONG_HZ`] takes to
    /// fall 60 dB, in seconds.
    Plates { low: f32, differ: f32, long: f32 },
    /// One bell on each part. The lowest tone of the middle bell in hertz, how
    /// long a tone at [`BELL_LONG_HZ`] takes to fall 60 dB, in seconds, and each
    /// tone of a bell as a ratio to its lowest, with its level.
    Bells {
        low: f32,
        long: f32,
        tones: &'static [(f32, f32)],
    },
    /// One shell that every part wakes.
    Shell(&'static [Tone]),
}

/// The numbers of one kind of rattle. All of them are our own, but the plate's
/// ratios.
#[derive(Debug)]
pub(super) struct Rattle {
    /// How far a part can go, in metres, and how much that differs among them.
    pub gap: f32,
    pub gaps_differ: f32,
    /// The share of its speed a part keeps at a bounce, how much that differs
    /// among them, and how uneven it is from one bounce to the next.
    pub keeps: f32,
    pub keeps_differ: f32,
    pub rough: f32,
    /// What holds a part back as it flies, in 1/s, and how much that differs.
    pub drag: f32,
    pub drags_differ: f32,
    /// The speed below which a part rests, in metres a second.
    pub least: f32,
    /// The least share of the frame's movement a part feels along its own line,
    /// and the least share of its weight that pulls it along that line.
    pub feels: f32,
    pub pull: f32,
    /// How late a part follows the hand, from the soonest to the latest, in
    /// seconds. 0 for parts in a stiff frame.
    pub lag: [f32; 2],
    pub tones: Tones,
    /// Where a bounce at half the full speed has lost half of a tone, in hertz.
    pub soft: f32,
    /// What a bounce leaves of what rang in the part: the wall touches it.
    pub left: f32,
    /// The fewest and the most parts that play.
    pub count: [usize; 2],
}

impl Rattle {
    /// How many sets of tones it has.
    const fn sets(&self) -> usize {
        match self.tones {
            Tones::Shell(_) => 1,
            _ => self.count[1],
        }
    }

    /// How many parts play for a setting from 0, the fewest, to 1, the most.
    #[inline]
    pub(super) fn parts(&self, setting: f32) -> usize {
        let [few, many] = self.count;
        few + ((many - few) as f32 * setting.clamp(0.0, 1.0) + 0.5) as usize
    }
}

/// A concert tambourine's jingles: pairs of hammered discs of about 5 cm, each
/// pair on a pin in a slot of the wooden shell.
pub(super) const JINGLES: Rattle = Rattle {
    gap: 0.006,
    gaps_differ: 0.3,
    keeps: 0.45,
    keeps_differ: 0.2,
    rough: 0.3,
    drag: 3.0,
    drags_differ: 0.0,
    least: 0.03,
    feels: 0.85,
    pull: 0.3,
    lag: [0.0, 0.0],
    tones: Tones::Plates {
        low: 950.0,
        differ: 0.12,
        long: 0.6,
    },
    soft: 12_000.0,
    left: 0.7,
    count: [2, 12],
};

/// Harness bells: cast bells of about 4 cm with a pellet of iron in each, pinned
/// to a leather strap that bends. Each bell's tones stand in groups like those
/// of the recording: our own ratios, and no measured bell.
pub(super) const BELLS: Rattle = Rattle {
    gap: 0.022,
    gaps_differ: 0.2,
    keeps: 0.55,
    keeps_differ: 0.15,
    rough: 0.4,
    drag: 1.0,
    drags_differ: 0.0,
    least: 0.04,
    feels: 0.7,
    pull: 0.4,
    lag: [0.004, 0.034],
    tones: Tones::Bells {
        low: 2400.0,
        long: 1.3,
        tones: &[(1.0, 0.5), (2.25, 0.6), (2.9, 0.8), (4.2, 1.0), (6.6, 0.7), (3.4, 0.5)],
    },
    soft: 14_000.0,
    left: 0.8,
    count: [2, SETS],
};

/// Dried peas in a gourd as large as a fist. They land on each other as often
/// as on the wall, so no two bounces are alike, and all wake the same few short
/// tones of the wall.
pub(super) const PEAS: Rattle = Rattle {
    gap: 0.045,
    gaps_differ: 0.35,
    keeps: 0.2,
    keeps_differ: 0.0,
    rough: 0.9,
    drag: 2.0,
    drags_differ: 0.5,
    least: 0.06,
    feels: 0.55,
    pull: 0.3,
    lag: [0.0, 0.0],
    tones: Tones::Shell(&[
        (3300.0, 0.014, 0.25),
        (4600.0, 0.012, 0.6),
        (6000.0, 0.01, 1.0),
        (7600.0, 0.009, 1.0),
        (9500.0, 0.008, 0.8),
        (12_500.0, 0.006, 0.5),
    ]),
    soft: 5000.0,
    left: 1.0,
    count: [10, PARTS],
};

/// The tones whose times to fall are the `long` of [`Tones`], in hertz. Higher
/// ones fall sooner, as [`FALLS`] says.
const PLATE_LONG_HZ: f32 = 8000.0;
const BELL_LONG_HZ: f32 = 6000.0;

/// How much sooner a higher tone falls, as a power of how much higher.
const FALLS: f32 = 0.3;

/// Where a jingle sends out half of a tone, in hertz. It sends out less of what
/// is lower.
const SENDS_HZ: f32 = 7000.0;

/// How far apart in pitch the lowest and the highest bell are, as shares of
/// the middle one.
const BELLS_SPAN: [f32; 2] = [0.82, 1.22];

/// The speed of a full stroke, in metres a second.
pub(super) const FULL: f32 = 2.2;

/// How hard a bounce can be, as a multiple of a full stroke's. A hand that
/// shakes as fast as it can throws no harder than this.
const HARDEST: f32 = 1.0;

/// The fastest a hand moves, in metres a second, and the fastest a part flies.
/// A hand that jumps from one end of its range to the other would throw every
/// part across its gap in one sample, again and again, and all of them would
/// land as one.
const HAND_FASTEST: f32 = 1.5 * FULL;

/// The most a hand's speed changes in a second, in metres a second squared: a
/// full stroke that stops on the palm in 2 ms. A hand that is told to jump
/// would else drive its wall into every part that lies on it, in one sample,
/// and all of them would sound as one.
const HAND_QUICKEST: f32 = FULL / 0.002;
const FASTEST: f32 = 1.5 * FULL;

/// How far the hand goes from the middle to one end of its range, in metres.
pub(super) const REACH: f32 = 0.15;

/// The most that [`around`] gives to the tones of one bounce.
const MOST_AROUND: f32 = 1.5;

/// The longest a stroke is taken to have begun before its gate, in seconds.
const LONGEST_FLIGHT: f32 = 0.25;

/// How long a tone takes to fade by 60 dB when a new size puts it too high to
/// carry, in seconds.
const FADES_IN: f32 = 0.002;

/// How many even steps, and then how many halves of one step, a part on a
/// strap is looked for in after a stroke, to find when it lands.
const STEPS: usize = 24;
const HALVES: usize = 10;

/// The pull of the earth, in metres a second squared.
const WEIGHT: f32 = 9.8;

/// The seed the parts are made from: every rattle of a kind is the same one.
const MADE_FROM: u32 = 0x9E37_79B9;

/// How many tones a rattle can have in all, and how many are worked out as
/// one group.
const MODES: usize = SETS * TONES;
const GROUP: usize = 8;

/// The loose parts of one rattle, and what rings in them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Loose {
    /// The slowest bounce that sounds, in metres a second.
    least: f32,
    /// How far each part can go, in metres.
    gap: [f32; PARTS],
    /// The share of its speed each keeps at a bounce.
    keeps: [f32; PARTS],
    /// The share of the frame's movement each feels along its own line.
    feels: [f32; PARTS],
    /// How its weight pulls each along that line, in metres a second squared.
    pull: [f32; PARTS],
    /// What each keeps of its speed in a sample as it flies.
    slides: [f32; PARTS],
    /// The share of what each is behind the hand that it catches up in a
    /// sample: all of it in a stiff frame.
    catches: [f32; PARTS],
    /// How late each follows the hand, in seconds.
    late: [f32; PARTS],
    place: [f32; PARTS],
    speed: [f32; PARTS],
    /// How much of the hand's change of speed each part has still to feel.
    behind: [f32; PARTS],
    /// Whether any part moves, or has something still to feel.
    awake: bool,
    /// How fast the frame moves, in metres a second.
    frame: f32,
    /// How many sets of tones there are, how many tones each has, and how many
    /// of the sets may ring.
    sets: usize,
    each: usize,
    live: usize,
    tones: [[Tone; TONES]; SETS],
    /// Every tone as a decaying sine, set after set: its last two samples, and
    /// what the next is made of them (J. O. Smith, *Introduction to Digital
    /// Filters*, 2007, on the resonator of two poles). This is the decaying sine
    /// of [`ring`](crate::ring) with half the work, which so many tones need.
    last: [f32; MODES],
    before: [f32; MODES],
    of_last: [f32; MODES],
    of_before: [f32; MODES],
    /// What a bounce of 1 adds to the sample before the last of each tone, so
    /// that the tone starts from nothing, as a thing that is struck moves away
    /// from where it lay, and rings as high as it is loud. So a tone starts in
    /// the same way at any sample rate.
    starts: [f32; MODES],
    /// What a slow bounce loses of each tone: the square of its pitch over
    /// [`Rattle::soft`].
    high: [f32; MODES],
    /// The settings each set is tuned to.
    tuned: [Option<[f32; 3]>; SETS],
    /// Which set is looked at next.
    turn: usize,
    /// Whether anything rings in a set.
    rings_on: [bool; SETS],
    rate: f32,
}

/// 1, more or less `spread`.
#[inline]
fn around(seed: &mut u32, spread: f32) -> f32 {
    1.0 + spread * next_white(seed)
}

impl Loose {
    /// The parts of `kind`, at rest.
    pub(super) fn new(kind: &Rattle, rate: f32) -> Self {
        let mut seed = MADE_FROM;
        // From 0 to 1, and 1, more or less `by`.
        let mut any = || 0.5 + 0.5 * next_white(&mut seed);
        let mut differs = |by: f32| 1.0 + by * (2.0 * any() - 1.0);
        let mut new = Self {
            least: kind.least,
            gap: [kind.gap; PARTS],
            keeps: [kind.keeps; PARTS],
            feels: [1.0; PARTS],
            pull: [WEIGHT; PARTS],
            slides: [1.0; PARTS],
            catches: [1.0; PARTS],
            late: [0.0; PARTS],
            place: [0.0; PARTS],
            speed: [0.0; PARTS],
            behind: [0.0; PARTS],
            awake: false,
            frame: 0.0,
            sets: kind.sets(),
            each: 0,
            live: 0,
            tones: [[(0.0, 1.0, 0.0); TONES]; SETS],
            last: [0.0; MODES],
            before: [0.0; MODES],
            of_last: [0.0; MODES],
            of_before: [0.0; MODES],
            starts: [0.0; MODES],
            high: [0.0; MODES],
            tuned: [None; SETS],
            turn: 0,
            rings_on: [false; SETS],
            rate,
        };
        for b in 0..kind.count[1] {
            new.gap[b] = kind.gap * differs(kind.gaps_differ);
            new.keeps[b] = kind.keeps * differs(kind.keeps_differ);
            new.slides[b] = 1.0 - kind.drag * differs(kind.drags_differ) / rate;
            // Each part lies along a line of its own, so it feels its own share
            // of the stroke and of its weight.
            new.feels[b] = kind.feels + (1.0 - kind.feels) * differs(1.0) * 0.5;
            new.pull[b] = WEIGHT * (kind.pull + (1.0 - kind.pull) * differs(1.0) * 0.5);
            let [soon, latest] = kind.lag;
            if latest > 0.0 {
                new.late[b] = soon + (latest - soon) * differs(1.0) * 0.5;
                new.catches[b] = per_sample(new.late[b], rate);
            }
            match kind.tones {
                Tones::Plates { low, differ, long } => {
                    // Two discs in a slot, each with a lowest tone of its own.
                    // Each sounds some of a plate's tones, and no two discs the
                    // same ones.
                    new.each = TONES;
                    let mut at = 0;
                    for disc in 0..2 {
                        let low = low * differs(differ);
                        let picked = (PLATE_FROM..PLATE.len())
                            .filter(|k| (k + b + disc) % 2 == 0 || (k * 7 + b * 3 + disc) % 5 == 0);
                        for k in picked.take(TONES / 2) {
                            let hz = low * PLATE[k] * differs(0.01);
                            let seconds = long * (PLATE_LONG_HZ / hz).powf(FALLS) * differs(0.2);
                            let sends = (hz / SENDS_HZ).powi(2);
                            new.tones[b][at] = (hz, seconds, sends / (1.0 + sends));
                            at += 1;
                        }
                    }
                }
                Tones::Bells {
                    low,
                    long,
                    tones: of_one,
                } => {
                    // No two bells are one size. They are strung in no order, so
                    // a few of them are spread as widely as all.
                    new.each = of_one.len();
                    let spot = (b as f32 * 0.618_034).fract();
                    let [lowest, highest] = BELLS_SPAN;
                    let low = low * (lowest + (highest - lowest) * spot) * differs(0.04);
                    for (tone, &(ratio, level)) in new.tones[b].iter_mut().zip(of_one) {
                        let hz = low * ratio * differs(0.015);
                        *tone = (hz, long * (BELL_LONG_HZ / hz).powf(FALLS) * differs(0.2), level);
                    }
                }
                Tones::Shell(shell) => {
                    new.each = shell.len();
                    new.tones[0][..shell.len()].copy_from_slice(shell);
                }
            }
        }
        debug_assert!(new.each <= TONES && kind.count[1] <= PARTS && new.sets <= SETS);
        new
    }

    /// Tunes one set of tones, if a setting is new for it: `[size, ring,
    /// hardness]`, and the level of the whole. A bigger one is lower. One set at
    /// a time, so a setting that moves costs no more than one that stands. New
    /// sets are all tuned at once.
    pub(super) fn look(&mut self, kind: &Rattle, wanted: [f32; 3], level: f32, colours: impl Fn(f32, f32) -> f32) {
        if self.tuned[..self.sets].contains(&None) {
            (0..self.sets).for_each(|s| self.tune(s, kind, wanted, level, &colours));
            return;
        }
        let s = self.turn;
        self.turn = (s + 1) % self.sets;
        // Ends tones too weak to hear, so none runs on numbers too small for
        // the processor to handle quickly.
        let mut rings = false;
        for at in s * self.each..(s + 1) * self.each {
            if self.last[at].abs() + self.before[at].abs() < 1e-9 {
                (self.last[at], self.before[at]) = (0.0, 0.0);
            } else {
                rings = true;
            }
        }
        self.rings_on[s] = rings;
        self.live = self.rings_on.iter().rposition(|&on| on).map_or(0, |last| last + 1);
        if self.tuned[s] != Some(wanted) {
            self.tune(s, kind, wanted, level, &colours);
        }
    }

    /// Tunes set `s`.
    fn tune(&mut self, s: usize, kind: &Rattle, wanted: [f32; 3], level: f32, colours: &impl Fn(f32, f32) -> f32) {
        self.tuned[s] = Some(wanted);
        let [size, ring, hardness] = wanted;
        let tones = &self.tones[s][..self.each];
        let (mut before, mut after) = (0.0, 0.0);
        for &(hz, _, loud) in tones {
            before += loud * loud;
            after += (loud * colours(hardness, hz / size)).powi(2);
        }
        // As loud as the usual ones, so that the hardness changes the colour alone.
        let even = if after > 0.0 { (before / after).sqrt() } else { 1.0 };
        // What a tone that is no longer carried keeps of its swing in a sample.
        let fades = exact::exp(-6.908 / (FADES_IN * self.rate));
        for (k, &(hz, seconds, loud)) in tones.iter().enumerate() {
            let hz = hz / size;
            let at = s * self.each + k;
            self.high[at] = (hz / kind.soft).powi(2);
            if let Some((cos, sin)) = turn(hz, seconds * ring, self.rate) {
                let shrinks = cos * cos + sin * sin;
                // A tone that rings goes on as high as it was, and from where
                // it was in its turn. Its last sample stays, and the one before
                // is worked out anew: the same two samples would be a tone of
                // another height at the new pitch.
                let (was_cos, was_shrinks) = (0.5 * self.of_last[at], self.of_before[at]);
                let was_sin = (was_shrinks - was_cos * was_cos).max(0.0).sqrt();
                if was_sin > 0.0 {
                    let across = (self.last[at] * was_cos - was_shrinks * self.before[at]) / was_sin;
                    self.before[at] = (self.last[at] * cos - across * sin) / shrinks;
                }
                (self.of_last[at], self.of_before[at]) = (2.0 * cos, shrinks);
                self.starts[at] = -loud * level * even * colours(hardness, hz) * sin / shrinks;
            } else {
                // Too high to carry at this sample rate. Nothing wakes it, and
                // what rings of it fades at the height it had: cut at once, it
                // would step the sound.
                self.of_last[at] *= fades;
                self.of_before[at] *= fades * fades;
                self.starts[at] = 0.0;
            }
        }
    }

    /// A stroke of the hand, of a `strength` from 0 to 1, on the `count` parts
    /// that play. The hand stopped a moment ago, so every part flies already,
    /// and the first lands now.
    pub(super) fn stroke(&mut self, strength: f32, count: usize) {
        let lost = FULL * strength;
        if lost <= 0.0 {
            return;
        }
        let count = count.min(PARTS);
        // When each part would land, if the hand stopped now.
        let mut first = f32::MAX;
        let mut gains = [0.0; PARTS];
        let mut rests = [false; PARTS];
        for b in 0..count {
            let (gap, pull, place) = (self.gap[b], self.pull[b], self.place[b]);
            // A part that the hand holds on the far wall is thrown back from
            // it. Thrown at it, all such parts would sound as one.
            let side = if place >= gap { -1.0 } else { 1.0 };
            gains[b] = side * lost * self.feels[b];
            let speed = self.speed[b] + gains[b];
            let lands = if self.late[b] > 0.0 {
                let (late, was) = (self.late[b], self.speed[b]);
                if place <= 0.0 && was <= 0.0 && gains[b] <= pull * late {
                    // The strap gives it the stroke more slowly than its weight
                    // takes it away: it never leaves its wall.
                    rests[b] = true;
                    continue;
                }
                // Where it is after a time, of which `still` of the stroke is
                // still to come, and whether that is between its walls.
                let between = |after: f32, still: f32| {
                    let at =
                        place + was * after + gains[b] * (after - late * (1.0 - still)) - 0.5 * pull * after * after;
                    (0.0..=gap).contains(&at)
                };
                // It is looked for in even steps, and then in halves of the
                // step it left its gap in. The count of both is fixed.
                let step = LONGEST_FLIGHT / STEPS as f32;
                let shrinks = exact::exp(-step / late);
                let (mut still, mut inside, mut outside) = (1.0, 0.0, f32::MAX);
                for k in 1..=STEPS {
                    still *= shrinks;
                    let after = k as f32 * step;
                    if !between(after, still) {
                        outside = after;
                        break;
                    }
                    inside = after;
                }
                if outside == f32::MAX {
                    continue;
                }
                for _ in 0..HALVES {
                    let middle = 0.5 * (inside + outside);
                    if between(middle, exact::exp(-middle / late)) {
                        inside = middle;
                    } else {
                        outside = middle;
                    }
                }
                let still = exact::exp(-inside / late);
                let lands_at = was + gains[b] * (1.0 - still) - pull * inside;
                if lands_at < 0.0 && -lands_at < self.least {
                    // It only hops, and falls back too slowly to sound. It is
                    // no first bounce to put on the beat.
                    (self.place[b], self.speed[b]) = (0.0, 0.0);
                    rests[b] = true;
                    continue;
                }
                inside
            } else {
                let up = speed * speed - 2.0 * pull * (gap - place);
                if speed > 0.0 && up > 0.0 {
                    // It reaches the far wall against its weight.
                    (speed - up.sqrt()) / pull
                } else {
                    // It turns, and falls back to the wall it lay on.
                    let lands_at = (speed * speed + 2.0 * pull * place).sqrt();
                    if lands_at < self.least {
                        // Too slowly to sound: no first bounce to put on the
                        // beat.
                        (self.place[b], self.speed[b]) = (0.0, 0.0);
                        rests[b] = true;
                        continue;
                    }
                    (speed + lands_at) / pull
                }
            };
            first = first.min(lands);
        }
        let ago = (0.97 * first).clamp(0.0, LONGEST_FLIGHT);
        for (b, &gains) in gains.iter().enumerate().take(count) {
            // What a part on a strap has felt of the stroke by now, and how far
            // that took it.
            let (felt, went) = if self.late[b] > 0.0 {
                // The same bits on every machine, as a last bit here would in
                // time change every bounce.
                let still = exact::exp(-ago / self.late[b]);
                // The rest of the stroke comes the same way as its start: back
                // from the far wall for a part that was held on it.
                self.behind[b] -= gains.signum() * lost * still;
                if rests[b] {
                    continue;
                }
                (1.0 - still, ago - self.late[b] * (1.0 - still))
            } else if rests[b] {
                continue;
            } else {
                (1.0, ago)
            };
            let place = self.place[b] + self.speed[b] * ago + gains * went - 0.5 * self.pull[b] * ago * ago;
            self.place[b] = place.clamp(0.0, self.gap[b]);
            self.speed[b] += gains * felt - self.pull[b] * ago;
        }
        self.awake = true;
    }

    /// The next sample. The hand moves at `speed` metres a second, `count`
    /// parts play, a bounce keeps `lasting` times its usual share of what it
    /// loses, and is `loud` times as loud as usual.
    #[inline]
    pub(super) fn tick(
        &mut self,
        kind: &Rattle,
        speed: f32,
        count: usize,
        [lasting, loud]: [f32; 2],
        seed: &mut u32,
    ) -> f32 {
        // No hand is faster than this, or changes its speed sooner, whatever
        // it is told.
        let speed = speed.clamp(-HAND_FASTEST, HAND_FASTEST);
        let most = HAND_QUICKEST / self.rate;
        let moved = (speed - self.frame).clamp(-most, most);
        self.frame += moved;
        // Parts that lie on their walls under a still frame stay there. A part
        // that is taken away stays where it is, and what rang in it rings out.
        if self.awake || moved != 0.0 {
            self.fly(kind, moved, count.min(PARTS), [lasting, loud], seed);
        }
        self.ring()
    }

    /// Moves every part by one sample, and lets those that meet a wall bounce.
    #[inline]
    fn fly(&mut self, kind: &Rattle, moved: f32, count: usize, [lasting, loud]: [f32; 2], seed: &mut u32) {
        let dt = 1.0 / self.rate;
        // Every part alike, with no bounce yet.
        for b in 0..count {
            let behind = self.behind[b] + moved;
            let felt = behind * self.catches[b];
            let rest = behind - felt;
            self.behind[b] = if rest.abs() < 1e-9 { 0.0 } else { rest };
            // No hand throws a part faster than this, whatever it is told.
            let speed = (self.speed[b] - felt * self.feels[b] - self.pull[b] * dt) * self.slides[b];
            let speed = speed.clamp(-FASTEST, FASTEST);
            self.speed[b] = speed;
            self.place[b] += speed * dt;
        }
        let shared = self.sets == 1;
        let mut awake = false;
        for b in 0..count {
            let (place, speed) = (self.place[b], self.speed[b]);
            let (hit, wall) = if place <= 0.0 && speed < 0.0 {
                (-speed, 0.0)
            } else if place >= self.gap[b] && speed > 0.0 {
                (speed, self.gap[b])
            } else {
                awake = true;
                continue;
            };
            self.place[b] = wall;
            if hit < kind.least {
                // It rests on the wall.
                self.speed[b] = 0.0;
                awake |= self.behind[b] != 0.0 || wall != 0.0;
                continue;
            }
            awake = true;
            // What it loses at a bounce, made longer or shorter.
            let loses = ((1.0 - self.keeps[b]) / lasting).clamp(0.05, 1.0);
            self.speed[b] = -speed * (1.0 - loses) * around(seed, kind.rough);
            // No bounce is harder than the hardest stroke.
            let strength = (hit / FULL).min(HARDEST);
            let slow = 1.0 - strength.min(1.0);
            let s = if shared { 0 } else { b };
            for at in s * self.each..(s + 1) * self.each {
                // The wall takes from what rang before, and not from this bounce.
                let wakes = loud * strength * around(seed, 0.5) / (1.0 + slow * self.high[at]);
                // Parts that share a shell land at places of their own, and a
                // tone moves one way at one place and the other way at the
                // next. So parts that land together do not add up as one.
                let wakes = if shared && next_white(seed) < 0.0 {
                    -wakes
                } else {
                    wakes
                };
                let last = self.last[at] * kind.left;
                let before = self.before[at] * kind.left + wakes * self.starts[at];
                // A part of its own that bounces again and again while it
                // rings gives its tones no more than its hardest bounce from
                // rest would. It has no more to give.
                let (cos, shrinks) = (0.5 * self.of_last[at], self.of_before[at]);
                let sin2 = shrinks - cos * cos;
                let across2 = (last * cos - shrinks * before).powi(2);
                let high2 = last * last * sin2 + across2;
                let most2 = (MOST_AROUND * loud * self.starts[at] * shrinks).powi(2);
                // A tone that fades because it is too high to carry is given
                // nothing, and is left to fade.
                let fits = if !shared && self.starts[at] != 0.0 && high2 > most2 {
                    (most2 / high2).sqrt()
                } else {
                    1.0
                };
                self.last[at] = last * fits;
                self.before[at] = before * fits;
            }
            self.rings_on[s] = true;
            self.live = self.live.max(s + 1);
        }
        self.awake = awake;
    }

    /// The next sample of every tone that may ring. The tones are added up in
    /// groups, in an order that is the same on every machine.
    #[inline]
    fn ring(&mut self) -> f32 {
        let to = (self.live * self.each).next_multiple_of(GROUP);
        let (last, _) = self.last[..to].as_chunks_mut::<GROUP>();
        let (before, _) = self.before[..to].as_chunks_mut::<GROUP>();
        let (of_last, _) = self.of_last[..to].as_chunks::<GROUP>();
        let (of_before, _) = self.of_before[..to].as_chunks::<GROUP>();
        let mut sums = [0.0; GROUP];
        for (((last, before), of_last), of_before) in last.iter_mut().zip(before).zip(of_last).zip(of_before) {
            for k in 0..GROUP {
                let next = of_last[k] * last[k] - of_before[k] * before[k];
                before[k] = last[k];
                last[k] = next;
                sums[k] += next;
            }
        }
        ((sums[0] + sums[4]) + (sums[1] + sums[5])) + ((sums[2] + sums[6]) + (sums[3] + sums[7]))
    }
}

#[cfg(test)]
mod tests;
