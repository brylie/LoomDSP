//! Where a refresh of the panel values reads a modulated parameter's live
//! position (`docs/design/modulation.md`, Live value).
//!
//! In full motion it reads the engine, except for a parameter with named
//! choices: that one it holds for 250 ms, as with reduced motion. A curve
//! that slides can be followed at any rate, but a mark that jumps between a
//! few places at the refresh rate would flicker (module-faces.md, A live
//! choice). With reduced motion on it reads [`HeldPositions`], the positions taken at the last 250 ms boundary, so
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
    /// Where a refresh at `now` reads: these positions, taken again first if
    /// a boundary has passed. They hold every modulated parameter while
    /// motion is `reduced`, and else only the ones with named choices. `engine` is the engine's number: positions read from another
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
        if self.engine != engine {
            self.engine = engine;
            self.positions.clear();
        }
        if self.step.open(now, crate::motion::STEP) {
            self.positions = controller
                .graph()
                .assignments()
                .filter(|(_, a)| a.enabled && (reduced || has_choices(controller, a.target, a.param)))
                .filter_map(|(_, a)| Some(((a.target, a.param), controller.modulated(a.target, a.param)?)))
                .collect();
        }
        LiveSource::Held { held: self, reduced }
    }
}

/// True for a parameter that picks one of a few named things.
fn has_choices(controller: &Controller, module: ModuleId, param: usize) -> bool {
    let node = controller.graph().node(module);
    node.and_then(|node| node.descriptor.params.get(param))
        .is_some_and(|spec| !spec.options.choices.is_empty())
}

/// Where a refresh reads live positions.
#[derive(Debug)]
pub(crate) enum LiveSource<'a> {
    /// The engine, as it is now: a still picture, and a test of one refresh.
    Now,
    /// The app's own refreshes.
    Held {
        /// The positions of the last boundary.
        held: &'a mut HeldPositions,
        /// True while motion is reduced: every parameter is held, not only
        /// the ones with choices.
        reduced: bool,
    },
}

impl LiveSource<'_> {
    /// The live position of a parameter, from 0 to 1. A held position with
    /// no live value in the engine any more is dropped at once. One that was
    /// never taken is read once, and held from then.
    pub(crate) fn position(&mut self, controller: &Controller, module: ModuleId, param: usize) -> Option<f32> {
        let now = controller.modulated(module, param);
        let Self::Held { held, reduced } = self else {
            return now;
        };
        if !*reduced && !has_choices(controller, module, param) {
            return now;
        }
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
