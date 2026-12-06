//! Pitch modules: the patch's Scale and Tuning module
//! (`docs/design/scale-and-tuning.md`) and the Pitch Quantiser
//! (`docs/design/p2-modules.md`).

mod quantise;
mod scale;
pub use quantise::QUANTISE;
pub use scale::{IMPORTED, SCALE};

/// Most classes a tuning has, and so the cells of one scale lane.
pub(crate) const CLASSES: usize = loom_theory::MAX_CLASSES;

/// Every class, for a scale lane's default: every class in.
pub(crate) const EVERY_CLASS: [usize; CLASSES] = {
    let mut classes = [0; CLASSES];
    let mut i = 0;
    while i < CLASSES {
        classes[i] = i;
        i += 1;
    }
    classes
};
