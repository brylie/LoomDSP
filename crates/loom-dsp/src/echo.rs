//! The parts of an echo's loop: the soft limit on every write, the heads that
//! move to a new time by a crossfade or a glide, a tape's slow wobble, and
//! the two heads that read backward.
//!
//! Spec: `docs/design/delay-effect.md`, rules 9 to 11, 15, 20 to 22, and 26.
//! Explainer: `docs/learn/echoes-and-reverberation.md`.
//!
//! Sources:
//!
//! - J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus",
//!   J. Audio Eng. Soc. 45(10), 1997, section 6.2.12: a splice crossfaded with
//!   a raised cosine has no click; section 4.4.3: a head whose delay grows by
//!   2 a sample reads backward at the speed of the write.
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
    bend(x, KNEE, CEILING)
}

/// The soft limit's shape for any `knee` and `ceiling` above it: exactly
/// linear up to `knee`, then `knee + (ceiling - knee) × tanh((|x| - knee) /
/// (ceiling - knee))`, with the sign of x. Its slope is 1 at the knee, so it
/// has no corner, and it never passes `ceiling`. A sample that is not finite
/// comes out as 0 (delay-effect.md, rules 15 and 21).
#[inline]
pub fn bend(x: f32, knee: f32, ceiling: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let size = x.abs();
    if size <= knee {
        // A branch, not the formula: the formula is not exact below the knee.
        x
    } else {
        let bent = knee + (ceiling - knee) * ((size - knee) / (ceiling - knee)).tanh();
        bent.min(ceiling).copysign(x)
    }
}

/// The roughness's input passes [`bend`] with this ceiling, inside the range
/// where its polynomial rises.
const ROUGH_CEILING: f32 = 1.5;
/// Each of the second and third harmonics of the roughness on a full-scale
/// sine, as a share of the fundamental: 4% / √2, so the two give 4%.
const ROUGH_HARMONIC: f32 = 0.028_284_272;
/// The fundamental of `u + a u² + b u³` on a full-scale sine is `1 + 3b/4`.
/// With `b = -4 h f` it is `f = 1 / (1 + 3h)`.
const ROUGH_FUNDAMENTAL: f32 = 1.0 / (1.0 + 3.0 * ROUGH_HARMONIC);
/// The second-order term: its harmonic is `a / 2` of a full-scale sine.
const ROUGH_A: f32 = 2.0 * ROUGH_HARMONIC * ROUGH_FUNDAMENTAL;
/// The third-order term: its harmonic is `-b / 4` of a full-scale sine.
const ROUGH_B: f32 = -4.0 * ROUGH_HARMONIC * ROUGH_FUNDAMENTAL;

/// The mild distortion of a long clocked chain of storage cells:
/// `p(u) = u + a u² + b u³` with `u = bend(x, 1, 1.5)`, so a full-scale sine
/// gets 2.83% of each of the second and third harmonics, 4% in all. Raffel
/// and Smith measure about 1% for every 1,024 stages, so 4% for 4,096 (C.
/// Raffel and J. Smith, "Practical Modeling of Bucket-Brigade Device
/// Circuits", DAFx-10, 2010, section 4.4; delay-effect.md, rule 21).
///
/// `bend` is exact below 1 in size, so the 4% holds at full scale, and it
/// keeps any input, however large, within 1.5, inside the range where p
/// rises, about -1.63 to 1.96. So a louder input never comes out quieter.
/// The even term makes a little DC, which a high-pass after it takes out.
#[inline]
pub fn roughness(x: f32) -> f32 {
    let u = bend(x, 1.0, ROUGH_CEILING);
    u + ROUGH_A * u * u + ROUGH_B * u * u * u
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

/// The most taps a set of heads holds (delay-effect.md, rule 26).
pub const MOST_TAPS: usize = 4;

/// Where one set of taps reads. Tap k (from 1) of N is at `k × T / N` for
/// the time T, and every tap reads `shift` samples sooner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taps {
    /// Each tap's delay, in samples: where it reads, the shift taken off.
    /// Only the first `count` are used; the rest are 0.
    delays: [f64; MOST_TAPS],
    /// How many taps there are, from 1 to [`MOST_TAPS`]. Only this module
    /// builds a set, so it is never 0.
    count: usize,
    /// How much sooner every tap reads than its time, in samples.
    shift: f64,
}

impl Taps {
    /// The taps of `target` on whole samples: tap k at `round(k × T / N)`,
    /// less the shift. The last tap is at T itself, so with one tap the
    /// delay is `T - shift` exactly.
    #[inline]
    fn whole(target: Target) -> Self {
        let mut delays = [0.0; MOST_TAPS];
        let count = target.count();
        for (k, delay) in delays.iter_mut().enumerate().take(count) {
            let time = if k + 1 == count {
                target.time
            } else {
                (target.time * (k + 1) as f64 / count as f64).round()
            };
            *delay = time - target.shift;
        }
        Self {
            delays,
            count,
            shift: target.shift,
        }
    }

    /// Where tap k of `target` glides to: `k × T / N` exactly, less the
    /// shift, so the taps converge to their ratios while they move.
    #[inline]
    fn glide_to(target: Target, k: usize) -> f64 {
        let count = target.count();
        let time = if k + 1 == count {
            target.time
        } else {
            target.time * (k + 1) as f64 / count as f64
        };
        time - target.shift
    }

    /// The last tap's delay: the one at the time, which feeds back.
    #[inline]
    pub fn last(&self) -> f64 {
        self.delays[self.count - 1]
    }

    /// The taps in use.
    #[inline]
    pub fn used(&self) -> &[f64] {
        &self.delays[..self.count]
    }

    /// How many taps there are, from 1 to [`MOST_TAPS`].
    #[inline]
    pub fn count(&self) -> usize {
        self.count
    }

    /// How much sooner every tap reads than its time, in samples.
    #[inline]
    pub fn shift(&self) -> f64 {
        self.shift
    }
}

/// What a set of heads moves to: the time, in whole samples, the number of
/// taps, and how much sooner every tap reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// The last tap's time, a whole number of samples.
    pub time: f64,
    /// The number of taps, held between 1 and [`MOST_TAPS`].
    pub taps: usize,
    /// How much sooner every tap reads, in samples.
    pub shift: f64,
}

impl Target {
    /// One tap at `delay`, read as it is.
    #[inline]
    pub fn one(delay: f64) -> Self {
        Self {
            time: delay,
            taps: 1,
            shift: 0.0,
        }
    }

    /// The number of taps, held between 1 and [`MOST_TAPS`].
    #[inline]
    fn count(&self) -> usize {
        self.taps.clamp(1, MOST_TAPS)
    }
}

/// Where to read now: the old set of taps, the new set, and the new set's
/// level. Read `old × (1 - level) + new × level`. With no fade running,
/// `level` is 0 and `new` equals `old`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadsNow {
    /// The taps that are fading out, or the one set.
    pub old: Taps,
    /// The taps that are fading in.
    pub new: Taps,
    /// The new set's level, from 0 to 1.
    pub level: f32,
}

/// One or two sets of read heads, each with up to [`MOST_TAPS`] taps, that
/// follow a target (delay-effect.md, rules 9 to 11 and 26). The target time
/// is a whole number of samples. In [`Move::Fade`], taps at rest sit on
/// whole samples, so they read the buffer exactly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heads {
    /// The taps that play, or fade out while a fade runs.
    old: Taps,
    /// The taps fading in, while a fade runs.
    new: Taps,
    /// Frames into the running fade, or `None`.
    fading: Option<u32>,
    /// Frames in a fade.
    length: u32,
    sample_rate: f64,
}

impl Heads {
    /// One tap at `delay` samples, at rest.
    #[inline]
    pub fn new(delay: f64, sample_rate: f32) -> Self {
        let sample_rate = f64::from(sample_rate);
        let taps = Taps::whole(Target::one(delay));
        Self {
            old: taps,
            new: taps,
            fading: None,
            length: ((FADE_SECONDS * sample_rate).round() as u32).max(1),
            sample_rate,
        }
    }

    /// Puts the taps on `target` at once, with no fade.
    #[inline]
    pub fn settle(&mut self, target: Target) {
        self.old = Taps::whole(target);
        self.new = self.old;
        self.fading = None;
    }

    /// Moves every tap of each set later by `by` of that set, in samples,
    /// at once, and lets a running fade go on. So a read moved by a wobble,
    /// each set by its own offset, stays where it is when the wobble stops,
    /// and a fade under way does not step. With no fade running the two sets
    /// are one, and move alike.
    #[inline]
    pub fn move_by(&mut self, by: impl Fn(&Taps) -> f64) {
        for taps in [&mut self.old, &mut self.new] {
            let by = by(taps);
            for delay in &mut taps.delays[..taps.count] {
                *delay += by;
            }
        }
    }

    /// True while a fade runs.
    #[inline]
    pub fn is_fading(&self) -> bool {
        self.fading.is_some()
    }

    /// The last tap's delay, which the heads move toward or rest at, in
    /// samples: the new set's while a fade runs.
    #[inline]
    pub fn delay(&self) -> f64 {
        self.moving_to().last()
    }

    /// The taps the heads move toward or rest at: the new set while a fade
    /// runs.
    #[inline]
    pub fn moving_to(&self) -> Taps {
        if self.fading.is_some() { self.new } else { self.old }
    }

    /// Frames in one fade.
    #[inline]
    pub fn fade_length(&self) -> u32 {
        self.length
    }

    /// Starts a fade to `target`'s taps on whole samples.
    #[inline]
    fn fade_to(&mut self, target: Target) {
        self.new = Taps::whole(target);
        self.fading = Some(0);
    }

    /// Steps one frame toward `target` and says where to read.
    ///
    /// - A running fade goes on to its end whatever `how` is, and a new target
    ///   waits until then.
    /// - A new number of taps, or a new shift, always starts a fade: it moves
    ///   where the heads read (rules 26 and 28).
    /// - In [`Move::Fade`], a fade starts when any tap is not exactly on its
    ///   whole sample: 1 sample or more away, or between samples after a
    ///   glide.
    /// - In [`Move::Glide`], every tap moves a one-pole step toward `k × T / N`,
    ///   all scaled alike so that none moves more than [`MOST_GLIDE`]
    ///   samples, so they converge to their ratios and keep them. Taps that
    ///   start on rounded samples, off their ratios by up to half a sample,
    ///   reach them as they go, with no jump. They snap together when every
    ///   tap is within 0.001 samples. An inner tap then left between samples
    ///   fades to its whole sample.
    #[inline]
    pub fn tick(&mut self, target: Target, how: Move) -> HeadsNow {
        if self.fading.is_none() {
            let count = target.count();
            if count != self.old.count || target.shift != self.old.shift {
                self.fade_to(target);
            } else {
                match how {
                    Move::Fade => {
                        if self.old != Taps::whole(target) {
                            self.fade_to(target);
                        }
                    }
                    Move::Glide(seconds) => self.glide(target, seconds),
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
        // The new set's level, 1 minus the old set's (1 + cos(π n / N)) / 2.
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

    /// One glide step toward `target`, with the same number of taps and the
    /// same shift as the heads have.
    #[inline]
    fn glide(&mut self, target: Target, seconds: f64) {
        let count = self.old.count;
        let whole = Taps::whole(target);
        if self.old == whole {
            // At rest on whole samples.
            return;
        }
        let share = 1.0 - (-1.0 / (seconds * self.sample_rate)).exp();
        let mut steps = [0.0; MOST_TAPS];
        let mut at_rest = true;
        for (k, step) in steps.iter_mut().enumerate().take(count) {
            let to = Taps::glide_to(target, k);
            *step = (to - self.old.delays[k]) * share;
            at_rest &= self.old.delays[k] == to;
        }
        if at_rest {
            // Where the glide ends, inner taps can sit between samples: they
            // fade to their whole samples.
            self.fade_to(target);
            return;
        }
        // One scale for every tap, so each tap's distance from its ratio
        // shrinks by the same share on every frame and never grows; the largest
        // step is clamped, so it is exactly the most.
        let largest = steps[..count].iter().fold(0.0f64, |most, step| most.max(step.abs()));
        let scale = if largest > MOST_GLIDE {
            MOST_GLIDE / largest
        } else {
            1.0
        };
        let mut near = true;
        for (k, &step) in steps.iter().enumerate().take(count) {
            let moved = if step.abs() == largest {
                step.clamp(-MOST_GLIDE, MOST_GLIDE)
            } else {
                step * scale
            };
            self.old.delays[k] += moved;
            near &= (Taps::glide_to(target, k) - self.old.delays[k]).abs() < SNAP;
        }
        if near {
            for (k, delay) in self.old.delays.iter_mut().enumerate().take(count) {
                *delay = Taps::glide_to(target, k);
            }
        }
        self.new = self.old;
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
        let (wow, flutter) = self.tick_parts();
        wow + flutter
    }

    /// The wow and the flutter now, in seconds, apart, then one frame on.
    /// The wow is at most 3 ms in size and the flutter 0.05 ms. A clocked
    /// chain's slow drift is the wow alone (delay-effect.md, rule 21).
    #[inline]
    pub fn tick_parts(&mut self) -> (f64, f64) {
        let joined = self.from + (self.to - self.from) * (1.0 - (PI * self.along).cos()) / 2.0;
        let wow = WOW_SECONDS * (TAU * self.wow).sin() + WOW_SECONDS * joined;
        let flutter = FLUTTER_SECONDS * (TAU * self.flutter).sin();
        self.wow = wrap(self.wow + WOW_HZ * self.step);
        self.flutter = wrap(self.flutter + FLUTTER_HZ * self.step);
        self.along += self.step;
        if self.along >= 1.0 {
            self.along -= 1.0;
            self.from = self.to;
            self.to = self.draw();
        }
        (wow, flutter)
    }
}

/// The delay a reversed head starts at: 2 samples, the nearest a 4-point
/// read may come to the write (delay-effect.md, rule 8).
pub const REVERSE_START: f64 = 2.0;

/// Where Reverse's two heads read on one frame, in samples, and their levels,
/// which sum to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverserNow {
    /// Each head's delay, a whole number of samples.
    pub delays: [f64; 2],
    /// Each head's level.
    pub levels: [f32; 2],
}

/// Reverse's two heads and the window clock they share (delay-effect.md,
/// rule 22).
///
/// - The clock runs in halves of H samples, `H = round(W / 2)`, at least 1,
///   for the window W. It reads W only at a half's start, so a new window
///   takes effect at the next half and every restart falls on a frame.
/// - Within a half, the phase `u = n / H` runs from 0 toward 1. The rising
///   head's level is `sin²(π u / 2)`, and the falling head's is 1 minus it,
///   so the levels sum to 1 with one sine a frame.
/// - A head restarts at the start of its rising half, where its level is 0.
///   Its delay starts at 2 samples and grows by 2 a frame, so it reads
///   backward through the buffer at the speed of the write (Dattorro 1997,
///   Part 2, section 4.4.3, a pitch ratio of -1), on whole samples, exactly.
/// - Over its two halves a head's level is a Hann window, the raised-cosine
///   splice of Dattorro 1997, Part 2, section 6.2.12, so no restart clicks.
/// - A head born in a half of `H_1` and falling in one of `H_2` ends below
///   `2 + 2(H_1 + H_2)`, so a window of at most 4 s reads within 8 s.
///
/// [`start`](Self::start) puts the falling head at `2 + 2H`, as if it had
/// already lived one half, so the first frame is a full-level read.
///
/// ```
/// use loom_dsp::echo::Reverser;
///
/// let mut reverser = Reverser::new(8.0);
/// let first = reverser.tick(8.0);
/// assert_eq!(first.delays, [2.0, 10.0]);
/// assert_eq!(first.levels, [0.0, 1.0]);
/// let next = reverser.tick(8.0);
/// assert_eq!(next.delays, [4.0, 12.0]);
/// assert_eq!(next.levels[0] + next.levels[1], 1.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reverser {
    /// The half now, in whole samples, at least 1.
    half: u32,
    /// Frames into this half, from 0 to `half - 1`.
    n: u32,
    /// Each head's delay, in samples.
    delays: [f64; 2],
    /// The head whose level rises in this half.
    rising: usize,
}

impl Reverser {
    /// A Reverser started for the window `window`, in samples.
    #[inline]
    pub fn new(window: f64) -> Self {
        let mut reverser = Self {
            half: 1,
            n: 0,
            delays: [REVERSE_START; 2],
            rising: 0,
        };
        reverser.start(window);
        reverser
    }

    /// The half for a window of `window` samples: `round(W / 2)`, at least 1.
    /// A window that is not a number gives 1.
    #[inline]
    fn half_of(window: f64) -> u32 {
        let half = (window / 2.0).round();
        if half >= 1.0 {
            half.min(f64::from(u32::MAX)) as u32
        } else {
            1
        }
    }

    /// Starts again for the window `window`, in samples: head 0 rises from
    /// 2 samples at level 0, and head 1 falls from `2 + 2H` at level 1.
    #[inline]
    pub fn start(&mut self, window: f64) {
        self.half = Self::half_of(window);
        self.n = 0;
        self.rising = 0;
        self.delays = [REVERSE_START, REVERSE_START + 2.0 * f64::from(self.half)];
    }

    /// The half now, in samples.
    #[inline]
    pub fn half(&self) -> u32 {
        self.half
    }

    /// The heads and levels for this frame, then one frame on. At the end
    /// of a half the heads swap roles, the falling one restarts at 2
    /// samples, and the clock reads `window` for the next half.
    #[inline]
    pub fn tick(&mut self, window: f64) -> ReverserNow {
        let u = f64::from(self.n) / f64::from(self.half);
        let sine = (0.5 * PI * u).sin() as f32;
        let rising = sine * sine;
        let mut levels = [0.0; 2];
        levels[self.rising] = rising;
        levels[1 - self.rising] = 1.0 - rising;
        let now = ReverserNow {
            delays: self.delays,
            levels,
        };
        self.delays = self.delays.map(|delay| delay + 2.0);
        self.n += 1;
        if self.n >= self.half {
            self.n = 0;
            self.rising = 1 - self.rising;
            self.delays[self.rising] = REVERSE_START;
            self.half = Self::half_of(window);
        }
        now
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
