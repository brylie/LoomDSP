//! A tone built from many sine partials (sound-sources.md, Additive
//! oscillator).
//!
//! Any periodic tone is a sum of sines at whole multiples of its
//! fundamental (J. O. Smith, *Spectral Audio Signal Processing*, 2011, sums
//! of sinusoids). Partial `k` here plays `sin(2π (k φ + δₖ))`, where `φ` is
//! the fundamental's phase in cycles and `δₖ` is the partial's own offset.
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
//! The level of partial `k` is `k^−slope`, with odd or even partials turned
//! down by the balance. The levels are scaled by their sum, so the tone never
//! passes 1. A partial whose frequency nears the top of the band fades out,
//! so a rising pitch never folds it back down as an alias.

use crate::gradient_noise::{gradient_noise, slope};
use crate::hard_sync::Wave;
use core::f64::consts::TAU;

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

/// What the tone is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How many partials play, from 1 to [`MOST_PARTIALS`].
    pub partials: usize,
    /// How fast the levels fall: partial `k` is `k^−slope`. 0 is flat, 1 a
    /// saw's spectrum, 2 a triangle's. From 0 to 3.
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
    /// 16 partials at a saw's slope, harmonic and still.
    pub const DEFAULT: Self = Self {
        partials: 16,
        slope: 1.0,
        balance: 0.0,
        stretch: 0.0,
        drift: 0.0,
    };

    /// True when every field is in its range.
    #[inline]
    #[must_use]
    pub fn is_valid(&self) -> bool {
        (1..=MOST_PARTIALS).contains(&self.partials)
            && (0.0..=3.0).contains(&self.slope)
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
    let n = k as f64;
    n * (1.0 + MOST_STRETCH * stretch * stretch * n * n).sqrt()
}

/// Partial `k`'s level before scaling, from 1: `k^−slope`, times
/// `1 − balance` (at most 1) for an odd partial or `1 + balance` (at most 1)
/// for an even one.
#[inline]
#[must_use]
pub fn level(k: usize, slope: f64, balance: f64) -> f64 {
    let tilt = if k % 2 == 1 { 1.0 - balance } else { 1.0 + balance };
    (k as f64).powf(-slope) * tilt.min(1.0)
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
    /// The tone at the fundamental's phase `t`, in cycles.
    #[inline]
    #[must_use]
    pub fn at(&self, t: f64) -> f64 {
        let mut sum = 0.0;
        for k in 0..self.live {
            sum += self.gain[k] * sine((k + 1) as f64 * t + self.offset[k]);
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

/// The partials' state: their levels and ratios for the settings, their
/// offsets, and the drift.
///
/// Each frame, [`Bank::advance`] moves it by the fundamental's step, then
/// [`Bank::partials`] gives the wave to read. It is plain data, so a copy
/// carries the tone on (ADR-0022).
#[derive(Debug, Clone, Copy)]
pub struct Bank {
    /// The levels, scaled so they sum to 1.
    level: [f64; MOST_PARTIALS],
    /// The ratios for the stretch.
    ratio: [f64; MOST_PARTIALS],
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
    /// A bank at `rate` hertz with the default settings, its drift from
    /// `seed`. The rate is meant to be an audio rate. The drift counts a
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
        let mut bank = Self {
            level: [0.0; MOST_PARTIALS],
            ratio: [0.0; MOST_PARTIALS],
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
        };
        bank.levels();
        bank.ratios();
        bank
    }

    /// Uses `settings` from the next [`advance`](Self::advance). Settings
    /// out of range or not finite are refused, and the last ones stay.
    /// Levels and ratios are worked out only when they change.
    #[inline]
    pub fn set(&mut self, settings: Settings) {
        if !settings.is_valid() || settings == self.settings {
            return;
        }
        let old = self.settings;
        self.settings = settings;
        if (old.partials, old.slope, old.balance) != (settings.partials, settings.slope, settings.balance) {
            self.levels();
        }
        if old.stretch != settings.stretch {
            self.ratios();
        }
        if settings.drift == 0.0 {
            // Drift off puts every partial back on its ratio, so the
            // offsets stop moving (they keep where drift left them).
            self.drift = [0.0; MOST_PARTIALS];
        }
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
    }

    /// Moves the partials on by `step`, the cycles the fundamental moved
    /// this frame (negative while it runs backward). A step that is not
    /// finite moves nothing.
    #[inline]
    pub fn advance(&mut self, step: f64) {
        let step = if step.is_finite() { step } else { 0.0 };
        let drifting = self.settings.drift > 0.0;
        if drifting {
            self.wander();
        }
        let speed = step.abs();
        let mut live = 0;
        for k in 0..self.settings.partials {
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

    /// Works out the scaled levels.
    fn levels(&mut self) {
        let Settings {
            partials,
            slope,
            balance,
            ..
        } = self.settings;
        let mut sum = 0.0;
        for (k, slot) in self.level.iter_mut().enumerate() {
            *slot = if k < partials {
                level(k + 1, slope, balance)
            } else {
                0.0
            };
            sum += *slot;
        }
        let scale = if sum > 0.0 { 1.0 / sum } else { 0.0 };
        for slot in &mut self.level {
            *slot *= scale;
        }
        for gain in &mut self.now.gain[partials..] {
            *gain = 0.0;
        }
    }

    /// Works out the ratios.
    fn ratios(&mut self) {
        let stretch = self.settings.stretch;
        for (k, slot) in self.ratio.iter_mut().enumerate() {
            *slot = ratio(k + 1, stretch);
        }
    }
}

#[cfg(test)]
mod tests;
