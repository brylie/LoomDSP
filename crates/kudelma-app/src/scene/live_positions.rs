//! Where a refresh of the panel values reads a modulated parameter's live
//! position (`docs/design/modulation.md`, Live value).
//!
//! In full motion it reads the engine. With reduced motion on it reads
//! [`HeldPositions`], the positions taken at the last 250 ms boundary, so
//! every mark that follows a modulated value steps together, whichever
//! refresh draws it (module-faces.md, Reduced motion).
//!
//! The readings are held, not the marks. So a live shape still follows at once
//! the knob of a parameter that nothing moves. A moved parameter's own knob
//! shows in its dot and its line with the next boundary.

use kudelma_core::{Controller, ModuleId};
use std::collections::BTreeMap;
use std::time::Instant;

/// The live positions taken at the last 250 ms boundary, by module and
/// parameter.
#[derive(Debug, Default)]
pub(crate) struct HeldPositions {
    /// The next boundary.
    step: crate::motion::Gate,
    /// The engine they were read from.
    engine: u64,
    /// Each position, from 0 to 1.
    positions: BTreeMap<(ModuleId, usize), f32>,
}

impl HeldPositions {
    /// Where a refresh at `now` reads: the engine itself, or, while motion
    /// is `reduced`, these positions, taken again first if a boundary has
    /// passed. `engine` is the engine's number: positions read from another
    /// are forgotten.
    ///
    /// A boundary takes the position of every parameter with an enabled
    /// assignment, whichever refresh reaches it first. So marks drawn by
    /// different refreshes still step together, and the positions of
    /// assignments that are gone are forgotten.
    pub(crate) fn source(
        &mut self,
        controller: &Controller,
        reduced: bool,
        engine: u64,
        now: Instant,
    ) -> LiveSource<'_> {
        if !reduced {
            self.positions.clear();
            return LiveSource::Now;
        }
        if self.engine != engine {
            self.engine = engine;
            self.positions.clear();
        }
        if self.step.open(now, crate::motion::STEP) {
            self.positions = controller
                .graph()
                .assignments()
                .filter(|(_, a)| a.enabled)
                .filter_map(|(_, a)| Some(((a.target, a.param), controller.modulated(a.target, a.param)?)))
                .collect();
        }
        LiveSource::Held(self)
    }
}

/// Where a refresh reads live positions.
#[derive(Debug)]
pub(crate) enum LiveSource<'a> {
    /// The engine, as it is now: full motion.
    Now,
    /// The positions of the last boundary: reduced motion.
    Held(&'a mut HeldPositions),
}

impl LiveSource<'_> {
    /// The live position of a parameter, from 0 to 1. A held position with
    /// no live value in the engine any more is dropped at once. One that was
    /// never taken is read once, and held from then.
    pub(crate) fn position(&mut self, controller: &Controller, module: ModuleId, param: usize) -> Option<f32> {
        let now = controller.modulated(module, param);
        let Self::Held(held) = self else {
            return now;
        };
        let key = (module, param);
        match now {
            Some(now) => Some(*held.positions.entry(key).or_insert(now)),
            None => {
                held.positions.remove(&key);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
