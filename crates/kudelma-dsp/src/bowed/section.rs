//! Sections of bowed strings: players of the same instrument who play one part.
//!
//! - **Every player is a whole instrument,** a [`Bowed`]. Nothing is copied,
//!   delayed, or blurred to sound like more.
//! - **They differ** as people do: how big the instrument is, how it is tuned,
//!   how soon the player is at the note, how hard and how fast the bow goes, and
//!   how the hand rocks for vibrato. The differences are numbers of our own.
//!   One control makes all of them smaller or larger. The seed draws them, so
//!   another seed is another dozen people.
//! - **They differ around the middle,** spread evenly but not in mirrored pairs.
//!   Those who play are in tune in the mean, whoever they are. Two players who are
//!   as far above the pitch as below it would beat in step with every other such
//!   pair, and the whole section would swell and sink.
//! - **A player who joins or leaves** fades in or out, so the change is no click.
//! - **Each player drifts** inside a held note: the bow's speed, weight, and
//!   place, and the pitch, each to a new chance value about once a second.
//! - **A slow Legato note leans in:** the bow starts slower and lighter, and the
//!   players come in further apart. A note that comes soon after the last does not.

use super::{Bowed, Play, Technique};
use crate::exact::exp2;
use crate::random::Rng;
use crate::share::{power, sin_cos};
use std::f32::consts::TAU;

/// The most that can play.
pub const MOST: usize = 12;

/// How many seeds a section takes: the first picks the people, and then there is
/// one for the noise of each one's hair.
pub const SEEDS: usize = MOST + 1;

/// How far the differences go, each way. The tuning (in cents) is about the mean of those
/// who play, so one player can be a little farther from the note. The rest are the most
/// that players differ, as shares: in the size of the instrument, in the bow's speed and
/// weight, and in vibrato's width.
const TUNED: f32 = 12.0;
const SIZED: f32 = 0.05;
const BOWED: f32 = 0.2;
const ROCKED: f32 = 0.4;

/// The latest that a player is at a note, in seconds.
const LATEST: f32 = 0.06;

/// How often a hand rocks in a second, and how far players are from it.
const ROCKS: f32 = 5.6;
const ROCKS_APART: f32 = 0.7;

/// How far a player's tremolo is from the usual pace, as a share. With one pace
/// for all, every bow would turn at the same moments, which no section does. Our
/// own number.
const TREMBLES_APART: f32 = 0.15;

/// How much players differ when they are halfway between one louder player and
/// many.
const ALIKE: f32 = 0.1;

/// The vibrato, in cents, that sets players as far apart as all of the other
/// differences do.
const ROCKED_APART: f32 = 60.0;

/// The level of the section compared with one player's, so that a section at its usual
/// settings is about as loud as one player. A dozen players who move as one, at full
/// speed, still stay below full scale.
const LEVEL: f32 = 0.85;

/// Where a peak starts to bend, and what it never reaches. Our own numbers. Within an
/// instrument's range a heavy, fast bow hardly comes there. An arm that is thrown about
/// does, and so does a heavy, fast bow far below the range.
const BENDS: [f32; 2] = [0.8, 0.99];

/// `x` as it is up to the first of [`BENDS`], and from there ever nearer to the second.
/// The slope is 1 where it starts, so there is no corner.
#[inline]
fn bent(x: f32) -> f32 {
    let [from, most] = BENDS;
    let over = (x.abs() - from) / (most - from);
    if over <= 0.0 {
        return x;
    }
    (from + (most - from) * over / (1.0 + over)).copysign(x)
}

/// How long a player takes to join or to leave, in seconds.
const JOINS: f32 = 0.02;

/// How far each player's bow speed, weight, and place, and pitch in cents, drift
/// either way at Wander 1. Our own sizes, inside the movement of the Iowa violin
/// takes (0.7 to 4.4 dB, 2 to 8 cents).
const WANDER: [f32; 4] = [0.15, 0.15, 0.1, 3.0];
/// How long one drift lasts, in seconds, at the middle pace, and how far a
/// player's pace is from it, either way.
const WANDER_SPAN: f32 = 0.9;
const WANDER_APART: f32 = 0.2;
/// The lots of the drift come from the hair's seed, mixed with this word, so the
/// two never follow each other.
const WANDER_WORD: u32 = 0x57A2_D3E1;

/// How much players who drift fully differ, for their level, as a share of
/// what the Difference control gives at its most.
const WANDERED_APART: f32 = 0.3;

/// How long a note that leans fully takes to come to its whole bow, in seconds,
/// from the least to the most late player.
const LEAN: [f32; 2] = [0.2, 0.4];
/// Where a note that leans fully starts: its share of the bow's speed and weight.
const LEAN_FROM: [f32; 2] = [0.25, 0.6];
/// A Legato note this soon after the last one, in seconds, does not lean, and one
/// this long after leans fully. Our own numbers.
const LEAN_GAP: [f32; 2] = [0.25, 0.75];

/// Samples between two looks at what moves slowly.
const LOOK: u32 = 32;

/// What the section is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// What every player is told.
    pub each: super::Settings,
    /// How many play, from 1 to [`MOST`].
    pub players: usize,
    /// How much they differ in tuning, time, bow, and body, from 0 to 1.
    pub difference: f32,
    /// How far each hand rocks, in cents.
    pub vibrato: f32,
    /// How far each player's bow and pitch drift inside a held note, from 0 to 1.
    pub wander: f32,
    /// How softly a slow Legato note begins, from 0 to 1.
    pub lean: f32,
}

impl Settings {
    /// Eight players, as they usually play.
    #[inline]
    #[must_use]
    pub const fn usual(instrument: super::Instrument) -> Self {
        Self {
            each: super::Settings::usual(instrument),
            players: 8,
            difference: 0.5,
            vibrato: 12.0,
            wander: 1.0,
            lean: 1.0,
        }
    }
}

/// What the section is told at one sample, which a late player hears later.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Told {
    hz: f32,
    gate: bool,
    /// How many notes have started, and how hard the last one is. Counted, so that
    /// a player whose lateness changes never misses a note.
    notes: u32,
    pull: f32,
    /// How deep the last note leans, from 0 to 1.
    deep: f32,
}

/// How one player differs, each about from -1 to 1, and what moves for them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Own {
    /// How large their instrument is, as a multiple of the usual one.
    size: f32,
    tuning: f32,
    speed: f32,
    weight: f32,
    /// How late, from 0 to 1.
    late: f32,
    /// Where the hand is in its rocking, from 0 to 1, how far it rocks compared with
    /// the others, and how much of a turn it makes between two looks.
    turn: f32,
    wide: f32,
    rocks: f32,
    /// How fast they tremble, as a multiple of the usual pace.
    trembles: f32,
    /// What the pitch is multiplied with now, and what it changes by at a sample.
    bend: f32,
    step: f32,
    /// How much of them is heard, from 0 to 1.
    here: f32,
    /// How many notes they have started.
    notes: u32,
    /// How many samples late they hear what is told now. It may shrink at once,
    /// but grows by at most a sample in each sample, so they never hear a moment
    /// twice: a wider spread holds what they hear until it is wide enough.
    lag: f32,
}

/// What drifts slowly in one player, and how far into a lean they are.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Wander {
    lots: Rng,
    /// The drift of speed, weight, place, and pitch, each from -1 to 1: where it
    /// comes from and goes to, how far it is, from 0 to 1, and how much a look takes.
    from: [f32; 4],
    to: [f32; 4],
    at: f32,
    pace: f32,
    /// How far into the lean, from 0 to 1, how much a look takes, and how deep
    /// this note leans.
    lean: f32,
    leans: f32,
    deep: f32,
}

impl Wander {
    /// A player's drift, drawn from `seed`. `late` is how late they are, from 0 to 1.
    fn new(seed: u32, late: f32, rate: f32) -> Self {
        let mut lots = Rng::new(seed ^ WANDER_WORD);
        let from = core::array::from_fn(|_| 2.0 * lots.draw() - 1.0);
        let to = core::array::from_fn(|_| 2.0 * lots.draw() - 1.0);
        let at = lots.draw();
        let span = WANDER_SPAN * (1.0 + WANDER_APART * (2.0 * lots.draw() - 1.0));
        Self {
            lots,
            from,
            to,
            at,
            pace: LOOK as f32 / rate / span,
            lean: 1.0,
            leans: LOOK as f32 / rate / (LEAN[0] + (LEAN[1] - LEAN[0]) * late),
            deep: 0.0,
        }
    }

    /// Drifts as `other` does from now on, from where it is.
    fn become_like(&mut self, other: Self) {
        *self = Self {
            from: self.from,
            to: self.to,
            at: self.at,
            lean: self.lean,
            deep: self.deep,
            ..other
        };
    }

    /// Moves on by one look.
    #[inline]
    fn look(&mut self) {
        self.at += self.pace;
        if self.at >= 1.0 {
            self.at -= 1.0;
            self.from = self.to;
            self.to = core::array::from_fn(|_| 2.0 * self.lots.draw() - 1.0);
        }
        self.lean = (self.lean + self.leans).min(1.0);
    }

    /// The drift now, `k` of speed, weight, place, and pitch, from -1 to 1.
    #[inline]
    fn now(&self, k: usize) -> f32 {
        let t = self.at * self.at * (3.0 - 2.0 * self.at);
        self.from[k] + (self.to[k] - self.from[k]) * t
    }

    /// How much of the bow's speed and weight, from what the note starts with to 1.
    /// Exactly 1 when the note does not lean.
    #[inline]
    fn leaned(&self) -> [f32; 2] {
        let short = 1.0 - self.lean * self.lean * (3.0 - 2.0 * self.lean);
        LEAN_FROM.map(|from| 1.0 - self.deep * (1.0 - from) * short)
    }
}

/// How deep a Legato note leans that starts `gap` seconds after the last one.
#[inline]
fn deep_for(gap: f32) -> f32 {
    let t = ((gap - LEAN_GAP[0]) / (LEAN_GAP[1] - LEAN_GAP[0])).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One player.
#[derive(Debug, Clone, PartialEq)]
struct Player {
    string: Bowed,
    own: Own,
    wander: Wander,
}

/// Everything else that moves.
#[derive(Debug, Clone, Copy, PartialEq)]
struct State {
    write: usize,
    /// The most samples a player is late.
    latest: f32,
    wait: u32,
    /// How much of the section each player is, so that it stays as loud, and what
    /// it changes by at a sample.
    part: f32,
    part_step: f32,
    /// How fast players join, in each sample.
    joins: f32,
    /// What was told last.
    now: Told,
    /// Samples since the last note started, and how many seconds a sample is.
    since: u32,
    second: f32,
    /// Whether nothing was told yet.
    new: bool,
}

/// What the players differ in.
const TRAITS: usize = 8;

/// How far a lot moves a player from their even place among the others, each way,
/// so that no two pairs lie the same way about the middle.
const MOVED: f32 = 0.04;

/// The dozen people that `seed` draws, by what they differ in, each from -1 to 1.
/// Each trait is spread evenly over the players: the fractional parts of multiples
/// of an irrational number, from a start that the seed draws. Then a lot moves
/// each a little.
fn people(seed: u32) -> [[f32; TRAITS]; MOST] {
    const ROOTS: [f32; TRAITS] = [
        0.618_034,
        0.414_214,
        0.732_051,
        0.236_068,
        0.645_751,
        0.316_625,
        0.605_551,
        0.618_034,
    ];
    let mut lots = Rng::new(seed);
    let starts: [f32; TRAITS] = std::array::from_fn(|_| lots.draw());
    std::array::from_fn(|number| {
        std::array::from_fn(|what| {
            let even = 2.0 * (starts[what] + (number + 1) as f32 * ROOTS[what]).fract() - 1.0;
            (even + MOVED * (2.0 * lots.draw() - 1.0)).clamp(-1.0, 1.0)
        })
    })
}

impl Own {
    /// How `person` plays, before their first note.
    fn new(person: [f32; TRAITS], rate: f32) -> Self {
        let [sized, tuning, speed, weight, late, wide, rocks, turn] = person;
        Self {
            size: 1.0 + SIZED * sized,
            tuning,
            speed,
            weight,
            late: 0.5 + 0.5 * late,
            turn: 0.5 + 0.5 * turn,
            wide,
            rocks: (ROCKS + ROCKS_APART * rocks) * LOOK as f32 / rate,
            // The same lot as the hand's place, which nothing else hears.
            trembles: 1.0 + TREMBLES_APART * turn,
            bend: 1.0,
            step: 0.0,
            here: 0.0,
            notes: 0,
            lag: 0.0,
        }
    }

    /// Plays from now on as `other` does, who comes to the same seat in the middle
    /// of a note. The hand goes on from where it is.
    fn become_like(&mut self, other: Self) {
        *self = Self {
            turn: self.turn,
            bend: self.bend,
            step: self.step,
            here: self.here,
            notes: self.notes,
            lag: self.lag,
            ..other
        };
    }

    /// Rocks the hand on, and tunes towards where it is by the next look. `mean` is
    /// the tuning of all who play.
    #[inline]
    fn look(&mut self, difference: f32, vibrato: f32, mean: f32, drift: f32) {
        self.turn = (self.turn + self.rocks).fract();
        let rocks = vibrato * (1.0 + ROCKED * difference * self.wide) * sin_cos(TAU * self.turn).0;
        let cents = TUNED * difference * (self.tuning - mean) + rocks + drift;
        self.step = (exp2(cents / 1200.0) - self.bend) / LOOK as f32;
    }
}

impl State {
    /// A section that waits for its first note.
    fn new(rate: f32) -> Self {
        Self {
            write: 0,
            latest: LATEST * rate,
            wait: 0,
            part: 0.0,
            part_step: 0.0,
            joins: 1.0 / (JOINS * rate),
            now: Told::default(),
            // The first note comes long after any other.
            since: u32::MAX,
            second: 1.0 / rate,
            new: true,
        }
    }
}

/// A section of up to [`MOST`] players.
///
/// ```
/// use kudelma_dsp::bowed::section::{SEEDS, Section, Settings};
/// use kudelma_dsp::bowed::{Instrument, Play};
///
/// let mut cellos = Section::new(48_000.0, &[1; SEEDS]);
/// let settings = Settings::usual(Instrument::Cello);
/// let start = Play { hz: 110.0, gate: true, strike: Some(1.0), arm: 0.0 };
/// let _ = cellos.tick(&settings, start);
/// let held = Play { strike: None, ..start };
/// let loudest = (0..48_000).map(|_| cellos.tick(&settings, held).abs()).fold(0.0, f32::max);
/// assert!(loudest > 0.05);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    players: Vec<Player>,
    told: Box<[Told]>,
    state: State,
    rate: f32,
}

impl Section {
    /// A silent section of violas, at a sample rate above 0. `seeds` pick
    /// the players, as [`SEEDS`] says. Allocates, as
    /// [`Bowed::new`] does for every player.
    #[inline]
    #[must_use]
    pub fn new(rate: f32, seeds: &[u32; SEEDS]) -> Self {
        Self {
            players: people(seeds[0])
                .iter()
                .enumerate()
                .map(|(number, &person)| {
                    let own = Own::new(person, rate);
                    let mut string = Bowed::sized(rate, seeds[1 + number], own.size);
                    string.pace(own.trembles);
                    let wander = Wander::new(seeds[1 + number], own.late, rate);
                    Player { string, own, wander }
                })
                .collect(),
            // A note that leans spreads the players up to twice as far.
            told: vec![Told::default(); ((2.0 * LATEST * rate) as usize + 2).next_power_of_two()].into(),
            state: State::new(rate),
            rate,
        }
    }

    /// Back to the state of [`new`](Self::new) with `seeds`, with no allocation.
    #[inline]
    pub fn reset(&mut self, seeds: &[u32; SEEDS]) {
        for ((player, person), &hair) in self.players.iter_mut().zip(people(seeds[0])).zip(&seeds[1..]) {
            player.own = Own::new(person, self.rate);
            player.wander = Wander::new(hair, player.own.late, self.rate);
            player.string.renew(hair, player.own.size);
            player.string.pace(player.own.trembles);
        }
        self.told.fill(Told::default());
        self.state = State::new(self.rate);
    }

    /// Other people take the seats, the ones `seeds` pick, each with their own noise
    /// of the hair. What sounds goes on without a click. Before the first sample it is
    /// as a [`new`](Self::new) section with `seeds`.
    ///
    /// Every body is built anew, so this is for the start of a note and not for each sample.
    #[inline]
    pub fn reseed(&mut self, seeds: &[u32; SEEDS]) {
        if self.state.new {
            self.reset(seeds);
            return;
        }
        for ((player, person), &hair) in self.players.iter_mut().zip(people(seeds[0])).zip(&seeds[1..]) {
            player.own.become_like(Own::new(person, self.rate));
            player.wander.become_like(Wander::new(hair, player.own.late, self.rate));
            player.string.size(player.own.size);
            player.string.reseed(hair);
            player.string.pace(player.own.trembles);
        }
    }

    /// Whether nothing was played yet.
    #[inline]
    #[must_use]
    pub fn is_new(&self) -> bool {
        self.state.new
    }

    /// Takes over `other`'s state, with no allocation. False, with nothing
    /// changed, when the two were made for other sample rates.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        if self.rate != other.rate {
            return false;
        }
        for (player, from) in self.players.iter_mut().zip(&other.players) {
            // The rate is the same, so this always copies.
            let _ = player.string.copy_from(&from.string);
            player.own = from.own;
            player.wander = from.wander;
        }
        self.told.copy_from_slice(&other.told);
        self.state = other.state;
        true
    }

    /// The first player, who stands for the section on a face.
    #[inline]
    #[must_use]
    pub fn leader(&self) -> &Bowed {
        &self.players[0].string
    }

    /// The bytes that it holds on the heap.
    #[inline]
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        let strings: usize = self.players.iter().map(|player| player.string.heap_bytes()).sum();
        strings + self.players.len() * size_of::<Player>() + size_of_val(&*self.told)
    }

    /// The next sample. Every setting of a player works as it does for
    /// [`Bowed::tick`]. Each player hears a note as late as they are, and the arm
    /// at once.
    #[inline]
    pub fn tick(&mut self, settings: &Settings, play: Play) -> f32 {
        self.tick_each(settings, play, |_, _| ())
    }

    /// The next sample, as [`tick`](Self::tick) gives it. `hear` is told what each
    /// player who is heard plays, by their number from 0.
    #[inline]
    pub fn tick_each(&mut self, settings: &Settings, play: Play, hear: impl FnMut(usize, f32)) -> f32 {
        bent(self.straight(settings, play, hear))
    }

    /// The next sample before its peak is bent.
    #[inline]
    fn straight(&mut self, settings: &Settings, play: Play, mut hear: impl FnMut(usize, f32)) -> f32 {
        debug_assert!((1..=MOST).contains(&settings.players));
        let &Settings {
            each,
            players: count,
            difference,
            vibrato,
            wander,
            lean,
        } = settings;
        let state = &mut self.state;
        if let Some(pull) = play.strike {
            state.now.notes = state.now.notes.wrapping_add(1);
            state.now.pull = pull;
            // Only a Legato note leans, and only when it comes slowly.
            state.now.deep = if each.technique == Technique::Legato {
                lean * deep_for(state.since as f32 * state.second)
            } else {
                0.0
            };
            state.since = 0;
        }
        state.since = state.since.saturating_add(1);
        state.now.hz = play.hz;
        state.now.gate = play.gate;
        self.told[state.write] = state.now;
        let new = state.new;
        state.new = false;
        let look = state.wait == 0;
        let mut mean = 0.0;
        if look {
            state.wait = LOOK;
            // Whoever plays, they are in tune together.
            mean = mean_tuning(&self.players[..count]);
            // Players who differ add up as noises do, and players who hardly do
            // add up as one louder player. Hands that rock apart make them differ
            // too.
            let apart = difference + vibrato / ROCKED_APART + WANDERED_APART * wander;
            let alike = 1.0 - 0.5 * apart / (apart + ALIKE);
            // Whoever still fades counts as much as they are heard.
            let heard = if new {
                count as f32
            } else {
                self.players.iter().map(|player| player.own.here).sum()
            };
            let part = LEVEL * power(heard.max(1.0), -alike);
            if new {
                state.part = part;
            }
            state.part_step = (part - state.part) / LOOK as f32;
        }
        state.wait -= 1;
        state.part += state.part_step;
        let mask = self.told.len() - 1;
        let first = self.players[0].string.bowing();
        let mut sum = 0.0;
        for (number, player) in self.players.iter_mut().enumerate() {
            let Player {
                string,
                own,
                wander: drift,
            } = player;
            let wanted = number < count;
            if !wanted && own.here == 0.0 {
                continue;
            }
            // A note that leans spreads the players further, up to twice as far.
            let lag = state.latest * (1.0 + state.now.deep) * difference * own.late;
            own.lag = if new || own.here == 0.0 || lag <= own.lag {
                lag
            } else {
                (own.lag + 1.0).min(lag)
            };
            let late = own.lag as usize;
            let told = self.told[state.write.wrapping_sub(late) & mask];
            if own.here == 0.0 && !new {
                // Whoever joins takes their seat with a still string, and hears
                // what is told from now on. Until a new note they play as
                // the first player does.
                string.sit(first);
                own.notes = told.notes;
                own.step = 0.0;
            }
            own.here = if new {
                1.0
            } else if wanted {
                (own.here + state.joins).min(1.0)
            } else {
                (own.here - state.joins).max(0.0)
            };
            // A note is new if it is ahead of the last one they started.
            let ahead = told.notes.wrapping_sub(own.notes) as i32;
            if ahead > 0 {
                drift.deep = told.deep;
                drift.lean = 0.0;
            }
            if look {
                drift.look();
                own.look(difference, vibrato, mean, wander * WANDER[3] * drift.now(3));
            }
            own.bend += own.step;
            let mut each = each;
            each.speed *= 1.0 + BOWED * difference * own.speed;
            each.weight *= 1.0 + BOWED * difference * own.weight;
            each.speed *= 1.0 + wander * WANDER[0] * drift.now(0);
            each.weight *= 1.0 + wander * WANDER[1] * drift.now(1);
            each.place *= 1.0 + wander * WANDER[2] * drift.now(2);
            let [speed, weight] = drift.leaned();
            each.speed *= speed;
            each.weight *= weight;
            let strike = (ahead > 0).then_some(told.pull);
            own.notes = own.notes.wrapping_add(ahead.max(0) as u32);
            let play = Play {
                hz: told.hz * own.bend,
                gate: told.gate,
                strike,
                arm: play.arm,
            };
            let sound = own.here * string.tick(&each, play);
            hear(number, sound);
            sum += sound;
        }
        state.write = (state.write + 1) & mask;
        state.part * sum
    }

    /// How far player `number`, from 0, is tuned from the note when `players` play
    /// and differ by `difference`, in cents.
    #[inline]
    #[must_use]
    pub fn tuned(&self, number: usize, players: usize, difference: f32) -> f32 {
        let mean = mean_tuning(&self.players[..players]);
        TUNED * difference * (self.players[number].own.tuning - mean)
    }
}

/// The mean tuning of `players`, who are one or more.
fn mean_tuning(players: &[Player]) -> f32 {
    players.iter().map(|player| player.own.tuning).sum::<f32>() / players.len() as f32
}

#[cfg(test)]
mod tests;
