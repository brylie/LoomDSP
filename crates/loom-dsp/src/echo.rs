//! The parts of an echo's loop: the soft limit on every write, the heads that
//! move to a new time by a crossfade or a glide, and a tape's slow wobble.
//!
//! Spec: `docs/design/delay-effect.md`, rules 9 to 11, 15, and 20.
//! Explainer: `docs/learn/echoes-and-reverberation.md`.
//!
//! Sources:
//!
//! - J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus",
//!   J. Audio Eng. Soc. 45(10), 1997, section 6.2.12: a splice crossfaded with
//!   a raised cosine has no click.
//! - J. Chowdhury, "Real-Time Physical Modelling for Analog Tape Machines",
//!   DAFx-19, 2019, section 4.4: wow and flutter as a delay line moved in time.
//!
//! ```
//! use loom_dsp::echo::soft_limit;
//!
//! // Exact up to the knee, and never past 2 above it.
//! assert_eq!(soft_limit(0.75), 0.75);
//! assert!(soft_limit(40.0) <= 2.0);
//! ```

use crate::random::Rng;
use core::f64::consts::{PI, TAU};

/// Where the soft limit starts to bend: 1, 0 dBFS.
pub const KNEE: f32 = 1.0;

/// The size the soft limit never passes: 2.
pub const CEILING: f32 = 2.0;

/// Exactly linear up to [`KNEE`], then bends smoothly toward [`CEILING`] and
/// never passes it: `sign(x) × (1 + tanh(|x| - 1))`. Its slope is 1 at the
/// knee, so the bend has no corner. A sample that is not finite comes out as
/// 0, so it cannot circulate (delay-effect.md, rules 15 and 16).
#[inline]
pub fn soft_limit(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let size = x.abs();
    if size <= KNEE {
        // A branch, not the formula: the formula is not exact below the knee.
        x
    } else {
        let bent = KNEE + (CEILING - KNEE) * ((size - KNEE) / (CEILING - KNEE)).tanh();
        bent.min(CEILING).copysign(x)
    }
}

/// The length of a crossfade between two heads: 30 ms.
pub const FADE_SECONDS: f64 = 0.030;

/// A glide is within this many samples of its target when it snaps there.
const SNAP: f64 = 0.001;

/// The most a glide moves the delay in one sample: half a sample. So the
/// read never stops or runs backward, and the pitch stays between 0.5 and
/// 1.5 times (delay-effect.md, rule 10).
pub const MOST_GLIDE: f64 = 0.5;

/// How a head moves to a new time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move {
    /// A second head starts at the new time, and the two crossfade with a
    /// raised cosine over [`FADE_SECONDS`].
    Fade,
    /// The head's delay follows the new time through a one-pole smoother,
    /// with this time constant in seconds, moving at most [`MOST_GLIDE`]
    /// samples per sample. The pitch bends while it moves.
    Glide(f64),
}

/// Where to read now: the old head, the new head, and the new head's level.
/// Read `old × (1 - level) + new × level`. With no fade running, `level` is 0
/// and `new` equals `old`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadsNow {
    /// The delay of the head that is fading out, or of the one head, in samples.
    pub old: f64,
    /// The delay of the head that is fading in, in samples.
    pub new: f64,
    /// The new head's level, from 0 to 1.
    pub level: f32,
}

/// One or two read heads that follow a target time (delay-effect.md, rules 9
/// to 11). The target is a whole number of samples. In [`Move::Fade`], a head
/// at rest sits on a whole sample, so it reads the buffer exactly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heads {
    /// The head's delay, in samples.
    old: f64,
    /// The delay of the head fading in, while a fade runs.
    new: f64,
    /// Frames into the running fade, or `None`.
    fading: Option<u32>,
    /// Frames in a fade.
    length: u32,
    sample_rate: f64,
}

impl Heads {
    /// One head at `delay` samples, at rest.
    #[inline]
    pub fn new(delay: f64, sample_rate: f32) -> Self {
        let sample_rate = f64::from(sample_rate);
        Self {
            old: delay,
            new: delay,
            fading: None,
            length: ((FADE_SECONDS * sample_rate).round() as u32).max(1),
            sample_rate,
        }
    }

    /// Puts the head at `delay` at once, with no fade.
    #[inline]
    pub fn settle(&mut self, delay: f64) {
        self.old = delay;
        self.new = delay;
        self.fading = None;
    }

    /// True while a fade runs.
    #[inline]
    pub fn is_fading(&self) -> bool {
        self.fading.is_some()
    }

    /// The delay the heads move toward or rest at, in samples: the new head's
    /// while a fade runs.
    #[inline]
    pub fn delay(&self) -> f64 {
        if self.fading.is_some() { self.new } else { self.old }
    }

    /// Frames in one fade.
    #[inline]
    pub fn fade_length(&self) -> u32 {
        self.length
    }

    /// Steps one frame toward `target` samples and says where to read.
    ///
    /// - A running fade goes on to its end whatever `how` is, and a new target
    ///   waits until then.
    /// - In [`Move::Fade`], a fade starts when the head is not exactly on the
    ///   target: 1 sample or more away, or between samples after a glide.
    /// - In [`Move::Glide`], the head moves a one-pole step toward the target,
    ///   at most [`MOST_GLIDE`] samples, and snaps to it within 0.001 samples.
    #[inline]
    pub fn tick(&mut self, target: f64, how: Move) -> HeadsNow {
        if self.fading.is_none() {
            match how {
                Move::Fade => {
                    if self.old != target {
                        self.new = target;
                        self.fading = Some(0);
                    }
                }
                Move::Glide(seconds) => {
                    let share = 1.0 - (-1.0 / (seconds * self.sample_rate)).exp();
                    self.old += ((target - self.old) * share).clamp(-MOST_GLIDE, MOST_GLIDE);
                    if (target - self.old).abs() < SNAP {
                        self.old = target;
                    }
                    self.new = self.old;
                }
            }
        }
        let Some(frame) = self.fading else {
            return HeadsNow {
                old: self.old,
                new: self.old,
                level: 0.0,
            };
        };
        // The new head's level, 1 minus the old head's (1 + cos(π n / N)) / 2.
        let level = (0.5 - 0.5 * (PI * f64::from(frame) / f64::from(self.length)).cos()) as f32;
        let now = HeadsNow {
            old: self.old,
            new: self.new,
            level,
        };
        if frame >= self.length {
            self.old = self.new;
            self.fading = None;
        } else {
            self.fading = Some(frame + 1);
        }
        now
    }
}

/// The wow's sine: 0.4 Hz.
const WOW_HZ: f64 = 0.4;
/// The wow's sine and its random part each reach this far: 1.5 ms.
const WOW_SECONDS: f64 = 0.0015;
/// The flutter: 6 Hz.
const FLUTTER_HZ: f64 = 6.0;
/// The flutter's reach: 0.05 ms.
const FLUTTER_SECONDS: f64 = 0.000_05;

/// The most a [`Wobble`] offset can be, in seconds: 3.05 ms.
pub const WOBBLE_MOST: f64 = 2.0 * WOW_SECONDS + FLUTTER_SECONDS;

/// A tape's slow pitch wobble, as an offset of the read head in seconds
/// (delay-effect.md, rule 20). Wow is a 0.4 Hz sine plus a seeded random value
/// drawn once a second and joined to the next by a raised cosine. Flutter is a
/// 6 Hz sine. The offset is a bounded value, never a drifting speed, so it
/// never wanders off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wobble {
    /// The wow sine's phase, in cycles from 0 to 1.
    wow: f64,
    /// The flutter's phase, in cycles from 0 to 1.
    flutter: f64,
    /// How far through the second between two random values, from 0 to 1.
    along: f64,
    /// The random value the second started at, from -1 to 1.
    from: f64,
    /// The random value the second ends at, from -1 to 1.
    to: f64,
    rng: Rng,
    /// The seed and the starting phase, kept for a reset.
    seed: u32,
    start: f64,
    step: f64,
}

impl Wobble {
    /// A wobble from `seed`, its sines starting at `start` cycles (0.25 starts
    /// them a quarter period later), at `sample_rate`.
    #[inline]
    pub fn new(seed: u32, start: f64, sample_rate: f32) -> Self {
        let mut wobble = Self {
            wow: 0.0,
            flutter: 0.0,
            along: 0.0,
            from: 0.0,
            to: 0.0,
            rng: Rng::new(seed),
            seed,
            start,
            step: 1.0 / f64::from(sample_rate),
        };
        wobble.reset();
        wobble
    }

    /// Starts again from the seed.
    #[inline]
    pub fn reset(&mut self) {
        self.rng = Rng::new(self.seed);
        // A later start is a phase behind.
        self.wow = (1.0 - self.start).rem_euclid(1.0);
        self.flutter = self.wow;
        self.along = 0.0;
        self.from = self.draw();
        self.to = self.draw();
    }

    /// A random value from -1 to 1.
    #[inline]
    fn draw(&mut self) -> f64 {
        f64::from(self.rng.draw()) * 2.0 - 1.0
    }

    /// The offset now, in seconds, then one frame on. It is at most
    /// [`WOBBLE_MOST`] in size.
    #[inline]
    pub fn tick(&mut self) -> f64 {
        let joined = self.from + (self.to - self.from) * (1.0 - (PI * self.along).cos()) / 2.0;
        let offset =
            WOW_SECONDS * (TAU * self.wow).sin() + WOW_SECONDS * joined + FLUTTER_SECONDS * (TAU * self.flutter).sin();
        self.wow = wrap(self.wow + WOW_HZ * self.step);
        self.flutter = wrap(self.flutter + FLUTTER_HZ * self.step);
        self.along += self.step;
        if self.along >= 1.0 {
            self.along -= 1.0;
            self.from = self.to;
            self.to = self.draw();
        }
        offset
    }
}

/// A phase in cycles, wrapped to 0 up to 1.
#[inline]
fn wrap(cycles: f64) -> f64 {
    if cycles >= 1.0 { cycles - 1.0 } else { cycles }
}

/// The prime number nearest `n`, the lower one on a tie, and at least 2. For
/// delay lengths that share no factor, so their echoes do not pile up on the
/// same frames.
#[inline]
pub fn nearest_prime(n: usize) -> usize {
    if n <= 2 {
        return 2;
    }
    let mut distance = 0;
    loop {
        if is_prime(n - distance) {
            return n - distance;
        }
        if is_prime(n + distance) {
            return n + distance;
        }
        distance += 1;
    }
}

/// True for a prime number.
#[inline]
fn is_prime(n: usize) -> bool {
    if n < 2 {
        return false;
    }
    let mut d = 2;
    while d * d <= n {
        if n.is_multiple_of(d) {
            return false;
        }
        d += 1;
    }
    true
}

#[cfg(test)]
mod tests;
