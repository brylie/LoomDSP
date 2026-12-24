//! Fuzzes the engine with a random graph, edited live (`graph/mod.rs`).
//! Any steps must play without a panic, never allocate or free inside
//! `Engine::process`, and keep every output sample finite and within -1 to
//! 1, as output safety promises in every mode.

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
    // Some blocks whole, some cut small, as a feedback loop or a small
    // device buffer plays them.
    let piece = if session.piece < 128 { 1024 } else { usize::from(session.piece % 64) + 1 };
    let played = graph::play(&REGISTRY, &session, piece);
    graph::check_output(&played);
});
