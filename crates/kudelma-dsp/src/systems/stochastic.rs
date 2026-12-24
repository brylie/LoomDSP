//! Dynamic stochastic synthesis: a wave drawn as a closed polygon whose
//! corners take a random walk each cycle (I. Xenakis, *Formalized Music*,
//! revised edition, Pendragon, 1992, the chapter on dynamic stochastic
//! synthesis; M.-H. Serra, "Stochastic Composition and Stochastic Timbre:
//! GENDY3 by Iannis Xenakis", *Perspectives of New Music* 31(1), 1993;
//! P. Hoffmann, "The New GENDYN Program", *Computer Music Journal* 24(2),
//! 2000).
//!
//! - The wave has [`CORNERS`] corners. Each has an amplitude and a duration,
//!   and lines join them.
//! - At each wrap of the phase every corner takes one step of two random
//!   walks, as in the method: a Cauchy step moves the corner's speed, held
//!   by mirror barriers, and the speed moves the corner, held by mirror
//!   barriers too. Amplitudes stay in -1 to 1, durations in [`SHORTEST`] to
//!   [`LONGEST`] times the mean.
//! - Chaos sets the size of the steps and the speed barriers. At 0 nothing
//!   walks, and the wave is a fixed seeded shape.
//!
//! Two departures from the method, both on purpose (oscillators.md, Chaotic
//! source):
//!
//! 1. The durations are scaled to sum to one cycle of the phase, so the
//!    pitch is the phase's. In the method the summed durations make the
//!    pitch, and it wanders.
//! 2. The Cauchy step is `tan(π(u − ½))` from the seeded [`Rng`], with tan
//!    as the ratio of [`exact::sin_cos`], so every machine gives the same
//!    bits.
//!
//! **Continuity.** Four cycles are kept: two before this one, this one, and
//! the next. The last line of a cycle ends on the next cycle's first corner,
//! so the wave never jumps at a wrap. Knowing the next cycle also gives the
//! change of slope at every corner before the read reaches it, so each
//! corner is rounded by [`poly_blamp`] on both sides, as a triangle's are.
//!
//! ```
//! use kudelma_dsp::systems::stochastic::Stochastic;
//!
//! let mut wave = Stochastic::new(7);
//! let before = wave.read(0.999_999, 0.0);
//! wave.wrap(0.5);
//! let after = wave.read(0.0, 0.0);
//! assert!((before - after).abs() < 1e-4, "no jump at the wrap");
//! ```

use crate::exact;
use crate::oscillator::poly_blamp;
use crate::random::Rng;

/// How many corners the wave has.
pub const CORNERS: usize = 12;

/// The shortest a corner's duration can be, as a share of the mean.
pub const SHORTEST: f64 = 0.25;

/// The longest a corner's duration can be, as a share of the mean.
pub const LONGEST: f64 = 4.0;

/// The Cauchy step's scale at Chaos 1.
const STEP: f64 = 0.05;

/// The fastest an amplitude moves per cycle at Chaos 1.
const AMPLITUDE_SPEED: f64 = 0.4;

/// The fastest a duration moves per cycle at Chaos 1.
const DURATION_SPEED: f64 = 0.6;

/// The largest Cauchy step kept, so a draw near the pole stays a number the
/// barriers can fold.
const WIDEST: f64 = 1.0e6;

/// One cycle of the wave: each corner's amplitude and its place in the
/// cycle, from 0 to 1. The first corner is always at 0.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cycle {
    amplitude: [f64; CORNERS],
    at: [f64; CORNERS],
}

impl Cycle {
    /// The slope of the first line, in amplitude per cycle.
    #[inline]
    fn first_slope(&self) -> f64 {
        (self.amplitude[1] - self.amplitude[0]) / self.at[1]
    }
}

/// A wave from dynamic stochastic synthesis. See the module notes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stochastic {
    /// Two cycles before this one, the one before, this one, and the next.
    cycles: [Cycle; 4],
    /// Each corner's amplitude as its walk leaves it.
    amplitude: [f64; CORNERS],
    /// Each corner's duration as its walk leaves it.
    duration: [f64; CORNERS],
    /// The speed of each amplitude's walk.
    amplitude_speed: [f64; CORNERS],
    /// The speed of each duration's walk.
    duration_speed: [f64; CORNERS],
    rng: Rng,
    seed: u32,
}

/// `x` folded into `lo` to `hi` by mirrors at both ends. A span of 0 or
/// less, or an `x` that is not a finite number, gives `lo`.
#[inline]
pub fn mirror(x: f64, lo: f64, hi: f64) -> f64 {
    let span = hi - lo;
    if span.is_nan() || span <= 0.0 || !x.is_finite() {
        return lo;
    }
    let period = 2.0 * span;
    let mut u = (x - lo) - period * ((x - lo) / period).floor();
    if u > span {
        u = period - u;
    }
    lo + u.clamp(0.0, span)
}

/// A Cauchy draw of scale 1 from `u` in 0 to 1: `tan(π(u − ½))`, from exact
/// sine and cosine, held to ±1e6 so a draw near the pole stays a number
/// the barriers can fold.
#[inline]
pub fn cauchy(u: f64) -> f64 {
    let (s, c) = exact::sin_cos(core::f64::consts::PI * (u - 0.5));
    let t = s / c;
    if t.is_finite() { t.clamp(-WIDEST, WIDEST) } else { 0.0 }
}

impl Stochastic {
    /// A wave seeded by `seed`: each corner's amplitude drawn at random, the
    /// durations even, and nothing moving.
    #[inline]
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let amplitude = core::array::from_fn(|_| 2.0 * f64::from(rng.draw()) - 1.0);
        let duration = [1.0; CORNERS];
        let first = Self::cycle_of(&amplitude, &duration);
        Self {
            cycles: [first; 4],
            amplitude,
            duration,
            amplitude_speed: [0.0; CORNERS],
            duration_speed: [0.0; CORNERS],
            rng,
            seed,
        }
    }

    /// Back to the seeded start, as [`Stochastic::new`] gives it.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new(self.seed);
    }

    /// The cycle that the walks' amplitudes and durations make: the
    /// durations scaled to sum to 1.
    fn cycle_of(amplitude: &[f64; CORNERS], duration: &[f64; CORNERS]) -> Cycle {
        let total: f64 = duration.iter().sum();
        let mut at = [0.0; CORNERS];
        let mut sum = 0.0;
        for k in 1..CORNERS {
            sum += duration[k - 1];
            at[k] = sum / total;
        }
        Cycle {
            amplitude: *amplitude,
            at,
        }
    }

    /// One Cauchy step at `scale`.
    #[inline]
    fn step(&mut self, scale: f64) -> f64 {
        scale * cauchy(f64::from(self.rng.draw()))
    }

    /// Starts the next cycle: every corner takes one step of its walks at
    /// `chaos` (0 to 1, held; not a number counts as 1), and the cycles move
    /// on by one.
    #[inline]
    pub fn wrap(&mut self, chaos: f64) {
        let chaos = if chaos.is_finite() { chaos.clamp(0.0, 1.0) } else { 1.0 };
        let step = STEP * chaos;
        let (amplitude_top, duration_top) = (AMPLITUDE_SPEED * chaos, DURATION_SPEED * chaos);
        for k in 0..CORNERS {
            let push = self.step(step);
            self.amplitude_speed[k] = mirror(self.amplitude_speed[k] + push, -amplitude_top, amplitude_top);
            self.amplitude[k] = mirror(self.amplitude[k] + self.amplitude_speed[k], -1.0, 1.0);
            let push = self.step(step);
            self.duration_speed[k] = mirror(self.duration_speed[k] + push, -duration_top, duration_top);
            self.duration[k] = mirror(self.duration[k] + self.duration_speed[k], SHORTEST, LONGEST);
        }
        self.cycles = [
            self.cycles[1],
            self.cycles[2],
            self.cycles[3],
            Self::cycle_of(&self.amplitude, &self.duration),
        ];
    }

    /// The wave at `t` (0 to 1) of this cycle. `dt` is the phase's step per
    /// sample: from 0 to 0.5 each corner within a step of `t` is rounded by
    /// [`poly_blamp`]; outside it nothing is.
    #[inline]
    pub fn read(&self, t: f64, dt: f64) -> f64 {
        read(&self.cycles[1], &self.cycles[2], &self.cycles[3], t, dt)
    }

    /// The wave a quarter of a cycle before `t`, read the same way. Before a
    /// quarter, it reads the last cycle, so it has no jump at the wrap.
    #[inline]
    pub fn read_back(&self, t: f64, dt: f64) -> f64 {
        if t >= 0.25 {
            read(&self.cycles[1], &self.cycles[2], &self.cycles[3], t - 0.25, dt)
        } else {
            read(&self.cycles[0], &self.cycles[1], &self.cycles[2], t + 0.75, dt)
        }
    }
}

/// Corner `k`'s amplitude and place in `this`, where `k == CORNERS` is the
/// `next` cycle's first corner, at 1.
#[inline]
fn corner(this: &Cycle, next: &Cycle, k: usize) -> (f64, f64) {
    if k < CORNERS {
        (this.amplitude[k], this.at[k])
    } else {
        (next.amplitude[0], 1.0)
    }
}

/// The slope of line `k` of `this`, from corner `k` to corner `k + 1`, in
/// amplitude per cycle.
#[inline]
fn slope(this: &Cycle, next: &Cycle, k: usize) -> f64 {
    let (a0, p0) = corner(this, next, k);
    let (a1, p1) = corner(this, next, k + 1);
    (a1 - a0) / (p1 - p0)
}

/// The wave at `t` of `this`, between `before` and `next`, with each corner
/// near `t` rounded. See [`Stochastic::read`].
fn read(before: &Cycle, this: &Cycle, next: &Cycle, t: f64, dt: f64) -> f64 {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    let k = this.at.iter().rposition(|&p| p <= t).unwrap_or(0);
    let (a0, p0) = corner(this, next, k);
    let mut y = a0 + slope(this, next, k) * (t - p0);
    if dt > 0.0 && dt < 0.5 {
        for j in 0..=CORNERS {
            let (_, at) = corner(this, next, j);
            let since = t - at;
            // Within a step after the corner, or a step before it, in the
            // form `poly_blamp` reads: 0 is the corner, and 1 - dt to 1 the
            // step before it. The first corner's step before belongs to the
            // last cycle and the last corner's step after to the next.
            let at_blamp = if (0.0..dt).contains(&since) && j < CORNERS {
                since
            } else if since < 0.0 && since > -dt && j > 0 {
                1.0 + since
            } else {
                continue;
            };
            let change = match j {
                0 => slope(this, next, 0) - slope(before, this, CORNERS - 1),
                CORNERS => next.first_slope() - slope(this, next, CORNERS - 1),
                _ => slope(this, next, j) - slope(this, next, j - 1),
            };
            y += change * dt * f64::from(poly_blamp(at_blamp as f32, dt as f32));
        }
    }
    y
}

#[cfg(test)]
mod tests;
