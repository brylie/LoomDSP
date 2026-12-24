//! Lorenz's system: three equations that model a convecting fluid and never
//! settle into a repeating path (E. N. Lorenz, "Deterministic Nonperiodic
//! Flow", *Journal of the Atmospheric Sciences* 20(2), 1963).
//!
//! `dx/dt = σ (y − x)`, `dy/dt = x (ρ − z) − y`, `dz/dt = x y − β z`. Lorenz
//! used σ = 10, β = 8/3, and ρ = 28, where the path is chaotic; it is
//! chaotic for ρ above about 24.74 (S. H. Strogatz, *Nonlinear Dynamics and
//! Chaos*, 2nd ed., 2015, chapter 9). Run it with [`super::flow::Stepper`].
//!
//! The origin is a rest point. Below ρ = 1 every path falls to it, and in
//! floating point `x` and `y` can shrink to exactly 0, where the path would
//! stay at every ρ. So [`Flow::guard`] holds `x` at least [`FLOOR`] from 0
//! while `x` and `y` are both that small, and the path leaves again when ρ
//! rises above 1.

/// The least size `x` keeps while `x` and `y` are both near 0: 2^−40.
pub const FLOOR: f64 = 1.0 / 1_099_511_627_776.0;

use super::flow::Flow;

/// Lorenz's system with its three settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lorenz {
    /// σ, the Prandtl number.
    pub sigma: f64,
    /// ρ, the Rayleigh number: the main control.
    pub rho: f64,
    /// β, a ratio of the cell's sizes.
    pub beta: f64,
}

impl Lorenz {
    /// Lorenz's own settings: σ = 10, ρ = 28, β = 8/3.
    pub const CLASSIC: Self = Self {
        sigma: 10.0,
        rho: 28.0,
        beta: 8.0 / 3.0,
    };

    /// The classic settings with ρ set to `rho`.
    #[inline]
    pub fn with_rho(rho: f64) -> Self {
        Self { rho, ..Self::CLASSIC }
    }
}

impl Flow<3> for Lorenz {
    #[inline]
    fn derivative(&self, s: &[f64; 3]) -> [f64; 3] {
        let [x, y, z] = *s;
        [self.sigma * (y - x), x * (self.rho - z) - y, x * y - self.beta * z]
    }

    #[inline]
    fn guard(&self, s: [f64; 3]) -> [f64; 3] {
        let [x, y, z] = s;
        if x.abs() < FLOOR && y.abs() < FLOOR {
            [FLOOR, y, z]
        } else {
            s
        }
    }
}

#[cfg(test)]
mod tests;
