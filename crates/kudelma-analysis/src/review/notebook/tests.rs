//! Tests of the listening page's writer.

use super::*;

/// Read both clocks and an unmatched case back from a saved comparison.
/// A formula stays text and a cut leaves the later readings blank.
#[test]
fn the_curves_keep_their_own_duration_and_the_shared_clock() {
    let dir = tempfile::tempdir().unwrap();
    let mut run = report(dir.path());
    let mut case = Case {
        title: "Test, two levels".into(),
        matched: Some(0.1),
        tracks: vec![
            Track::mono("=test", vec![0.5; RATE / 4], json!({})),
            Track::mono("Second", vec![0.25; RATE / 8], json!({})),
            Track::mono("Third", vec![0.125; RATE / 6], json!({})),
        ],
        ..Case::default()
    };
    run.case(&case).unwrap();
    case.matched = None;
    run.case(&case).unwrap();
    let page = std::fs::read_to_string(run.finish().unwrap()).unwrap();
    let saved: Value = serde_json::from_slice(&std::fs::read(dir.path().join("report.json")).unwrap()).unwrap();
    let first = &saved["cases"][0]["curves"];
    assert_eq!(first["pairs"].as_array().unwrap().len(), 3);
    assert_eq!(first["tracks"][0]["short_dbfs"].as_array().unwrap().len(), 50);
    assert_eq!(first["pairs"][0]["delta"]["raw_db"][0], 6.02);
    assert!(saved["cases"][1].get("curves").is_none());
    assert!(page.contains("shape_db"));
    let csv = std::fs::read_to_string(dir.path().join("curves.csv")).unwrap();
    let rows: Vec<_> = csv.lines().collect();
    assert_eq!(rows.len(), 1 + 50 + 50 + 33);
    assert_eq!(rows[1], "\"Test, two levels\",'=test,Second,0,-6.021,-12.041,,,,");
    assert_eq!(
        rows[7],
        "\"Test, two levels\",'=test,Second,30,-6.021,-12.041,-6.021,-12.041,6.02,0.0"
    );
    assert_eq!(rows[40], "\"Test, two levels\",'=test,Second,195,-6.021,,-6.021,,,");
}

/// One second of a rising ramp from 0 to 1.
fn ramp() -> Vec<f64> {
    (0..RATE).map(|i| i as f64 / RATE as f64).collect()
}

/// A report that writes into `out`.
fn report(out: &Path) -> Report {
    Report::new(out.to_path_buf(), "tour", json!({ "commit": "test" }))
}

/// Read a matched comparison back from the files. A case keeps its own
/// cues, or offers only the intervals that every track can reach.
#[test]
fn timing_and_bands_reach_the_private_player_and_table() {
    let folder = tempfile::tempdir().unwrap();
    let mut report = report(folder.path());
    let track = |duration, gain| {
        Track::mono(
            "Strike",
            (0..duration)
                .map(|i| gain * (std::f64::consts::TAU * 1600. * i as f64 / RATE as f64).sin())
                .collect(),
            json!({"read":{"sample_rate":16000,"sha256":"the-input"}}),
        )
    };
    let mut case = Case {
        title: "Test".into(),
        matched: Some(0.1),
        origin: Some(0),
        tracks: vec![track(RATE, 0.5), track(RATE / 4, 0.25)],
        ..Case::default()
    };
    report.case(&case).unwrap();
    case.cues = vec![("Own".into(), 0.1, 0.2)];
    report.case(&case).unwrap();
    case.matched = None;
    case.cues.clear();
    report.case(&case).unwrap();
    let page = std::fs::read_to_string(report.finish().unwrap()).unwrap();
    let csv = std::fs::read_to_string(folder.path().join("bands.csv")).unwrap();
    assert!(page.contains("id=\"envelopes\""));
    let data: Value = serde_json::from_slice(&std::fs::read(folder.path().join("report.json")).unwrap()).unwrap();
    let cases = &data["cases"];
    assert_eq!(cases[0]["cues"].as_array().unwrap().len(), 1);
    assert_eq!(cases[0]["cues"][0][1], 0.14);
    assert_eq!(cases[0]["cues"][0][2], 0.245);
    assert_eq!(cases[1]["cues"][0][0], "Own");
    assert_eq!(cases[2]["cues"], json!([]));
    assert!(cases[2]["tracks"][0].get("envelope").is_none());
    let readings = &cases[0]["tracks"][0]["envelope"]["windows"][2]["readings"];
    assert_eq!(readings[5]["level_db"].as_f64(), Some(0.));
    assert_eq!(readings[7], Value::Null);
    assert!(csv.contains("Test,Strike,the-input,fixed,35,85,1250"));
    assert_eq!(csv.lines().count(), band_rows(&report.cases).len());
}

/// The rows for a known note name the multiples and keep the original
/// source rate. An out-of-range group has no peak or level.
#[test]
fn the_band_table_keeps_the_pitch_and_the_source_rate() {
    let folder = tempfile::tempdir().unwrap();
    let mut report = report(folder.path());
    let case = Case {
        title: "Test".into(),
        matched: Some(0.1),
        origin: Some(0),
        tracks: vec![Track::mono("Note", ramp(), json!({"sample_rate":8_000}))],
        hz: Some(500.),
        ..Case::default()
    };
    report.case(&case).unwrap();
    let rows = band_rows(&report.cases);
    let missing = rows
        .iter()
        .find(|row| row.ends_with(&[json!(500.), json!(5), json!(8)]))
        .unwrap();
    assert_eq!(missing[6], 2250.);
    assert_eq!(missing[7], 4250.);
    assert!(missing[8].is_null());
    assert!(missing[12].is_null());
}

/// Base64 follows the standard's own examples, with padding.
#[test]
fn base64_follows_the_standard() {
    for (plain, coded) in [
        ("", ""),
        ("f", "Zg=="),
        ("ab", "YWI="),
        ("foo", "Zm9v"),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(plain.as_bytes()), coded);
    }
    assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
}

/// A preview is a 16-bit WAV file: a header of 44 bytes, the silence, then
/// each frame with its channels in turn.
#[test]
fn a_preview_is_a_16_bit_wav_file() {
    let sound = Sound {
        left: vec![1.0, -1.0],
        right: Some(vec![0.5, 2.0]),
    };
    let text = listen(&sound, 0.5, 1);
    // 44 + 3 frames of 4 bytes is 56 bytes, so 76 characters.
    assert_eq!(text.len(), 76);
    assert!(text.starts_with("UklGR"));
    // Half of full scale is 16,383.5, which goes to the even 16,384. A sample
    // past full scale is held there and does not wrap.
    // The file is 56 bytes, so its last 14 start a group of three.
    let end = base64(&[0, 0, 0, 0, 0, 0, 0x00, 0x40, 0x00, 0x20, 0x00, 0xc0, 0xff, 0x7f]);
    assert!(text.ends_with(&end), "{text}");
}

/// A run's folder is new, private, and outside any Git checkout.
#[test]
fn a_run_needs_a_new_folder_outside_git() {
    let folder = tempfile::tempdir().unwrap();
    let out = fresh_folder(&folder.path().join("a/run")).unwrap();
    assert!(out.is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&out).unwrap().permissions().mode() & 0o777, 0o700);
    }
    assert!(fresh_folder(&out).unwrap_err().0.contains("exists"));
    std::fs::create_dir(folder.path().join("a/.git")).unwrap();
    assert!(
        fresh_folder(&folder.path().join("a/other"))
            .unwrap_err()
            .0
            .contains("Git")
    );
    assert!(fresh_folder(&folder.path().join("a/deep/er/still")).is_err());
    // A `..` through a folder that is not there would hide the checkout.
    let hidden = folder.path().join("missing/../a/run2");
    assert!(fresh_folder(&hidden).is_err());
    // Windows takes the `..` out of the path first, and then the checkout
    // is seen: the refusal is the same, with another message.
    #[cfg(unix)]
    assert!(fresh_folder(&hidden).unwrap_err().0.contains(".."));
    assert!(!folder.path().join("missing").exists());
}

/// Text a spreadsheet could run gets a quote mark, and a comma or a quote
/// is quoted the usual way.
#[test]
fn a_table_cannot_carry_a_formula() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("t.csv");
    let rows = vec![vec![
        json!(" =sum()"),
        json!("a,\"b\""),
        json!(null),
        json!(true),
        json!(1.5),
        json!("@x"),
        json!("-1"),
    ]];
    csv_rows(&path, &rows).unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "' =sum(),\"a,\"\"b\"\"\",,True,1.5,'@x,'-1\r\n"
    );
}

/// The page holds only the bundled markup: a title that is markup stays
/// data, and nothing points at a network.
#[test]
fn a_title_never_becomes_markup() {
    let folder = tempfile::tempdir().unwrap();
    let mut report = report(folder.path());
    let title = "</script><img src=x>";
    report
        .case(&Case {
            title: title.to_owned(),
            tracks: vec![Track::mono("a", ramp(), json!({}))],
            ..Case::default()
        })
        .unwrap();
    let page = std::fs::read_to_string(report.finish().unwrap()).unwrap();
    assert!(!page.contains(title));
    assert!(page.contains("\\u003c/script>\\u003cimg src=x>"));
    assert!(!page.contains("https://") && !page.contains("http://"));
    assert!(page.contains("default-src 'none'"));
    assert_eq!(page.matches("data:audio/wav;base64,").count(), 1);
    assert!(!page.contains("map.html\">Explore"));
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.path().join("report.json")).unwrap()).unwrap();
    assert_eq!(saved["cases"][0]["title"], title);
    assert_eq!(saved["run"]["command"], "tour");
    assert_eq!(saved["run"]["tools"].as_object().unwrap().len(), 4);
}

/// With no matching, every track of a case gets one gain, the levels cover
/// the whole sound, and nothing is moved.
#[test]
fn an_unmatched_case_keeps_one_gain_and_its_timing() {
    let folder = tempfile::tempdir().unwrap();
    let mut report = report(folder.path());
    let stereo = |scale: f64| Sound {
        left: ramp().iter().map(|v| v * scale).collect(),
        right: Some(ramp().iter().map(|v| -v * scale).collect()),
    };
    let tracks = vec![
        Track {
            label: "New".into(),
            sound: stereo(1.0),
            meta: json!({}),
        },
        Track {
            label: "Old".into(),
            sound: stereo(0.5),
            meta: json!({}),
        },
    ];
    report
        .case(&Case {
            title: "Mix".into(),
            group: "Library".into(),
            tracks,
            ..Case::default()
        })
        .unwrap();
    let tracks = &report.cases[0]["tracks"];
    assert_eq!(tracks[0]["gain_db"], tracks[1]["gain_db"]);
    assert_eq!(tracks[1]["level_db"].as_array().unwrap().len(), 100);
    assert_eq!(tracks[1]["preview_pad"], 0);
    assert_eq!(tracks[1]["playback_channels"], 2);
    assert!(tracks[1].get("attack").is_none() && tracks[1].get("motion").is_none());
    assert_eq!(report.cases[0]["match"], Value::Null);
    assert_eq!(report.rows[2][1], "Old");
}

/// The link to the map is there only when the map is.
#[test]
fn the_page_links_to_a_map_that_is_there() {
    let folder = tempfile::tempdir().unwrap();
    let mut report = report(folder.path());
    report
        .case(&Case {
            title: "a".into(),
            tracks: vec![Track::mono("a", ramp(), json!({}))],
            ..Case::default()
        })
        .unwrap();
    std::fs::write(folder.path().join("map.html"), "").unwrap();
    assert!(
        std::fs::read_to_string(report.finish().unwrap())
            .unwrap()
            .contains("href=\"map.html\"")
    );
}

/// A report with no case, a case with no track or with seven, and a sample
/// that is not a number are all errors.
#[test]
fn an_empty_or_broken_case_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let mut report = report(folder.path());
    assert!(report.finish().is_err());
    assert!(report.case(&Case::default()).is_err());
    let seven = (0..7).map(|_| Track::mono("a", ramp(), json!({}))).collect();
    assert!(
        report
            .case(&Case {
                tracks: seven,
                ..Case::default()
            })
            .is_err()
    );
    let broken = vec![Track::mono("a", vec![f64::NAN; 4800], json!({}))];
    assert!(
        report
            .case(&Case {
                tracks: broken,
                ..Case::default()
            })
            .is_err()
    );
}

/// A quieter copy changes the signed raw reading. Its shape and colour
/// agree until the copy ends. An out-of-range band stays empty.
#[test]
fn band_curves_keep_both_clocks_and_the_sign_of_a_gain_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut run = report(dir.path());
    let signal = |gain: f64, len, rate| {
        Track::mono(
            "String",
            (0..len)
                .map(|i| gain * (std::f64::consts::TAU * 1600. * i as f64 / RATE as f64).sin())
                .collect(),
            json!({"read":{"sample_rate":rate}}),
        )
    };
    let case = Case {
        title: "One".into(),
        matched: Some(0.1),
        hz: Some(400.),
        origin: Some(0),
        tracks: vec![signal(0.5, RATE / 4, 48000), signal(0.25, RATE / 8, 8000)],
        ..Case::default()
    };
    run.case(&case).unwrap();
    let page = std::fs::read_to_string(run.finish().unwrap()).unwrap();
    assert!(page.contains("id=\"bandmotion\""));
    let bands = &run.cases[0]["curves"]["bands"];
    assert_eq!(bands[0][0]["width_ms"], 80.);
    assert_eq!(bands[0][2]["width_ms"], 20.);
    assert_eq!(bands[0][5]["width_ms"], 10.);
    assert_eq!(bands[0][9]["multiples"]["first"], 1);
    assert_eq!(bands[1][6]["points"], json!([]));
    let csv = std::fs::read_to_string(dir.path().join("band-curves.csv")).unwrap();
    let data: Vec<_> = csv
        .lines()
        .skip(1)
        .map(|row| row.split(',').collect::<Vec<_>>())
        .filter(|row| row[3] == "fixed" && row[4].parse::<f64>().unwrap() == 1250.)
        .collect();
    assert_eq!(data.len(), 97);
    assert_eq!(&data[1][6..9], &["2.5", "7.5", "12.5"]);
    for i in [11, 14, 17] {
        let expected = if i == 11 { 6.0206 } else { 0. };
        assert!((data[1][i].parse::<f64>().unwrap() - expected).abs() < 0.003);
    }
    assert!(!data[47][9].is_empty());
    assert_eq!(data[47][10], "");
    assert_eq!(data[47][11], "");
    assert_eq!(data[47][17], "");
}

/// Opposite changes in one band do not cancel in the time series.
/// The fundamental stays steady while the upper band changes strength.
#[test]
fn a_changing_overtone_reverses_the_signed_difference() {
    let dir = tempfile::tempdir().unwrap();
    let mut run = report(dir.path());
    let track = |reverse| {
        Track::mono(
            "Wind",
            (0..RATE / 2)
                .map(|i| {
                    let phase = std::f64::consts::TAU * 400. * i as f64 / RATE as f64;
                    let gain = if (i < RATE / 4) ^ reverse { 0.2 } else { 0.05 };
                    0.4 * phase.sin() + gain * (4. * phase).sin()
                })
                .collect(),
            json!({}),
        )
    };
    let case = Case {
        title: "Opposite".into(),
        matched: Some(0.2),
        origin: Some(0),
        tracks: vec![track(false), track(true)],
        ..Case::default()
    };
    run.case(&case).unwrap();
    let bands = &run.cases[0]["curves"]["bands"];
    let difference = |i: usize, j: usize| {
        let get = |t: usize| bands[t][i]["points"][j][0].as_f64().unwrap();
        get(0) - get(1)
    };
    assert!(difference(5, 30) > 11.9);
    assert!(difference(5, 150) < -11.9);
    assert!(difference(3, 30).abs() < 0.1);
    assert!(difference(3, 65).abs() < 0.1);
}
