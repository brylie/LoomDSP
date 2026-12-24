//! Fuzzes the patch loader (#44) along the path the app opens a file by:
//! `Patch::from_ron`, then `Patch::prepare`, which settles the saved panels,
//! refreshes linked sub-patches from a library, and installs the patch in
//! an engine with every built-in module. A patch that loads then plays a
//! few buffers, saves, and reads again from what it saved. The library
//! browser's `Metadata::from_ron` reads the same text.
//!
//! Any input must give an error or a working engine, never a panic or a
//! hang.

#![no_main]

use libfuzzer_sys::fuzz_target;
use kudelma_core::EngineConfig;
use kudelma_patch::{Library, LibraryError, Metadata, Patch};
use std::sync::{Arc, LazyLock};

/// Every built-in module, built once.
static REGISTRY: LazyLock<Arc<kudelma_core::Registry>> = LazyLock::new(kudelma_modules::registry);

/// A library in which every path holds the input itself, so a linked
/// sub-patch can link to itself, and to a file that does not parse.
struct Itself<'a>(&'a str);

impl Library for Itself<'_> {
    fn read(&self, _path: &str) -> Result<Patch, LibraryError> {
        Patch::from_ron(self.0).map_err(|e| LibraryError::Unreadable(e.to_string()))
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let _ = Metadata::from_ron(text);
    let Ok(patch) = Patch::from_ron(text) else {
        return;
    };
    let library = Itself(text);
    let Ok(mut prepared) = patch.prepare(REGISTRY.clone(), EngineConfig::default(), Some(&library)) else {
        return;
    };
    // A patch that loads must also play.
    let (mut left, mut right) = ([0.0f32; 256], [0.0f32; 256]);
    for _ in 0..4 {
        prepared.parts.engine.process(&mut left, &mut right);
    }
    assert!(
        left.iter().chain(&right).all(|s| s.is_finite() && s.abs() <= 1.0),
        "the output is finite and within -1 to 1"
    );
    // And save, and read again from what it saved.
    let saved = prepared.patch.to_ron().expect("a patch that loads saves");
    Patch::from_ron(&saved).expect("a saved patch reads again");
});
