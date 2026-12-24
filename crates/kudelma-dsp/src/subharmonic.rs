//! A subharmonic: follows the period of a single-note input from its upward
//! crossings of zero, and plays a sine at a whole-number fraction of its
//! frequency, locked in phase to it and at its level.
//!
//! Spec: `docs/design/subharmonic.md`, rules 1 to 7. Our own derivation: the
//! period from zero crossings with hysteresis is the method of a frequency
//! counter, and a low-pass before it leaves the fundamental's crossings.
//!
//! ```
//! use kudelma_dsp::subharmonic::Subharmonic;
//!
//! // Before two crossings are found, the sub tone is silent.
//! let mut sub = Subharmonic::new(48_000.0);
//! assert_eq!(sub.tick(0.5, 2), 0.0);
//! ```

use crate::blend;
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
/// How long without a crossing before the next crossing starts a new
/// measurement (rule 5).
const FORGET_SECONDS: f64 = 0.1;
/// The crossfade from the old division's sub tone to the new one's, and
/// the fade out once the period is forgotten, in seconds (rules 5 and 7).
const FADE_SECONDS: f32 = 0.01;
/// How far a new period may lie from the last, as a share of it, and be
/// taken at once. A larger jump, and a first period, wait for the next
/// crossing to confirm it (rule 1).
const JUMP: f64 = 0.125;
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
    /// Frames since the level's window began: the last crossing, or one
    /// period after the window before it when no crossing came (rule 4).
    window: f64,
    /// True once one crossing has been seen since the period was forgotten.
    seen: bool,
    /// The period in frames, once two crossings have found one.
    period: Option<f64>,
    /// A period far from the last, waiting for the next crossing to confirm
    /// it (rule 1).
    candidate: Option<f64>,
    /// Crossings since the first, wrapped at [`COUNT_WRAP`].
    count: u32,
    division: u32,
    /// A division waiting for the next crossing (rule 7).
    pending: Option<u32>,
    /// The old division and its phase, while the sub tone fades from it to
    /// the new one (rule 7).
    old: Option<(u32, f64)>,
    /// How far the fade has gone, 0 to 1.
    fade: f32,
    fade_step: f32,
    /// The sub tone's phase, 0 to 1.
    phase: f64,
    /// A phase correction spread over the next input cycle: added to the
    /// phase each frame, for `trim_left` more frames (rule 3).
    trim: f64,
    trim_left: f64,
    /// The sub tone's gate: it opens over 10 ms at a first lock and closes
    /// over 10 ms once the period is forgotten (rule 5).
    gate: f32,
    opening: bool,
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
            window: 0.0,
            seen: false,
            period: None,
            candidate: None,
            count: 0,
            division: *DIVISIONS.start(),
            pending: None,
            old: None,
            fade: 0.0,
            fade_step: 1.0 / (FADE_SECONDS * sample_rate),
            phase: 0.0,
            trim: 0.0,
            trim_left: 0.0,
            gate: 0.0,
            opening: false,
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

    /// The division the sub tone plays now, which a new one replaces at the
    /// next crossing, fading from the old over 10 ms (rule 7).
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
        self.window += 1.0;
        self.cycle_peak = self.cycle_peak.max(x.abs());
        if let Some(period) = self.period {
            // The phase moves on every frame, a crossing's too, so a lock
            // compares the phase reached on this frame (rule 3).
            let mut step = 1.0 / (f64::from(self.division) * period);
            if self.trim_left > 0.0 {
                // Rule 3: the lock's correction, spread over a cycle.
                step += self.trim * self.trim_left.min(1.0);
                self.trim_left -= 1.0;
            }
            self.phase = (self.phase + step).rem_euclid(1.0);
        }
        if let Some(past) = self.crossing(copy) {
            self.on_crossing(past);
        } else {
            if self.seen && self.age > FORGET_SECONDS * f64::from(self.sample_rate) {
                // Rule 5: after 100 ms with no crossing, the next one starts
                // a new measurement, and the gate closes over 10 ms before
                // the period is dropped.
                self.seen = false;
                self.opening = false;
                // A first period waiting for its confirming crossing is
                // dropped too, so the next note confirms its own.
                self.candidate = None;
            }
            if let Some(period) = self.period
                && self.window > period
            {
                // Rule 4: a period with no crossing still ends the level's
                // window, so a stopped input's level falls.
                self.held_peak = self.cycle_peak;
                self.cycle_peak = 0.0;
                self.window -= period;
            }
        }
        self.follow_fade();
        self.follow_level();
        if self.period.is_none() {
            return 0.0;
        }
        if self.opening {
            self.gate = (self.gate + self.fade_step).min(1.0);
        } else {
            self.gate -= self.fade_step;
            if self.gate <= 0.0 {
                // Rule 5: closed, so the period goes with no step.
                self.gate = 0.0;
                self.period = None;
                self.candidate = None;
                self.old = None;
                self.trim_left = 0.0;
                return 0.0;
            }
        }
        let gain = self.gate;
        let new = (TAU * self.phase).sin();
        let tone = match self.old {
            Some((_, phase)) => {
                // Rule 7: linear gains, as both tones start together.
                let (old_gain, new_gain) = blend::linear(self.fade);
                f64::from(old_gain) * (TAU * phase).sin() + f64::from(new_gain) * new
            }
            None => new,
        };
        (f64::from(gain * self.level) * tone) as f32
    }

    /// Moves the old division's phase on and the fade toward the new
    /// division, and ends the fade at 1 (rule 7).
    #[inline]
    fn follow_fade(&mut self) {
        let Some((division, phase)) = self.old.as_mut() else {
            return;
        };
        // On the fade's first frame the old phase has already moved on with
        // the frame's own step, before the crossing saved it.
        if self.fade > 0.0
            && let Some(period) = self.period
        {
            *phase = (*phase + 1.0 / (f64::from(*division) * period)).fract();
        }
        self.fade += self.fade_step;
        if self.fade >= 1.0 {
            self.old = None;
            self.fade = 0.0;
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
        self.window = past;
        self.held_peak = self.cycle_peak;
        self.cycle_peak = 0.0;
        if !self.seen {
            self.seen = true;
            self.count = 0;
            return;
        }
        let rate = f64::from(self.sample_rate);
        let in_range = interval >= rate / HIGHEST_HZ && interval <= rate / LOWEST_HZ;
        let near = |period: f64| (interval / period - 1.0).abs() <= JUMP;
        // A first lock sets the phase and opens the gate; any later one
        // trims the phase (rules 3 and 5).
        let first = self.period.is_none();
        let mut fresh = first;
        match self.period {
            Some(period) if near(period) => {
                if in_range {
                    self.period = Some(interval);
                }
                self.candidate = None;
            }
            _ => {
                // A first period, a jump, or a stray crossing such as the
                // detection copy's ring after an abrupt stop: taken only
                // when the next crossing confirms it. Until then the
                // crossing is not counted, and the phase runs on.
                if in_range && self.candidate.is_some_and(near) {
                    self.period = Some(interval);
                    self.candidate = None;
                } else {
                    self.candidate = in_range.then_some(interval);
                    return;
                }
            }
        }
        self.count = (self.count + 1) % COUNT_WRAP;
        if let Some(division) = self.pending
            && self.old.is_none()
        {
            // The old tone fades out from where it is, and the new one
            // starts its count from this crossing, at phase 0.
            self.old = Some((self.division, self.phase));
            self.fade = 0.0;
            self.division = division;
            self.count = 0;
            self.pending = None;
            // The new tone fades in from 0, so its phase is set.
            fresh = true;
        }
        if first && self.period.is_some() {
            self.gate = 0.0;
            self.opening = true;
        }
        if let Some(period) = self.period {
            // The copy crosses later than the input by the detection
            // filters' phase lag, so the lock counts from the input's own
            // crossing.
            let since = past + self.detection_lag(period);
            let division = f64::from(self.division);
            let step = f64::from(self.count % self.division) / division;
            let target = (step + since / (division * period)).rem_euclid(1.0);
            if fresh {
                self.phase = target;
                self.trim_left = 0.0;
            } else {
                // The error, the shorter way round, closes over the next
                // input cycle as a small change of frequency, so the sub
                // tone never jumps (rule 3).
                let error = (target - self.phase + 0.5).rem_euclid(1.0) - 0.5;
                self.trim = error / period;
                self.trim_left = period;
            }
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
