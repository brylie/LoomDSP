//! The `kudelma-lab` command, run as a person runs it.

use std::process::{Command, Output};

/// Runs `kudelma-lab` with `words`.
fn lab(words: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kudelma-lab"))
        .args(words)
        .output()
        .unwrap()
}

/// What a run printed, when it worked.
fn printed(words: &[&str]) -> String {
    let out = lab(words);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

/// What a run complained about, when it failed.
fn complaint(words: &[&str]) -> String {
    let out = lab(words);
    assert!(!out.status.success());
    String::from_utf8(out.stderr).unwrap()
}

/// The list names each instrument, its source, and its controls.
#[test]
fn the_list_names_the_instruments() {
    let list = printed(&["list"]);
    assert!(list.contains("flute (sketch)"));
    assert!(list.contains("\nmodal-resonator\n"));
    assert!(list.contains("speed"));
}

/// A scene becomes a WAV file, and measuring the file finds the scene's pitch.
#[test]
fn a_scene_is_rendered_and_measured() {
    let folder = tempfile::tempdir().unwrap();
    let path = |name: &str| folder.path().join(name).display().to_string();
    let scene = path("ring.scene");
    std::fs::write(
        &scene,
        "instrument = modal-resonator\nbody = String\nseconds = 1\nnote = 0 1 220\n",
    )
    .unwrap();
    let out = path("sounds");
    assert!(printed(&["render", &scene, "--out", &out]).contains("pitch 220.00 Hz"));
    let wav = path("sounds/ring.wav");
    let measured = printed(&["measure", &wav]);
    assert!(
        measured.contains("pitch 220.0") || measured.contains("pitch 219.9"),
        "{measured}"
    );
    assert!(printed(&["measure", &wav, "--hz", "110"]).contains("pitch 110.00 Hz"));
    // The render and the measurement each leave a picture and the numbers.
    let more = path("more");
    printed(&[
        "measure",
        &wav,
        "--out",
        &more,
        "--from",
        "0.2",
        "--to",
        "0.7",
        "--step",
        "0.1",
    ]);
    for name in [
        "sounds/ring.png",
        "sounds/ring.csv",
        "sounds/ring.json",
        "more/ring.png",
    ] {
        assert!(std::fs::metadata(path(name)).unwrap().len() > 100, "{name}");
    }
    let table = std::fs::read_to_string(path("more/ring.csv")).unwrap();
    assert_eq!(table.lines().count(), 6);
}

/// A report is saved, and a run against it compares the two.
#[test]
fn a_report_is_saved_and_compared() {
    let folder = tempfile::tempdir().unwrap();
    let saved = folder.path().join("before.json").display().to_string();
    assert!(printed(&["report", "marimba", "--save", &saved]).contains("64 copies"));
    let again = printed(&["report", "marimba", "--against", &saved]);
    assert!(
        again.contains("Nothing changed.") || again.contains("% of real time"),
        "{again}"
    );
    let other = printed(&["report", "modal-resonator", "--against", &saved]);
    assert!(other.contains("modal-resonator: new"));
}

/// A sweep prints a line for each value of the control.
#[test]
fn a_control_is_swept() {
    let table = printed(&["sweep", "modal-resonator", "damping", "--steps", "3"]);
    assert_eq!(table.lines().count(), 5);
}

/// Each mistake says what is wrong and where.
#[test]
fn mistakes_are_explained() {
    assert!(complaint(&["report", "kazoo"]).contains("no instrument \"kazoo\""));
    assert!(complaint(&["sweep", "kazoo", "breath"]).contains("no instrument"));
    assert!(complaint(&["sweep", "reed", "x"]).contains("It has breath"));
    assert!(complaint(&["sweep", "reed", "breath", "--hz", "5"]).contains("30 to 5000"));
    assert!(complaint(&["render", "missing.scene"]).contains("missing.scene"));
    assert!(complaint(&["measure", "missing.wav"]).contains("missing.wav"));
    let folder = tempfile::tempdir().unwrap();
    let bad = folder.path().join("bad.scene");
    std::fs::write(&bad, "instrument = reed\nbreath = lots\n").unwrap();
    assert!(complaint(&["render", &bad.display().to_string()]).contains("line 2"));
    assert!(complaint(&["report", "reed", "--against", &bad.display().to_string()]).contains("bad.scene"));
}

/// A rate too low for the highest notes is refused, and says what is taken.
#[test]
fn a_low_rate_is_refused() {
    for words in [
        ["render", "--rate", "8000"].as_slice(),
        ["sweep", "violin", "weight", "--rate", "8000"].as_slice(),
    ] {
        let said = complaint(words);
        assert!(said.contains("44100..=192000"), "{said}");
    }
}
