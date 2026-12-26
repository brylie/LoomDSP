//! Note sources and note effects: the Chord Sequencer, which plays from data of
//! its own (`docs/design/p2-modules.md`, Chord Sequencer), and the shared
//! halves every note source is built from (`docs/design/note-effects.md`).
//! Also Note values, which reads the notes held
//! (`docs/design/modulation-sources.md`).

pub(crate) mod arpeggiator;
mod chord;
mod filter;
mod hold;
pub mod picture;
mod repeat;
pub(crate) mod stream;
pub(crate) mod strum;
mod values;
pub(crate) mod variation;
pub use arpeggiator::ARPEGGIATOR;
pub use chord::CHORD_SEQUENCER;
pub use filter::FILTER;
pub use hold::HOLD;
pub use repeat::REPEAT;
pub use strum::STRUM;
pub use values::NOTE_VALUES;
pub use variation::VARIATION;

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &NOTE_VALUES,
    &CHORD_SEQUENCER,
    &FILTER,
    &VARIATION,
    &STRUM,
    &HOLD,
    &ARPEGGIATOR,
    &REPEAT,
];
