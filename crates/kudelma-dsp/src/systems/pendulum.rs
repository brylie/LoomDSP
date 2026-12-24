//! A double pendulum: two equal arms of equal mass, hinged end to end,
//! swinging under gravity. Released low it swings almost regularly; released
//! high it tumbles, and two releases a hair apart soon part ways.
//!
//! **Equations.** With unit arms and masses, angles `a1` and `a2` from
//! straight down, speeds `w1` and `w2`, and `d = a1 - a2`, the Lagrangian
//! `L = w1^2 + w2^2/2 + w1 w2 cos d + g (2 cos a1 + cos a2)` gives (first
//! principles; the method is in H. Goldstein, C. Poole, and J. Safko,
//! *Classical Mechanics*, 3rd ed., 2002, chapter 1):
//!
//! `2 a1'' + cos d a2'' = -sin d w2^2 - 2 g sin a1`
//! `cos d a1'' + a2'' = sin d w1^2 - g sin a2`
//!
//! a pair of linear equations in the two accelerations whose determinant,
//! `1 + sin^2 d`, is never below 1, so they always solve.
//!
//! **Time.** Small swings have two shapes (normal modes) with
//! `w^2 = g (2 -+ sqrt 2)`. [`G`] is chosen so the slow one takes exactly
//! one unit of system time, and the [`super::flow::Stepper`] takes
//! [`STEPS_PER_SWING`] steps per unit (living-systems.md, rule 10).
//!
//! **Friction** subtracts `c w` from each acceleration. That is a drag
//! proportional to the masses, so every small swing shape fades at the same
//! rate, `e^(-c t / 2)`; at [`DoublePendulum::friction`] 1, `c` is 8 and a
//! small swing shrinks by `e^-4` (98%) each slow swing.
//!
//! Sine and cosine come from [`crate::exact`], so every machine gives the
//! same path.
//!
//! ```
//! use kudelma_dsp::systems::flow::Stepper;
//! use kudelma_dsp::systems::pendulum::{release, DoublePendulum, STEP};
//!
//! let flow = DoublePendulum { friction: 0.0 };
//! let mut swing = Stepper::new(release(0.2));
//! let state = swing.advance(&flow, STEP, 1.0);
//! assert!(state[0] < release(0.2)[0], "it starts to fall");
//! ```

use super::flow::Flow;
use crate::exact::sin_cos;

/// Gravity in the system's units: `4 π^2 / (2 - sqrt 2)`, so the slow small
/// swing lasts one unit of system time.
pub const G: f64 = 67.393_874_402_912_96;

/// Steps per slow swing.
pub const STEPS_PER_SWING: f64 = 256.0;

/// The step size, in units of system time.
pub const STEP: f64 = 1.0 / STEPS_PER_SWING;

/// The fastest either arm turns, in radians per unit of system time. A
/// release from the top reaches about 28; this only holds a numerical
/// runaway.
pub const MOST_SPEED: f64 = 64.0;

/// How far the outer arm starts past the inner one, in radians: 2^-10.
/// Released from exactly straight up, both arms would balance there for a
/// long time; this tips them off at once, the same way on every machine.
pub const NUDGE: f64 = 1.0 / 1_024.0;

/// `π`, the `f64` nearest it.
const PI: f64 = core::f64::consts::PI;

/// `1 / (2 π)`, the `f64` nearest it.
const TURN: f64 = 0.5 * core::f64::consts::FRAC_1_PI;

/// The double pendulum, with its friction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DoublePendulum {
    /// From 0, none, to 1, where a small swing shrinks by `e^-4` each slow
    /// swing.
    pub friction: f64,
}

impl Flow<4> for DoublePendulum {
    /// `[a1, a2, w1, w2]` to their rates of change.
    #[inline]
    fn derivative(&self, x: &[f64; 4]) -> [f64; 4] {
        let [a1, a2, w1, w2] = *x;
        let (s1, _) = sin_cos(a1);
        let (s2, _) = sin_cos(a2);
        let (sd, cd) = sin_cos(a1 - a2);
        let r1 = -sd * w2 * w2 - 2.0 * G * s1;
        let r2 = sd * w1 * w1 - G * s2;
        let det = 1.0 + sd * sd;
        let drag = 8.0 * self.friction;
        let e1 = (r1 - cd * r2) / det - drag * w1;
        let e2 = (2.0 * r2 - cd * r1) / det - drag * w2;
        [w1, w2, e1, e2]
    }

    /// Holds each speed within [`MOST_SPEED`]. The angles are left whole,
    /// never wrapped, so the stepper's straight-line read between two steps
    /// stays right through a tumble; they are wrapped only when read as a
    /// phase ([`phase`]).
    #[inline]
    fn guard(&self, x: [f64; 4]) -> [f64; 4] {
        let [a1, a2, w1, w2] = x;
        [
            a1,
            a2,
            w1.clamp(-MOST_SPEED, MOST_SPEED),
            w2.clamp(-MOST_SPEED, MOST_SPEED),
        ]
    }
}

/// Both arms at rest, at `height` of a half turn up from straight down (0
/// to 1), the outer arm [`NUDGE`] further.
#[inline]
pub fn release(height: f64) -> [f64; 4] {
    let height = if height.is_finite() {
        height.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let angle = height * PI;
    [angle, angle + NUDGE, 0.0, 0.0]
}

/// An angle as a phase from 0 to 1, with 0.5 straight down, so a tumble
/// crosses the wrap at the top.
#[inline]
pub fn phase(angle: f64) -> f64 {
    let turns = angle * TURN + 0.5;
    let p = turns - turns.floor();
    // A tiny negative value rounds up to exactly 1.
    if p < 1.0 { p } else { 0.0 }
}

/// Where the tip is, each from -1 to 1: across, and up, with -1 hanging
/// straight down and 1 straight up.
#[inline]
pub fn tip(state: &[f64; 4]) -> (f64, f64) {
    let (s1, c1) = sin_cos(state[0]);
    let (s2, c2) = sin_cos(state[1]);
    ((s1 + s2) * 0.5, -(c1 + c2) * 0.5)
}

/// The energy: `w1^2 + w2^2/2 + w1 w2 cos d - g (2 cos a1 + cos a2)`. It
/// stays put with no friction, and only falls with it.
#[inline]
pub fn energy(state: &[f64; 4]) -> f64 {
    let [a1, a2, w1, w2] = *state;
    let (_, c1) = sin_cos(a1);
    let (_, c2) = sin_cos(a2);
    let (_, cd) = sin_cos(a1 - a2);
    w1 * w1 + 0.5 * w2 * w2 + w1 * w2 * cd - G * (2.0 * c1 + c2)
}

#[cfg(test)]
mod tests;
