//! The all-modules patch is built from the registry, never by hand. It
//! holds every built-in module the browser offers, once, set by set in
//! [`kudelma_modules::MODULE_SETS`] order, with no tile over another, so panel
//! layouts can be checked side by side (panels.md, Panel layout).
//!
//! The patch is not committed, because every new module changed it and
//! parallel pull requests kept conflicting there. Tests build it in memory
//! with [`all_modules_file`]. `mise run all-modules-patch` writes it to
//! `examples/dev/all-modules.ron`, which Git ignores, to open in the app.

use kudelma_canvas::GRID;
use std::collections::BTreeMap;
use std::fmt::Write;

/// Set to 1 to write the patch to [`PATH`].
const WRITE: &str = "KUDELMA_WRITE_ALL_MODULES";

/// Where `mise run all-modules-patch` writes the patch, from the crate's
/// folder. Git ignores it.
const PATH: &str = "../../examples/dev/all-modules.ron";

/// The room between two tiles, in grid units.
const GAP: f32 = 4.0;

/// A row wraps before it gets wider than this, in pixels.
const ROW_WIDTH: f32 = 2400.0;

/// The browsable built-in modules, set by set.
fn modules() -> Vec<&'static kudelma_core::ModuleDescriptor> {
    kudelma_modules::MODULE_SETS
        .iter()
        .flat_map(|set| set.iter().copied())
        .filter(|d| !kudelma_modules::INTERNAL.iter().any(|i| std::ptr::eq(*i, *d)))
        .collect()
}

/// The patch text, with each module at its position (id 1 first).
fn patch_text(positions: &[(f32, f32)]) -> String {
    let mut text = String::from(
        "// Every built-in module on a grid, with no cables, to check panel layouts\n\
         // side by side (panels.md, Panel layout). Written by `mise run\n\
         // all-modules-patch` from the registry, one row per module set. Git\n\
         // ignores it: write it again after adding a module. Render it with:\n\
         //   cargo run --release -p kudelma-app -- examples/dev/all-modules.ron --screenshot /tmp/all.png\n\
         Patch(\n    version: 1,\n    metadata: Metadata(name: \"All modules\"),\n    modules: [\n",
    );
    for (i, (d, (x, y))) in modules().iter().zip(positions).enumerate() {
        writeln!(
            text,
            "        PatchModule(id: {}, kind: \"{}@{}\", position: Some(({x:.1}, {y:.1}))),",
            i + 1,
            d.id,
            d.version
        )
        .unwrap();
    }
    text.push_str("    ],\n)\n");
    text
}

/// Each module's tile size, read from the app with every tile at 0, 0.
/// A tile's size comes only from its port counts and its panel's size in
/// grid units (`kudelma_canvas::scene::tile_size`), never from measured text,
/// so the patch is the same on every platform.
fn tile_sizes() -> BTreeMap<u32, (f32, f32)> {
    let dir = kudelma_test::TempDir::new("all-modules");
    let path = dir.path().join("all-modules.ron");
    std::fs::write(&path, patch_text(&vec![(0.0, 0.0); modules().len()])).unwrap();
    let app = crate::App::new(crate::Args {
        patch: Some(path),
        ..crate::tests::app_args()
    });
    app.session
        .scene
        .modules()
        .iter()
        .map(|m| {
            let b = m.bounds();
            (m.id, (b.width, b.height))
        })
        .collect()
}

/// `n` pixels rounded up to a whole number of grid units.
fn on_grid(n: f32) -> f32 {
    (n / GRID).ceil() * GRID
}

/// The patch as the registry writes it: each set starts a row, and a
/// row wraps before [`ROW_WIDTH`].
fn all_modules_patch() -> String {
    let sizes = tile_sizes();
    let mut positions = Vec::new();
    let (mut x, mut y, mut row_height) = (0.0_f32, 0.0_f32, 0.0_f32);
    let mut id = 1;
    for set in kudelma_modules::MODULE_SETS {
        // Each set starts a row of its own.
        if id > 1 {
            (x, y, row_height) = (0.0, y + row_height + GAP * GRID, 0.0);
        }
        let shown = set
            .iter()
            .filter(|d| !kudelma_modules::INTERNAL.iter().any(|i| std::ptr::eq(*i, **d)));
        for _ in shown {
            let (w, h) = sizes[&id];
            let (w, h) = (on_grid(w), on_grid(h));
            if x > 0.0 && x + w > ROW_WIDTH {
                (x, y, row_height) = (0.0, y + row_height + GAP * GRID, 0.0);
            }
            positions.push((x, y));
            x += w + GAP * GRID;
            row_height = row_height.max(h);
            id += 1;
        }
    }
    patch_text(&positions)
}

/// The patch written to a new temporary folder, for a test that opens it
/// in the app. The folder goes away when the returned [`kudelma_test::TempDir`]
/// drops, so keep it alive while the app reads the file.
pub(crate) fn all_modules_file() -> (kudelma_test::TempDir, std::path::PathBuf) {
    let dir = kudelma_test::TempDir::new("all-modules-patch");
    let path = dir.path().join("all-modules.ron");
    std::fs::write(&path, all_modules_patch()).unwrap();
    (dir, path)
}

/// With `KUDELMA_WRITE_ALL_MODULES=1`, writes the patch to [`PATH`] for
/// `mise run all-modules-patch`. Otherwise it only builds the patch, which
/// the scene and layout tests open through [`all_modules_file`].
#[test]
fn write_all_modules_patch() {
    let made = all_modules_patch();
    if std::env::var(WRITE).is_ok_and(|v| v == "1") {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PATH);
        std::fs::write(&path, &made).unwrap();
    }
}
