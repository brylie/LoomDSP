//! Hard sync: a wave whose own phase restarts each time another phase, the
//! master, wraps, with little aliasing.
//!
//! A restart can fall anywhere inside a sample, and the wave jumps from
//! wherever it was to wherever it starts. [`edge_fraction`] finds where in the
//! sample the master wrapped. [`Synced`] then makes the plain wave, jumps and
//! all, many times per sample, with the restart at its own place between the
//! samples, and filters the whole of it down with a [`Decimator`].
//!
//! Nothing in this depends on the wave. A jump, a corner, and a smooth wave
//! cut part way all go the same way, so any [`Wave`] can be synced. It says its
//! value at a phase, and whether it jumps between two phases.
//!
//! The filter makes the wave [`DELAY`] samples late. The aliasing that is left
//! comes from harmonics too high even for the raised rate. The figures are in
//! `docs/design/dsp-algorithms.md`.
//!
//! Background: oversampling is textbook practice. The restart's place in the
//! sample: E. Brandt, "Hard Sync Without Aliasing", ICMC 2001, section 4.2. The
//! rest is from first principles. See `docs/learn/hard-sync.md`.
//!
//! ```
//! use kudelma_dsp::hard_sync::{Shape, Synced, edge_fraction};
//! use kudelma_dsp::phase::Phasor;
//!
//! let (master_step, own_step) = (Phasor::step_for(220.0, 48_000.0), Phasor::step_for(594.0, 48_000.0));
//! let (mut master, mut slave) = (Phasor::new(), Synced::new());
//! let mut previous = master.tick(master_step);
//! slave.tick(&Shape::Saw, own_step, None);
//! for _ in 0..1_000 {
//!     let now = master.tick(master_step);
//!     // A caller finds the wrap with kudelma-core's `WrapDetector`.
//!     let edge = ((now - previous).abs() > 0.5).then(|| edge_fraction(previous, now));
//!     assert!(slave.tick(&Shape::Saw, own_step, edge).abs() <= 2.0);
//!     previous = now;
//! }
//! ```

use crate::additive::sine;
use crate::decimate::Decimator;
use crate::phase::shortest_step;

pub use crate::decimate::DELAY;

/// A wave a [`Synced`] can play: any wave read from a phase. The four basic
/// shapes are [`Shape`]; a sum of partials or a phase-modulated sine is
/// another. It is called several times per sample with no allocation, and
/// [`Synced::tick`] is generic over the wave, so the calls are static.
pub trait Wave {
    /// The wave at `t`, from 0 up to but not including 1, with no band limit.
    fn value(&self, t: f64) -> f64;

    /// Whether the wave has a jump of its own between the phases `from` and
    /// `to`, less than a cycle apart and not wrapped. A `true` costs time and
    /// changes nothing else, and a missed jump is made too coarsely. A corner
    /// is not a jump.
    #[inline]
    fn jumps(&self, _from: f64, _to: f64) -> bool {
        false
    }
}

/// The shapes of [`crate::oscillator`], as a [`Wave`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// A sine, as [`crate::oscillator::sine`].
    Sine,
    /// A rising saw, as [`crate::saw_table::SawTable::saw`]: -1 at phase 0, near 1 at
    /// the end of the cycle.
    Saw,
    /// A triangle lined up with the sine, as [`crate::oscillator::triangle`].
    Triangle,
    /// A pulse, as [`crate::saw_table::SawTable::pulse`]: 1 up to `width`, then -1.
    /// `width` must be above 0 and below 1.
    Pulse {
        /// Where the pulse falls, from 0 to 1.
        width: f32,
    },
}

impl Wave for Shape {
    #[inline]
    fn value(&self, t: f64) -> f64 {
        match *self {
            Self::Sine => sine(t),
            Self::Saw => 2.0 * t - 1.0,
            Self::Triangle => 4.0 * (wrap(t - 0.25) - 0.5).abs() - 1.0,
            Self::Pulse { width } => {
                if t < f64::from(width) {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }

    #[inline]
    fn jumps(&self, from: f64, to: f64) -> bool {
        let wraps = from.floor() != to.floor();
        match *self {
            Self::Sine | Self::Triangle => false,
            Self::Saw => wraps,
            Self::Pulse { width } => {
                let width = f64::from(width);
                wraps || (from - width).floor() != (to - width).floor()
            }
        }
    }
}

/// How long before `now` the master wrapped, as a share of a sample, from 0
/// up to but not including 1. Call it on a frame where the master wrapped,
/// which kudelma-core's `WrapDetector` finds. A rising master wrapped when it
/// passed 1, so the time since is `now / step`; a falling one wrapped when it
/// passed 0, so the time since is `(1 - now) / step`. Both phases must lie
/// from 0 up to but not including 1.
#[inline]
#[must_use]
pub fn edge_fraction(previous: f32, now: f32) -> f32 {
    let step = shortest_step(now, previous);
    if step <= 0.0 {
        return 0.0;
    }
    let rising = now < previous;
    let since = if rising { now } else { 1.0 - now };
    (since / step).clamp(0.0, 1.0f32.next_down())
}

/// A wave read from a phase that restarts at a master's wrap, made
/// faster than the sample rate and filtered down. It plays [`DELAY`] samples
/// late.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Synced {
    /// The phase of the last sample, from 0 up to but not including 1.
    phase: f64,
    /// Whether a sample has been made since the reset.
    started: bool,
    /// The filter down to the sample rate.
    filter: Decimator,
}

impl Synced {
    /// A wave at phase 0, with silence before it.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Back to phase 0, as new.
    #[inline]
    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.started = false;
        self.filter.reset();
    }

    /// Goes on from a sample some other code read at `phase`, as if this had
    /// made `wave` up to it at `step` per sample: a caller that switches to
    /// sync mid-note keeps its phase, and the filter starts full. A jump inside
    /// those few samples is made with one point a cell, so fade in from here.
    #[inline]
    pub fn resume<W: Wave>(&mut self, wave: &W, phase: f64, step: f64) {
        self.filter.prefill(|before| wave.value(wrap(phase - before * step)));
        self.phase = wrap(phase);
        self.started = true;
    }

    /// The phase of the last sample.
    #[inline]
    #[must_use]
    pub fn phase(&self) -> f64 {
        self.phase
    }

    /// The next sample of `wave`, on a phase this keeps, moving `step` per
    /// sample, from `-MAX_STEP` to `MAX_STEP` of [`crate::phase`]. `edge` is
    /// `Some(late)` on a sample where the master wrapped, `late` from
    /// [`edge_fraction`]: the phase restarts at 0 at the edge and has moved
    /// `late * step` by now. The first sample after a reset is at phase 0.
    #[inline]
    pub fn tick<W: Wave>(&mut self, wave: &W, step: f64, edge: Option<f32>) -> f32 {
        let (now, edge) = match edge {
            _ if !self.started => (0.0, None),
            Some(late) => (f64::from(late) * step, Some(late)),
            None => (self.phase + step, None),
        };
        self.tick_at(wave, now, step, edge)
    }

    /// The next sample of `wave`, read at `now`, a phase the caller keeps:
    /// an oscillator's own phase with its phase modulation added, say. `step`
    /// is how far that phase moved since the last sample, signed. On a sample
    /// with a restart, `edge` says how long before it the restart fell, and
    /// `step` is the speed on both sides of it: the phase left the last
    /// sample at that speed, and came to `now` at it. The first sample after a
    /// reset reads `now` as if the phase had come to it by `step`.
    ///
    /// The wave is drawn from the last sample's phase to `now` whatever
    /// `step` says, so two samples always join. `step` only says how many
    /// whole turns lie between them, so it need not be exact.
    #[inline]
    pub fn tick_at<W: Wave>(&mut self, wave: &W, now: f64, step: f64, edge: Option<f32>) -> f32 {
        let from = if self.started { self.phase } else { now - step };
        let edge = edge.filter(|_| self.started);
        self.phase = wrap(now);
        self.started = true;
        if let Some(late) = edge {
            let late = f64::from(late);
            return self.filter.fill_fine(|before| {
                wave.value(wrap(if before <= late {
                    now - step * before
                } else {
                    from + step * (1.0 - before)
                }))
            });
        }
        let moved = now - from;
        let moved = moved - (moved - step).round();
        let at = |before: f64| wave.value(wrap(from + moved * (1.0 - before)));
        if wave.jumps(from, from + moved) {
            self.filter.fill_fine(at)
        } else {
            self.filter.fill_smooth(at)
        }
    }
}

/// `x - floor(x)`, from 0 up to but not including 1, in `f64`.
#[inline]
fn wrap(x: f64) -> f64 {
    let wrapped = x - x.floor();
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

#[cfg(test)]
mod tests;
