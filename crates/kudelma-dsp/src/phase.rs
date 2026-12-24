//! A phase generator: a ramp from 0 to 1 that drives the shapes in
//! [`crate::oscillator`].
//!
//! Keeping time apart from wave shape lets one ramp drive any shape, and lets a
//! caller bend time before it becomes sound. The phase is an `f64`, because
//! adding a small `f32` step to a phase near 1 would round, and the pitch would
//! drift. This is plain accumulation, from first principles.
//!
//! See `docs/learn/phase-and-cycles.md`.
//!
//! ```
//! use kudelma_dsp::oscillator::sine;
//! use kudelma_dsp::phase::Phasor;
//!
//! let step = Phasor::step_for(440.0, 48_000.0);
//! let mut phasor = Phasor::new();
//! let first = sine(phasor.tick(step));
//! assert_eq!(first, 0.0);
//! assert!(phasor.phase() > 0.0);
//! assert_eq!(kudelma_dsp::phase::wrap(1.25), 0.25);
//! ```

pub mod warp;

/// A value as a place in the cycle: `x - floor(x)`, from 0 up to but not
/// including 1. NaN and infinity give NaN, so a caller that keeps the result in
/// its state must check first. An oscillator shape need not: it keeps no value
/// past the next good phase.
///
/// A tiny negative value rounds up to exactly 1, which is not a place in the
/// cycle, so that gives 0. The two are the same point of the cycle.
#[inline]
pub fn wrap(x: f32) -> f32 {
    let wrapped = x - x.floor();
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

/// How far the phase moved from `previous` to `phase`, the shorter way round
/// the cycle: `min(dt, 1 - dt)` with `dt = wrap(phase - previous)`, from 0 to
/// 1/2. Each phase is wrapped first, so two finite phases far apart cannot
/// overflow the difference. A falling phase wraps to a `dt` near 1, so its step is `1 - dt`. A
/// band-limited shape reads its frequency from it (`docs/design/oscillators.md`,
/// rule 7).
#[inline]
#[must_use]
pub fn shortest_step(phase: f32, previous: f32) -> f32 {
    let dt = wrap(wrap(phase) - wrap(previous));
    dt.min(1.0 - dt)
}

/// The last place in the cycle: the largest `f32` below 1. A phase from 0 up to
/// but not including 1 is held here where rounding would give exactly 1, so a
/// wave never reads the place past its end.
pub const LAST: f32 = 1.0f32.next_down();

/// How far `count` is through a cycle of `of` steps, as a phase: the smallest
/// `f32` that is not below `count / of`, held at [`LAST`]. `of` 0 gives 0.
///
/// Rounding to the nearest `f32` is not enough when something then reads the
/// phase in steps. Three of 7 steps, rounded down, times 7 is a little below 3,
/// so the reader is still on step 2. Rounded up, `floor(phase * of)` is `count`
/// again, and a reader that fires at a point fires on that point's frame, not
/// one late.
///
/// It is exact while `of` is below 2^29, over three hours of frames at 48 kHz:
/// the 24 bits of the `f32` and the 29 bits of `of` fit in an `f64`. Above that
/// it can be the next `f32` either way. From first principles.
///
/// ```
/// use kudelma_dsp::phase::{LAST, fraction};
///
/// assert_eq!(fraction(1, 4), 0.25);
/// assert_eq!((fraction(3, 7) * 7.0).floor(), 3.0);
/// assert_eq!(fraction(4, 4), LAST);
/// ```
#[inline]
pub fn fraction(count: u64, of: u64) -> f32 {
    if of == 0 {
        return 0.0;
    }
    let (count, of) = (count as f64, of as f64);
    let near = (count / of) as f32;
    let up = if f64::from(near) * of < count {
        near.next_up()
    } else {
        near
    };
    up.min(LAST)
}

/// The largest phase step per sample: just under half a cycle, the Nyquist
/// frequency. A frequency above it cannot be heard as itself anyway.
///
/// Not exactly 0.5: the phase would then read 0, 0.5, 0, 0.5, and no step would
/// be more than half a cycle, so nothing watching the ramp could tell a wrap
/// from a step. At 0.49 every wrap is a jump of 0.51, clear of `f32` rounding.
pub const MAX_STEP: f64 = 0.49;

/// A running phase, from 0 up to but not including 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Phasor {
    phase: f64,
}

impl Phasor {
    /// Creates a phasor at phase 0.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// The phase step per sample for a frequency, from `-MAX_STEP` to
    /// [`MAX_STEP`]. A negative frequency runs the phase backward.
    ///
    /// The limit also keeps a bad value out of the state: `inf - floor(inf)` is
    /// NaN, and the phase would then stay NaN for good. NaN gives a step of 0,
    /// so the phase stops.
    #[inline]
    #[expect(
        clippy::manual_clamp,
        reason = "`clamp` measured 13% slower here; see the comment in the body"
    )]
    pub fn step_for(hz: f32, sample_rate: f32) -> f64 {
        let step = f64::from(hz) / f64::from(sample_rate);
        if step.is_nan() {
            0.0
        } else {
            // `min` and `max`, not `clamp`: this runs per sample in a feedback
            // loop, and `clamp` measured 13% slower on the whole of
            // `fm-feedback.ron`.
            step.min(MAX_STEP).max(-MAX_STEP)
        }
    }

    /// The phase now.
    #[inline]
    pub fn phase(&self) -> f64 {
        self.phase
    }

    /// Moves the phase on by `step`, wrapping it to 0 to 1. `step` must be
    /// finite, which any value from [`Phasor::step_for`] is.
    #[inline]
    pub fn advance(&mut self, step: f64) {
        debug_assert!(step.is_finite(), "step {step}");
        self.phase += step;
        self.phase -= self.phase.floor();
    }

    /// Sets the phase, wrapped to 0 to 1. A phase that is not finite gives
    /// 0, so a bad value never reaches the state.
    #[inline]
    pub fn set(&mut self, phase: f64) {
        self.phase = if phase.is_finite() { phase - phase.floor() } else { 0.0 };
        // `x - floor(x)` rounds up to 1 for a tiny negative `x`.
        if self.phase >= 1.0 {
            self.phase = 0.0;
        }
    }

    /// Back to phase 0.
    #[inline]
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Returns the phase now, then moves on by `step`. So the first sample
    /// after a reset is exactly 0.
    #[inline]
    pub fn tick(&mut self, step: f64) -> f32 {
        let phase = self.phase as f32;
        self.advance(step);
        phase
    }
}

#[cfg(test)]
mod tests;
