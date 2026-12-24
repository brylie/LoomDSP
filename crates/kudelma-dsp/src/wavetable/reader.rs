//! Reading a wavetable at a phase and a position, without aliasing
//! (`docs/design/wavetables.md`, rules 1 to 3, 10 to 12, and 14).
//!
//! - **The level pick.** The reader takes the phase step, the shorter way round
//!   the cycle, and picks the first level whose top harmonic stays below half
//!   the sample rate at that step. It mixes that level with the next one up, by
//!   a weight that moves in a straight line with the logarithm of the step.
//!   Both levels are free of aliasing, so the top of the band dips a little as
//!   the weight moves.
//! - **Within a frame,** the reader is the 4-point Catmull-Rom cubic. Between
//!   two frames, it is a straight crossfade by position.
//! - **A new table** is seen by its id. The reader holds its last output and
//!   ramps from it to the new table over [`RAMP_SECONDS`], one equal step a
//!   sample, as a cable change does: the first sample of the ramp is the held
//!   value. The first table after `reset` plays at once, and so does a table
//!   that replaces a value that is not finite.
//!
//! The level pick, the strict blend, and the level lengths have no published
//! source that we could open. The research snapshot
//! `docs/research/2026-12-wavetable-aliasing.md` measured them, and the tests
//! check the aliasing and the gain of the top harmonics.
//!
//! ```
//! use kudelma_dsp::wavetable::levels::{LevelBuilder, UPPER_SAMPLES};
//! use kudelma_dsp::wavetable::reader::{Reader, TableView};
//!
//! let frame: Vec<f32> = (0..2_048).map(|n| (std::f32::consts::TAU * n as f32 / 2_048.0).sin()).collect();
//! let mut levels = vec![0.0; UPPER_SAMPLES];
//! LevelBuilder::new(2_048).build(&frame, &mut levels);
//! let table = TableView::stored(&frame, &levels, 1).unwrap();
//! let mut reader = Reader::new(48_000.0);
//! // A still phase reads the frame as stored.
//! assert_eq!(reader.tick(&table, 0.25, 0.0), frame[512]);
//! ```

use super::levels::{ALL_SAMPLES, FRAME, LEVELS, UPPER_SAMPLES, offset};
use crate::interpolate::catmull_rom;
use crate::phase::{shortest_step, wrap};

/// How long a new table takes to fade in, in seconds.
pub const RAMP_SECONDS: f32 = 0.005;

/// The top level, a sine.
const TOP_LEVEL: usize = LEVELS.len() - 1;

/// The largest step at which each level is free of aliasing: its top harmonic
/// then moves half a cycle a sample.
const STOPS: [f32; LEVELS.len()] = stops();

/// `1 / start` for each level pair `a`, `a + 1`, where `start` is the step at
/// which the pair begins: where level `a - 1` stops, and for level 0 a step
/// `h(1) / h(0)` below where level 0 stops (rule 10).
const INVERSE_STARTS: [f32; TOP_LEVEL] = inverse_starts();

/// `1 / ln(end / start)` for each level pair: the span of its weight, in the
/// logarithm of the step. `end / start` is `h(a - 1) / h(a)`, and for level 0
/// `h(0) / h(1)`. A test checks each against its logarithm.
const INVERSE_SPANS: [f32; TOP_LEVEL] = [
    2.884501,
    2.884501,
    2.8862798,
    2.884501,
    2.8862798,
    2.884501,
    2.8862798,
    2.83913,
    2.9331827,
    2.83913,
    2.9331827,
    2.6688483,
    3.1401737,
    2.6688483,
    3.1401737,
    2.127643,
    4.48142,
    std::f32::consts::LOG2_E,
];

/// [`STOPS`]: `0.5 / h(a)` for each level.
const fn stops() -> [f32; LEVELS.len()] {
    let mut all = [0.0; LEVELS.len()];
    let mut level = 0;
    while level < LEVELS.len() {
        all[level] = 0.5 / LEVELS[level].top as f32;
        level += 1;
    }
    all
}

/// [`INVERSE_STARTS`]: `2·h(a - 1)`, and for level 0 `2·h(0)² / h(1)`.
const fn inverse_starts() -> [f32; TOP_LEVEL] {
    let mut all = [0.0; TOP_LEVEL];
    all[0] = 2.0 * (LEVELS[0].top * LEVELS[0].top) as f32 / LEVELS[1].top as f32;
    let mut level = 1;
    while level < TOP_LEVEL {
        all[level] = 2.0 * LEVELS[level - 1].top as f32;
        level += 1;
    }
    all
}

/// Where each level starts in a frame's slice that holds level 0.
const WITH_LEVEL_0: [usize; LEVELS.len()] = offsets(true);
/// Where each level starts in a frame's slice that holds levels 1 to 18 only.
const WITHOUT_LEVEL_0: [usize; LEVELS.len()] = offsets(false);

/// [`offset`] of every level. Level 0 has none in a slice without it.
const fn offsets(with_level_0: bool) -> [usize; LEVELS.len()] {
    let mut all = [0; LEVELS.len()];
    let mut level = 1;
    while level < LEVELS.len() {
        all[level] = offset(level, with_level_0);
        level += 1;
    }
    all
}

/// A table and its levels, borrowed for one block. Level 0 of each frame and
/// its levels above 0 can sit in different slices: a stored frame of 2,048 is
/// its own level 0.
#[derive(Debug, Clone, Copy)]
pub struct TableView<'a> {
    /// Level 0 of every frame, one after another.
    level_0: &'a [f32],
    /// Samples from one frame's level 0 to the next frame's.
    level_0_stride: usize,
    /// The levels of every frame.
    levels: &'a [f32],
    /// Samples from one frame's levels to the next frame's.
    stride: usize,
    /// Where each level starts within one frame's levels.
    offsets: &'static [usize; LEVELS.len()],
    /// The number of frames, at least 1.
    frames: usize,
    /// Says which table this is. Another id is another table.
    id: u64,
}

impl<'a> TableView<'a> {
    /// A table of frames of 2,048 samples: `original` holds the frames, which
    /// are their own level 0, and `levels` holds levels 1 to 18 of each, as
    /// [`LevelBuilder`](super::levels::LevelBuilder) writes them. `None` when
    /// the two do not hold the same whole number of frames, at least one.
    #[inline]
    #[must_use]
    pub fn stored(original: &'a [f32], levels: &'a [f32], id: u64) -> Option<Self> {
        let frames = original.len() / FRAME;
        let fits = frames > 0 && original.len() == frames * FRAME && levels.len() == frames * UPPER_SAMPLES;
        fits.then_some(Self {
            level_0: original,
            level_0_stride: FRAME,
            levels,
            stride: UPPER_SAMPLES,
            offsets: &WITHOUT_LEVEL_0,
            frames,
            id,
        })
    }

    /// A table whose `levels` hold levels 0 to 18 of each frame: a frame
    /// resized from another length, or a built-in table. `None` when they do
    /// not hold a whole number of frames, at least one.
    #[inline]
    #[must_use]
    pub fn resized(levels: &'a [f32], id: u64) -> Option<Self> {
        let frames = levels.len() / ALL_SAMPLES;
        let fits = frames > 0 && levels.len() == frames * ALL_SAMPLES;
        fits.then_some(Self {
            level_0: levels,
            level_0_stride: ALL_SAMPLES,
            levels,
            stride: ALL_SAMPLES,
            offsets: &WITH_LEVEL_0,
            frames,
            id,
        })
    }

    /// The number of frames.
    #[inline]
    #[must_use]
    pub fn frames(&self) -> usize {
        self.frames
    }

    /// The table's id.
    #[inline]
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Level `level` of frame `frame` at phase `t`, from 0 to 1, through the
    /// cubic.
    fn read(&self, level: usize, frame: usize, t: f32) -> f32 {
        let length = LEVELS[level].length;
        let start = if level == 0 {
            frame * self.level_0_stride
        } else {
            frame * self.stride + self.offsets[level]
        };
        let samples = &self.levels_of(level)[start..start + length];
        let mask = length - 1;
        let x = t * length as f32;
        let whole = x.floor();
        let i = whole as usize;
        let at = |k: usize| samples[k & mask];
        let fraction = x - whole;
        // On a sample the cubic gives that sample, but its weights can
        // overflow for samples near the largest float: read it as it is.
        if fraction == 0.0 {
            return at(i);
        }
        catmull_rom(at(i.wrapping_sub(1)), at(i), at(i + 1), at(i + 2), fraction)
    }

    /// The slice that holds `level`.
    fn levels_of(&self, level: usize) -> &'a [f32] {
        if level == 0 { self.level_0 } else { self.levels }
    }
}

/// Reads a wavetable, one sample at a time. Its state is the last phase, the
/// table it reads, and the ramp to a new table; it holds no memory of its own,
/// so a copy takes all of it over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reader {
    /// The last phase read, from 0 to 1.
    last: f32,
    /// True after `reset`, until the first sample: that sample's step is 0, and
    /// its table plays with no ramp.
    fresh: bool,
    /// The id of the table it read last.
    id: u64,
    /// The last output.
    out: f32,
    /// The output the ramp starts from.
    held: f32,
    /// Samples left in the ramp, 0 when there is none.
    left: u32,
    /// Samples in a ramp.
    ramp: u32,
}

impl Reader {
    /// A reader for an engine at `sample_rate`, which must be above 0.
    #[inline]
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self::new_with_ramp((RAMP_SECONDS * sample_rate).round().max(1.0) as u32)
    }

    /// Back to the state of `new`: the next phase has a step of 0, and the next
    /// table plays at once.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new_with_ramp(self.ramp);
    }

    /// A reader with ramps of `ramp` samples.
    fn new_with_ramp(ramp: u32) -> Self {
        Self {
            last: 0.0,
            fresh: true,
            id: 0,
            out: 0.0,
            held: 0.0,
            left: 0,
            ramp,
        }
    }

    /// Whether the output is ramping to a new table.
    #[inline]
    #[must_use]
    pub fn is_ramping(&self) -> bool {
        self.left > 0
    }

    /// The level pick for a phase `step` from 0 to 1/2: the first level `a`
    /// whose top harmonic times the step is at most 1/2, and the weight, from
    /// 0 to 1, of level `a + 1` in the mix. A step of 0, below 0, or not a
    /// number plays level 0, and a step of 1/4 or more plays the top level, a
    /// sine.
    #[inline]
    #[must_use]
    pub fn pick(step: f32) -> (usize, f32) {
        if step.is_nan() || step <= 0.0 {
            return (0, 0.0);
        }
        if step >= STOPS[TOP_LEVEL - 1] {
            return (TOP_LEVEL, 0.0);
        }
        let mut level = 0;
        while level < TOP_LEVEL - 1 && step > STOPS[level] {
            level += 1;
        }
        if step >= STOPS[level] {
            return (level, 1.0);
        }
        let weight = (step * INVERSE_STARTS[level]).ln() * INVERSE_SPANS[level];
        (level, weight.clamp(0.0, 1.0))
    }

    /// The wave of `table` at `phase` and `position`. `phase` wraps to 0 to 1.
    /// One that is not a number reads as 0, at level 0, and the last phase
    /// becomes 0: the next good phase then makes one large step, which reads a
    /// higher level for that sample. `position` is held
    /// to 0 to 1: 0 is the first frame, 1 the last, and between them the two
    /// nearest frames are mixed.
    #[inline]
    pub fn tick(&mut self, table: &TableView<'_>, phase: f32, position: f32) -> f32 {
        let t = wrap(phase);
        let (t, step) = if t.is_nan() {
            (0.0, 0.0)
        } else if self.fresh {
            (t, 0.0)
        } else {
            (t, shortest_step(t, self.last))
        };
        self.last = t;
        let (level, weight) = Self::pick(step);
        let value = mixed(table, level, weight, t, position);
        if table.id != self.id {
            // A held value that is not finite would only spread a broken value
            // into the new table, so the table switches at once (live patching,
            // rule 9).
            if !self.fresh && self.out.is_finite() {
                self.held = self.out;
                self.left = self.ramp;
            } else {
                // A ramp that was running when the output broke ends too.
                self.left = 0;
            }
            self.id = table.id;
        }
        self.fresh = false;
        let out = if self.left > 0 {
            let done = self.ramp - self.left;
            self.left -= 1;
            if done == 0 {
                self.held
            } else {
                let t = done as f32 * (1.0 / self.ramp as f32);
                // The two-weight form cannot overflow for finite values of
                // opposite sign, and the clamp catches the one rounding step
                // that two same-sign values near the largest float can take
                // past it (ADR-0037).
                (self.held * (1.0 - t) + value * t).clamp(f32::MIN, f32::MAX)
            }
        } else {
            value
        };
        self.out = out;
        out
    }
}

/// Frame `frame` of `table` at phase `t`, with level `level` and level
/// `level + 1` mixed by `weight`.
fn blended(table: &TableView<'_>, level: usize, weight: f32, frame: usize, t: f32) -> f32 {
    if weight <= 0.0 {
        table.read(level, frame, t)
    } else if weight >= 1.0 {
        table.read(level + 1, frame, t)
    } else {
        let low = table.read(level, frame, t);
        low + weight * (table.read(level + 1, frame, t) - low)
    }
}

/// `table` at phase `t`, with its two levels mixed by `weight`, and its two
/// frames nearest `position` mixed by their distance.
fn mixed(table: &TableView<'_>, level: usize, weight: f32, t: f32, position: f32) -> f32 {
    let last = table.frames - 1;
    let position = if position.is_nan() {
        0.0
    } else {
        position.clamp(0.0, 1.0)
    };
    let index = position * last as f32;
    let whole = index.floor();
    let frame = (whole as usize).min(last);
    let fraction = index - whole;
    let here = blended(table, level, weight, frame, t);
    if fraction <= 0.0 || frame == last {
        here
    } else {
        here + fraction * (blended(table, level, weight, frame + 1, t) - here)
    }
}

#[cfg(test)]
mod tests;
