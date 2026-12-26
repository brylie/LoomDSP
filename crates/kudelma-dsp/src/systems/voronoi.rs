//! A plane divided into cells around seed points that wander, read at a
//! probe.
//!
//! Each point of the plane belongs to its nearest seed: a Voronoi diagram.
//! S. Worley, "A Cellular Texture Basis Function", SIGGRAPH 1996, reads such a
//! plane through the distance to the nearest seed, F1, and to the second
//! nearest, F2. The edge between the two nearest cells is the line of points
//! equally far from both seeds, so the distance from the probe `p` to it is
//! `(F2^2 - F1^2) / (2 |s2 - s1|)` (first principles: the difference of two
//! squared distances is linear along the line from `s1` to `s2`).
//!
//! The plane runs from -1 to 1 each way and wraps at its edges, like the
//! surface of a ring, so no cell is cut by a wall. Each seed starts at a
//! seeded place and wanders by one layer of gradient noise per axis
//! ([`crate::gradient_noise`]), up to 1 each way, so its place is a function
//! of the seed and of how far the noise has run. Only `+`, `-`, `*`, `/`,
//! `sqrt`, and `floor` are used, so every machine gives the same bits.
//!
//! ```
//! use kudelma_dsp::systems::voronoi::Voronoi;
//!
//! let mut field = Voronoi::new(7);
//! let first = field.tick((0.0, 0.0), 8, 0.001);
//! assert!(first.cell < 8);
//! assert!(first.edge >= 0.0);
//! ```

use crate::gradient_noise::{gradient_noise, slope};

/// The most seeds the plane holds.
pub const MOST_SEEDS: usize = 16;

/// The noise layers a seed's start is read from: past the layers its wander
/// uses, so the two are unrelated.
const START_LAYERS: u32 = 2 * MOST_SEEDS as u32;

/// What one tick read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tick {
    /// The nearest seed's number, from 0 to the seed count less 1.
    pub cell: usize,
    /// The distance from the probe to the edge between the nearest two cells,
    /// in units of the plane (2 wide). 0 on the edge.
    pub edge: f64,
    /// True when the nearest seed differs from the last tick's.
    pub crossed: bool,
}

/// `value` wrapped onto -1 up to but not including 1: a place on the plane,
/// or the short way from one place to another.
#[inline]
pub fn wrap(value: f64) -> f64 {
    value - 2.0 * ((value + 1.0) * 0.5).floor()
}

/// The plane, its seeds, and how far their wander has run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Voronoi {
    seed: u32,
    /// The wander's lattice point. Wraps after 2^32 points.
    point: u32,
    /// How far past `point`, from 0 to 1.
    along: f64,
    /// The last tick's cell, or `None` before the first tick.
    last: Option<usize>,
}

impl Voronoi {
    /// A plane for `seed`, with every seed at its start.
    #[inline]
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            point: 0,
            along: 0.0,
            last: None,
        }
    }

    /// Takes a new seed. The wander's clock stays, so the seeds move to their
    /// places for the new seed at the same time.
    #[inline]
    pub fn set_seed(&mut self, seed: u32) {
        self.seed = seed;
    }

    /// Every seed back to its start.
    #[inline]
    pub fn reset(&mut self) {
        self.point = 0;
        self.along = 0.0;
        self.last = None;
    }

    /// The wander's clock: lattice points run, as a whole number and a
    /// fraction. The seeds' places are a function of this and the seed.
    #[inline]
    pub fn clock(&self) -> (u32, f64) {
        (self.point, self.along)
    }

    /// Where seed `index` (below [`MOST_SEEDS`]) is now, each coordinate from
    /// -1 up to but not including 1.
    #[inline]
    pub fn place(&self, index: usize) -> (f64, f64) {
        let index = (index % MOST_SEEDS) as u32;
        let axis = |a: u32| {
            let start = slope(self.seed, START_LAYERS + 2 * index + a, 0);
            let wander = 2.0 * gradient_noise(self.seed, 2 * index + a, self.point, self.along);
            wrap(start + wander)
        };
        (axis(0), axis(1))
    }

    /// Reads the plane at `probe` with the first `seeds` seeds (2 to
    /// [`MOST_SEEDS`]), then moves the wander on by `step` lattice points (0
    /// or more).
    #[inline]
    pub fn tick(&mut self, probe: (f64, f64), seeds: usize, step: f64) -> Tick {
        let seeds = seeds.clamp(2, MOST_SEEDS);
        let probe = (
            if probe.0.is_finite() { wrap(probe.0) } else { 0.0 },
            if probe.1.is_finite() { wrap(probe.1) } else { 0.0 },
        );
        // The wrapped offset from each seed to the probe, and its square
        // length; the nearest two by a scan.
        let mut best = [(f64::INFINITY, 0usize, (0.0, 0.0)); 2];
        for index in 0..seeds {
            let (x, y) = self.place(index);
            let offset = (wrap(probe.0 - x), wrap(probe.1 - y));
            let distance = offset.0 * offset.0 + offset.1 * offset.1;
            if distance < best[0].0 {
                best[1] = best[0];
                best[0] = (distance, index, offset);
            } else if distance < best[1].0 {
                best[1] = (distance, index, offset);
            }
        }
        let [(f1, cell, o1), (f2, _, o2)] = best;
        // s2 - s1 = (p - s1) - (p - s2).
        let gap = (o1.0 - o2.0, o1.1 - o2.1);
        let apart = (gap.0 * gap.0 + gap.1 * gap.1).sqrt();
        let edge = if apart > 0.0 { (f2 - f1) / (2.0 * apart) } else { 0.0 };
        let crossed = self.last.is_some_and(|last| last != cell);
        self.last = Some(cell);
        let step = if step.is_finite() { step.max(0.0) } else { 0.0 };
        let along = self.along + step;
        let whole = along.floor();
        // Wrapping is the point: the wander repeats after 2^32 points.
        self.point = self.point.wrapping_add(whole as u64 as u32);
        self.along = along - whole;
        Tick { cell, edge, crossed }
    }
}

#[cfg(test)]
mod tests;
