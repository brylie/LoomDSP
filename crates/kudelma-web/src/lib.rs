//! Plays one patch in a web page (`docs/design/web-player.md`).
//!
//! [`Player`] holds a patch and its engine. [`page`] is what the page's audio
//! worklet calls, built for WebAssembly. Both halves of the engine live in the
//! worklet, on the browser's audio thread (ADR-0003): a patch is read before
//! the sound starts, and a control changes between two blocks.

pub mod page;
pub mod player;

pub use player::{BLOCK, Player};
