//! Note sources and note effects: Chord, which plays from data of its own
//! (`docs/design/p2-modules.md`, Chord), and the shared halves every note
//! source is built from (`docs/design/note-effects.md`).
//! Also Note values, which reads the notes held
//! (`docs/design/modulation-sources.md`).

mod arpeggiator;
mod chord;
mod filter;
mod hold;
mod repeat;
pub(crate) mod stream;
mod strum;
mod values;
mod variation;
pub use arpeggiator::ARPEGGIATOR;
pub use chord::CHORD;
pub use filter::FILTER;
pub use hold::HOLD;
pub use repeat::REPEAT;
pub use strum::STRUM;
pub use values::NOTE_VALUES;
pub use variation::VARIATION;
