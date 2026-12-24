//! `kudelma-app --module`: the statuses and messages of the command itself.

use kudelma_modules::{filter, structure, test_modules};
use std::process::{Command, Output};

/// Runs the app with these arguments.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kudelma-app"))
        .args(args)
        .output()
        .expect("kudelma-app runs")
}

/// An ID that cannot open ends the app with status 1 and a message, before
/// any window opens, also when the run would play.
#[test]
fn an_id_that_cannot_open_exits_with_1() {
    for (id, says) in [
        // Kept as text (ADR-0080): a misspelt ID, on purpose.
        // ast-grep-ignore: module-id-literal
        ("core.filter.svff", filter::LADDER.id),
        (structure::FADE.id, "internal"),
        (test_modules::PANEL.id, "--test-modules"),
    ] {
        for mode in [&["--fake-audio"][..], &["--dump-ui"]] {
            let result = run(&[&["--module", id], mode].concat());
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert_eq!(result.status.code(), Some(1), "{id} {mode:?}: {stderr}");
            assert!(stderr.contains(says), "{id} {mode:?}: {stderr}");
        }
    }
}

/// With `--drive`, signals reach the module, and every output of it carries
/// one.
#[test]
fn drive_cables_the_module() {
    let result = run(&["--module", filter::SVF.id, "--drive", "--dump-ui", "--frames", "4800"]);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let json: serde_json::Value = serde_json::from_slice(&result.stdout).expect("JSON");
    let tiles = json["tiles"].as_array().expect("tiles");
    let module = tiles.iter().find(|t| t["id"] == 1).expect("module 1");
    let outputs = module["outputs"].as_array().expect("outputs");
    assert!(!outputs.is_empty());
    assert!(outputs.iter().all(|o| o["carrying"] == true), "{module}");
}

/// A sheet's path must fit: a PNG file for one module, a folder for all.
#[test]
fn a_sheet_refuses_a_path_of_the_wrong_kind() {
    let folder = env!("CARGO_TARGET_TMPDIR");
    let file = std::path::Path::new(folder).join("not-a-folder.txt");
    std::fs::write(&file, "text").expect("a file");
    let file = file.to_str().expect("a path");
    for (id, path, says) in [
        (filter::SVF.id, folder, "is a folder"),
        ("all", file, "is a file"),
        // Kept as text (ADR-0080): a misspelt ID, on purpose.
        // ast-grep-ignore: module-id-literal
        ("core.filter.svff", "unused.png", filter::LADDER.id),
    ] {
        let result = run(&["--module", id, "--module-sheet", path]);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(1), "{id}: {stderr}");
        assert!(stderr.contains(says), "{id}: {stderr}");
    }
    assert_eq!(std::fs::read_to_string(file).expect("the file"), "text");
}
