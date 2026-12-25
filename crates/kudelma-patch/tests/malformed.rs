//! Malformed patches give an error, never a panic or a hang (#44,
//! NFR-REL-04, NFR-SEC-01).
//!
//! The `patch_loader` fuzz target in `fuzz/` searches for such inputs, but
//! it needs a nightly compiler, so pull request CI does not run it
//! (docs/dev/fuzzing.md). This test runs on stable, in every CI job. It
//! loads three kinds of input the same way the fuzz target does:
//!
//! - every file in `tests/malformed/`: inputs the fuzzer or a person found
//!   that once broke the loader, kept so the bug stays fixed;
//! - hand-written edge cases: extreme IDs, numbers, sizes, and nesting;
//! - seeded random changes of every example patch: cut, deleted, copied,
//!   and replaced bytes, and swapped tokens.

use kudelma_core::EngineConfig;
use kudelma_patch::{Library, LibraryError, Metadata, Patch};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Longest time one input may take to load and play. Far more than any
/// input needs, so it fails only on a hang or a runaway loop.
const LIMIT: Duration = Duration::from_secs(5);

/// Random changes made to each example patch.
const MUTATIONS: usize = 400;

/// A library in which every path holds the same text, as in the fuzz
/// target: a linked sub-patch can link to itself, or to a file that does
/// not parse.
struct Itself<'a>(&'a str);

impl Library for Itself<'_> {
    fn read(&self, _path: &str) -> Result<Patch, LibraryError> {
        Patch::from_ron(self.0).map_err(|e| LibraryError::Unreadable(e.to_string()))
    }
}

/// Loads `text` as the fuzz target does, along the path the app opens a
/// file by: read its metadata, parse it, and prepare it with every
/// built-in module and a library that serves `text` for every path. A
/// patch that loads then plays a few buffers, saves, and reads again from
/// what it saved. Returns true when the patch loaded. Panics if it takes
/// longer than [`LIMIT`], or the output is not finite and within -1 to 1.
fn load_and_play(text: &str, what: &str) -> bool {
    let started = Instant::now();
    let _ = Metadata::from_ron(text);
    let loaded = match Patch::from_ron(text) {
        Ok(patch) => match patch.prepare(
            kudelma_modules::registry(),
            EngineConfig::default(),
            Some(&Itself(text)),
        ) {
            Ok(mut prepared) => {
                let (mut left, mut right) = ([0.0f32; 256], [0.0f32; 256]);
                for _ in 0..4 {
                    prepared.parts.engine.process(&mut left, &mut right);
                }
                assert!(
                    left.iter().chain(&right).all(|s| s.is_finite() && s.abs() <= 1.0),
                    "{what}: the output is finite and within -1 to 1"
                );
                let saved = prepared
                    .patch
                    .to_ron()
                    .unwrap_or_else(|e| panic!("{what}: a patch that loads saves: {e}"));
                if let Err(e) = Patch::from_ron(&saved) {
                    panic!("{what}: a saved patch reads again: {e}");
                }
                true
            }
            Err(_) => false,
        },
        Err(_) => false,
    };
    assert!(started.elapsed() < LIMIT, "{what}: took {:?}", started.elapsed());
    loaded
}

/// The folder of a crate-relative path.
fn crate_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// The files in `folder` with extension `ron`, sorted.
fn ron_files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", folder.display()))
        .map(|entry| entry.expect("a folder entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "ron"))
        .collect();
    files.sort();
    files
}

/// Inputs that once broke the loader still give an error or a working
/// engine. Each file says in a comment what it found.
#[test]
fn saved_inputs_that_broke_the_loader_load_safely() {
    let files = ron_files(&crate_path("tests/malformed"));
    assert!(!files.is_empty(), "tests/malformed holds inputs");
    for file in files {
        let bytes = std::fs::read(&file).expect("a readable file");
        // Fuzz inputs may not be UTF-8; the fuzz target skips those too.
        if let Ok(text) = std::str::from_utf8(&bytes) {
            load_and_play(text, &file.display().to_string());
        }
    }
}

/// A patch with one module, made of the given module fields.
fn one_module(fields: &str) -> String {
    format!("Patch(version: 1, modules: [PatchModule({fields})])")
}

/// Edge cases a person thought of: numbers at their limits, IDs that
/// clash, references to nothing, very large and very deep input.
#[test]
fn edge_cases_load_safely() {
    let sine = "kind: \"core.osc.oscillator@1\"";
    let mut cases: Vec<(String, bool)> = vec![
        (String::new(), false),
        ("Patch()".into(), false),
        ("Patch(version: 1)".into(), true),
        ("Patch(version: 4294967295)".into(), false),
        ("Patch(version: -1)".into(), false),
        (one_module(&format!("id: 0, {sine}")), true),
        (one_module(&format!("id: 4294967295, {sine}")), false),
        (one_module(&format!("id: 4294967296, {sine}")), false),
        (one_module(&format!("id: 1, {sine}, params: {{\"level\": 1.0}}")), false),
        (one_module("id: 1, kind: \"core.osc.oscillator\""), false),
        (one_module("id: 1, kind: \"@1\""), false),
        (one_module("id: 1, kind: \"core.osc.oscillator@99999999999\""), false),
        (one_module("id: 1, kind: \"core.osc.oscillator@0\""), true),
        (
            one_module("id: 1, kind: \"core.filter.multimode@2\", params: {\"cutoff\": NaN, \"resonance\": inf}"),
            true,
        ),
        (
            one_module("id: 1, kind: \"core.filter.multimode@2\", params: {\"cutoff\": -inf, \"resonance\": 1e38}"),
            true,
        ),
        (one_module(&format!("id: 1, {sine}, position: Some((NaN, inf))")), true),
        (
            format!("Patch(version: 1, modules: [PatchModule(id: 1, {sine}), PatchModule(id: 1, {sine})])"),
            false,
        ),
        (
            format!(
                "Patch(version: 1, modules: [PatchModule(id: 1, {sine})], cables: [PatchCable(from: (1, \"out\"), to: (1, \"phase\"))])"
            ),
            true,
        ),
        (
            format!(
                "Patch(version: 1, modules: [PatchModule(id: 1, {sine})], cables: [PatchCable(from: (2, \"out\"), to: (1, \"phase\"))])"
            ),
            false,
        ),
        (
            "Patch(version: 1, modules: [PatchModule(id: 1, kind: \"core.filter.multimode@2\")], modulation: [PatchModulation(source: (1, \"low_pass\"), target: (1, \"cutoff\"), depth: NaN)])".to_string(),
            true,
        ),
        (
            "Patch(version: 1, modules: [PatchModule(id: 1, kind: \"core.filter.multimode@2\")], midi: [PatchMidiMapping(target: (1, \"cutoff\"), channel: 255, controller: 255)])".to_string(),
            false,
        ),
    ];
    // Many modules, more than the engine has slots for.
    let many: Vec<String> = (1..=2_000).map(|id| format!("PatchModule(id: {id}, {sine})")).collect();
    cases.push((format!("Patch(version: 1, modules: [{}])", many.join(", ")), false));
    // Deep nesting, which must not overflow the stack.
    let deep = 100_000;
    cases.push((
        format!(
            "Patch(version: 1, metadata: Metadata(name: {}{}))",
            "[".repeat(deep),
            "]".repeat(deep)
        ),
        false,
    ));
    cases.push((
        format!("{}Patch(version: 1){}", "(".repeat(deep), ")".repeat(deep)),
        false,
    ));
    // A very long string.
    cases.push((
        format!(
            "Patch(version: 1, metadata: Metadata(name: \"{}\"))",
            "x".repeat(1_000_000)
        ),
        true,
    ));
    // Only a check that the cases mean what they say: what matters is
    // that none of them panics.
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(text, should_load)| {
            let what = if text.len() > 200 { &text[..200] } else { text };
            let loaded = load_and_play(text, what);
            (loaded != *should_load).then(|| format!("{what}: loaded {loaded}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A small seeded random number generator (xorshift64), so the mutations
/// are the same on every run and every platform (AGENTS.md hard rule 3).
struct Random(u64);

impl Random {
    /// A number below `n`, which must not be 0.
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// Tokens a mutation may put in: numbers at their limits, brackets, and
/// pieces of the format.
const TOKENS: &[&str] = &[
    "subpatch: Some(\"voice\"),",
    "library: Some(\"linked.ron\"),",
    "\"core.struct.subpatch@1\"",
    "\"core.struct.input@1\"",
    "\"core.struct.output@1\"",
    "0",
    "-1",
    "4294967295",
    "4294967296",
    "18446744073709551616",
    "255",
    "256",
    "NaN",
    "inf",
    "-inf",
    "1e39",
    "1e-45",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    ",",
    ":",
    "\"",
    "Some(",
    "None",
    "true",
    "\"core.route.one-sample-delay@1\"",
    "\"core.io.audio-out@1\"",
    "PatchModule(id: 4294967295, kind: \"core.osc.oscillator@1\"),",
    "PatchCable(from: (1, \"out\"), to: (1, \"in\")),",
];

/// One random change to `text`: cut it short, delete a range, copy a
/// range, put a token in, or replace a byte. The result may not be valid
/// UTF-8 at a cut; such changes are skipped by the caller.
fn mutate(text: &[u8], random: &mut Random) -> Vec<u8> {
    let mut out = text.to_vec();
    let len = out.len().max(1);
    let at = random.below(len);
    match random.below(5) {
        0 => out.truncate(at),
        1 => {
            let end = (at + random.below(64) + 1).min(out.len());
            out.drain(at.min(end)..end);
        }
        2 => {
            let end = (at + random.below(256) + 1).min(out.len());
            let copy = out[at.min(end)..end].to_vec();
            let to = random.below(len);
            out.splice(to..to, copy);
        }
        3 => {
            let token = TOKENS[random.below(TOKENS.len())];
            out.splice(at..at, token.bytes());
        }
        _ => {
            if let Some(byte) = out.get_mut(at) {
                *byte = b"0123456789()[]{},:\"-.e"[random.below(22)];
            }
        }
    }
    out
}

/// The test parts [`changed_example_patches_load_safely`] spreads the
/// example patches over, so the test runner runs them on several cores.
const PARTS: usize = 4;

/// Random changes to every example patch of part `part` give an error or a
/// working engine: the patches whose place in the sorted list leaves `part`
/// over when divided by [`PARTS`]. Several changes are stacked, so a patch
/// can break in more than one place. Each patch has its own seed, from its
/// place in the list, so its changes do not depend on how the patches are
/// split.
fn changed_patches_load_safely(part: usize) {
    let mut patches = ron_files(&crate_path("../../patch-library/patches"));
    patches.extend(ron_files(&crate_path("../../examples/held")));
    assert!(!patches.is_empty(), "patch-library/patches holds patches");
    let mut loaded = 0;
    for (index, patch) in patches.iter().enumerate().filter(|(index, _)| index % PARTS == part) {
        let mut random = Random((0x5EED_1234_ABCD_0042 ^ (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1);
        let original = std::fs::read(patch).expect("a readable file");
        assert!(
            load_and_play(std::str::from_utf8(&original).expect("UTF-8"), "the example"),
            "{} loads",
            patch.display()
        );
        for i in 0..MUTATIONS {
            let mut text = original.clone();
            for _ in 0..=random.below(3) {
                text = mutate(&text, &mut random);
            }
            if let Ok(text) = std::str::from_utf8(&text) {
                let what = format!("{} change {i}", patch.display());
                loaded += usize::from(load_and_play(text, &what));
            }
        }
    }
    // Some changes still load, so the test also plays odd patches, not
    // only parse errors.
    assert!(loaded > 0, "some changed patches still load");
}

/// [`changed_patches_load_safely`] on each part of the example patches.
mod changed_example_patches_load_safely {
    use super::{PARTS, changed_patches_load_safely};

    const _: () = assert!(PARTS == 4, "one test per part");

    /// The first part.
    #[test]
    fn part_1() {
        changed_patches_load_safely(0);
    }

    /// The second part.
    #[test]
    fn part_2() {
        changed_patches_load_safely(1);
    }

    /// The third part.
    #[test]
    fn part_3() {
        changed_patches_load_safely(2);
    }

    /// The fourth part.
    #[test]
    fn part_4() {
        changed_patches_load_safely(3);
    }
}
