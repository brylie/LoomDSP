//! One reader for the four basic shapes, and a blend of two of them.
//!
//! An oscillator that can change its shape while it plays needs two things.
//! The new shape must know the phase step on its first sample, so its band
//! limit is right at once. And the change must fade, because two shapes
//! rarely stand at the same height. [`Shaped`] keeps the last phase and the
//! last width, which is all any of the shapes remembers, so every shape can
//! go on from any other. [`Blended`] is a weighted sum of two shapes at one
//! phase. It is also a [`Wave`], so hard sync makes the sum in one run.
//!
//! From first principles. The gains come from [`crate::blend::MemberFade`].
//!
//! ```
//! use kudelma_dsp::blend::{Law, MemberFade};
//! use kudelma_dsp::oscillator::{Basic, Blended, Shaped};
//! use kudelma_dsp::phase::Phasor;
//! use kudelma_dsp::saw_table::SawTable;
//!
//! let table = SawTable::new();
//! let step = Phasor::step_for(110.0, 48_000.0);
//! let (mut phasor, mut osc) = (Phasor::new(), Shaped::new());
//! // Playing a sine, then 240 samples of fade to a saw.
//! let mut fade = MemberFade::new(240, Basic::Sine as usize);
//! for _ in 0..500 {
//!     let blend = fade.tick_with(Basic::Saw as usize, Law::Linear);
//!     osc.tick(&table, &Blended::new(blend, 0.5), phasor.tick(step));
//! }
//! assert!(!fade.is_fading());
//! ```

use super::{sine, triangle};
use crate::blend::Blend;
use crate::hard_sync::{Shape, Wave};
use crate::phase::{shortest_step, wrap};
use crate::saw_table::SawTable;

/// The four basic shapes, in the order a list shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basic {
    /// A sine: [`sine`].
    Sine,
    /// A triangle lined up with the sine: [`triangle`].
    Triangle,
    /// A rising saw: [`SawTable::saw`].
    Saw,
    /// A pulse: [`SawTable::pulse`].
    Pulse,
}

impl Basic {
    /// Every shape, in the order of their numbers.
    pub const ALL: [Self; 4] = [Self::Sine, Self::Triangle, Self::Saw, Self::Pulse];

    /// The shape with this number; one past the end gives the last.
    #[inline]
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Sine,
            1 => Self::Triangle,
            2 => Self::Saw,
            _ => Self::Pulse,
        }
    }

    /// The same shape for hard sync. Only a pulse reads `width`.
    #[inline]
    fn synced(self, width: f32) -> Shape {
        match self {
            Self::Sine => Shape::Sine,
            Self::Triangle => Shape::Triangle,
            Self::Saw => Shape::Saw,
            Self::Pulse => Shape::Pulse { width },
        }
    }
}

/// A weighted sum of two basic shapes at one phase, for one sample of a
/// fade between them. With no fade running it is one shape alone, bit for
/// bit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blended {
    from: Basic,
    to: Basic,
    gain_from: f32,
    gain_to: f32,
    width: f32,
}

impl Blended {
    /// The shapes and gains of `blend`, whose members are the numbers of
    /// [`Basic`]. `width` is the pulse's, above 0 and below 1. Give it on
    /// every sample, whatever the shape, so a pulse that comes in knows how
    /// its falling edge moved.
    #[inline]
    #[must_use]
    pub fn new(blend: Blend, width: f32) -> Self {
        Self {
            from: Basic::from_index(blend.from),
            to: Basic::from_index(blend.to),
            gain_from: blend.gain_from,
            gain_to: blend.gain_to,
            width,
        }
    }

    /// True when only one shape plays.
    #[inline]
    fn is_one(&self) -> bool {
        self.from == self.to
    }
}

impl Wave for Blended {
    #[inline]
    fn value(&self, t: f64) -> f64 {
        let to = self.to.synced(self.width).value(t);
        if self.is_one() {
            return to;
        }
        let from = self.from.synced(self.width).value(t);
        f64::from(self.gain_from) * from + f64::from(self.gain_to) * to
    }

    #[inline]
    fn jumps(&self, from: f64, to: f64) -> bool {
        self.to.synced(self.width).jumps(from, to) || (!self.is_one() && self.from.synced(self.width).jumps(from, to))
    }
}

/// Reads any of the four shapes, or a blend of two, and works out the phase
/// step. Each shape gives the same samples as its own reader,
/// [`super::Saw`], [`super::Pulse`], or [`super::Triangle`], bit for bit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shaped {
    previous: f32,
    width: f32,
}

impl Default for Shaped {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl Shaped {
    /// A reader at phase 0, as if the width had been 0.5.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self {
            previous: 0.0,
            width: 0.5,
        }
    }

    /// Back to phase 0 at `width`.
    #[inline]
    pub fn reset(&mut self, width: f32) {
        *self = Self { previous: 0.0, width };
    }

    /// The value of `wave` at `phase`, which wraps to 0 to 1.
    #[inline]
    pub fn tick(&mut self, table: &SawTable, wave: &Blended, phase: f32) -> f32 {
        let t = wrap(phase);
        let last = core::mem::replace(
            self,
            Self {
                previous: t,
                width: wave.width,
            },
        );
        let to = last.read(table, wave.to, t, wave.width);
        if wave.is_one() {
            return to;
        }
        wave.gain_from * last.read(table, wave.from, t, wave.width) + wave.gain_to * to
    }

    /// One shape at `t`, from 0 to 1, with the step from the phase and the
    /// width this holds.
    #[inline]
    fn read(self, table: &SawTable, shape: Basic, t: f32, width: f32) -> f32 {
        if shape == Basic::Sine {
            return sine(t);
        }
        let step = shortest_step(t, self.previous);
        match shape {
            Basic::Triangle => triangle(t, step),
            Basic::Pulse => {
                // A width that moves makes the falling edge run at its own
                // speed, and both edges take the band limit of the faster
                // one, as `super::Pulse` does.
                let fall = shortest_step(wrap(t - width), wrap(self.previous - self.width));
                table.pulse(t, width, step.max(fall))
            }
            Basic::Saw | Basic::Sine => table.saw(t, step),
        }
    }
}

#[cfg(test)]
mod tests;
