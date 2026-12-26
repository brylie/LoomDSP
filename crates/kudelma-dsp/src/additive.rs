//! A tone built from many sine partials (sound-sources.md, Additive
//! oscillator).
//!
//! Any periodic tone is a sum of sines at whole multiples of its
//! fundamental (J. O. Smith, *Spectral Audio Signal Processing*, 2011, sums
//! of sinusoids). Partial `k` here plays `−sin(2π (k φ + δₖ))`, where `φ` is
//! the fundamental's phase in cycles and `δₖ` is the partial's own offset.
//! The minus makes the drawing `1/k` a saw that rises, as the Saw does.
//!
//! - With no stretch and no drift, every `δₖ` stays 0, and the tone is a plain
//!   function of `φ`: a phase cable reads it as a table, and phase modulation
//!   moves each partial by `k` times as much, as it moves a harmonic.
//! - Stretch moves partial `k` to `k √(1 + B k²)` times the fundamental, the
//!   inharmonicity of a stiff string (N. H. Fletcher and T. D. Rossing, *The
//!   Physics of Musical Instruments*, 2nd ed., 1998, the stiff string).
//! - Drift moves each partial's frequency a little and slowly, each along its
//!   own seeded gradient noise ([`crate::gradient_noise`]), so the tone lives.
//!
//! Both act only through `δₖ`, which gathers each frame the partial's extra
//! cycles, `(rₖ − k)` times the fundamental's step. So the wave read at any
//! one frame is still a function of `φ` alone, which [`Partials`] gives as a
//! [`Wave`], and hard sync can restart it.
//!
//! The level of partial `k` is the one the player draws, times `k^slope`,
//! with odd or even partials turned down by the balance. A full one plays at
//! the Saw's level, and all are turned down together when their power would
//! pass an ideal saw's ([`gains`]). A partial whose frequency nears the top
//! of the band fades out, so a rising pitch never folds it back down as an
//! alias.
//!
//! The levels and the ratios are worked out every [`LEVELS_EVERY`] frames,
//! and each moves on a straight line to the next.

use crate::exact::{exp2_unrounded, log2};
use crate::gradient_noise::{gradient_noise, slope};
use crate::hard_sync::Wave;
use core::f64::consts::{FRAC_2_PI, TAU};

/// The most partials a [`Bank`] plays.
pub const MOST_PARTIALS: usize = 64;

/// The inharmonicity `B` at full stretch. At `B = 0.01` the 10th partial is
/// `√2` times as high as a harmonic, a bell-like spread. A piano's strings
/// lie near `B = 0.0001` to `0.001` (Fletcher and Rossing).
pub const MOST_STRETCH: f64 = 0.01;

/// The most drift moves a partial, as a share of its frequency: 1%, about
/// 17 cents up or down.
pub const MOST_DRIFT: f64 = 0.01;

/// Where a partial starts to fade, as a share of the sample rate.
pub const FADE_FROM: f64 = 0.40;

/// Where a partial is silent, as a share of the sample rate: the filters' own
/// limit (filters.md, rule 2), as the modal resonator uses.
pub const HIGHEST_SHARE: f64 = 0.45;

/// How many frames apart drift is worked out again. Drift is far slower than
/// this, so its steps are below hearing, and it costs a 32nd as much.
pub const DRIFT_EVERY: u32 = 32;

/// The lowest rate the drift works at, in hertz. Below it one drift step
/// would cross so many lattice points that the count overflows.
pub const LOWEST_DRIFT_RATE: f64 = 1.0;

/// How fast drift wanders: lattice points of its noise per second.
pub const DRIFT_HZ: f64 = 0.3;

/// How many frames apart the levels are worked out again: 0.7 ms at 48 kHz,
/// so a moving slope follows an envelope, at a 32nd of the cost.
pub const LEVELS_EVERY: u32 = 32;

/// The gain of a partial drawn full: a saw's first partial, `2/π`, so the
/// drawing `1/k` is a saw at its own level.
pub const FULL: f64 = FRAC_2_PI;

/// The most the root of the summed squares of the levels is, before
/// [`FULL`]: `π/√6`, the root of `1 + 1/4 + 1/9 + …`, an ideal saw's.
pub const CEILING: f64 = 1.282_549_830_161_864;

/// How long a drawn level takes to its new place, in seconds.
pub const DRAWN_GLIDE: f64 = 0.005;

/// How long the partials take back into line once stretch and drift are
/// both 0, in seconds.
pub const IN_LINE_GLIDE: f64 = 2.0;

/// The drawing of a saw: `1/k` for partial `k`.
pub const SAW_DRAWING: [f64; MOST_PARTIALS] = {
    let mut levels = [0.0; MOST_PARTIALS];
    let mut k = 0;
    while k < MOST_PARTIALS {
        levels[k] = 1.0 / (k + 1) as f64;
        k += 1;
    }
    levels
};

/// What the tone is made of, beside its drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How many partials play, from 1 to [`MOST_PARTIALS`].
    pub partials: usize,
    /// The tilt of the drawing: partial `k` times `k^slope`. Above 0 is
    /// brighter, below it darker. From −2 to 2.
    pub slope: f64,
    /// −1 plays the odd partials only, 0 all of them, and 1 the even ones
    /// only, which leaves the fundamental out.
    pub balance: f64,
    /// From 0 (harmonic) to 1 (`B` = [`MOST_STRETCH`]).
    pub stretch: f64,
    /// From 0 (still) to 1 ([`MOST_DRIFT`]).
    pub drift: f64,
}

impl Settings {
    /// Every partial, with the drawing as it is, harmonic and still.
    pub const DEFAULT: Self = Self {
        partials: MOST_PARTIALS,
        slope: 0.0,
        balance: 0.0,
        stretch: 0.0,
        drift: 0.0,
    };

    /// True when every field is in its range.
    #[inline]
    #[must_use]
    pub fn is_valid(&self) -> bool {
        (1..=MOST_PARTIALS).contains(&self.partials)
            && (-2.0..=2.0).contains(&self.slope)
            && (-1.0..=1.0).contains(&self.balance)
            && (0.0..=1.0).contains(&self.stretch)
            && (0.0..=1.0).contains(&self.drift)
    }
}

impl Default for Settings {
    #[inline]
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Partial `k`'s frequency over the fundamental's, from 1: `k √(1 + B k²)`
/// with `B` = `stretch²` × [`MOST_STRETCH`], so the knob is fine near 0.
#[inline]
#[must_use]
pub fn ratio(k: usize, stretch: f64) -> f64 {
    debug_assert!(k >= 1 && (0.0..=1.0).contains(&stretch));
    let n = k as f64;
    n * (1.0 + MOST_STRETCH * stretch * stretch * n * n).sqrt()
}

/// What slope and balance make of partial `k`'s drawn level, from 1:
/// `k^slope`, times `1 − balance` (at most 1) for an odd partial or
/// `1 + balance` (at most 1) for an even one. The power comes from [`crate::exact`],
/// so it has the same bits on every machine.
#[inline]
#[must_use]
pub fn tilt(k: usize, slope: f64, balance: f64) -> f64 {
    debug_assert!(k >= 1 && (-2.0..=2.0).contains(&slope) && (-1.0..=1.0).contains(&balance));
    let side = if k % 2 == 1 { 1.0 - balance } else { 1.0 + balance };
    // Partial 1, and every partial with no slope, stays exactly as drawn.
    let octaves = slope * log2(k as f64);
    let power = if octaves == 0.0 { 1.0 } else { exp2_unrounded(octaves) };
    power * side.min(1.0)
}

/// Each partial's gain, from the levels `drawn` and the slope, balance, and
/// partial count of `settings`: its drawn level, tilted, times [`FULL`].
///
/// When the root of the summed squares of the tilted levels is above
/// [`CEILING`], all are turned down together to it, so the tone's power never
/// passes an ideal saw's. The sound and its picture both read this.
#[must_use]
#[inline]
pub fn gains(drawn: &[f64; MOST_PARTIALS], settings: &Settings) -> [f64; MOST_PARTIALS] {
    debug_assert!(settings.is_valid());
    let mut gains = [0.0; MOST_PARTIALS];
    let mut power = 0.0;
    for (k, (gain, drawn)) in gains.iter_mut().zip(drawn).enumerate().take(settings.partials) {
        // A silent partial needs no power function.
        if *drawn > 0.0 {
            *gain = drawn * tilt(k + 1, settings.slope, settings.balance);
            power += *gain * *gain;
        }
    }
    let root = power.sqrt();
    let scale = if root > CEILING { FULL * CEILING / root } else { FULL };
    for gain in &mut gains {
        *gain *= scale;
    }
    gains
}

/// How loud a partial at `share` of the sample rate plays: 1 below
/// [`FADE_FROM`], 0 from [`HIGHEST_SHARE`], and a straight line between.
#[inline]
#[must_use]
pub fn band_fade(share: f64) -> f64 {
    ((HIGHEST_SHARE - share) / (HIGHEST_SHARE - FADE_FROM)).clamp(0.0, 1.0)
}

/// `sin(2π x)` for `x` in cycles, to within 1e-7, at about half the cost
/// of `f64::sin`. It uses only `+`, `−`, `×`, `abs`, `copysign`, and
/// `floor`, which IEEE 754 rounds the same way everywhere, so it gives the
/// same bits on every machine; a golden-bits test pins that. It is a fast
/// sine for sums of many partials, not an exact one.
///
/// `x` is folded into the quarter cycle from −1/4 to 1/4, where `sin` is
/// odd and the Taylor series to the `θ¹¹` term (M. Abramowitz and I. A.
/// Stegun, *Handbook of Mathematical Functions*, 1964, 4.3.65) is off by at
/// most `(π/2)¹³ / 13!`, about 6e-8.
#[inline]
#[must_use]
pub fn sine(x: f64) -> f64 {
    // `u` from −1/2 to 1/2, then folded at ±1/4: `sin(π − θ) = sin θ`.
    // `abs` and `copysign` are exact, and with no branch the loop over the
    // partials runs as vector code.
    let u = x - (x + 0.5).floor();
    let folded = 0.25 - (u.abs() - 0.25).abs();
    let t = TAU * folded.copysign(u);
    let t2 = t * t;
    // Horner's rule on 1 − θ²/3! + θ⁴/5! − θ⁶/7! + θ⁸/9! − θ¹⁰/11!.
    let p = 1.0 / 39_916_800.0;
    let p = 1.0 / 362_880.0 - t2 * p;
    let p = 1.0 / 5_040.0 - t2 * p;
    let p = 1.0 / 120.0 - t2 * p;
    let p = 1.0 / 6.0 - t2 * p;
    let p = 1.0 - t2 * p;
    t * p
}

/// The wave of one frame: each playing partial's gain and offset. It is a
/// function of the fundamental's phase alone, so it is a [`Wave`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Partials {
    /// Partial `k + 1`'s gain: its scaled level times its band fade.
    gain: [f64; MOST_PARTIALS],
    /// Partial `k + 1`'s offset `δ`, in cycles, from 0 up to 1.
    offset: [f64; MOST_PARTIALS],
    /// How many partials from the first have a gain above 0.
    live: usize,
}

impl Partials {
    /// The tone at the fundamental's phase `t`, in cycles: the sines taken
    /// away from 0, so a saw drawing rises, as the Saw does.
    #[inline]
    #[must_use]
    pub fn at(&self, t: f64) -> f64 {
        let mut sum = 0.0;
        for k in 0..self.live {
            sum -= self.gain[k] * sine((k + 1) as f64 * t + self.offset[k]);
        }
        sum
    }

    /// How many partials from the first play.
    #[inline]
    #[must_use]
    pub fn live(&self) -> usize {
        self.live
    }
}

impl Wave for Partials {
    #[inline]
    fn value(&self, t: f64) -> f64 {
        self.at(t)
    }
}

/// The drawn levels, on their way from one drawing to the next.
#[derive(Debug, Clone, Copy)]
struct Drawing {
    /// The levels the glide left.
    from: [f64; MOST_PARTIALS],
    /// The levels it goes to.
    to: [f64; MOST_PARTIALS],
    /// How many times the levels are worked out until it is there.
    left: u32,
    /// How many times a whole glide takes.
    whole: u32,
}

impl Drawing {
    /// The levels now.
    fn now(&self) -> [f64; MOST_PARTIALS] {
        if self.left == 0 {
            return self.to;
        }
        let back = f64::from(self.left) / f64::from(self.whole);
        core::array::from_fn(|k| self.to[k] + (self.from[k] - self.to[k]) * back)
    }
}

/// The partials' way back into line once stretch and drift are both 0.
#[derive(Debug, Clone, Copy)]
struct Return {
    /// Each partial's offset when the way back began, from above −1/2 to
    /// 1/2: the shorter way to 0, and down from exactly half a cycle.
    from: [f64; MOST_PARTIALS],
    /// Frames left; 0 while no way back is under way.
    left: u32,
    /// How many frames the whole way takes.
    whole: u32,
}

/// The partials' state: their levels and ratios for the settings, their
/// offsets, and the drift.
///
/// Each frame, [`Bank::advance`] moves it by the fundamental's step, then
/// [`Bank::partials`] gives the wave to read. It is plain data, so a copy
/// carries the tone on (ADR-0022).
///
/// ```
/// use kudelma_dsp::additive::{Bank, Settings};
///
/// // A 110 Hz tone at 48 kHz, of its first 8 partials.
/// let mut bank = Bank::new(48_000.0, 1);
/// bank.set(Settings { partials: 8, ..Settings::DEFAULT });
/// let step = 110.0 / 48_000.0;
/// let mut phase = 0.0_f64;
/// let mut peak = 0.0_f64;
/// for _ in 0..480 {
///     bank.advance(step);
///     peak = peak.max(bank.partials().at(phase).abs());
///     phase = (phase + step).fract();
/// }
/// assert!(peak > 0.9 && peak < 1.25);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Bank {
    /// Each partial's gain now, before its band fade.
    level: [f64; MOST_PARTIALS],
    /// The gains the levels are on a straight line to.
    target: [f64; MOST_PARTIALS],
    /// How far each gain moves in a frame.
    slide: [f64; MOST_PARTIALS],
    /// Whether any gain or ratio moves.
    sliding: bool,
    /// How many partials from the first may be heard before the target.
    reach: usize,
    /// Frames until the levels are worked out again.
    until_levels: u32,
    /// Whether the next frame starts at its levels, with no glide.
    fresh: bool,
    /// The levels the player drew.
    drawing: Drawing,
    /// The settings the target was worked out from.
    aimed: Settings,
    /// Whether an offset may be other than 0.
    apart: bool,
    /// The way back into line.
    home: Return,
    /// Each partial's frequency over the fundamental's now, before drift.
    ratio: [f64; MOST_PARTIALS],
    /// The ratios the partials are on a straight line to.
    ratio_target: [f64; MOST_PARTIALS],
    /// How far each ratio moves in a frame.
    ratio_slide: [f64; MOST_PARTIALS],
    /// Whether every ratio is a harmonic's.
    harmonic: bool,
    /// Each partial's drift now, as a share of its frequency.
    drift: [f64; MOST_PARTIALS],
    /// The wave of this frame.
    now: Partials,
    /// The settings in use.
    settings: Settings,
    /// The drift's seed.
    seed: u32,
    /// Frames until drift is worked out again.
    countdown: u32,
    /// The drift noise's lattice point.
    point: u32,
    /// How far past `point` the drift noise is, from 0 up to 1.
    along: f64,
    /// How far `along` moves each time drift is worked out.
    drift_step: f64,
    /// The sample rate in hertz.
    rate: f64,
}

impl Bank {
    /// A bank at `rate` hertz with the default settings and a saw's drawing,
    /// its drift from `seed`. The rate is meant to be an audio rate. The drift counts a
    /// rate below [`LOWEST_DRIFT_RATE`], or one that is not a number, as
    /// that rate, so its step stays a few lattice points at most.
    #[inline]
    #[must_use]
    pub fn new(rate: f64, seed: u32) -> Self {
        let drift_rate = if rate >= LOWEST_DRIFT_RATE {
            rate
        } else {
            LOWEST_DRIFT_RATE
        };
        // A rate that is not a number casts to 0 frames, held to 1.
        let ticks = (rate * DRAWN_GLIDE / f64::from(LEVELS_EVERY)).ceil() as u32;
        Self {
            level: [0.0; MOST_PARTIALS],
            target: [0.0; MOST_PARTIALS],
            slide: [0.0; MOST_PARTIALS],
            sliding: false,
            reach: 0,
            until_levels: 0,
            fresh: true,
            drawing: Drawing {
                from: SAW_DRAWING,
                to: SAW_DRAWING,
                left: 0,
                whole: ticks.max(1),
            },
            aimed: Settings::DEFAULT,
            apart: false,
            home: Return {
                from: [0.0; MOST_PARTIALS],
                left: 0,
                whole: ((rate * IN_LINE_GLIDE).round() as u32).max(1),
            },
            ratio: ratios(0.0),
            ratio_target: ratios(0.0),
            ratio_slide: [0.0; MOST_PARTIALS],
            harmonic: true,
            drift: [0.0; MOST_PARTIALS],
            now: Partials {
                gain: [0.0; MOST_PARTIALS],
                offset: [0.0; MOST_PARTIALS],
                live: 0,
            },
            settings: Settings::DEFAULT,
            seed,
            countdown: 0,
            point: 0,
            along: 0.0,
            drift_step: DRIFT_HZ * f64::from(DRIFT_EVERY) / drift_rate,
            rate,
        }
    }

    /// Uses `settings` from the next [`advance`](Self::advance). Settings
    /// out of range or not finite are refused, and the last ones stay.
    /// The levels and the ratios follow when they are next worked out, on a
    /// straight line.
    #[inline]
    pub fn set(&mut self, settings: Settings) {
        if !settings.is_valid() || settings == self.settings {
            return;
        }
        self.settings = settings;
        if settings.drift == 0.0 {
            // Drift off puts every partial back on its ratio.
            self.drift = [0.0; MOST_PARTIALS];
        }
    }

    /// Uses the levels `drawn`, one for each partial, from 0 to 1. A new
    /// drawing glides over [`DRAWN_GLIDE`], and the first one, or one after
    /// [`settle`](Self::settle), is there at once. A level out of range is
    /// held in it, and one that is not a number is silent.
    #[inline]
    pub fn draw(&mut self, drawn: impl Fn(usize) -> f64) {
        let next: [f64; MOST_PARTIALS] = core::array::from_fn(|k| {
            let level = drawn(k);
            if level > 0.0 { level.min(1.0) } else { 0.0 }
        });
        if next == self.drawing.to {
            return;
        }
        self.drawing.from = self.drawing.now();
        self.drawing.to = next;
        self.drawing.left = self.drawing.whole;
    }

    /// Starts the next frame at the levels and the ratios it is set to, with
    /// no glide.
    #[inline]
    pub fn settle(&mut self) {
        self.fresh = true;
        self.until_levels = 0;
    }

    /// Whether the partials are out of line, or on their way back into it.
    #[inline]
    #[must_use]
    pub fn is_apart(&self) -> bool {
        self.apart
    }

    /// The settings in use.
    #[inline]
    #[must_use]
    pub fn settings(&self) -> Settings {
        self.settings
    }

    /// Starts the drift again from `seed`, and puts every partial back in
    /// line with the fundamental.
    #[inline]
    pub fn restart(&mut self, seed: u32) {
        self.seed = seed;
        self.countdown = 0;
        self.point = 0;
        self.along = 0.0;
        self.drift = [0.0; MOST_PARTIALS];
        self.now.offset = [0.0; MOST_PARTIALS];
        self.apart = false;
        self.home.left = 0;
    }

    /// Moves the partials on by `step`, the cycles the fundamental moved
    /// this frame (negative while it runs backward). A step that is not
    /// finite moves nothing.
    #[inline]
    pub fn advance(&mut self, step: f64) {
        self.advance_read_at(step, step);
    }

    /// [`advance`](Self::advance) for a wave that is read at another speed
    /// than the fundamental's, as phase modulation reads it: `read` is the
    /// cycles the read phase moved this frame. The offsets move by `step`,
    /// and the partials fade out near the top of the band by `read`, the
    /// speed they are heard at. A `read` that is not finite counts as `step`.
    #[inline]
    pub fn advance_read_at(&mut self, step: f64, read: f64) {
        let step = if step.is_finite() { step } else { 0.0 };
        let speed = if read.is_finite() { read.abs() } else { step.abs() };
        let drifting = self.settings.drift > 0.0;
        if drifting {
            self.wander();
        }
        if self.until_levels == 0 {
            self.aim();
        }
        self.until_levels -= 1;
        if self.sliding {
            for (level, slide) in self.level.iter_mut().zip(&self.slide).take(self.reach) {
                *level += slide;
            }
            for (ratio, slide) in self.ratio.iter_mut().zip(&self.ratio_slide) {
                *ratio += slide;
            }
        }
        if self.harmonic && !drifting {
            self.come_home();
        } else {
            self.home.left = 0;
            self.apart |= step != 0.0;
        }
        let mut live = 0;
        for k in 0..self.reach {
            let ratio = self.ratio[k] * (1.0 + self.drift[k]);
            let fade = band_fade(ratio * speed);
            let gain = self.level[k] * fade;
            self.now.gain[k] = gain;
            if gain > 0.0 {
                live = k + 1;
            }
            let extra = (ratio - (k + 1) as f64) * step;
            // A step so large that `extra` overflows would leave a NaN
            // offset behind, so such a step moves no offset.
            if extra != 0.0 && extra.is_finite() {
                let x = self.now.offset[k] + extra;
                self.now.offset[k] = x - x.floor();
            }
        }
        self.now.live = live;
    }

    /// Works out the gains and the ratios to go to in the next
    /// [`LEVELS_EVERY`] frames, and how far each moves in a frame.
    #[inline(never)]
    fn aim(&mut self) {
        self.until_levels = LEVELS_EVERY;
        if self.fresh {
            self.fresh = false;
            self.drawing.left = 0;
            self.aimed = self.settings;
            self.target = gains(&self.drawing.to, &self.settings);
            self.ratio_target = ratios(self.settings.stretch);
        }
        // The line's own end, not the sum of its steps, which rounds.
        self.level = self.target;
        self.ratio = self.ratio_target;
        let bent = self.aimed.stretch != self.settings.stretch;
        self.harmonic = self.aimed.stretch == 0.0 && !bent;
        let key = |s: &Settings| (s.partials, s.slope, s.balance, s.stretch);
        self.sliding = self.drawing.left > 0 || key(&self.aimed) != key(&self.settings);
        if self.sliding {
            self.drawing.left = self.drawing.left.saturating_sub(1);
            self.aimed = self.settings;
            self.target = gains(&self.drawing.now(), &self.settings);
            let share = 1.0 / f64::from(LEVELS_EVERY);
            for ((slide, to), from) in self.slide.iter_mut().zip(&self.target).zip(&self.level) {
                *slide = (to - from) * share;
            }
            self.ratio_slide = [0.0; MOST_PARTIALS];
            if bent {
                self.ratio_target = ratios(self.settings.stretch);
                let ways = self.ratio_target.iter().zip(&self.ratio);
                for (slide, (to, from)) in self.ratio_slide.iter_mut().zip(ways) {
                    *slide = (to - from) * share;
                }
            }
        }
        // A partial that falls silent plays until its line ends.
        let heard = |k: &usize| self.level[*k] > 0.0 || self.target[*k] > 0.0;
        self.reach = (0..MOST_PARTIALS).rev().find(heard).map_or(0, |k| k + 1);
    }

    /// Moves every offset on its way to 0, which it reaches exactly after
    /// [`IN_LINE_GLIDE`]. The way starts and ends gently, so the bend it
    /// makes has no step.
    #[inline]
    fn come_home(&mut self) {
        if !self.apart {
            return;
        }
        if self.home.left == 0 {
            self.home.left = self.home.whole;
            self.home.from = self.now.offset.map(|x| if x > 0.5 { x - 1.0 } else { x });
        }
        self.home.left -= 1;
        if self.home.left == 0 {
            self.now.offset = [0.0; MOST_PARTIALS];
            self.apart = false;
            return;
        }
        let u = f64::from(self.home.left) / f64::from(self.home.whole);
        let share = u * u * (3.0 - 2.0 * u);
        for (offset, from) in self.now.offset.iter_mut().zip(&self.home.from) {
            let x = from * share;
            *offset = x - x.floor();
        }
    }

    /// The wave of this frame.
    #[inline]
    #[must_use]
    pub fn partials(&self) -> &Partials {
        &self.now
    }

    /// The sample rate in hertz.
    #[inline]
    #[must_use]
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// Moves the drift on, every [`DRIFT_EVERY`] frames.
    #[inline]
    fn wander(&mut self) {
        if self.countdown > 0 {
            self.countdown -= 1;
            return;
        }
        self.countdown = DRIFT_EVERY - 1;
        let depth = 2.0 * MOST_DRIFT * self.settings.drift;
        for (k, drift) in self.drift.iter_mut().enumerate().take(self.settings.partials) {
            // Each partial starts at its own seeded place along its noise,
            // so the partials never pass a lattice point, where the noise
            // is 0, all together.
            let layer = k as u32;
            let along = self.along + 0.5 * (slope(self.seed, layer, u32::MAX) + 1.0);
            let (point, along) = if along >= 1.0 {
                (self.point.wrapping_add(1), along - 1.0)
            } else {
                (self.point, along)
            };
            *drift = depth * gradient_noise(self.seed, layer, point, along);
        }
        // At a very low rate one step crosses more than one lattice point,
        // so the point moves by every whole one crossed.
        self.along += self.drift_step;
        let whole = self.along.floor();
        self.along -= whole;
        self.point = self.point.wrapping_add(whole as u32);
    }
}

/// Every partial's [`ratio`] at `stretch`.
#[inline]
fn ratios(stretch: f64) -> [f64; MOST_PARTIALS] {
    core::array::from_fn(|k| ratio(k + 1, stretch))
}

#[cfg(test)]
mod tests;
