//! A sine whose frequency sweeps from a start to an end
//! (docs/design/sound-sources.md, Swept sine).
//!
//! An exponential sweep spends the same time on each octave: at position `p`
//! from 0 to 1, its frequency is `start × (end / start)^p` (A. Farina,
//! "Simultaneous Measurement of Impulse Response and Distortion with a
//! Swept-Sine Technique", 108th AES Convention, 2000). A linear sweep spends
//! the same time on each hertz: `start + (end − start) × p` (J. O. Smith,
//! *Mathematics of the Discrete Fourier Transform*, 2nd ed., 2007, the linear
//! chirp).
//!
//! The wave is `sin(2π φ)`, and its phase `φ` rises by the frequency over the
//! sample rate each frame. It is summed frame by frame, not taken from
//! Farina's closed form, so a change of position, curve, or setting changes
//! only the frequency and the wave never jumps.
//!
//! ```
//! use kudelma_dsp::sweep::{Curve, Repeat, Sweep};
//!
//! let mut sweep = Sweep::new();
//! let (start, end, rate) = (20.0, 20_000.0, 48_000.0);
//! let step = 1.0 / (2.0 * rate); // a sweep of 2 seconds
//! let first = sweep.tick(start, end, Curve::Exponential, Repeat::Loop, step, rate);
//! assert_eq!(first.value, 0.0); // it starts at a zero crossing
//! assert_eq!(first.hz, 20.0);
//! ```

use crate::phase::MAX_STEP;
use std::f64::consts::TAU;

/// How the frequency moves between the start and the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    /// Equal time for each octave.
    Exponential,
    /// Equal time for each hertz.
    Linear,
}

/// What the own position does when it reaches the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    /// Starts again from the start.
    Loop,
    /// Holds the end until the next zero crossing, then falls silent.
    Once,
}

/// Where the sweep is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Stage {
    /// Sweeping.
    #[default]
    Running,
    /// Past the end of a Once sweep, waiting for a zero crossing.
    Finishing,
    /// Silent after a Once sweep, until a restart.
    Silent,
}

/// One frame of a sweep.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tick {
    /// The wave, from -1 to 1.
    pub value: f32,
    /// True on the frame the sweep reaches its end.
    pub done: bool,
    /// The frequency the wave plays on this frame, in hertz: held at
    /// [`MAX_STEP`] of the rate, as the wave is.
    pub hz: f64,
}

/// A swept sine: an own position through the sweep, and the wave's phase.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sweep {
    /// The own position, from 0 to 1.
    position: f64,
    /// The last position a cable gave, to find its wrap, or `None` before
    /// the first.
    cable: Option<f64>,
    /// The wave's phase, from 0 up to but not including 1.
    wave: f64,
    stage: Stage,
}

/// The frequency at position `p` (0 to 1) of a sweep from `start` to `end`
/// hertz. Both must be above 0 for the exponential curve.
#[inline]
pub fn frequency(start: f64, end: f64, curve: Curve, p: f64) -> f64 {
    match curve {
        Curve::Exponential => start * (end / start).powf(p),
        Curve::Linear => start + (end - start) * p,
    }
}

impl Sweep {
    /// A sweep at its start, with the wave at phase 0.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts the sweep again from its start. The wave keeps its phase, so
    /// it does not step; after a silent Once it starts from phase 0.
    #[inline]
    pub fn restart(&mut self) {
        self.position = 0.0;
        if self.stage == Stage::Silent {
            self.wave = 0.0;
        }
        self.stage = Stage::Running;
    }

    /// The own position, from 0 to 1.
    #[inline]
    pub fn position(&self) -> f64 {
        self.position
    }

    /// One frame on the own position, which then moves on by `step` (one
    /// over the sweep's length in frames).
    #[inline]
    pub fn tick(&mut self, start: f64, end: f64, curve: Curve, repeat: Repeat, step: f64, rate: f64) -> Tick {
        match self.stage {
            Stage::Silent => Tick {
                value: 0.0,
                done: false,
                hz: heard(end, rate),
            },
            Stage::Finishing => {
                let value = self.wave_value();
                let before = self.wave;
                let hz = self.advance(end, rate);
                // A whole or half cycle passed: the next frame is at a zero
                // crossing, so the wave stops there.
                if half_cycles(self.wave) != half_cycles(before) || self.wave < before {
                    self.stage = Stage::Silent;
                    self.wave = 0.0;
                }
                Tick { value, done: false, hz }
            }
            Stage::Running => {
                let value = self.wave_value();
                let hz = self.advance(frequency(start, end, curve, self.position), rate);
                self.position += step;
                let done = self.position >= 1.0;
                if done {
                    match repeat {
                        Repeat::Loop => {
                            // Carry what passed 1, so each sweep keeps its
                            // length at any sample rate.
                            self.position -= self.position.floor();
                        }
                        Repeat::Once => {
                            self.position = 1.0;
                            self.stage = Stage::Finishing;
                        }
                    }
                }
                Tick { value, done, hz }
            }
        }
    }

    /// One frame at `position` from a cable, wrapped to 0 to 1. The own
    /// position holds. `done` is true when the cable wraps: a jump of more
    /// than half in either direction, so a phase running backward wraps too.
    /// On the first frame it is true only at position 0. This is the shared
    /// rule of `kudelma_core::signal::WrapDetector` (phase-and-cycles.md).
    #[inline]
    pub fn tick_at(&mut self, start: f64, end: f64, curve: Curve, position: f64, rate: f64) -> Tick {
        let p = position - position.floor();
        let done = match self.cable {
            Some(last) => (p - last).abs() > 0.5,
            None => p == 0.0,
        };
        self.cable = Some(p);
        if self.stage == Stage::Silent {
            self.wave = 0.0;
        }
        self.stage = Stage::Running;
        let value = self.wave_value();
        let hz = self.advance(frequency(start, end, curve, p), rate);
        Tick { value, done, hz }
    }

    /// The wave at its phase now.
    #[inline]
    fn wave_value(&self) -> f32 {
        (TAU * self.wave).sin() as f32
    }

    /// Moves the wave's phase on by one frame at `hz`, held below half the
    /// sample rate, and returns the frequency it moved at.
    #[inline]
    fn advance(&mut self, hz: f64, rate: f64) -> f64 {
        let step = (hz / rate).clamp(0.0, MAX_STEP);
        let next = self.wave + if step.is_nan() { 0.0 } else { step };
        self.wave = next - next.floor();
        heard(hz, rate)
    }
}

/// The frequency the wave plays for `hz`: held at [`MAX_STEP`] of the
/// rate, as `Sweep::advance` holds its step.
#[inline]
fn heard(hz: f64, rate: f64) -> f64 {
    hz.min(rate * MAX_STEP)
}

/// How many half cycles of the wave lie below phase `wave`.
#[inline]
fn half_cycles(wave: f64) -> u8 {
    u8::from(wave >= 0.5)
}

#[cfg(test)]
mod tests;
