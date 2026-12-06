//! A spring: two feedback loops per side, each with a long cascade of
//! stretched all-passes that bends every echo into a chirp (reverb.md,
//! rule 17).
//!
//! Source: J. Parker, "Efficient Dispersion Generation Structures for Spring
//! Reverb Emulation", EURASIP Journal on Advances in Signal Processing, 2011,
//! article 646134: section 2 and Figures 2 and 3 (the loops, the minus sign at
//! each sum, the output after the cascade), eq. 3 (the cascade), eq. 4 (its
//! group delay), and sections 3.2 and 3.3 (f_C, and the high loop's negative
//! coefficient).

use crate::delay::DelayLine;
use crate::echo::soft_limit;
use crate::filter::butterworth_dampings;
use crate::filter::svf::{Coefficients, Svf};
use crate::random::Drift;

/// Products smaller than this are written as 0, so a tail that has died away
/// never holds denormals (delay.md, rule 9).
const FLUSH: f32 = 1e-20;

/// How many stages a cascade's chain runs before the value it passes on is
/// flushed. A value just above [`FLUSH`] shrinks by at most 0.6 a stage, and
/// 0.6^64 times 1e-20 is still far above the smallest normal `f32`, so no
/// value shrinks into a subnormal as it passes along a chain.
const FLUSH_EVERY: usize = 64;

/// `x`, or 0 if it is too small to matter.
#[inline(always)]
fn flushed(x: f32) -> f32 {
    if x.abs() < FLUSH { 0.0 } else { x }
}

/// The transition frequency f_C, where the low loop's chirps have their
/// longest delay, in Hz (rule 17).
pub const TRANSITION_HZ: f64 = 4500.0;

/// The low loop's all-pass coefficient: above 0, so the group delay peaks at
/// f_C (rule 17).
pub const LOW_COEFFICIENT: f32 = 0.6;

/// The low loop's number of stretched all-passes (rule 17).
pub const LOW_STAGES: usize = 80;

/// The high loop's all-pass coefficient: below 0, so its longest delay is at
/// the lowest frequencies (Parker, section 3.3).
pub const HIGH_COEFFICIENT: f32 = -0.6;

/// The high loop's number of all-passes, at every rate (rule 17).
pub const HIGH_STAGES: usize = 40;

/// The gain at which each loop is fed: 1/16, so its writes stay below the
/// soft limit's knee (rule 17).
pub const INPUT_GAIN: f32 = 1.0 / 16.0;

/// The gain on each loop's output, which undoes the input's 1/16.
pub const OUTPUT_GAIN: f32 = 16.0;

/// The high loop's level in the output: -20 dB (rule 17).
pub const HIGH_LEVEL: f32 = 0.1;

/// The sections of the 8th-order Butterworth low-pass after the low loop.
pub const LOW_PASS_SECTIONS: usize = 4;

/// The low loop, the first of a side's two.
pub const LOW: usize = 0;

/// The high loop, the second of a side's two.
pub const HIGH: usize = 1;

/// The stretch k that puts the low loop's first group-delay peak, at
/// `ω = π / k`, nearest f_C: `round(f_s / (2 f_C))`, at least 1 (rule 17).
#[inline]
#[must_use]
pub fn stretch(sample_rate: f64) -> usize {
    ((sample_rate / (2.0 * TRANSITION_HZ)).round() as usize).max(1)
}

/// The frequency the low loop's chirps peak at for a whole stretch:
/// `f_s / (2 k)`. Within 10% of 4.5 kHz at the usual rates (rule 17).
#[inline]
#[must_use]
pub fn transition(sample_rate: f64) -> f64 {
    sample_rate / (2.0 * stretch(sample_rate) as f64)
}

/// The high loop's stretch at `sample_rate`: `round(f_s / 48 kHz)`, at
/// least 1. Its delay curve over 0 to 24 kHz is then the same at 48, 96, and
/// 192 kHz, and at 88.2 kHz the same as at 44.1 kHz; its repeats lie above
/// 24 kHz (rule 17).
#[inline]
#[must_use]
pub fn high_stretch(sample_rate: f64) -> usize {
    ((sample_rate / 48_000.0).round() as usize).max(1)
}

/// A cascade of first-order all-passes, each stretched by k:
/// `A(z^k)^M` with `A(z^k) = (a + z⁻ᵏ) / (1 + a z⁻ᵏ)` (Parker, eq. 3). Each
/// stage keeps every frequency's level and delays each by its own time, so a
/// click comes out as a chirp. All stages share one k, so they share one
/// place in their memories.
#[derive(Debug, Clone, PartialEq)]
pub struct Cascade {
    /// The all-pass coefficient a.
    coefficient: f32,
    /// The stretch k.
    stretch: usize,
    /// The last k values of `v = x - a v[n-k]` of every stage, place after
    /// place: one row of every stage's value for each of the k places, so a
    /// frame works through one row in order.
    memory: Box<[f32]>,
    /// Where in each stage's k values the next frame reads and writes.
    place: usize,
}

impl Cascade {
    /// Allocates `stages` all-passes of coefficient `coefficient`, each
    /// stretched by `stretch` (at least 1).
    #[inline]
    #[must_use]
    pub fn new(coefficient: f32, stretch: usize, stages: usize) -> Self {
        let stretch = stretch.max(1);
        Self {
            coefficient,
            stretch,
            memory: vec![0.0; stretch * stages].into_boxed_slice(),
            place: 0,
        }
    }

    /// The number of all-passes.
    #[inline]
    #[must_use]
    pub fn stages(&self) -> usize {
        self.memory.len() / self.stretch
    }

    /// The group delay at `omega` radians a sample, in samples:
    /// `D(ω) = k M (1 - a²) / (1 + 2a cos(ωk) + a²)` (Parker, eq. 4).
    #[inline]
    #[must_use]
    pub fn delay_at(&self, omega: f64) -> f64 {
        let a = f64::from(self.coefficient);
        let k = self.stretch as f64;
        k * self.stages() as f64 * (1.0 - a * a) / (1.0 + 2.0 * a * (omega * k).cos() + a * a)
    }

    /// Clears every stage.
    #[inline]
    pub fn reset(&mut self) {
        self.memory.fill(0.0);
        self.place = 0;
    }

    /// Takes over `other`'s memory, with no allocation. False, with nothing
    /// changed, when the two differ in coefficient, stretch, or stages.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        if self.coefficient != other.coefficient
            || self.stretch != other.stretch
            || self.memory.len() != other.memory.len()
        {
            return false;
        }
        self.memory.copy_from_slice(&other.memory);
        self.place = other.place;
        true
    }

    /// The bytes the stages hold on the heap.
    #[inline]
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        core::mem::size_of_val(&*self.memory)
    }

    /// One sample through every stage. Each runs `v = x - a v[n-k]` and gives
    /// `a v + v[n-k]`. A value too small to matter is written as 0, and the
    /// value passed on is flushed every [`FLUSH_EVERY`] stages, so the
    /// cascade never stores a subnormal, and no value shrinks into one as it
    /// passes along. If the
    /// output is not finite, every stage is cleared and 0 comes out. Only a
    /// value near the range of an `f32` can overflow, and a stored value that
    /// did makes the output not finite when its place is read again, k
    /// frames later at most, so nothing bad stays in the memory.
    #[inline]
    pub fn tick(&mut self, input: f32) -> f32 {
        let (a, rest) = (self.coefficient, self.rest());
        let mut x = input;
        for (n, chunk) in self.row().chunks_mut(FLUSH_EVERY).enumerate() {
            if n > 0 {
                x = flushed(x);
            }
            x = chunk.iter_mut().fold(x, |x, cell| stage(a, rest, cell, x));
        }
        self.finish(x)
    }

    /// `1 - a²`, the weight [`stage`] gives a stage's old value.
    #[inline]
    fn rest(&self) -> f32 {
        1.0 - self.coefficient * self.coefficient
    }

    /// Every stage's value at this frame's place, in stage order.
    #[inline]
    fn row(&mut self) -> &mut [f32] {
        let stages = self.memory.len() / self.stretch;
        &mut self.memory[self.place * stages..(self.place + 1) * stages]
    }

    /// Ends a frame whose last stage gave `x`: moves to the next place, and
    /// clears every stage and gives 0 if `x` is not finite.
    #[inline]
    fn finish(&mut self, x: f32) -> f32 {
        self.place = if self.place + 1 == self.stretch {
            0
        } else {
            self.place + 1
        };
        if !x.is_finite() {
            self.reset();
            return 0.0;
        }
        x
    }
}

/// One stretched all-pass of coefficient `a` on `x`, whose value from k
/// frames ago is in `cell`: stores `v = x - a v[n-k]` and gives
/// `a v + v[n-k]`, written as `a x + (1 - a²) v[n-k]` with `rest = 1 - a²`.
/// That is the same sum, but the chain from stage to stage then waits on
/// one multiply and one add, since the second product needs no `x`. The
/// stored value is flushed here; the one passed on is flushed only every
/// [`FLUSH_EVERY`] stages, so the flush stays out of that chain too.
#[inline(always)]
fn stage(a: f32, rest: f32, cell: &mut f32, x: f32) -> f32 {
    let old = *cell;
    let v = x - a * old;
    *cell = if v.abs() < FLUSH { 0.0 } else { v };
    a * x + rest * old
}

// The low cascade has exactly two stages for each of the high cascade's,
// so [`cascades_together`] can run them as one loop.
const _: () = assert!(LOW_STAGES == 2 * HIGH_STAGES);

/// Both sides' low and high cascades for one frame. Each step of one loop
/// runs two low stages and one high stage on each side, so four independent
/// chains of stages run together from the first stage to the last. The
/// values passed on are flushed where [`Cascade::tick`] flushes them, so the
/// result is the same as each cascade's own [`Cascade::tick`], bit for bit.
#[inline]
fn cascades_together(loops: &mut [[Loop; 2]; 2], inputs: [[f32; 2]; 2]) -> [[f32; 2]; 2] {
    let [[low_l, high_l], [low_r, high_r]] = loops;
    let (a_low, rest_low) = (low_l.cascade.coefficient, low_l.cascade.rest());
    let (a_high, rest_high) = (high_l.cascade.coefficient, high_l.cascade.rest());
    let (low_rows_l, low_rows_r) = (low_l.cascade.row(), low_r.cascade.row());
    let (high_rows_l, high_rows_r) = (high_l.cascade.row(), high_r.cascade.row());
    debug_assert_eq!(low_rows_l.len(), 2 * high_rows_l.len());
    let (low_pairs_l, _) = low_rows_l.as_chunks_mut::<2>();
    let (low_pairs_r, _) = low_rows_r.as_chunks_mut::<2>();
    let mut low = [inputs[0][LOW], inputs[1][LOW]];
    let mut high = [inputs[0][HIGH], inputs[1][HIGH]];
    // A low flush falls every FLUSH_EVERY / 2 steps, so the steps run in
    // pieces of that many, with no test inside a piece.
    const PIECE: usize = FLUSH_EVERY / 2;
    let pieces = low_pairs_l
        .chunks_mut(PIECE)
        .zip(low_pairs_r.chunks_mut(PIECE))
        .zip(high_rows_l.chunks_mut(PIECE).zip(high_rows_r.chunks_mut(PIECE)));
    for (n, ((piece_ll, piece_lr), (piece_hl, piece_hr))) in pieces.enumerate() {
        if n > 0 {
            low = low.map(flushed);
            if (n * PIECE).is_multiple_of(FLUSH_EVERY) {
                high = high.map(flushed);
            }
        }
        let steps = piece_ll
            .iter_mut()
            .zip(piece_lr.iter_mut())
            .zip(piece_hl.iter_mut().zip(piece_hr.iter_mut()));
        for ((pair_l, pair_r), (cell_hl, cell_hr)) in steps {
            let [first_l, second_l] = pair_l;
            let [first_r, second_r] = pair_r;
            low = [
                stage(a_low, rest_low, first_l, low[0]),
                stage(a_low, rest_low, first_r, low[1]),
            ];
            high = [
                stage(a_high, rest_high, cell_hl, high[0]),
                stage(a_high, rest_high, cell_hr, high[1]),
            ];
            low = [
                stage(a_low, rest_low, second_l, low[0]),
                stage(a_low, rest_low, second_r, low[1]),
            ];
        }
    }
    [
        [low_l.cascade.finish(low[0]), high_l.cascade.finish(high[0])],
        [low_r.cascade.finish(low[1]), high_r.cascade.finish(high[1])],
    ]
}

/// One feedback loop, in Parker's Figure 2 order: the input minus the
/// feedback enters the cascade, the cascade's output is limited and written
/// into the round-trip delay, and the delay's output, through the damping
/// low-pass and times the gain, is the next feedback. The loop's output is
/// its write.
#[derive(Debug, Clone, PartialEq)]
pub struct Loop {
    cascade: Cascade,
    line: DelayLine,
    damping: Svf,
}

impl Loop {
    /// A loop with `cascade` and a round trip of up to `longest` samples.
    #[inline]
    #[must_use]
    pub fn new(cascade: Cascade, longest: usize) -> Self {
        Self {
            cascade,
            line: DelayLine::with_samples(longest),
            damping: Svf::new(),
        }
    }

    /// The loop's cascade.
    #[inline]
    #[must_use]
    pub fn cascade(&self) -> &Cascade {
        &self.cascade
    }

    /// The longest round trip the loop can take, in samples.
    #[inline]
    #[must_use]
    pub fn longest(&self) -> usize {
        self.line.max_samples()
    }

    /// The value written last, the loop's last output.
    #[inline]
    #[must_use]
    pub fn newest(&self) -> f32 {
        self.line.newest()
    }

    /// Clears the cascade, the delay, and the damping.
    #[inline]
    pub fn reset(&mut self) {
        self.cascade.reset();
        self.line.reset();
        self.damping.reset();
    }

    /// Takes over `other`'s state, with no allocation. False, with nothing
    /// changed, when the two were made differently.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        let fits = self.cascade.heap_bytes() == other.cascade.heap_bytes()
            && self.line.heap_bytes() == other.line.heap_bytes();
        if !fits || !self.cascade.copy_from(&other.cascade) {
            return false;
        }
        self.damping = other.damping;
        self.line.copy_from(&other.line)
    }

    /// The bytes the loop holds on the heap.
    #[inline]
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        self.cascade.heap_bytes() + self.line.heap_bytes()
    }

    /// One sample: `input` minus `gain` times the damped read at `round_trip`
    /// samples goes through the cascade, and its output, soft-limited, is
    /// written and returned. The feedback is subtracted (rule 17), so the
    /// loop's gain at 0 Hz is `1 / (1 + gain)`.
    #[inline]
    pub fn tick(&mut self, input: f32, round_trip: f64, gain: f32, damping: Coefficients) -> f32 {
        let fed = self.feed(input, round_trip, gain, damping);
        let passed = self.cascade.tick(fed);
        self.store(passed)
    }

    /// The first part of [`Loop::tick`]: `input` minus the feedback, what
    /// the cascade takes. A value too small to matter is given as 0, since
    /// the cascade flushes what it passes on only every [`FLUSH_EVERY`]
    /// stages, and a tiny value would shrink into subnormals before that.
    #[inline]
    fn feed(&mut self, input: f32, round_trip: f64, gain: f32, damping: Coefficients) -> f32 {
        let read = self.line.read(round_trip);
        let damped = self.damping.tick(read, damping).low;
        let mut feedback = gain * damped;
        if feedback.abs() < FLUSH {
            feedback = 0.0;
        }
        let fed = input - feedback;
        if fed.abs() < FLUSH { 0.0 } else { fed }
    }

    /// The last part of [`Loop::tick`]: the cascade's output, soft-limited,
    /// written and returned.
    #[inline]
    fn store(&mut self, passed: f32) -> f32 {
        let mut write = soft_limit(passed);
        if write.abs() < FLUSH {
            write = 0.0;
        }
        self.line.write(write);
        write
    }
}

/// What the spring reads and how it filters, for one frame, by side then by
/// loop ([`LOW`], [`HIGH`]). The caller changes it only when a value it
/// depends on moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringSettings {
    /// Each loop's round trip in samples, gliding, without its modulation.
    pub round_trips: [[f64; 2]; 2],
    /// Each loop's gain, `10^(-3 T_loop / decay)`, below 1.
    pub gains: [[f32; 2]; 2],
    /// The damping low-pass inside every loop.
    pub damping: Coefficients,
    /// The peak of the modulation, in samples.
    pub depth: f64,
}

/// Both sides of a spring: on each, a low loop whose output passes an
/// 8th-order Butterworth low-pass at f_C, and a high loop mixed in at
/// -20 dB, each round trip moved by its own [`Drift`] (rule 17).
#[derive(Debug, Clone, PartialEq)]
pub struct Spring {
    /// Each side's two loops.
    loops: [[Loop; 2]; 2],
    /// Each side's low-pass after its low loop.
    low_pass: [[Svf; LOW_PASS_SECTIONS]; 2],
    low_pass_coefficients: [Coefficients; LOW_PASS_SECTIONS],
    /// Each loop's random motion, a new value every 0.5 s.
    drifts: [[Drift; 2]; 2],
}

/// How often each loop's drift draws a new value, in seconds (rule 17).
pub const DRIFT_SECONDS: f64 = 0.5;

impl Spring {
    /// Allocates both sides' loops at `sample_rate`, each round trip for up to
    /// `longest[side][loop]` samples, with `seeds[side][loop]` for each drift.
    #[inline]
    #[must_use]
    pub fn new(sample_rate: f64, longest: [[usize; 2]; 2], seeds: [[u32; 2]; 2]) -> Self {
        let rate = sample_rate as f32;
        let cutoff = transition(sample_rate) as f32;
        let loops = core::array::from_fn(|side| {
            [
                Loop::new(
                    Cascade::new(LOW_COEFFICIENT, stretch(sample_rate), LOW_STAGES),
                    longest[side][LOW],
                ),
                Loop::new(
                    Cascade::new(HIGH_COEFFICIENT, high_stretch(sample_rate), HIGH_STAGES),
                    longest[side][HIGH],
                ),
            ]
        });
        Self {
            loops,
            low_pass: [[Svf::new(); LOW_PASS_SECTIONS]; 2],
            low_pass_coefficients: butterworth_dampings::<LOW_PASS_SECTIONS>()
                .map(|damping| Coefficients::new(cutoff, damping, rate)),
            drifts: seeds.map(|seeds| seeds.map(|seed| Drift::new(seed, DRIFT_SECONDS, rate))),
        }
    }

    /// One loop, by side and by loop ([`LOW`], [`HIGH`]).
    #[inline]
    #[must_use]
    pub fn loop_at(&self, side: usize, which: usize) -> &Loop {
        &self.loops[side][which]
    }

    /// Clears every loop and filter, and starts every drift again.
    #[inline]
    pub fn reset(&mut self) {
        self.loops.iter_mut().flatten().for_each(Loop::reset);
        self.low_pass.iter_mut().flatten().for_each(Svf::reset);
        self.drifts.iter_mut().flatten().for_each(Drift::reset);
    }

    /// Takes over `other`'s state, with no allocation. False, with nothing
    /// changed, when any loop was made differently: every loop is compared
    /// before the first is copied.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        let same = self
            .loops
            .iter()
            .flatten()
            .zip(other.loops.iter().flatten())
            .all(|(a, b)| {
                a.cascade.coefficient == b.cascade.coefficient
                    && a.cascade.stretch == b.cascade.stretch
                    && a.cascade.memory.len() == b.cascade.memory.len()
                    && a.line.heap_bytes() == b.line.heap_bytes()
            });
        if !same || self.low_pass_coefficients != other.low_pass_coefficients {
            return false;
        }
        // Every loop fits, so every copy succeeds.
        for (a, b) in self.loops.iter_mut().flatten().zip(other.loops.iter().flatten()) {
            a.copy_from(b);
        }
        self.low_pass = other.low_pass;
        self.drifts = other.drifts;
        true
    }

    /// The bytes the spring holds on the heap.
    #[inline]
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        self.loops.iter().flatten().map(Loop::heap_bytes).sum()
    }

    /// One frame. Each side's input is fed to its two loops at 1/16. Returns
    /// each side's wet signal: 16 times the low loop's output through the
    /// low-pass, plus 16 times the high loop's output at -20 dB. A loop's
    /// output holds at most 2, so `|wet| ≤ 16 × 2 × (1.75 + 0.1) = 59.2`.
    #[inline]
    pub fn tick(&mut self, input: [f32; 2], settings: &SpringSettings) -> [f32; 2] {
        let fed: [[f32; 2]; 2] = core::array::from_fn(|side| {
            let x = INPUT_GAIN * input[side];
            core::array::from_fn(|which| {
                let moved = settings.depth * self.drifts[side][which].tick();
                self.loops[side][which].feed(
                    x,
                    settings.round_trips[side][which] + moved,
                    settings.gains[side][which],
                    settings.damping,
                )
            })
        });
        let passed = cascades_together(&mut self.loops, fed);
        let mut wet = [0.0; 2];
        for (side, out) in wet.iter_mut().enumerate() {
            let outputs: [f32; 2] = core::array::from_fn(|which| self.loops[side][which].store(passed[side][which]));
            let low = self.low_pass[side]
                .iter_mut()
                .zip(self.low_pass_coefficients)
                .fold(outputs[LOW], |y, (section, coefficients)| {
                    section.tick(y, coefficients).low
                });
            *out = OUTPUT_GAIN * (low + HIGH_LEVEL * outputs[HIGH]);
        }
        wet
    }
}

#[cfg(test)]
mod tests;
