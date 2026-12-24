//! Continuous systems stepped at a fixed system time
//! (living-systems.md, rule 10).
//!
//! A flow is a set of differential equations `dx/dt = f(x)`. [`rk4`] takes
//! one classical fourth-order Runge-Kutta step of size `h` (W. H. Press et
//! al., *Numerical Recipes*, 3rd ed., 2007, section 17.1). [`Stepper`] runs
//! whole steps of a fixed size and joins them with straight lines, so the
//! path through the system is the same at every sample rate and at every
//! speed: only how fast it is read changes. Only `+`, `-`, `*`, and `/` are
//! used, so a flow whose derivative uses only those gives the same bits on
//! every machine.

/// A system of `N` differential equations.
pub trait Flow<const N: usize> {
    /// The rate of change of each variable at `x`.
    fn derivative(&self, x: &[f64; N]) -> [f64; N];

    /// A state after a whole step, kept out of a trap that only rounding
    /// reaches: for example an unstable rest point the path can land on
    /// exactly and never leave. [`Stepper`] applies it after each step. By
    /// default it changes nothing.
    #[inline]
    fn guard(&self, x: [f64; N]) -> [f64; N] {
        x
    }
}

/// `x + h × k`, for each variable.
#[inline]
fn along<const N: usize>(x: &[f64; N], k: &[f64; N], h: f64) -> [f64; N] {
    core::array::from_fn(|i| x[i] + h * k[i])
}

/// One classical Runge-Kutta step of size `h` from `x`.
#[inline]
pub fn rk4<const N: usize>(flow: &impl Flow<N>, x: &[f64; N], h: f64) -> [f64; N] {
    let k1 = flow.derivative(x);
    let k2 = flow.derivative(&along(x, &k1, h / 2.0));
    let k3 = flow.derivative(&along(x, &k2, h / 2.0));
    let k4 = flow.derivative(&along(x, &k3, h));
    core::array::from_fn(|i| x[i] + h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]))
}

/// The most whole steps one call to [`Stepper::advance`] takes. A faster
/// read holds there, so a frame's work is bounded.
pub const MOST_STEPS: u32 = 64;

/// Runs a flow in whole steps of a fixed system time, and reads the path
/// between the last two steps with a straight line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stepper<const N: usize> {
    last: [f64; N],
    next: [f64; N],
    /// How far from `last` to `next` the read is, from 0 to 1.
    fraction: f64,
}

impl<const N: usize> Stepper<N> {
    /// A stepper at `x0`. The first call to [`Stepper::advance`] takes the
    /// first step.
    #[inline]
    pub fn new(x0: [f64; N]) -> Self {
        Self {
            last: x0,
            next: x0,
            fraction: 1.0,
        }
    }

    /// The state the read is at now.
    #[inline]
    pub fn state(&self) -> [f64; N] {
        core::array::from_fn(|i| self.last[i] + (self.next[i] - self.last[i]) * self.fraction)
    }

    /// Moves the read on by `steps` system steps of size `h`, taking whole
    /// steps as it passes each one, at most [`MOST_STEPS`], and returns the
    /// state there, after [`Flow::guard`]. A `steps` that is not a finite
    /// number above 0 moves nothing. A step that would leave the finite numbers is not taken, and
    /// the read holds at the last good state.
    #[inline]
    pub fn advance(&mut self, flow: &impl Flow<N>, h: f64, steps: f64) -> [f64; N] {
        if steps.is_finite() && steps > 0.0 {
            self.fraction += steps;
            let mut taken = 0;
            while self.fraction >= 1.0 && taken < MOST_STEPS {
                let step = flow.guard(rk4(flow, &self.next, h));
                if step.iter().all(|v| v.is_finite()) {
                    self.last = self.next;
                    self.next = step;
                } else {
                    self.last = self.next;
                }
                self.fraction -= 1.0;
                taken += 1;
            }
            self.fraction = self.fraction.min(1.0);
        }
        self.state()
    }
}

#[cfg(test)]
mod tests;
