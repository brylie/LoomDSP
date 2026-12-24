//! The integration tests of kudelma-dsp, built as one test binary.
//!
//! Each file in this folder is a module here, so the crate links once for all
//! of them instead of once per file (CONTRIBUTING.md, Where tests live).
//! `no_alloc.rs` stays a binary of its own: it installs a global allocator, and
//! an allocator applies to its whole binary.

mod purity;
mod same_bits;
