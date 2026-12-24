//! Tests of reading a study again.

use super::super::{grid, render};
use super::*;
use kudelma_analysis::review::read::write_float;

/// A render is used again only while its record, its scene, and its sound
/// are the ones the study wrote.
#[test]
fn only_checked_scenes_and_sounds_are_used_again() {
    let folder = tempfile::tempdir().unwrap();
    let controls = grid("violin", None)[0];
    let take = render(folder.path(), "violin", "E5", 76, 0, &controls, 0.5).unwrap();
    let read = |record: &Value| model(folder.path(), "violin", "E5", 0, &controls, record);
    let (y, identity) = read(&take.meta).unwrap();
    assert_eq!(y, take.x);
    assert_eq!(json!(identity), take.meta["sha256"]);

    // A record for other settings, or for another file, is refused.
    let mut other = take.meta.clone();
    other["settings"]["weight"] = json!(41.0);
    assert!(read(&other).unwrap_err().to_string().contains("mismatched"));
    let mut elsewhere = take.meta.clone();
    elsewhere["filename"] = json!("../secret.wav");
    assert!(read(&elsewhere).unwrap_err().to_string().contains("mismatched"));

    // A changed sound, a missing sound, and a changed scene are refused.
    let wav = folder.path().join("violin-E5-0.wav");
    write_float(&wav, &vec![0.25; 4800]).unwrap();
    assert!(read(&take.meta).unwrap_err().to_string().contains("render"));
    std::fs::remove_file(&wav).unwrap();
    assert!(read(&take.meta).is_err());
    std::fs::write(folder.path().join("violin-E5-0.scene"), "changed").unwrap();
    assert!(read(&take.meta).unwrap_err().to_string().contains("scene"));
}

/// A map is made only of a fit at 48 kHz that used this list of recordings.
#[test]
fn a_map_needs_a_fit_with_this_list() {
    let folder = tempfile::tempdir().unwrap();
    let report = Report::new(folder.path().to_path_buf(), "map", json!({}));
    let study_of = |run: Value| study(&report, folder.path(), folder.path(), run.as_object());
    let error = study_of(json!({ "command": "tour", "rate": 48_000 })).unwrap_err();
    assert!(error.to_string().contains("fit study"), "{error}");
    let error = study_of(json!({ "command": "fit", "rate": 48_000, "tools": { "iowa.json": "other" } })).unwrap_err();
    assert!(error.to_string().contains("manifest"), "{error}");
    // With no record given and no report.json in the folder, there is no study.
    assert!(study(&report, folder.path(), folder.path(), None).is_err());
    let hash = digest_bytes(MANIFEST.as_bytes());
    let error = study_of(json!({ "command": "fit", "rate": 48_000, "tools": { "iowa.json": hash } })).unwrap_err();
    assert!(error.to_string().contains("violin-lock.json"), "{error}");
}

/// Saved controls must be the family's own two numbers.
#[test]
fn saved_controls_are_two_numbers_of_the_family() {
    assert_eq!(
        controls_of("violin", &json!({ "weight": 40, "place": 10 })).unwrap(),
        [("weight", 40.0), ("place", 10.0)]
    );
    assert!(controls_of("violin", &json!({ "weight": 40, "ring": 1 })).is_err());
    assert!(controls_of("marimba", &json!({ "ring": 1, "more": 2, "hardness": 0.4 })).is_err());
    assert!(controls_of("marimba", &json!({ "hardness": "soft", "ring": 1 })).is_err());
}
