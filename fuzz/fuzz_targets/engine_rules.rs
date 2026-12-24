//! Fuzzes the engine's hard rules with a random graph, edited live
//! (`graph/mod.rs`). On top of what `engine_graph` checks:
//!
//! - no module makes NaN or infinity, since every input it gets is finite
//!   (ADR-0037): the safety stage silences no sample;
//! - the same steps played again, with each block cut into small pieces,
//!   give the same output, bit for bit (hard rules 2 and 3).
//!
//! Kept apart from `engine_graph`, so a broken rule here never hides a
//! panic there.

#![no_main]

mod graph;

use assert_no_alloc::AllocDisabler;
use libfuzzer_sys::fuzz_target;
use std::sync::{Arc, LazyLock};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// Every built-in module, built once.
static REGISTRY: LazyLock<Arc<kudelma_core::Registry>> = LazyLock::new(kudelma_modules::registry);

fuzz_target!(|session: graph::Session| {
    let whole = graph::play(&REGISTRY, &session, 1024);
    graph::check_output(&whole);
    assert_eq!(whole.silenced, 0, "a module made NaN or infinity from finite inputs");
    let piece = usize::from(session.piece % 64) + 1;
    let pieces = graph::play(&REGISTRY, &session, piece);
    let first = whole
        .out
        .iter()
        .zip(&pieces.out)
        .position(|(a, b)| a.to_bits() != b.to_bits());
    assert_eq!(first, None, "played in pieces of {piece} frames, the output differs from sample");
});
