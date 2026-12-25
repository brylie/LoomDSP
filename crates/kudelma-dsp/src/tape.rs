//! A tape's sound: its saturation, the treble and the lowest lows it loses,
//! and the slow drift of its speed. The Delay's Tape mode uses these parts,
//! and its Analog mode takes the drift. The Tape module adds what a speed
//! sets ([`SPEEDS`]), the bump of the lows, the hiss, and the dropouts.
//!
//! Spec: `docs/design/tape.md`, The shared algorithm, and
//! `docs/design/delay-effect.md`, rules 19 to 21. Explainer:
//! `docs/learn/echoes-and-reverberation.md`.
//!
//! Sources:
//!
//! - J. Chowdhury, "Real-Time Physical Modelling for Analog Tape Machines",
//!   DAFx-19, 2019, "Wow and Flutter": a delay line moved in time; eq. 13 and
//!   14: a loss that rises with the frequency over the speed and with the
//!   space between the tape and the head; "Results": the bump of the lows.
//! - J. Kadis, "Magnetic Recording: Analog Tape", lecture notes, CCRMA,
//!   Stanford University, section "Tape transport": the bump follows the
//!   speed; section "Gap Loss": the hiss's low-pass.
//! - J. Parker, V. Zavalishin, and E. Le Bivic, "Reducing the Aliasing of
//!   Nonlinear Waveshaping Using Continuous-Time Convolution", DAFx-16, 2016,
//!   section 4: the first-order antiderivative method averages two samples at
//!   low levels, which the loss makes up for.
//!
//! ```
//! use kudelma_dsp::tape::{LossCoefficients, Stage};
//!
//! let loss = LossCoefficients::new(6_000.0, 40.0, 48_000.0);
//! let mut stage = Stage::new();
//! // The curve holds any input, however loud.
//! assert!(stage.tick(100.0, loss).abs() <= 1.0);
//! ```

use crate::decibels::db_to_gain;
use crate::filter::{eq, one_pole, svf};
use crate::random::{Drift, Rng};
use crate::shaper::{Curve, Waveshaper};
use core::f64::consts::TAU;

/// The wow's sine: 0.4 Hz.
const WOW_HZ: f64 = 0.4;
/// The wow's sine and its random part each reach this far: 1.5 ms.
const WOW_SECONDS: f64 = 0.0015;
/// The flutter: 6 Hz.
const FLUTTER_HZ: f64 = 6.0;
/// The flutter's reach: 0.05 ms.
const FLUTTER_SECONDS: f64 = 0.000_05;

/// How fast the sines move to a new start ([`Wobble::move_start`]), in cycles
/// a second, so the longest way, half a cycle, takes 4 s. The wow then runs at
/// most a third faster or slower, too little to hear as a jump.
const START_RATE: f64 = 0.125;

/// The most the wow part of a [`Wobble`] can be, in seconds: 3 ms.
pub const WOW_MOST: f64 = 2.0 * WOW_SECONDS;
/// The most the flutter part of a [`Wobble`] can be, in seconds: 0.05 ms.
pub const FLUTTER_MOST: f64 = FLUTTER_SECONDS;
/// The most a [`Wobble`] offset can be, in seconds: 3.05 ms.
pub const WOBBLE_MOST: f64 = WOW_MOST + FLUTTER_MOST;

/// A tape's slow pitch wobble, as an offset of the read head in seconds
/// (delay-effect.md, rule 20). Wow is a 0.4 Hz sine plus a [`Drift`] with a
/// new value once a second. Flutter is a 6 Hz sine. The offset is a bounded
/// value, never a drifting speed, so it never wanders off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wobble {
    /// The wow sine's phase, in cycles from 0 to 1.
    wow: f64,
    /// The flutter's phase, in cycles from 0 to 1.
    flutter: f64,
    /// The wow's random part.
    drift: Drift,
    /// The starting phase, kept for a reset.
    start: f64,
    /// How far the sines still have to move to `start`, in cycles.
    shift: f64,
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
            drift: Drift::new(seed, 1.0, sample_rate),
            start,
            shift: 0.0,
            step: 1.0 / f64::from(sample_rate),
        };
        wobble.reset();
        wobble
    }

    /// Starts again from the seed.
    #[inline]
    pub fn reset(&mut self) {
        self.drift.reset();
        // A later start is a phase behind.
        self.wow = (1.0 - self.start).rem_euclid(1.0);
        self.flutter = self.wow;
        self.shift = 0.0;
    }

    /// Moves the sines to where they would be had they begun at `start`,
    /// 0 to 1, the short way round and slowly, so the read has no step. A
    /// reset starts them there.
    #[inline]
    pub fn move_start(&mut self, start: f64) {
        let way = self.shift + self.start - start;
        self.shift = way - way.round();
        self.start = start;
    }

    /// Takes a new seed and keeps its place ([`Drift::reseed`]): the sines go
    /// on, and the random part moves on from where it is.
    #[inline]
    pub fn reseed(&mut self, seed: u32) {
        self.drift.reseed(seed);
    }

    /// The offset now, in seconds, then one frame on. It is at most
    /// [`WOBBLE_MOST`] in size.
    #[inline]
    pub fn tick(&mut self) -> f64 {
        let (wow, flutter) = self.tick_parts();
        wow + flutter
    }

    /// The wow and the flutter now, in seconds, apart, then one frame on.
    /// The wow is at most [`WOW_MOST`] in size and the flutter [`FLUTTER_MOST`]. A clocked
    /// chain's slow drift is the wow alone (delay-effect.md, rule 21).
    #[inline]
    pub fn tick_parts(&mut self) -> (f64, f64) {
        let joined = self.drift.tick();
        let wow = WOW_SECONDS * (TAU * self.wow).sin() + WOW_SECONDS * joined;
        let flutter = FLUTTER_SECONDS * (TAU * self.flutter).sin();
        self.wow = wrap(self.wow + WOW_HZ * self.step);
        self.flutter = wrap(self.flutter + FLUTTER_HZ * self.step);
        if self.shift != 0.0 {
            let most = START_RATE * self.step;
            let moved = self.shift.clamp(-most, most);
            self.shift -= moved;
            self.wow = (self.wow + moved).rem_euclid(1.0);
            self.flutter = (self.flutter + moved).rem_euclid(1.0);
        }
        (wow, flutter)
    }
}

/// A phase in cycles, wrapped to 0 up to 1.
#[inline]
fn wrap(cycles: f64) -> f64 {
    if cycles >= 1.0 { cycles - 1.0 } else { cycles }
}

/// A tape's saturation: `tanh` by the antiderivative method, started from 0,
/// as a tape starts silent (delay-effect.md, rule 19). At low levels it is
/// the average of two samples, half a sample late, which [`LossCoefficients`]
/// makes up for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Saturation {
    shaper: Waveshaper,
}

impl Saturation {
    /// A saturation whose last input was 0.
    #[inline]
    pub fn new() -> Self {
        let mut shaper = Waveshaper::new(Curve::Saturate);
        shaper.reset_to(0.0);
        Self { shaper }
    }

    /// Starts again from 0. [`Waveshaper::reset`] would take the next input
    /// as its memory instead.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Shapes one sample. `x` must be finite. The output is within -1 to 1.
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        self.shaper.tick(x) as f32
    }
}

impl Default for Saturation {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

/// The low-pass's damping with nothing else in the path: Q 0.5, so 6 dB down
/// at its cutoff.
const LOSS_DAMPING: f32 = 2.0;

/// A tape's loss at one setting: a 12 dB/octave low-pass and a 6 dB/octave
/// high-pass. Computing them costs two tangents and a cosine, so a caller
/// with a fixed setting computes them once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LossCoefficients {
    low_pass: svf::Coefficients,
    high_pass: one_pole::Coefficients,
}

impl LossCoefficients {
    /// The loss with its low-pass at `low_pass_hz`, held at 0.45 of
    /// `sample_rate`, and its high-pass at `high_pass_hz`. Both must be above
    /// 0, and `high_pass_hz` below half of `sample_rate`.
    ///
    /// The low-pass makes up for the [`Saturation`]'s two-sample average, so
    /// the two together are 6 dB down at `low_pass_hz`, up to a quarter of
    /// `sample_rate`. Above it, the average's own loss shows.
    #[inline]
    pub fn new(low_pass_hz: f32, high_pass_hz: f32, sample_rate: f32) -> Self {
        debug_assert!(low_pass_hz > 0.0, "low-pass {low_pass_hz} Hz");
        debug_assert!(
            high_pass_hz > 0.0 && high_pass_hz < 0.5 * sample_rate,
            "high-pass {high_pass_hz} Hz at {sample_rate} Hz"
        );
        // Held before the damping, which follows the cutoff it runs at.
        let cutoff = low_pass_hz.min(0.45 * sample_rate);
        Self::with_damping(cutoff, loss_damping(cutoff, sample_rate), high_pass_hz, sample_rate)
    }

    /// As [`LossCoefficients::new`], for a sound that does not pass the
    /// [`Saturation`]: a plain low-pass at Q 0.707, 3 dB down at
    /// `low_pass_hz` at every rate, with no make-up for an average.
    #[inline]
    fn plain(low_pass_hz: f32, high_pass_hz: f32, sample_rate: f32) -> Self {
        let cutoff = low_pass_hz.min(0.45 * sample_rate);
        Self::with_damping(cutoff, core::f32::consts::SQRT_2, high_pass_hz, sample_rate)
    }

    /// The two filters, with the low-pass at `cutoff`, already held.
    #[inline]
    fn with_damping(cutoff: f32, damping: f32, high_pass_hz: f32, sample_rate: f32) -> Self {
        Self {
            low_pass: svf::Coefficients::new(cutoff, damping, sample_rate),
            high_pass: one_pole::Coefficients::new(high_pass_hz, sample_rate),
        }
    }
}

/// The loss low-pass's damping at `sample_rate`, for a cutoff of `hz`.
/// The saturation's two-sample average is part of the loss: at low levels
/// it passes `cos(π f / f_s)` at f (Parker et al. 2016, section 4), so the
/// filter's Q is raised by its inverse, and the two together are 6 dB down
/// at the cutoff, as a Q of 0.5 alone is (delay-effect.md, rule 20). The
/// low-pass of a Svf passes `1 / damping` at its cutoff.
///
/// The damping is never below `sqrt(2)`, Q 0.707, the most a 12 dB/octave
/// low-pass takes with no peak. Above a quarter of the rate the full make-up
/// would need more, and at 0.45 f_s, where the cutoff is held, it would raise
/// the Q to 3.2 and lift the saturation's harmonics near the cutoff by about
/// 7 dB.
fn loss_damping(hz: f32, sample_rate: f32) -> f32 {
    (LOSS_DAMPING * (core::f32::consts::PI * hz / sample_rate).cos()).max(core::f32::consts::SQRT_2)
}

/// The state of a tape's loss: the treble a head cannot read, and the lowest
/// lows it cannot play.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Loss {
    low_pass: svf::Svf,
    high_pass: one_pole::OnePole,
}

impl Loss {
    /// A loss at rest.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears both filters.
    #[inline]
    pub fn reset(&mut self) {
        self.low_pass.reset();
        self.high_pass.reset();
    }

    /// Filters one sample: the low-pass, then the high-pass.
    #[inline]
    pub fn tick(&mut self, x: f32, coefficients: LossCoefficients) -> f32 {
        let low = self.low_pass.tick(x, coefficients.low_pass).low;
        self.high_pass.tick(low, coefficients.high_pass).high
    }
}

/// One pass through a tape: the [`Saturation`], then the [`Loss`]. It is the
/// Delay's Tape colour stage (delay-effect.md, rules 19 and 20).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stage {
    saturation: Saturation,
    loss: Loss,
}

impl Stage {
    /// A stage at rest.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears the saturation and the loss.
    #[inline]
    pub fn reset(&mut self) {
        self.saturation.reset();
        self.loss.reset();
    }

    /// Passes one sample. `x` must be finite.
    #[inline]
    pub fn tick(&mut self, x: f32, loss: LossCoefficients) -> f32 {
        self.loss.tick(self.saturation.tick(x), loss)
    }
}

/// What a tape's speed sets (tape.md, rule 8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speed {
    /// The loss's low-pass, in Hz, for [`LossCoefficients::new`].
    pub low_pass_hz: f32,
    /// The middle of the bump of the lows, in Hz.
    pub bump_hz: f32,
    /// The hiss's own low-pass, in Hz, where it is 3 dB down: what the
    /// playback head's gap leaves of noise that is already on the tape
    /// (tape.md, rules 8 and 13).
    pub hiss_low_pass_hz: f32,
    /// How much louder the hiss is than at 30 inches a second, in dB.
    pub hiss_db: f32,
}

/// The five speeds, slowest first: 1 7/8, 3 3/4, 7 1/2, 15, and 30 inches a
/// second. The values follow the theory's trend and are tuned by listening
/// (tape.md, rule 8).
pub const SPEEDS: [Speed; 5] = [
    Speed {
        low_pass_hz: 3_000.0,
        bump_hz: 50.0,
        hiss_low_pass_hz: 12_000.0,
        hiss_db: 8.0,
    },
    Speed {
        low_pass_hz: 6_000.0,
        bump_hz: 13.0,
        hiss_low_pass_hz: 20_000.0,
        hiss_db: 6.0,
    },
    Speed {
        low_pass_hz: 10_000.0,
        bump_hz: 25.0,
        hiss_low_pass_hz: 20_000.0,
        hiss_db: 4.0,
    },
    Speed {
        low_pass_hz: 15_000.0,
        bump_hz: 51.0,
        hiss_low_pass_hz: 20_000.0,
        hiss_db: 2.0,
    },
    Speed {
        low_pass_hz: 20_000.0,
        bump_hz: 102.0,
        hiss_low_pass_hz: 20_000.0,
        hiss_db: 0.0,
    },
];

impl Speed {
    /// The values `along` of the way to `to`, from 0 to 1: each frequency on
    /// a straight line in log frequency, and the hiss on one in dB (tape.md,
    /// rule 9). At 0 it is exactly `self`, and at 1 exactly `to`.
    #[inline]
    #[must_use]
    pub fn toward(self, to: Self, along: f32) -> Self {
        if along <= 0.0 {
            return self;
        }
        if along >= 1.0 {
            return to;
        }
        let log_line = |from: f32, to: f32| from * (to / from).powf(along);
        Self {
            low_pass_hz: log_line(self.low_pass_hz, to.low_pass_hz),
            bump_hz: log_line(self.bump_hz, to.bump_hz),
            hiss_low_pass_hz: log_line(self.hiss_low_pass_hz, to.hiss_low_pass_hz),
            hiss_db: self.hiss_db + along * (to.hiss_db - self.hiss_db),
        }
    }

    /// The loss at this speed. Its high-pass is the fall below the bump, two
    /// octaves under it (tape.md, rule 10).
    #[inline]
    pub fn loss(self, sample_rate: f32) -> LossCoefficients {
        LossCoefficients::new(self.low_pass_hz, self.bump_hz / 4.0, sample_rate)
    }

    /// The hiss's loss at this speed: brighter than the signal's, as the hiss
    /// meets only the playback head, with the same fall of the lows (tape.md,
    /// rule 13). It has no make-up for the [`Saturation`]'s average, which the
    /// hiss does not pass, so it is nearly as bright at every rate.
    #[inline]
    pub fn hiss_loss(self, sample_rate: f32) -> LossCoefficients {
        LossCoefficients::plain(self.hiss_low_pass_hz, self.bump_hz / 4.0, sample_rate)
    }

    /// The bump of the lows at this speed: a bell of `amount`, 0 to 1, times
    /// [`BUMP_MOST_DB`] (tape.md, rule 10).
    #[inline]
    pub fn bump(self, amount: f32) -> eq::Shape {
        debug_assert!((0.0..=1.0).contains(&amount), "amount {amount}");
        eq::Shape::Bell {
            hz: self.bump_hz,
            gain_db: BUMP_MOST_DB * amount,
            q: 1.0,
        }
    }
}

/// The most the bump lifts the lows, in dB.
pub const BUMP_MOST_DB: f32 = 6.0;

/// White noise even from -1 to 1 has an RMS level of `1 / √3`, so times this
/// its RMS level is 1. A hiss is `noise × HISS_FULL × its RMS level`, through
/// a [`Loss`]. The Tape module also scales it by the sample rate, to keep its
/// level where people hear (tape.md, rule 13).
pub const HISS_FULL: f32 = 1.732_050_8;

/// The most dropouts a second, while none runs.
const DROPOUTS_A_SECOND: f64 = 2.0;
/// The shortest and the longest dropout, in seconds.
const DROPOUT_SECONDS: (f32, f32) = (0.040, 0.250);
/// The shallowest and the deepest dropout, as shares of a whole lift, before
/// [`dropout_reach`].
const DROPOUT_DEPTHS: (f32, f32) = (0.4, 1.0);

/// How much of its depth a dropout has at `amount`: a quarter just above 0,
/// rising in a line to all of it at 40% (tape.md, rule 15).
fn dropout_reach(amount: f32) -> f32 {
    (0.25 + 1.875 * amount).min(1.0)
}

/// Seeded dropouts: short moments when the tape lifts off the head (tape.md,
/// rule 15). It gives how far the tape is lifted, 0 to 1, and [`Lift`] is
/// what that does to the sound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dropout {
    rng: Rng,
    /// The seed, kept for a reset.
    seed: u32,
    sample_rate: f32,
    /// The frame of the dropout that runs, from 1, or 0 when none does.
    frame: u32,
    /// Its length in frames.
    length: u32,
    /// Its depth.
    depth: f32,
}

impl Dropout {
    /// No dropout running, and the first to come drawn from `seed`.
    #[inline]
    pub fn new(seed: u32, sample_rate: f32) -> Self {
        Self {
            rng: Rng::new(seed),
            seed,
            sample_rate,
            frame: 0,
            length: 0,
            depth: 0.0,
        }
    }

    /// Starts again from the seed, with no dropout running.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new(self.seed, self.sample_rate);
    }

    /// Takes a new seed. A dropout that runs goes on to its end, so the sound
    /// does not step.
    #[inline]
    pub fn reseed(&mut self, seed: u32) {
        self.seed = seed;
        self.rng = Rng::new(seed);
    }

    /// How far the tape is lifted now, from 0 to 1, then one frame on. With
    /// no dropout running, one starts by a chance of `amount × 2` a second.
    /// `amount` is 0 to 1; at 0 none starts, and one that runs goes on to
    /// its end.
    #[inline]
    pub fn tick(&mut self, amount: f32) -> f32 {
        debug_assert!((0.0..=1.0).contains(&amount), "amount {amount}");
        if self.frame == 0 {
            // A whole number, because at 192 kHz the chance is about 1e-5,
            // near the step of an f32 draw. At an amount of 0
            // no word is below 0, so none starts.
            let chance = f64::from(amount) * DROPOUTS_A_SECOND / f64::from(self.sample_rate);
            if f64::from(self.rng.word()) >= (chance * 4_294_967_296.0).round() {
                return 0.0;
            }
            let within = |(least, most): (f32, f32), draw: f32| least + (most - least) * draw;
            let seconds = within(DROPOUT_SECONDS, self.rng.draw());
            self.length = ((seconds * self.sample_rate).round() as u32).max(1);
            self.depth = dropout_reach(amount) * within(DROPOUT_DEPTHS, self.rng.draw());
        }
        self.frame += 1;
        if self.frame >= self.length {
            self.frame = 0;
            return 0.0;
        }
        let turn = core::f32::consts::TAU * self.frame as f32 / self.length as f32;
        self.depth * 0.5 * (1.0 - turn.cos())
    }
}

/// The low-pass of a lift at rest, in Hz.
const LIFT_REST_HZ: f32 = 20_000.0;
/// The low-pass of a whole lift, as a share of the speed's own low-pass.
const LIFT_SHARE: f32 = 0.125;
/// How much quieter a whole lift is, in dB.
const LIFT_DB: f32 = -18.0;

/// What a tape lifted off its head loses: the treble first, then the level
/// (tape.md, rule 15).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiftCoefficients {
    low_pass: svf::Coefficients,
    gain: f32,
}

impl LiftCoefficients {
    /// The loss at a lift of `lifted`, 0 to 1, of a tape whose own low-pass is
    /// at `low_pass_hz`. The treble goes first: the lift's low-pass moves by
    /// `e (2 - e)` of the way, on a line in log frequency, from 20 kHz, held
    /// at 0.45 of `sample_rate`, down to an eighth of `low_pass_hz`. The level
    /// follows by `e²` of -18 dB. It costs a tangent and two powers, so a
    /// caller computes it only while the lift moves.
    #[inline]
    pub fn new(lifted: f32, low_pass_hz: f32, sample_rate: f32) -> Self {
        debug_assert!((0.0..=1.0).contains(&lifted), "lifted {lifted}");
        debug_assert!(low_pass_hz > 0.0, "low-pass {low_pass_hz} Hz");
        let top = LIFT_REST_HZ.min(0.45 * sample_rate);
        let bottom = (LIFT_SHARE * low_pass_hz).min(top);
        let hz = top * (bottom / top).powf(lifted * (2.0 - lifted));
        Self {
            low_pass: svf::Coefficients::new(hz, core::f32::consts::SQRT_2, sample_rate),
            gain: db_to_gain(LIFT_DB * lifted * lifted),
        }
    }
}

/// The filter's state of a tape that lifts. It runs on every frame, also at
/// rest, so a dropout starts with no step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Lift {
    low_pass: svf::Svf,
}

impl Lift {
    /// A lift at rest.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears the filter.
    #[inline]
    pub fn reset(&mut self) {
        self.low_pass.reset();
    }

    /// Passes one sample.
    #[inline]
    pub fn tick(&mut self, x: f32, coefficients: LiftCoefficients) -> f32 {
        self.low_pass.tick(x, coefficients.low_pass).low * coefficients.gain
    }
}

#[cfg(test)]
mod tests;
