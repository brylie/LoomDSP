#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs, missing_debug_implementations)]
// What could panic, or lose a number without a word. A test for what lints
// cannot see (a loop that never ends, and memory) is in `tests`.
#![deny(
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::arithmetic_side_effects,
    clippy::integer_division,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::allow_attributes_without_reason,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro
)]
// Tests may index, unwrap, and panic: `allow-*-in-tests` in this crate's
// clippy.toml.
#![cfg_attr(
    test,
    expect(
        clippy::arithmetic_side_effects,
        clippy::integer_division,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap,
        reason = "a test's numbers are its own"
    )
)]

pub mod flac;
pub mod md5;
pub mod wav;

mod crc;

// What the unit tests share with the integration tests. The files name nothing
// of the crate.
#[cfg(test)]
#[path = "../tests/support/build.rs"]
#[expect(dead_code, reason = "the integration tests use the rest of it")]
mod build;
#[cfg(test)]
#[path = "../tests/support/mutate.rs"]
mod mutate;
#[cfg(test)]
#[path = "../tests/support/signals.rs"]
mod signals;
