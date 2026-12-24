#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs, missing_debug_implementations)]
#![deny(
    clippy::missing_inline_in_public_items,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented
)]
// Tests may unwrap and panic: `allow-*-in-tests` in this crate's clippy.toml.

pub mod chord;
pub mod melody;
pub mod pitch;
pub mod scala;
pub mod scale;
pub mod snap;
pub mod tuning;

mod static_checks;

/// The most pitch classes a tuning holds. A scale is one pattern lane of 64
/// cells, one cell per class (the scale and tuning specification).
pub const MAX_CLASSES: usize = 64;
