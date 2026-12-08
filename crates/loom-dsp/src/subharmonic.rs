//! A subharmonic: follows the period of a single-note input from its upward
//! crossings of zero, and plays a sine at a whole-number fraction of its
//! frequency, locked in phase to it and at its level.
//!
//! Spec: `docs/design/subharmonic.md`, rules 1 to 7. Our own derivation: the
//! period from zero crossings with hysteresis is the method of a frequency
//! counter, and a low-pass before it leaves the fundamental's crossings.
//!
//! ```
//! use loom_dsp::subharmonic::Subharmonic;
//!
//! // Before two crossings are found, the sub tone is silent.
//! let mut sub = Subharmonic::new(48_000.0);
//! assert_eq!(sub.tick(0.5, 2), 0.0);
//! ```

use crate::filter::one_pole::{self, OnePole};
use crate::filter::svf::{self, Svf};
use crate::filter::{FLUSH, flushed};
use std::f64::consts::TAU;

/// The detection copy's high-pass, in Hz (rule 1).
const HIGH_PASS_HZ: f32 = 20.0;
/// The detection copy's low-passes, in Hz (rule 1).
const LOW_PASS_HZ: f32 = 1_000.0;
/// Butterworth damping, `1 / Q` with Q `1 / sqrt(2)`.
const BUTTERWORTH: f32 = std::f32::consts::SQRT_2;
/// The hysteresis, as a share of the detection copy's envelope (rule 1).
const HYSTERESIS: f32 = 0.1;
/// The fall of the detection copy's envelope, and of the level, in seconds.
const FALL_SECONDS: f32 = 0.05;
/// The rise of the level, in seconds (rule 4).
const RISE_SECONDS: f32 = 0.005;
/// The frequencies a period may have, in Hz (rule 1).
const LOWEST_HZ: f64 = 20.0;
const HIGHEST_HZ: f64 = 2_000.0;
/// How long without a crossing before the period is forgotten (rule 5).
const FORGET_SECONDS: f64 = 0.1;
/// The crossing count wraps at a multiple of every division from 2 to 8,
/// so `count mod division` never jumps.
const COUNT_WRAP: u32 = 840;

/// The smallest and largest division.
pub const DIVISIONS: std::ops::RangeInclusive<u32> = 2..=8;

/// The step of a one-pole follower for a time constant: `1 - e^(-1 / (τ f_s))`.
#[inline]
fn follower_step(seconds: f32, sample_rate: f32) -> f32 {
    1.0 - (-1.0 / (seconds * sample_rate)).exp()
}

/// The running state of one subharmonic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Subharmonic {
    sample_rate: f32,
    high_coefficients: one_pole::Coefficients,
    low_coefficients: svf::Coefficients,
    high_pass: OnePole,
    low_passes: [Svf; 2],
    /// The detection copy's last sample.
    previous: f32,
    /// The detection copy's peak follower.
    detect_envelope: f32,
    detect_fall: f32,
    /// True once the copy has gone below `-h` since the last crossing.
    armed: bool,
    /// Frames from the last crossing to this frame.
    age: f64,
    /// True once one crossing has been seen since the period was forgotten.
    seen: bool,
    /// The period in frames, once two crossings have found one.
    period: Option<f64>,
    /// Crossings since the first, wrapped at [`COUNT_WRAP`].
    count: u32,
    division: u32,
    /// A division waiting for the crossing that ends the old division's
    /// cycle (rule 7).
    pending: Option<u32>,
    /// The sub tone's phase, 0 to 1.
    phase: f64,
    /// The input's largest magnitude since the last crossing.
    cycle_peak: f32,
    /// The input's peak over its last whole cycle.
    held_peak: f32,
    /// The level the sub tone is played at.
    level: f32,
    rise: f32,
    fall: f32,
}

impl Subharmonic {
    /// A subharmonic at `sample_rate`, dividing by 2, with no period yet.
    #[inline]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            high_coefficients: one_pole::Coefficients::new(HIGH_PASS_HZ, sample_rate),
            low_coefficients: svf::Coefficients::new(LOW_PASS_HZ, BUTTERWORTH, sample_rate),
            high_pass: OnePole::new(),
            low_passes: [Svf::new(); 2],
            previous: 0.0,
            detect_envelope: 0.0,
            detect_fall: follower_step(FALL_SECONDS, sample_rate),
            armed: false,
            age: 0.0,
            seen: false,
            period: None,
            count: 0,
            division: *DIVISIONS.start(),
            pending: None,
            phase: 0.0,
            cycle_peak: 0.0,
            held_peak: 0.0,
            level: 0.0,
            rise: follower_step(RISE_SECONDS, sample_rate),
            fall: follower_step(FALL_SECONDS, sample_rate),
        }
    }

    /// Clears every state, as [`Subharmonic::new`] leaves it.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new(self.sample_rate);
    }

    /// The sub tone's frequency in Hz, once a period is known.
    #[inline]
    pub fn frequency(&self) -> Option<f32> {
        self.period
            .map(|period| (f64::from(self.sample_rate) / (period * f64::from(self.division))) as f32)
    }

    /// The division the sub tone plays now, which a new one replaces at a
    /// crossing (rule 7).
    #[inline]
    pub fn division(&self) -> u32 {
        self.division
    }

    /// The sub tone's phase, 0 to 1.
    #[inline]
    pub fn phase(&self) -> f64 {
        self.phase
    }

    /// One frame: the input `x`, finite, and the division wanted, clamped to
    /// 2 to 8. Gives the sub tone, at the input's level.
    #[inline]
    pub fn tick(&mut self, x: f32, division: u32) -> f32 {
        let division = division.clamp(*DIVISIONS.start(), *DIVISIONS.end());
        if division != self.division {
            self.pending = Some(division);
        } else {
            self.pending = None;
        }
        let copy = self.detect(x);
        self.age += 1.0;
        self.cycle_peak = self.cycle_peak.max(x.abs());
        if let Some(past) = self.crossing(copy) {
            self.on_crossing(past);
        } else if self.age > FORGET_SECONDS * f64::from(self.sample_rate) {
            // Rule 5: no crossing for 100 ms forgets the period.
            self.seen = false;
            self.period = None;
            self.held_peak = self.cycle_peak;
            self.cycle_peak = 0.0;
            self.age = 0.0;
        } else if let Some(period) = self.period {
            self.phase = (self.phase + 1.0 / (f64::from(self.division) * period)).fract();
        }
        self.follow_level();
        match self.period {
            Some(_) => (f64::from(self.level) * (TAU * self.phase).sin()) as f32,
            None => 0.0,
        }
    }

    /// The detection copy of `x` (rule 1), and its envelope.
    #[inline]
    fn detect(&mut self, x: f32) -> f32 {
        let high = self.high_pass.tick(x, self.high_coefficients).high;
        self.high_pass.flush();
        let mut copy = high;
        for filter in &mut self.low_passes {
            copy = filter.tick(copy, self.low_coefficients).low;
            filter.flush();
        }
        let magnitude = copy.abs();
        self.detect_envelope = if magnitude > self.detect_envelope {
            magnitude
        } else {
            flushed(self.detect_envelope + (magnitude - self.detect_envelope) * self.detect_fall)
        };
        copy
    }

    /// When the copy crosses zero upward on this frame, armed by the
    /// hysteresis, how many frames ago it crossed, found by a straight line
    /// between the two samples (rule 1).
    #[inline]
    fn crossing(&mut self, copy: f32) -> Option<f64> {
        let threshold = HYSTERESIS * self.detect_envelope;
        if copy < -threshold {
            self.armed = true;
        }
        let previous = self.previous;
        self.previous = copy;
        if !(self.armed && previous < 0.0 && copy >= 0.0 && threshold > 0.0) {
            return None;
        }
        self.armed = false;
        let fraction = f64::from(-previous) / f64::from(copy - previous);
        Some(1.0 - fraction)
    }

    /// A crossing `past` frames ago: measures the period, counts the
    /// crossing, applies a waiting division, and locks the phase (rules 1,
    /// 3, and 7).
    #[inline]
    fn on_crossing(&mut self, past: f64) {
        let interval = self.age - past;
        self.age = past;
        self.held_peak = self.cycle_peak;
        self.cycle_peak = 0.0;
        if !self.seen {
            self.seen = true;
            self.count = 0;
            return;
        }
        let rate = f64::from(self.sample_rate);
        if interval >= rate / HIGHEST_HZ && interval <= rate / LOWEST_HZ {
            self.period = Some(interval);
        }
        self.count = (self.count + 1) % COUNT_WRAP;
        if let Some(division) = self.pending
            && self.count.is_multiple_of(self.division)
        {
            // The old division's cycle ends here, at phase 0: the new one
            // starts its count from this crossing, also at phase 0.
            self.division = division;
            self.count = 0;
            self.pending = None;
        }
        if let Some(period) = self.period {
            // The copy crosses later than the input by the detection
            // filters' phase lag, so the lock counts from the input's own
            // crossing.
            let since = past + self.detection_lag(period);
            let division = f64::from(self.division);
            let step = f64::from(self.count % self.division) / division;
            self.phase = (step + since / (division * period)).rem_euclid(1.0);
        }
    }

    /// How many frames the detection copy's fundamental lags the input's,
    /// for a period of `period` frames: the phase of the high-pass and the
    /// two low-passes at its frequency, from their analogue prototypes at
    /// the warped frequency, which the bilinear transform matches exactly
    /// (V. Zavalishin, "The Art of VA Filter Design", sections 3.8 and 4.2).
    fn detection_lag(&self, period: f64) -> f64 {
        let rate = f64::from(self.sample_rate);
        let warp = |hz: f64| (std::f64::consts::PI * hz / rate).tan();
        let at = warp(rate / period);
        let high = at / warp(f64::from(HIGH_PASS_HZ));
        let low = at / warp(f64::from(LOW_PASS_HZ));
        // High-pass `s / (s + 1)`: leads by `π/2 - atan(w)`. Each
        // low-pass `1 / (s² + k s + 1)`: lags by `atan2(k w, 1 - w²)`.
        let lead = std::f64::consts::FRAC_PI_2 - high.atan();
        let lag = 2.0 * (f64::from(BUTTERWORTH) * low).atan2(1.0 - low * low);
        (lag - lead) / TAU * period
    }

    /// Moves the level toward the input's peak over its last cycle, or a
    /// higher peak in this one at once (rule 4).
    #[inline]
    fn follow_level(&mut self) {
        let target = self.held_peak.max(self.cycle_peak);
        let step = if target > self.level { self.rise } else { self.fall };
        self.level += (target - self.level) * step;
        if self.level < FLUSH {
            self.level = 0.0;
        }
    }
}

#[cfg(test)]
mod tests;
