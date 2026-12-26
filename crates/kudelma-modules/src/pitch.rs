//! Pitch modules: the patch's Scale and Tuning module
//! (`docs/design/scale-and-tuning.md`) and the Pitch Quantiser
//! (`docs/design/p2-modules.md`), and the own-scale pieces every
//! scale-aware module shares (TR-08, scale-and-tuning.md, Scale awareness).

use kudelma_core::scale::{Scale, Tuning};
use kudelma_core::{DataDefault, DataKind, DataSlotSpec, LaneKind, ParamOptions, ParamSpec, PatternSpec, PortIo};

mod chord;
mod math;
pub mod picture;
mod quantise;
mod scale;
pub use chord::CHORD;
pub use math::MATH;
pub use quantise::QUANTISE;
pub use scale::{IMPORTED, SCALE};

/// Most classes a tuning has, and so the cells of one scale lane.
pub(crate) const CLASSES: usize = kudelma_theory::MAX_CLASSES;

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

/// An own scale's one lane starts with every class in.
pub(crate) static OWN_DEFAULT: [&[usize]; 1] = [&EVERY_CLASS];

/// The Patch or Own `scale` setting of a scale-aware module (TR-08): a
/// graph-shaping whole number, Patch by default, so Patch adds the follow
/// edge (scale-and-tuning.md).
pub(crate) const fn scale_param(description: &'static str) -> ParamSpec {
    ParamSpec {
        name: "scale",
        label: "Scale",
        description,
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .shapes_graph()
    .patch_scale()
    .choices(&["Patch", "Own"])
}

/// The `scale` data slot of a scale-aware module: its own scale, one gate
/// lane with a cell per class of the tuning, every class in to start.
pub(crate) const fn own_scale_slot(description: &'static str) -> DataSlotSpec {
    DataSlotSpec {
        name: "scale",
        label: "Scale notes",
        description,
        kind: DataKind::Pattern(PatternSpec {
            lanes: &[LaneKind::Gates],
            steps: CLASSES,
            attributes: false,
        }),
        saved: true,
        default: DataDefault::Gates(&OWN_DEFAULT),
        shown_when: None,
    }
}

/// The classes of the own scale in data slot `slot`: a cell that is on puts
/// its class in. The engine lends the slot's default, every class on, until
/// the slot is edited.
pub(crate) fn own_bits(io: &PortIo<'_>, slot: usize) -> u64 {
    let pattern = io.pattern(slot);
    (0..CLASSES).fold(0u64, |bits, class| {
        bits | (u64::from(pattern.step(0, class).on) << class)
    })
}

/// The own scale in data slot `slot`, fitted to a tuning of `count`
/// classes. It counts no steps from a root, so its root is 0.
pub(crate) fn own_scale(io: &PortIo<'_>, slot: usize, count: usize) -> Scale {
    Scale::new(0, own_bits(io, slot)).fit(count)
}

/// `pitch`, in Kudelma's units, moved `steps` notes along `scale`: through
/// cents in `f64` and `kudelma_theory::snap::steps_from`, and back
/// (`docs/design/note-effects.md`, Moving a pitch by scale steps). Pitch
/// Math and Note Variation share it. 0 steps return `pitch` unchanged.
pub(crate) fn step_pitch(tuning: &Tuning, scale: Scale, pitch: f64, steps: i32) -> f64 {
    use kudelma_theory::snap::{CENTS_PER_PITCH, steps_from};
    if steps == 0 {
        return pitch;
    }
    steps_from(tuning, scale, pitch * CENTS_PER_PITCH, steps) / CENTS_PER_PITCH
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &SCALE,
    &QUANTISE,
    &MATH,
    &CHORD,
];
