//! A sound source from chaotic systems, played from a phase like any
//! oscillator (oscillators.md, Chaotic source). One cycle of the phase is:
//!
//! - **Logistic** and **Hénon**: [`STEPS_PER_CYCLE`] steps of the map. A map
//!   held in a cycle of 2 plays the phase's pitch; a cycle of 4 adds the
//!   octave below. A held value is a staircase, so it is made
//!   many times per sample, each step at its own place between the samples,
//!   and filtered down ([`crate::decimate`]). The maps play
//!   [`DELAY`] samples late for it.
//! - **Lorenz**: [`LORENZ_ORBIT`] steps of [`LORENZ_STEP`], the mean time
//!   between maxima of `z` at ρ = 28, measured over 20,806 orbits. Orbits
//!   vary by about 13%, so the pitch is near the phase's, not on it. A
//!   frame takes at most [`LORENZ_MOST`] steps, which holds the cost and
//!   slows the flow below the phase's pitch above about 8 kHz.
//! - **Stochastic**: one pass over the corners of [`Stochastic`]'s wave.
//!
//! Each system's Chaos range starts where its motion lasts, not at a still
//! point, so no setting is silent ([`logistic_r`], [`henon_a`],
//! [`lorenz_rho`]). Both outputs are put in fixed spans from each system's
//! bounds, then a [`DcBlocker`] at [`DC_CUTOFF_HZ`] takes off the mean. Its
//! pole is `1 − 2π fc / fs`, the first two terms of `exp(−2π fc / fs)`, so
//! every machine gives the same bits; at 5 Hz and 48 kHz the two differ by
//! about 4e-7.
//!
//! ```
//! use kudelma_dsp::systems::chaotic_source::{ChaoticSource, System};
//!
//! let mut source = ChaoticSource::new(0, 48_000.0);
//! let [out, y] = source.tick(System::Logistic, 0.25, 0.01, 0.2);
//! assert!(out.is_finite() && y.is_finite());
//! ```

use crate::decimate::Decimator;
use crate::filter::dc_blocker::DcBlocker;
use crate::systems::attractor::{LORENZ_START, LORENZ_STEP};
use crate::systems::flow::Stepper;
use crate::systems::henon::Henon;
use crate::systems::logistic::Logistic;
use crate::systems::lorenz::Lorenz;
use crate::systems::stochastic::Stochastic;

pub use crate::decimate::DELAY;

/// How many steps a map takes in one cycle of the phase.
pub const STEPS_PER_CYCLE: f64 = 2.0;

/// How many [`LORENZ_STEP`]s one cycle of the phase is.
pub const LORENZ_ORBIT: f64 = 96.0;

/// The most Lorenz steps one frame takes.
pub const LORENZ_MOST: f64 = 16.0;

/// Where the DC blocker's corner is, in Hz.
pub const DC_CUTOFF_HZ: f32 = 5.0;

/// The logistic map's start.
pub const LOGISTIC_START: f64 = 0.3;

/// Hénon's `b`, as Hénon set it.
const HENON_B: f64 = 0.3;

/// The four systems, in the order the module's select lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// The logistic map.
    Logistic,
    /// Hénon's map.
    Henon,
    /// Lorenz's flow.
    Lorenz,
    /// Dynamic stochastic synthesis.
    Stochastic,
}

impl System {
    /// The system at `index` in the select's order; past the end, the last.
    #[inline]
    pub fn from_index(index: u32) -> Self {
        match index {
            0 => Self::Logistic,
            1 => Self::Henon,
            2 => Self::Lorenz,
            _ => Self::Stochastic,
        }
    }
}

/// A Chaos from 0 to 1, held; not a number counts as 1.
#[inline]
fn unit(chaos: f64) -> f64 {
    if chaos.is_finite() { chaos.clamp(0.0, 1.0) } else { 1.0 }
}

/// The logistic map's `r` for Chaos 0 to 1: 3.1, in the cycle of 2, to 4.
/// Below 3 the map settles on one value, a still point, which is silent.
#[inline]
pub fn logistic_r(chaos: f64) -> f64 {
    3.1 + 0.9 * unit(chaos)
}

/// Hénon's `a` for Chaos 0 to 1: 0.45, in the cycle of 2, to 1.4. Below
/// about 0.37 the map settles on a still point.
#[inline]
pub fn henon_a(chaos: f64) -> f64 {
    0.45 + 0.95 * unit(chaos)
}

/// Lorenz's ρ for Chaos 0 to 1: 25 to 28. Below about 24.74 every path
/// settles on a still point.
#[inline]
pub fn lorenz_rho(chaos: f64) -> f64 {
    25.0 + 3.0 * unit(chaos)
}

/// The state of a chaotic source. See the module notes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChaoticSource {
    logistic: Logistic,
    henon: Henon,
    lorenz: Stepper<3>,
    stochastic: Stochastic,
    /// A map's value now, as `[out, y]` in its span.
    held: [f64; 2],
    /// The system the held value came from.
    held_from: System,
    /// Which half of the cycle the phase was in, for the map steps.
    half: i32,
    /// The phase last read, for the stochastic wave's wraps.
    last_t: f64,
    /// The filters down to the sample rate, for a map's two outputs.
    filters: [Decimator; 2],
    blockers: [DcBlocker; 2],
    /// The system's state made this frame, before the filters, for a scope
    /// of the state: a map's new value at its step, or the flow's or the
    /// wave's value every frame.
    point: Option<[f32; 2]>,
}

impl ChaoticSource {
    /// A source at its start, its stochastic wave seeded by `seed`.
    #[inline]
    pub fn new(seed: u32, sample_rate: f32) -> Self {
        let blocker = DcBlocker::with_coefficient(1.0 - core::f32::consts::TAU * DC_CUTOFF_HZ / sample_rate);
        let mut source = Self {
            logistic: Logistic::new(LOGISTIC_START),
            henon: Henon::new(0.0, 0.0),
            lorenz: Stepper::new(LORENZ_START),
            stochastic: Stochastic::new(seed),
            held: [0.0; 2],
            held_from: System::Logistic,
            half: 0,
            last_t: 0.0,
            filters: [Decimator::new(); 2],
            blockers: [blocker; 2],
            point: None,
        };
        source.reset();
        source
    }

    /// Seeds the stochastic wave with `seed` and puts it back at its start.
    /// The other systems carry on.
    #[inline]
    pub fn reseed(&mut self, seed: u32) {
        self.stochastic = Stochastic::new(seed);
    }

    /// Back to the start, with the filters cleared.
    #[inline]
    pub fn reset(&mut self) {
        self.restart(System::Logistic);
        for filter in &mut self.filters {
            filter.reset();
        }
        for blocker in &mut self.blockers {
            blocker.reset();
        }
    }

    /// Every system back to its start, with the phase at 0: what a sync
    /// does, so the wave repeats.
    #[inline]
    pub fn restart(&mut self, system: System) {
        self.logistic = Logistic::new(LOGISTIC_START);
        self.henon = Henon::new(0.0, 0.0);
        self.lorenz = Stepper::new(LORENZ_START);
        self.stochastic.reset();
        // Only a map has a held value; a flow or the wave primes the
        // logistic map, which leaves it as it is.
        let map = if system == System::Henon {
            System::Henon
        } else {
            System::Logistic
        };
        self.prime(map);
        self.held_from = system;
        self.half = 0;
        self.last_t = 0.0;
    }

    /// Takes the held value from the map `system`'s present state.
    fn prime(&mut self, system: System) {
        self.held = match system {
            System::Henon => {
                let (x, y) = self.henon.value();
                Self::henon_span(x, y)
            }
            System::Logistic | System::Lorenz | System::Stochastic => {
                let x = self.logistic.value();
                [2.0 * x - 1.0, 2.0 * x - 1.0]
            }
        };
        self.held_from = system;
    }

    /// Hénon's point in spans of -1 to 1: `x / 1.5` and `y / 0.5`, from its
    /// measured peaks of 1.43 and 0.43.
    #[inline]
    fn henon_span(x: f64, y: f64) -> [f64; 2] {
        [x / 1.5, y / 0.5]
    }

    /// One step of `system`'s map, as `[out, y]` in its span.
    fn step_map(&mut self, system: System, chaos: f64) -> [f64; 2] {
        match system {
            System::Henon => {
                let (x, y) = self.henon.step(henon_a(chaos), HENON_B);
                Self::henon_span(x, y)
            }
            _ => {
                let last = self.logistic.value();
                let x = self.logistic.step(logistic_r(chaos));
                [2.0 * x - 1.0, 2.0 * last - 1.0]
            }
        }
    }

    /// One frame: the phase at `t` (0 to 1), `dt` its step this frame
    /// (positive), and `chaos` from 0 to 1. Returns `[out, y]`.
    #[inline]
    pub fn tick(&mut self, system: System, t: f64, dt: f64, chaos: f64) -> [f32; 2] {
        let t = if t.is_finite() { t - t.floor() } else { 0.0 };
        let dt = if dt.is_finite() { dt.abs() } else { 0.0 };
        let wrapped = t < self.last_t - 0.5;
        self.last_t = t;
        self.point = None;
        let value = match system {
            System::Logistic | System::Henon => self.map(system, t, dt, chaos),
            System::Lorenz => {
                let steps = (dt * LORENZ_ORBIT).min(LORENZ_MOST);
                let [x, y, _] = self
                    .lorenz
                    .advance(&Lorenz::with_rho(lorenz_rho(chaos)), LORENZ_STEP, steps);
                self.held_from = system;
                let value = [x / 20.0, y / 30.0];
                self.point = Some(value.map(|v| v as f32));
                value
            }
            System::Stochastic => {
                if wrapped {
                    self.stochastic.wrap(chaos);
                }
                self.held_from = system;
                // The polygon itself, its corners not rounded.
                self.point = Some([self.stochastic.read(t, 0.0), self.stochastic.read_back(t, 0.0)].map(|v| v as f32));
                [self.stochastic.read(t, dt), self.stochastic.read_back(t, dt)]
            }
        };
        let mut out = [0.0; 2];
        for (i, v) in value.into_iter().enumerate() {
            let v = if v.is_finite() { v.clamp(-1.5, 1.5) } else { 0.0 };
            out[i] = self.blockers[i].tick(v as f32);
        }
        out
    }

    /// The state the last [`ChaoticSource::tick`] made, if it made one: a
    /// map's new value at its step (`[x_n, x_{n-1}]` for Logistic, `[x, y]`
    /// for Hénon), or Lorenz's `[x, y]` or the stochastic wave against itself a
    /// quarter of a cycle back, every frame. Each is in the outputs' spans,
    /// before the filters, so a scope of it draws the
    /// system and not the shaping of its sound.
    #[inline]
    pub fn point(&self) -> Option<[f32; 2]> {
        self.point
    }

    /// A map's frame: a step at each new half of the cycle, put at its place
    /// between the last frame and this one.
    fn map(&mut self, system: System, t: f64, dt: f64, chaos: f64) -> [f64; 2] {
        if system != self.held_from {
            let from_map = matches!(self.held_from, System::Logistic | System::Henon);
            self.prime(system);
            if !from_map {
                // What the filters hold is from the last time a map played.
                for (filter, &held) in self.filters.iter_mut().zip(&self.held) {
                    filter.prefill(|_| held);
                }
            }
        }
        let position = t * STEPS_PER_CYCLE;
        let half = position.floor() as i32;
        if half == self.half {
            let held = self.held;
            return core::array::from_fn(|i| f64::from(self.filters[i].fill_smooth(|_| held[i])));
        }
        self.half = half;
        let last = self.held;
        self.held = self.step_map(system, chaos);
        self.point = Some(self.held.map(|v| v as f32));
        // How long ago the step was, as a share of a frame.
        let step = dt * STEPS_PER_CYCLE;
        let since = if step > 0.0 {
            ((position - position.floor()) / step).min(1.0)
        } else {
            0.0
        };
        let held = self.held;
        core::array::from_fn(|i| {
            f64::from(self.filters[i].fill_fine(|before| if before <= since { held[i] } else { last[i] }))
        })
    }
}

/// Fills `out` with the values the map `system` settles on at `chaos`: its
/// first coordinate at each step, in the outputs' span, after `warm_up`
/// steps from its start. These are the steps [`ChaoticSource::tick`] plays,
/// by the same function, so a picture of them cannot differ from the sound.
/// A cycle of 2 fills it with 2 values in turn, and chaos with many. False,
/// with `out` left alone, for a system that is no map.
#[inline]
pub fn settled(system: System, chaos: f64, warm_up: usize, out: &mut [f32]) -> bool {
    if !matches!(system, System::Logistic | System::Henon) {
        return false;
    }
    // The rate sets only the filters, which these values come before.
    let mut source = ChaoticSource::new(0, 48_000.0);
    for _ in 0..warm_up {
        source.step_map(system, chaos);
    }
    for value in out {
        *value = source.step_map(system, chaos)[0] as f32;
    }
    true
}

#[cfg(test)]
mod tests;
