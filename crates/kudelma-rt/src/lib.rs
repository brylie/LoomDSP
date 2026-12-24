//! Real-time audio helpers for Kudelma.
//!
//! Everything in this crate is safe to call on the audio thread: no
//! allocation, no locks, no system calls.
//!
//! This crate has no Kudelma-specific types, so it can be published and
//! reused on its own.

#![warn(missing_docs)]
// The real-time bans (CONTRIBUTING, "Rules for audio code"). The audio
// thread must not panic, print, or stop. A control-thread module or a
// build-time check opts out with an `expect` attribute that gives a reason.
// Tests may unwrap, panic, and print: `allow-*-in-tests` in clippy.toml.
#![deny(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented
)]

mod denormal;
mod smooth;

pub use denormal::ScopedFlushDenormals;
pub use smooth::{Smoothed, Smoothed64};
