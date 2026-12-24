//! Reduced motion's steps (module-faces.md, Reduced motion; NFR-UX-09).
//!
//! With reduced motion on, a mark that moves on its own moves only at
//! [`STEP`] boundaries, showing its value there: a knob's live dot, a light
//! drawn at its brightness, a face's band. A trigger light holds for
//! [`STEP`] instead of fading. The four trace displays show a snapshot
//! refreshed at most every [`SNAPSHOT`] (`monitor.rs`). Nothing here reaches
//! the engine, so the sound is the same with it on and off.
//!
//! Each piece takes the time from its caller, so a test steps it.
//!
//! Explainer: `docs/learn/reduced-motion.md`.

use std::time::{Duration, Instant};

/// How often a mark steps with reduced motion on: the step at which the UI
/// shows live values (module-faces.md, rule 2). The style definition holds
/// it, so the token export reports this value.
pub const STEP: Duration = kudelma_style::limits::REDUCED_STEP;

/// How often a trace display's snapshot may change with reduced motion on
/// (module-faces.md, Reduced motion, The four displays).
pub const SNAPSHOT: Duration = kudelma_style::limits::SNAPSHOT;

/// Opens once per period, at fixed boundaries: a late call does not move the
/// boundaries after it. Plain data, with the time passed in.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Gate {
    /// The next boundary, or `None` before the first call.
    next: Option<Instant>,
}

impl Gate {
    /// True at the first call and at the first call on or after each
    /// boundary, `every` apart. A call more than a period late starts the
    /// boundaries again from `now`, so a long pause is not made up with a
    /// burst.
    pub fn open(&mut self, now: Instant, every: Duration) -> bool {
        if self.next.is_some_and(|next| now < next) {
            return false;
        }
        let next = self.next.map_or(now + every, |next| next + every);
        self.next = Some(if next <= now { now + every } else { next });
        true
    }
}

/// A value that changes only at [`STEP`] boundaries: the reading at the
/// boundary, held until the next.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stepped {
    gate: Gate,
    value: f32,
}

impl Stepped {
    /// The value to show at `now`, after a read of `reading`.
    pub fn held(&mut self, reading: f32, now: Instant) -> f32 {
        if self.gate.open(now, STEP) {
            self.value = reading;
        }
        self.value
    }
}

#[cfg(test)]
mod tests;
