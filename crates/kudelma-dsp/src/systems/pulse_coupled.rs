//! Phases that pull one another into step each time one of them wraps.
//!
//! The model of R. E. Mirollo and S. H. Strogatz, "Synchronization of
//! Pulse-Coupled Biological Oscillators", SIAM Journal on Applied Mathematics
//! 50(6), 1990. Each phase `p` runs from 0 to 1 and has a state `x = f(p)`,
//! where `f` rises from `f(0) = 0` to `f(1) = 1` and curves downward
//! (section 2.1). When one phase wraps, it fires, and every other state rises
//! by the pull `e`, to at most 1 (equation 1.2). A state that reaches 1
//! fires too, in the same moment, and from then on the two act as one: a
//! group that fires together pushes with the pull times its size (section
//! 3.3, "absorptions"). For almost every start, all of them end up firing
//! together (theorems 3.1 and 3.2).
//!
//! Here `f(p) = p (2 - p)`, so `p = 1 - sqrt(1 - x)`. Because `f` curves
//! downward, the same rise in the state moves a late phase further than an
//! early one: a phase about to fire is pulled over the edge, and one that has
//! just fired hardly moves. Only `+`, `-`, `*`, and `sqrt` are used, so the
//! result is the same on every machine.
//!
//! The paper's phases all run at one rate. Here each has its own, as nature's
//! do, so with no pull they drift apart, and with enough pull they lock.
//!
//! ```
//! use kudelma_dsp::systems::pulse_coupled::PulseCoupled;
//!
//! let mut phases = PulseCoupled::new([0.0, 0.3, 0.6, 0.9]);
//! let steps = [0.001; 4];
//! let mut together = 0;
//! for _ in 0..200_000 {
//!     let fired = phases.tick(&steps, 0.1);
//!     if fired.iter().all(|&f| f) {
//!         together += 1;
//!     }
//! }
//! assert!(together > 0);
//! ```

/// The state of a phase, `p (2 - p)`.
#[inline]
pub fn state(phase: f64) -> f64 {
    phase * (2.0 - phase)
}

/// The phase of a state, `1 - sqrt(1 - x)`, the inverse of [`state`].
#[inline]
pub fn phase_of(state: f64) -> f64 {
    1.0 - (1.0 - state.clamp(0.0, 1.0)).sqrt()
}

/// `N` phases, each from 0 up to but not including 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PulseCoupled<const N: usize> {
    phases: [f64; N],
}

impl<const N: usize> PulseCoupled<N> {
    /// Phases that start at `starts`, each brought into 0 to 1.
    #[inline]
    pub fn new(starts: [f64; N]) -> Self {
        let mut coupled = Self { phases: [0.0; N] };
        coupled.set_phases(starts);
        coupled
    }

    /// Moves every phase to `starts`, each brought into 0 to 1.
    #[inline]
    pub fn set_phases(&mut self, starts: [f64; N]) {
        for (phase, start) in self.phases.iter_mut().zip(starts) {
            *phase = if start.is_finite() { start - start.floor() } else { 0.0 };
        }
    }

    /// The phases now.
    #[inline]
    pub fn phases(&self) -> [f64; N] {
        self.phases
    }

    /// Moves each phase on by its `steps` (in cycles, 0 or more), then fires
    /// every phase that wrapped and lets each firing pull the others by
    /// `pull` (0 to 1). Returns which fired.
    ///
    /// A phase that wraps on its own keeps what it ran past the wrap. A phase
    /// pulled to the top fires and starts its next cycle at the smallest of
    /// those remainders, the one of the phases that wrapped on their own this
    /// tick nearest the wrap, so a group that fires together stays together.
    /// Each phase fires at most once per tick, so a tick takes at most `N`
    /// rounds. At a pull of 0 no firing moves another phase at all, so each
    /// runs exactly as it would alone.
    #[inline]
    pub fn tick(&mut self, steps: &[f64; N], pull: f64) -> [bool; N] {
        let pull = if pull.is_finite() { pull.clamp(0.0, 1.0) } else { 0.0 };
        let mut fired = [false; N];
        let mut round = [false; N];
        let mut start = f64::INFINITY;
        for i in 0..N {
            let step = if steps[i].is_finite() { steps[i].max(0.0) } else { 0.0 };
            let phase = self.phases[i] + step;
            if phase >= 1.0 {
                let past = phase - phase.floor();
                self.phases[i] = past;
                start = start.min(past);
                round[i] = true;
            } else {
                self.phases[i] = phase;
            }
        }
        if pull == 0.0 {
            return round;
        }
        while round.contains(&true) {
            let count = round.iter().filter(|&&f| f).count() as f64;
            for i in 0..N {
                fired[i] |= round[i];
            }
            let mut next = [false; N];
            for i in 0..N {
                if fired[i] {
                    continue;
                }
                let raised = state(self.phases[i]) + pull * count;
                if raised >= 1.0 {
                    self.phases[i] = start;
                    next[i] = true;
                } else {
                    self.phases[i] = phase_of(raised);
                }
            }
            round = next;
        }
        fired
    }
}

#[cfg(test)]
mod tests;
