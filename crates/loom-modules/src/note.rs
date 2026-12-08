//! Note sources and note effects: Chord, which plays from data of its own
//! (`docs/design/p2-modules.md`, Chord), and the shared halves every note
//! source is built from (`docs/design/note-effects.md`).

mod chord;
pub(crate) mod stream;
pub use chord::CHORD;
