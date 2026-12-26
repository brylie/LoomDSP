//! The orbit of a point under `z <- z^2 + c`, stepped at a rate, and how
//! many steps it takes to escape.
//!
//! For the Mandelbrot set the orbit starts at `z = 0` and `c` is the point;
//! for a Julia set it starts at the point and `c` is fixed (B. Mandelbrot,
//! *The Fractal Geometry of Nature*, 1982). Once `|z| > 2` and
//! `|z| >= |c|`, the next step gives `|z^2 + c| >= |z|^2 - |c| > 2|z| - |z|
//! = |z|`, and the excess over 2 grows each step, so the orbit runs away: the
//! triangle inequality, first principles. So for a Julia set the escape
//! radius is the larger of 2 and `|c|`. For the Mandelbrot set it is 2: the
//! orbit's first place is `c` itself, so a `c` outside the disc of radius 2
//! already meets both conditions and escapes on the first step.
//!
//! The test `|z|^2 > r^2` needs no square root. Only `+`, `-`, and `*` are
//! used, which IEEE 754 rounds the same way on every machine, so the same
//! point gives the same orbit everywhere.
//!
//! ```
//! use kudelma_dsp::systems::escape_time::{EscapeTime, Set};
//!
//! // c = 1 runs 0, 1, 2, 5: it escapes on the third step, so the count is
//! // the two steps that stayed in, out of 64.
//! let mut orbit = EscapeTime::new();
//! let mut escaped_after = None;
//! for _ in 0..10 {
//!     let tick = orbit.tick(1.0, Set::Mandelbrot, (1.0, 0.0), 64);
//!     if tick.escaped {
//!         escaped_after = Some(tick.count);
//!         break;
//!     }
//! }
//! assert_eq!(escaped_after, Some(2.0 / 64.0));
//! ```

/// The most steps one tick takes, so a tick's cost has a bound.
pub const MOST_STEPS_PER_TICK: u32 = 4;

/// The square of the smallest escape radius, 2.
const ESCAPE: f64 = 4.0;

/// Which set the orbit belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Set {
    /// The orbit starts at 0, and `c` is the point.
    Mandelbrot,
    /// The orbit starts at the point, and `c` is this fixed number, as
    /// (real, imaginary).
    Julia(f64, f64),
}

/// What one tick gave.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tick {
    /// For the last finished orbit: the steps it took before the step that
    /// escaped, over the limit, which is always below 1; or exactly 1 when it
    /// reached the limit without escaping. 0 before any orbit has finished.
    pub count: f64,
    /// True when an orbit escaped during this tick.
    pub escaped: bool,
    /// Where the orbit is now, as (real, imaginary).
    pub z: (f64, f64),
    /// True when a new orbit started during this tick.
    pub started: bool,
}

/// An orbit that steps at a rate and starts again from the point each time
/// it escapes or reaches the limit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EscapeTime {
    /// The orbit's place.
    z: (f64, f64),
    /// The number the orbit adds each step.
    c: (f64, f64),
    /// The square of the escape radius. The radius is 2 for the Mandelbrot
    /// set, and the larger of 2 and `|c|` for a Julia set.
    escape: f64,
    /// Steps taken in this orbit.
    steps: u32,
    /// Steps owed but not yet taken, from 0 to just below 1.
    owed: f64,
    /// The last finished orbit's count, as [`Tick::count`] says.
    count: f64,
    /// False until the first orbit starts.
    running: bool,
}

impl Default for EscapeTime {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl EscapeTime {
    /// An orbit that has not started. The first tick starts it at the point.
    #[inline]
    pub fn new() -> Self {
        Self {
            z: (0.0, 0.0),
            c: (0.0, 0.0),
            escape: ESCAPE,
            steps: 0,
            owed: 0.0,
            count: 0.0,
            running: false,
        }
    }

    /// Back to the state of [`EscapeTime::new`].
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Moves on by `steps` steps (0 or more, a fraction carries into the next
    /// tick, at most [`MOST_STEPS_PER_TICK`] are taken), reading `point` as
    /// (real, imaginary) and finishing an orbit after `limit` steps (at
    /// least 1). A new orbit starts from the point as it is when the last
    /// one ends.
    #[inline]
    pub fn tick(&mut self, steps: f64, set: Set, point: (f64, f64), limit: u32) -> Tick {
        let limit = limit.max(1);
        let mut started = !self.running;
        if started {
            self.start(set, point);
        }
        let steps = if steps.is_finite() { steps.max(0.0) } else { 0.0 };
        let owed = self.owed + steps;
        let whole = owed.floor();
        self.owed = owed - whole;
        let take = if whole >= f64::from(MOST_STEPS_PER_TICK) {
            self.owed = 0.0;
            MOST_STEPS_PER_TICK
        } else {
            whole as u32
        };
        let mut escaped = false;
        for _ in 0..take {
            // A limit lowered mid-orbit finishes the orbit, inside, before
            // another step, so the count stays within 0 to 1.
            if self.steps >= limit {
                self.count = 1.0;
                self.start(set, point);
                started = true;
            }
            if self.step() {
                self.count = f64::from(self.steps - 1) / f64::from(limit);
                escaped = true;
                self.start(set, point);
                started = true;
            } else if self.steps >= limit {
                self.count = 1.0;
                self.start(set, point);
                started = true;
            }
        }
        Tick {
            count: self.count,
            escaped,
            z: self.z,
            started,
        }
    }

    /// Takes the orbit one step on. True when that step escaped.
    #[inline]
    fn step(&mut self) -> bool {
        let (x, y) = self.z;
        self.z = (x * x - y * y + self.c.0, 2.0 * x * y + self.c.1);
        self.steps += 1;
        let (x, y) = self.z;
        x * x + y * y > self.escape
    }

    /// Starts a new orbit from `point`.
    #[inline]
    fn start(&mut self, set: Set, point: (f64, f64)) {
        let point = if point.0.is_finite() && point.1.is_finite() {
            point
        } else {
            (0.0, 0.0)
        };
        (self.z, self.c, self.escape) = match set {
            Set::Mandelbrot => ((0.0, 0.0), point, ESCAPE),
            Set::Julia(x, y) if x.is_finite() && y.is_finite() => (point, (x, y), (x * x + y * y).max(ESCAPE)),
            Set::Julia(..) => (point, (0.0, 0.0), ESCAPE),
        };
        self.steps = 0;
        self.running = true;
    }
}

/// How many steps the orbit of `point` stays before the step that escapes, or
/// `None` when it reaches `limit` without escaping: the count of one place,
/// for a picture of the set. It takes the same steps as [`EscapeTime`].
///
/// Two parts of the Mandelbrot set are known in closed form, the main
/// cardioid and the disc of period 2 on its left (first principles: where the
/// cycle of one or of two steps attracts). Points in them take no steps.
#[inline]
pub fn escape_after(set: Set, point: (f64, f64), limit: u32) -> Option<u32> {
    if set == Set::Mandelbrot {
        let (x, square) = (point.0 - 0.25, point.1 * point.1);
        let q = x * x + square;
        if q * (q + x) <= 0.25 * square || (point.0 + 1.0) * (point.0 + 1.0) + square <= 0.0625 {
            return None;
        }
    }
    let mut orbit = EscapeTime::new();
    orbit.start(set, point);
    (0..limit).find(|_| orbit.step())
}

#[cfg(test)]
mod tests;
