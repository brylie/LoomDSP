//! The guard behind the narrowed playing sweeps (module-test-harness.md,
//! "Playing runs"): every module that reads the transport is in
//! [`READERS`], so a playing sweep never leaves it out.

use crate::common;

use common::transport_readers::{READERS, follows_transport};
use kudelma_modules::transport;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The source folder of `kudelma-modules`.
fn source_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// True when `path` holds tests, not module code: a `tests.rs`, a
/// `*_tests.rs`, or a file in a `tests` folder.
fn is_test_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    name == "tests.rs" || name.ends_with("_tests.rs") || path.components().any(|part| part.as_os_str() == "tests")
}

/// Every module source file under `root`, as a path relative to `root` with
/// `/` between folders, with its text.
fn sources(root: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("a source folder") {
            let path = entry.expect("a folder entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") && !is_test_file(&path) {
                let relative = path.strip_prefix(root).expect("under the root");
                let name = relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                found.push((name, std::fs::read_to_string(&path).expect("a source file")));
            }
        }
    }
    found.sort();
    found
}

/// The names of the module descriptors `text` declares, from each
/// `static NAME: ModuleDescriptor`.
fn declared(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix("pub ").unwrap_or(line.trim_start());
            let rest = rest.strip_prefix("static ")?;
            let (name, kind) = rest.split_once(':')?;
            kind.trim_start()
                .starts_with("ModuleDescriptor")
                .then(|| name.trim().to_string())
        })
        .collect()
}

/// The files of `root` that call `.transport()`, each with the descriptors
/// it declares.
fn readers_in(root: &Path) -> Vec<(String, BTreeSet<String>)> {
    sources(root)
        .into_iter()
        .filter(|(_, text)| text.contains(".transport()"))
        .map(|(name, text)| {
            let names = declared(&text);
            (name, names)
        })
        .collect()
}

/// The differences between the files that read the transport and
/// [`READERS`], one line each: a reading file with no entry, an entry whose
/// file no longer reads it, and a file whose declared modules and listed
/// modules differ.
fn unlisted(found: &[(String, BTreeSet<String>)]) -> Vec<String> {
    let mut problems = Vec::new();
    for (file, names) in found {
        match READERS.iter().find(|(listed, _)| listed == file) {
            None => problems.push(format!("{file} calls ctx.transport() but is not in READERS")),
            Some((_, modules)) => {
                let listed: BTreeSet<String> = modules.iter().map(|(name, _)| name.to_string()).collect();
                if listed.is_empty() {
                    problems.push(format!("{file}: its READERS entry names no module"));
                }
                if !names.is_empty() && listed != *names {
                    problems.push(format!("{file} declares {names:?}, but READERS lists {listed:?}"));
                }
            }
        }
    }
    for (file, _) in READERS {
        if !found.iter().any(|(name, _)| name == file) {
            problems.push(format!("{file} is in READERS but no longer calls ctx.transport()"));
        }
    }
    problems
}

/// Every source file that calls `ctx.transport()` is in [`READERS`] with
/// every module it declares, and every entry still reads it. Without this,
/// a new module that reads the transport would miss its playing runs.
#[test]
fn every_transport_reader_is_listed() {
    let problems = unlisted(&readers_in(&source_root()));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The guard sees a reader that is not listed, and an entry whose file no
/// longer reads the transport, so it cannot pass by reading nothing.
#[test]
fn the_guard_catches_a_missing_and_a_stale_entry() {
    let mut found = readers_in(&source_root());
    assert!(found.len() >= READERS.len(), "the scan finds the listed readers");
    found.push(("new_module.rs".to_string(), BTreeSet::from(["NEW".to_string()])));
    let problems = unlisted(&found);
    assert!(
        problems.iter().any(|p| p.starts_with("new_module.rs calls")),
        "{problems:?}"
    );
    found.retain(|(name, _)| name != "clock.rs");
    let problems = unlisted(&found);
    assert!(
        problems.iter().any(|p| p.starts_with("clock.rs is in READERS")),
        "{problems:?}"
    );
}

/// A file with a second module that is not listed fails, so each module of
/// a reading file runs its playing sweeps.
#[test]
fn the_guard_catches_an_unlisted_module_in_a_listed_file() {
    let mut found = readers_in(&source_root());
    let phase = found
        .iter_mut()
        .find(|(name, _)| name == "phase.rs")
        .expect("phase.rs reads the transport");
    phase.1.insert("NEW_PHASE".to_string());
    let problems = unlisted(&found);
    assert!(
        problems.iter().any(|p| p.starts_with("phase.rs declares")),
        "{problems:?}"
    );
}

/// The Transport follows itself, and a module with a transport port
/// default follows the transport without a list entry.
#[test]
fn followers_include_the_transport_and_port_defaults() {
    assert!(follows_transport(&transport::TRANSPORT));
    assert!(
        follows_transport(&kudelma_modules::clock::START_RESET),
        "Start and Reset's inputs default to the transport"
    );
    assert!(!follows_transport(&kudelma_modules::math::ADD));
}
