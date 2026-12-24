//! A ball dropped from height 1 that keeps a share of its height at each
//! bounce.
//!
//! First principles, under constant gravity: a fall from height `H` takes a
//! time proportional to `sqrt(H)`, and an arc that peaks at `H` lasts twice
//! that. Time is counted in units of the first fall, so the drop from 1
//! takes 1 unit and an arc that peaks at `H` lasts `2 sqrt(H)`. Each bounce
//! keeps a share `K` of the height, so each arc lasts `sqrt(K)` times the one
//! before: the bounces speed up by a steady ratio. The arcs after the first
//! fall add up to `2 sqrt(K) / (1 - sqrt(K))`, a geometric series, so the
//! ball settles in finite time.
//!
//! Height inside an arc is the parabola `H (1 - (2u - 1)^2)`, for `u` from 0
//! to 1 through the arc, and `1 - u^2` in the first fall. Only `+`, `-`,
//! `*`, `/`, and `sqrt` are used, so the result is the same on every machine.
//!
//! ```
//! use kudelma_dsp::systems::bounce::Bounce;
//!
//! let mut ball = Bounce::new();
//! ball.release();
//! // A step of 1/4 of the fall time, keeping 60% of the height.
//! let mut landings = 0;
//! for _ in 0..12 {
//!     let tick = ball.tick(0.25, 0.6, 0.0);
//!     assert!((0.0..=1.0).contains(&tick.height));
//!     landings += usize::from(tick.landed);
//! }
//! assert_eq!(landings, 2);
//! ```

/// What one tick gave.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tick {
    /// The height now, from 0 to 1.
    pub height: f64,
    /// True when the ball hit the floor during this tick.
    pub landed: bool,
    /// True on the tick the ball came to rest.
    pub settled: bool,
}

/// Where the ball is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    /// On the floor, still.
    Resting,
    /// The first fall from height 1; `along` goes from 0 to 1.
    Falling { along: f64 },
    /// An arc that peaks at `peak`; `along` goes from 0 to 1.
    Arc { peak: f64, along: f64 },
}

/// A bouncing ball. It starts at rest on the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounce {
    state: State,
}

impl Default for Bounce {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl Bounce {
    /// A ball at rest on the floor.
    #[inline]
    pub fn new() -> Self {
        Self { state: State::Resting }
    }

    /// Back to rest on the floor.
    #[inline]
    pub fn reset(&mut self) {
        self.state = State::Resting;
    }

    /// Lets the ball go from height 1, from wherever it is.
    #[inline]
    pub fn release(&mut self) {
        self.state = State::Falling { along: 0.0 };
    }

    /// True while the ball is on the floor and still.
    #[inline]
    pub fn resting(&self) -> bool {
        self.state == State::Resting
    }

    /// The height now, from 0 to 1.
    #[inline]
    pub fn height(&self) -> f64 {
        match self.state {
            State::Resting => 0.0,
            State::Falling { along } => 1.0 - along * along,
            State::Arc { peak, along } => {
                let centred = 2.0 * along - 1.0;
                peak * (1.0 - centred * centred)
            }
        }
    }

    /// Moves on by `step` fall times (0 or more), keeping the share `keep`
    /// of the height at each bounce (0 to just below 1). An arc shorter than
    /// `shortest` fall times is not taken: the ball comes to rest instead.
    ///
    /// Time left over past a landing carries into the next arc, so the
    /// landings fall where the series says at any step size.
    #[inline]
    pub fn tick(&mut self, step: f64, keep: f64, shortest: f64) -> Tick {
        debug_assert!(step.is_nan() || step >= 0.0, "step must not be negative, got {step}");
        let keep = if keep.is_finite() { keep.clamp(0.0, 0.999) } else { 0.0 };
        let mut left = if step.is_finite() { step.max(0.0) } else { 0.0 };
        // At most one landing per tick: with a step longer than an arc, the
        // ball skips the rest of that arc, so a tick stays cheap.
        let (peak, along, length) = match self.state {
            State::Resting => return self.tick_result(false, false),
            State::Falling { along } => (1.0, along, 1.0),
            State::Arc { peak, along } => (peak, along, 2.0 * peak.sqrt()),
        };
        let reached = along + left / length;
        if reached < 1.0 {
            self.set_along(reached);
            return self.tick_result(false, false);
        }
        left = (reached - 1.0) * length;
        let next = peak * keep;
        let next_length = 2.0 * next.sqrt();
        let settled = next <= 0.0 || next_length < shortest;
        if settled {
            self.state = State::Resting;
        } else {
            let along = (left / next_length).min(1.0);
            // A step longer than the whole next arc rests at its end, so the
            // next tick lands it.
            self.state = State::Arc {
                peak: next,
                along: if along >= 1.0 { 1.0 - f64::EPSILON } else { along },
            };
        }
        self.tick_result(true, settled)
    }

    /// Sets how far through the arc or fall the ball is.
    #[inline]
    fn set_along(&mut self, value: f64) {
        match &mut self.state {
            State::Resting => {}
            State::Falling { along } | State::Arc { along, .. } => *along = value,
        }
    }

    /// The tick's result from the state now.
    #[inline]
    fn tick_result(&self, landed: bool, settled: bool) -> Tick {
        Tick {
            height: self.height().clamp(0.0, 1.0),
            landed,
            settled,
        }
    }
}

#[cfg(test)]
mod tests;
