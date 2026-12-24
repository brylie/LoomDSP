//! The feedback delay network: eight lines, their absorption filters, the
//! matrix, and slow modulation (reverb.md, rules 5, 10 to 12, 15, and 16).

use super::{Absorption, LEFT_SIGNS, LINES, MOST_INTEGRATOR_GAIN, OUTPUT_GAIN, RIGHT_SIGNS, mix};
use crate::delay::{Allpass, DelayLine};
use crate::echo::soft_limit;
use crate::filter::svf::{Coefficients, Svf};
use core::f64::consts::{FRAC_1_SQRT_2, TAU};

/// Products smaller than this are written as 0, so a tail that has died away
/// never holds denormals (delay.md, rule 9).
const FLUSH: f32 = 1e-20;

/// What the network reads and how it filters, for one frame. The caller
/// changes it only when a value it depends on moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Each line's length in samples, gliding, without its modulation.
    pub lengths: [f64; LINES],
    /// Each line's in-line all-pass length in samples, gliding.
    pub inline_lengths: [f64; LINES],
    /// The in-line all-passes' gain.
    pub inline_gain: f32,
    /// The peak of the modulation, in samples.
    pub depth: f64,
    /// Each line's gain g′, times the 1/√2 of the matrix.
    gains: [f32; LINES],
    /// Each line's low-pass.
    filters: [Coefficients; LINES],
    /// Whether the low-pass is heard. At damping 0 it is not, but it still
    /// runs, so damping leaving 0 does not step.
    low_pass: bool,
    /// Each line's modulation step: the cosine and sine of its angle a frame.
    turns: [(f64, f64); LINES],
}

impl Default for Settings {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl Settings {
    /// Lines of 2 samples, silent, with no modulation.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self {
            lengths: [2.0; LINES],
            inline_lengths: [2.0; LINES],
            inline_gain: 0.0,
            depth: 0.0,
            gains: [0.0; LINES],
            filters: [Coefficients::from_gain(MOST_INTEGRATOR_GAIN as f32, super::BUTTERWORTH); LINES],
            low_pass: false,
            turns: [(1.0, 0.0); LINES],
        }
    }

    /// Sets line `line`'s absorption. Every line has a low-pass or none, so
    /// the last call decides for all.
    #[inline]
    pub fn set_absorption(&mut self, line: usize, absorption: &Absorption) {
        self.gains[line] = (absorption.gain * FRAC_1_SQRT_2) as f32;
        self.filters[line] = absorption.coefficients();
        self.low_pass = absorption.integrator_gain.is_some();
    }

    /// Line `line`'s gain g′ as set, with the matrix's 1/√2 taken out again.
    #[inline]
    #[must_use]
    pub fn gain(&self, line: usize) -> f64 {
        f64::from(self.gains[line]) / FRAC_1_SQRT_2
    }

    /// Sets line `line`'s modulation rate. Its phase runs on, so the read
    /// never jumps.
    #[inline]
    pub fn set_rate(&mut self, line: usize, hz: f64, sample_rate: f64) {
        let angle = TAU * hz / sample_rate;
        self.turns[line] = (angle.cos(), angle.sin());
    }
}

/// Eight delay lines in a loop through an orthogonal matrix. Each line's read
/// is filtered by its absorption, mixed, and written back with the input
/// through the soft limit. The late output takes the reads with the signs of
/// two rows of the 8 × 8 Hadamard matrix (rule 5).
#[derive(Debug, Clone, PartialEq)]
pub struct Fdn {
    lines: [DelayLine; LINES],
    inline: [Allpass; LINES],
    filters: [Svf; LINES],
    /// Each line's modulation, a point on the unit circle.
    sines: [(f64, f64); LINES],
}

impl Fdn {
    /// Allocates line i for up to `longest[i]` samples and its in-line
    /// all-pass for up to `longest_inline[i]`. The caller adds the
    /// modulation's depth to a line's longest length, so a read never clamps.
    #[inline]
    #[must_use]
    pub fn new(longest: [usize; LINES], longest_inline: [usize; LINES]) -> Self {
        Self {
            lines: longest.map(DelayLine::with_samples),
            inline: longest_inline.map(Allpass::with_samples),
            filters: [Svf::new(); LINES],
            sines: Self::first_sines(),
        }
    }

    /// Line i's modulation starts at `i / 8` of a cycle (rule 12).
    fn first_sines() -> [(f64, f64); LINES] {
        core::array::from_fn(|i| {
            let angle = TAU * i as f64 / LINES as f64;
            (angle.cos(), angle.sin())
        })
    }

    /// Clears every line, all-pass, and filter, and starts the modulation
    /// again.
    #[inline]
    pub fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::reset);
        self.reset_inline();
        self.filters.iter_mut().for_each(Svf::reset);
        self.sines = Self::first_sines();
    }

    /// Clears the in-line all-passes alone, for a stage coming in (rule 14).
    #[inline]
    pub fn reset_inline(&mut self) {
        self.inline.iter_mut().for_each(Allpass::reset);
    }

    /// Takes over `other`'s state, with no allocation. False when the two
    /// were made with different lengths.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        let fits = self.heap_bytes() == other.heap_bytes()
            && self
                .lines
                .iter()
                .zip(&other.lines)
                .all(|(a, b)| a.heap_bytes() == b.heap_bytes())
            && self
                .inline
                .iter()
                .zip(&other.inline)
                .all(|(a, b)| a.heap_bytes() == b.heap_bytes());
        if !fits {
            return false;
        }
        for (a, b) in self.lines.iter_mut().zip(&other.lines) {
            a.copy_from(b);
        }
        for (a, b) in self.inline.iter_mut().zip(&other.inline) {
            a.copy_from(b);
        }
        self.filters = other.filters;
        self.sines = other.sines;
        true
    }

    /// The bytes the lines and all-passes hold on the heap.
    #[inline]
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        self.lines.iter().map(DelayLine::heap_bytes).sum::<usize>()
            + self.inline.iter().map(Allpass::heap_bytes).sum::<usize>()
    }

    /// The longest delay line `line` can read, in samples.
    #[inline]
    #[must_use]
    pub fn longest(&self, line: usize) -> usize {
        self.lines[line].max_samples()
    }

    /// The longest delay line `line`'s in-line all-pass can take, in samples.
    #[inline]
    #[must_use]
    pub fn longest_inline(&self, line: usize) -> usize {
        self.inline[line].max_samples()
    }

    /// The sample written last into line `line`.
    #[inline]
    #[must_use]
    pub fn newest(&self, line: usize) -> f32 {
        self.lines[line].newest()
    }

    /// One frame. `input` is each side's signal for the network, already
    /// scaled and diffused: the left enters the even lines and the right the
    /// odd ones. `inline_share` is the in-line all-passes' share, from 0 (left
    /// out) to 1: each takes √s on its input and on its output, so with the
    /// rest passed straight it acts as `(1 - s) + s × A` (rule 14). Returns
    /// the late part of each side. A debug build asserts that `inline_share`
    /// is in 0 to 1.
    #[inline]
    pub fn tick(&mut self, input: [f32; 2], settings: &Settings, inline_share: f32) -> [f32; 2] {
        debug_assert!((0.0..=1.0).contains(&inline_share), "inline share {inline_share}");
        let root = inline_share.sqrt();
        let rest = 1.0 - inline_share;
        let mut absorbed = [0.0; LINES];
        let mut late = [0.0; 2];
        for (j, value) in absorbed.iter_mut().enumerate() {
            let (cos, sin) = self.sines[j];
            let (turn_cos, turn_sin) = settings.turns[j];
            let (next_cos, next_sin) = (cos * turn_cos - sin * turn_sin, sin * turn_cos + cos * turn_sin);
            // One step of Newton's method toward radius 1, so rounding never
            // grows or shrinks the sine.
            let radius = 1.5 - 0.5 * (next_cos * next_cos + next_sin * next_sin);
            self.sines[j] = (next_cos * radius, next_sin * radius);

            let read = self.lines[j].read(settings.lengths[j] + settings.depth * sin);
            late[0] += LEFT_SIGNS[j] * read;
            late[1] += RIGHT_SIGNS[j] * read;
            let mut x = read;
            if inline_share > 0.0 {
                x = rest * read
                    + root * self.inline[j].tick(root * read, settings.inline_lengths[j], settings.inline_gain);
            }
            let filtered = self.filters[j].tick(x, settings.filters[j]);
            let low = filtered.low;
            // With no input the filter's state would shrink into
            // subnormals and stay there, so it is cleared once its input is
            // 0 and its outputs are below `FLUSH` (rule 16).
            if x == 0.0 && filtered.low.abs() < FLUSH && filtered.band.abs() < FLUSH {
                self.filters[j].reset();
            }
            if settings.low_pass {
                x = low;
            }
            *value = settings.gains[j] * x;
        }
        let mixed = mix(absorbed);
        for (i, (line, feedback)) in self.lines.iter_mut().zip(mixed).enumerate() {
            let mut write = soft_limit(input[i % 2] + feedback);
            if write.abs() < FLUSH {
                write = 0.0;
            }
            line.write(write);
        }
        [late[0] * OUTPUT_GAIN, late[1] * OUTPUT_GAIN]
    }
}

#[cfg(test)]
mod tests;
