//! Tests of the first-listen reels and of the one-control patch edits.

use super::*;
use kudelma_test::TempDir;

/// A report that writes into `out`.
fn report(out: &Path) -> Report {
    Report::new(out.to_path_buf(), "tour", json!({ "commit": "test" }))
}

/// Each part of a reel gets a cue from its start to its end: the fifth of
/// six parts of 100 ms runs from 0.4 to 0.5 s.
#[test]
fn a_reel_has_a_cue_for_each_part() {
    let temp = TempDir::new("cli-review-reel");
    let mut report = report(temp.path());
    let parts = pairs()
        .into_iter()
        .map(|(_, name, _, _)| (name.to_owned(), vec![0.0; 4800], json!({})))
        .collect();
    reel(&mut report, "Pairs", parts, "").unwrap();
    assert_eq!(report.cases[0]["cues"][4], json!(["Viola", 0.4, 0.5]));
    assert_eq!(report.cases[0]["group"], "First listen");
    assert_eq!(
        report.cases[0]["tracks"][0]["source"]["parts"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
}

/// The fade ends in silence and leaves the start alone.
#[test]
fn a_part_fades_out_over_50_ms() {
    let mut x = vec![1.0; 4800];
    fade(&mut x);
    assert_eq!((x[0], x[2399], x[2400], x[4799]), (1.0, 1.0, 1.0, 0.0));
    assert!((x[3600] - 0.5).abs() < 0.001);
    fade(&mut []);
}

/// A patch the tour has no edit for adds nothing, and a patch whose text
/// has changed is named as skipped, not guessed at.
#[test]
fn a_control_edit_needs_its_exact_text() {
    let temp = TempDir::new("cli-review-edit");
    let mut report = report(temp.path());
    let sound = Sound::mono(vec![0.0; 4800]);
    let other = temp.path().join("other.ron");
    std::fs::write(&other, "Patch()").unwrap();
    alternative(&mut report, &other, &sound, &json!({})).unwrap();
    assert!(report.info.get("skipped").is_none());
    let changed = temp.path().join("shaken-groove.ron");
    std::fs::write(&changed, "\"level3\": 0.9").unwrap();
    alternative(&mut report, &changed, &sound, &json!({})).unwrap();
    assert_eq!(
        report.info["skipped"],
        json!(["Lower shaker · patch changed, review the control edit"])
    );
    assert!(report.cases.is_empty());
}

/// The two library patches the tour edits hold the text of their edit
/// exactly once, so the trial versions are made.
#[test]
fn the_library_patches_hold_the_text_to_edit() {
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches");
    for (file, text) in [
        ("six-bowed-strings-one-tune.ron", "\"instrument\": \"Violin\""),
        ("shaken-groove.ron", "\"level3\": 0.8"),
    ] {
        let patch = std::fs::read_to_string(library.join(file)).unwrap();
        assert_eq!(patch.matches(text).count(), 1, "{file}");
    }
}

/// A patch plays from a private copy of the bytes that are hashed: the hash
/// is the file's own, the copy and the rendered file are gone after, and a
/// second run gives the same sound.
#[test]
fn a_patch_plays_from_the_bytes_that_are_hashed() {
    let temp = kudelma_test::TempDir::new("cli-review-mix");
    let patch = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/fm-feedback.ron");
    let (sound, audio, hash) = mix(temp.path(), &patch, 1).unwrap();
    assert_eq!(hash, digest_bytes(&std::fs::read(&patch).unwrap()));
    assert_eq!(sound.left.len(), 48_000);
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    let (_, again, _) = mix(temp.path(), &patch, 1).unwrap();
    assert_eq!(audio, again);
    assert!(mix(temp.path(), &temp.path().join("none.ron"), 1).is_err());
}
