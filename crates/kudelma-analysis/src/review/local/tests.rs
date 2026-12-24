//! Tests of the comparisons of local files.

use super::*;
use serde_json::{Value, json};

/// A report that writes into `out`.
fn report(out: &Path) -> Report {
    Report::new(out.to_path_buf(), "compare", json!({ "commit": "test" }))
}

/// Writes one second of a 440 Hz sine in stereo, the right channel turned
/// over, silent for its first 100 ms.
fn write_stereo(path: &Path, gain: f64) {
    let left: Vec<f32> = (0..RATE)
        .map(|i| {
            if i < 4800 {
                0.0
            } else {
                (gain * (TAU * 440.0 * i as f64 / RATE as f64).sin()) as f32
            }
        })
        .collect();
    let right = left.iter().map(|v| -v).collect();
    crate::write_wav(
        path,
        &crate::Audio {
            sample_rate: RATE as u32,
            channels: vec![left, right],
        },
    )
    .unwrap();
}

/// A set of two stereo files is lined up at the onsets, matched in level,
/// and written with nothing from a title or a label as markup or a formula.
#[test]
fn a_set_is_lined_up_matched_and_escaped() {
    let folder = tempfile::tempdir().unwrap();
    write_stereo(&folder.path().join("a.wav"), 0.5);
    write_stereo(&folder.path().join("b.wav"), 0.1);
    let title = "</script><img src=x>";
    let spec = folder.path().join("set.json");
    let cases = format!(
        r#"[{{"title": {}, "hz": 440, "tracks": {{"other": "b.wav", "=sum()": "a.wav"}}}}]"#,
        json!(title)
    );
    std::fs::write(&spec, cases).unwrap();
    let out = folder.path().join("report");
    std::fs::create_dir(&out).unwrap();
    let mut report = report(&out);
    set(&mut report, &spec).unwrap();
    let page = std::fs::read_to_string(report.finish().unwrap()).unwrap();

    let saved: Value = serde_json::from_str(&std::fs::read_to_string(out.join("report.json")).unwrap()).unwrap();
    let tracks = &saved["cases"][0]["tracks"];
    // The order of the file is kept, not the order of the names.
    assert_eq!(
        (tracks[0]["label"].as_str(), tracks[1]["label"].as_str()),
        (Some("other"), Some("=sum()"))
    );
    assert_eq!(
        (tracks[0]["onset"].as_u64(), tracks[1]["onset"].as_u64()),
        (Some(4800), Some(4800))
    );
    let apart = tracks[0]["gain_db"].as_f64().unwrap() - tracks[1]["gain_db"].as_f64().unwrap();
    assert!((apart - 20.0 * 5.0_f64.log10()).abs() < 1e-5, "{apart}");
    assert_eq!(tracks[0]["level_db"].as_array().unwrap().len(), 90);
    assert_eq!(tracks[0]["playback_channels"], 2);
    assert_eq!(tracks[0]["source"]["filename"], "b.wav");
    assert!(tracks[0]["motion"].get("span_db").is_some());

    assert!(!page.contains(title));
    assert!(!page.contains("https://"));
    // Each preview is the second of sound after 60 ms of silence, in stereo
    // and 16 bits: 44 + 50,880 · 4 bytes, so 271,420 characters.
    let clips: Vec<&str> = page
        .split("base64,")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .collect();
    assert_eq!(clips.iter().map(|c| c.len()).collect::<Vec<_>>(), vec![271_420; 2]);
    let table = std::fs::read_to_string(out.join("tracks.csv")).unwrap();
    assert!(table.lines().nth(2).unwrap().contains(",'=sum(),"), "{table}");
}

/// Files named on the command line are numbered in their order.
#[test]
fn named_files_are_numbered() {
    let folder = tempfile::tempdir().unwrap();
    let paths = [folder.path().join("base.wav"), folder.path().join("new.wav")];
    for path in &paths {
        write_stereo(path, 0.3);
    }
    let mut report = report(folder.path());
    files(&mut report, &paths, None).unwrap();
    assert_eq!(report.cases[0]["tracks"][1]["label"], "2 · new");
    assert_eq!(report.cases[0]["title"], "Local WAVs");
    assert!(report.cases[0]["tracks"][0].get("motion").is_none());
}

/// One file, seven files, a pitch out of range, a sound under 10 ms, and a
/// set that is not a list of cases are refused.
#[test]
fn a_comparison_outside_its_limits_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.wav");
    write_stereo(&path, 0.3);
    let mut report = report(folder.path());
    assert!(files(&mut report, std::slice::from_ref(&path), None).is_err());
    assert!(files(&mut report, &vec![path.clone(); 7], None).is_err());
    for hz in [0.5, 30_000.0, f64::NAN] {
        assert!(files(&mut report, &[path.clone(), path.clone()], Some(hz)).is_err());
    }
    let short = folder.path().join("short.wav");
    crate::write_wav(
        &short,
        &crate::Audio {
            sample_rate: RATE as u32,
            channels: vec![vec![0.5; 100]],
        },
    )
    .unwrap();
    assert!(
        files(&mut report, &[path.clone(), short], None)
            .unwrap_err()
            .0
            .contains("10 ms")
    );
    let spec = folder.path().join("set.json");
    for bad in [
        "{}",
        "[1]",
        "[{\"title\": \"a\", \"tracks\": [\"a.wav\"]}]",
        "[{\"tracks\": {\"a\": 1}}]",
    ] {
        std::fs::write(&spec, bad).unwrap();
        assert!(set(&mut report, &spec).is_err(), "{bad}");
    }
    assert!(set(&mut report, &folder.path().join("none.json")).is_err());
}

/// The demonstration writes its four tones and two cases, and the moving
/// tone's harmonics move while the steady one's do not.
#[test]
fn the_demonstration_shows_steady_and_moving_harmonics() {
    let folder = tempfile::tempdir().unwrap();
    let mut report = report(folder.path());
    demo(&mut report).unwrap();
    assert_eq!(report.cases.len(), 2);
    assert!(folder.path().join("G5-Moving.wav").is_file());
    let spans = |track: usize| {
        report.cases[0]["tracks"][track]["motion"]["span_db"][1]
            .as_f64()
            .unwrap()
    };
    assert!(spans(0) < 0.05);
    assert!(spans(1) > 6.0);
}
