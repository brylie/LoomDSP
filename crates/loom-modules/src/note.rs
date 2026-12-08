//! Note sources that play from data of their own: Chord
//! (`docs/design/p2-modules.md`, Chord). Also Note values, which reads the
//! notes held (`docs/design/modulation-sources.md`).

mod chord;
mod values;
pub use chord::CHORD;
pub use values::NOTE_VALUES;
