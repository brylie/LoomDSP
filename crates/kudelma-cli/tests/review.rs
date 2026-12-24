//! Tests for `kudelma review`, run on the built binary.

use kudelma_test::TempDir;
use std::path::Path;
use std::process::{Command, Output};

/// Runs `kudelma review` with `args`.
fn review(args: &[&str], out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kudelma"))
        .arg("review")
        .args(args)
        .arg("-o")
        .arg(out)
        .output()
        .unwrap()
}

/// The demonstration writes its page, its map, its numbers, and its four
/// tones into a new folder, and says where the pages are. A second run into
/// the same folder is refused, so no run is written over.
#[test]
fn the_demonstration_writes_a_page_and_a_map_once() {
    let temp = TempDir::new("cli-review-demo");
    let out = temp.path().join("demo");
    let first = review(&["demo"], &out);
    let stdout = String::from_utf8_lossy(&first.stdout);
    assert_eq!(
        first.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(
        stdout.contains("map.html") && stdout.contains("listen.html"),
        "{stdout}"
    );
    for file in [
        "listen.html",
        "map.html",
        "report.json",
        "map.json",
        "tracks.csv",
        "E5-Steady.wav",
    ] {
        assert!(out.join(file).is_file(), "{file}");
    }
    let page = std::fs::read_to_string(out.join("listen.html")).unwrap();
    assert!(page.contains("href=\"map.html\""));
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("report.json")).unwrap()).unwrap();
    assert_eq!(report["run"]["command"], "demo");
    assert_eq!(report["cases"].as_array().unwrap().len(), 2);

    let second = review(&["demo"], &out);
    assert_eq!(second.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&second.stderr).contains("exists"));
}

/// A run holds audio, so a folder inside a Git checkout is refused and
/// nothing is made there.
#[test]
fn a_folder_inside_a_git_checkout_is_refused() {
    let temp = TempDir::new("cli-review-git");
    std::fs::create_dir(temp.path().join(".git")).unwrap();
    let out = temp.path().join("inside");
    let run = review(&["demo"], &out);
    assert_eq!(run.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&run.stderr).contains("outside a Git checkout"));
    assert!(!out.exists());
}

/// Two WAV files from the demonstration are compared by name, and a set
/// cannot be given with files or a pitch.
#[test]
fn files_are_compared_and_a_set_stands_alone() {
    let temp = TempDir::new("cli-review-compare");
    let demo = temp.path().join("demo");
    assert_eq!(review(&["demo"], &demo).status.code(), Some(0));
    let (steady, moving) = (demo.join("E5-Steady.wav"), demo.join("E5-Moving.wav"));
    let out = temp.path().join("pair");
    let run = review(
        &[
            "compare",
            steady.to_str().unwrap(),
            moving.to_str().unwrap(),
            "--hz",
            "659.255",
        ],
        &out,
    );
    assert_eq!(run.status.code(), Some(0), "{}", String::from_utf8_lossy(&run.stderr));
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("report.json")).unwrap()).unwrap();
    assert_eq!(report["cases"][0]["tracks"][1]["label"], "2 · E5-Moving");
    assert!(
        report["cases"][0]["tracks"][1]["motion"]["span_db"][1]
            .as_f64()
            .unwrap()
            > 6.0
    );

    let set = temp.path().join("set.json");
    std::fs::write(&set, "[]").unwrap();
    let both = review(
        &["compare", steady.to_str().unwrap(), "--set", set.to_str().unwrap()],
        &temp.path().join("both"),
    );
    assert_eq!(both.status.code(), Some(2));
    let one = review(&["compare", steady.to_str().unwrap()], &temp.path().join("one"));
    assert_eq!(one.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&one.stderr).contains("two to six"));
}
