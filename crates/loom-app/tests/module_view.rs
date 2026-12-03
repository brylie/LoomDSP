//! `loom-app --module`: the statuses and messages of the command itself.

use std::process::{Command, Output};

/// Runs the app with these arguments.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_loom-app"))
        .args(args)
        .output()
        .expect("loom-app runs")
}

/// An ID that cannot open ends the app with status 1 and a message, before
/// any window opens, also when the run would play.
#[test]
fn an_id_that_cannot_open_exits_with_1() {
    for (id, says) in [
        ("loom.filter.svff", "loom.filter.svf"),
        ("loom.struct.fade", "internal"),
        ("test.panel", "--test-modules"),
    ] {
        for mode in [&["--fake-audio"][..], &["--dump-ui"]] {
            let result = run(&[&["--module", id], mode].concat());
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert_eq!(result.status.code(), Some(1), "{id} {mode:?}: {stderr}");
            assert!(stderr.contains(says), "{id} {mode:?}: {stderr}");
        }
    }
}

/// With `--drive`, the module has a cable on each of its ports.
#[test]
fn drive_cables_the_module() {
    let result = run(&[
        "--module",
        "loom.filter.svf",
        "--drive",
        "--dump-ui",
        "--frames",
        "4800",
    ]);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let json: serde_json::Value = serde_json::from_slice(&result.stdout).expect("JSON");
    let tiles = json["tiles"].as_array().expect("tiles");
    let module = tiles.iter().find(|t| t["id"] == 1).expect("module 1");
    let outputs = module["outputs"].as_array().expect("outputs");
    assert!(outputs.iter().any(|o| o["carrying"] == true), "{module}");
}
