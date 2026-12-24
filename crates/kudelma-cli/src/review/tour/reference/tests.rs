//! Tests of the recordings against their voices, with a made-up recording.

use super::*;
use kudelma_analysis::review::notebook::Report;
use kudelma_analysis::review::read::{digest, write_float};
use kudelma_analysis::review::references::recordings;
use kudelma_test::TempDir;

/// A run in a new folder under `temp`.
fn report(temp: &TempDir) -> Report {
    let folder = temp.path().join("run");
    std::fs::create_dir(&folder).unwrap();
    Report::new(folder, "tour", json!({ "commit": "test" }))
}

/// A made-up recording in `folder`, listed with its true hash: a quarter
/// second of silence, then a tone of `hz` that is `shaped` over its
/// `seconds`, as a WAV file named `file`.
fn written(folder: &Path, file: &str, hz: f64, seconds: f64, shaped: impl Fn(f64) -> f64) -> Recording {
    let silence = RATE / 4;
    let x: Vec<f64> = (0..silence + (seconds * RATE as f64) as usize)
        .map(|i| {
            let t = (i as f64 - silence as f64) / RATE as f64;
            if t < 0.0 {
                0.0
            } else {
                0.5 * shaped(t) * (std::f64::consts::TAU * hz * t).sin()
            }
        })
        .collect();
    let mut item = recordings().remove(0);
    item.file = file.into();
    write_float(&folder.join(&item.file), &x).unwrap();
    item.sha256 = digest(&folder.join(&item.file)).unwrap();
    item
}

/// A made-up recording of a marimba's C4: a decaying tone.
fn made_up(folder: &Path) -> Recording {
    written(folder, "made-up.wav", 261.63, 1.0, |t| (-4.0 * t).exp())
}

/// One number of a line of the table.
fn number(line: &str, column: usize) -> f64 {
    line.split(',').nth(column).unwrap().parse().unwrap()
}

/// With no folder the tour reads no recording, writes no table, adds no
/// case, and says so in the page's heading.
#[test]
fn no_folder_reads_no_recording() {
    let temp = TempDir::new("cli-review-no-references");
    let mut report = report(&temp);
    let mut tour = Tour::new(&mut report, None).unwrap();
    tour.recordings(None, &recordings()).unwrap();
    assert!(tour.report.cases.is_empty());
    assert!(!tour.report.out.join("references.csv").exists());
    assert!(tour.report.info["skipped"][0].as_str().unwrap().contains("no folder"));
}

/// A recording that is there is measured against its voice at every
/// velocity. A missing one is named and passed over. The kept sounds of
/// the tour gain nothing, so a recording is never taken for our own sound.
#[test]
fn a_recording_is_measured_against_its_voice() {
    let temp = TempDir::new("cli-review-references");
    let shared = temp.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    let mut missing = made_up(&shared);
    let item = made_up(&shared);
    missing.file = "absent.wav".into();
    let mut report = report(&temp);
    let mut tour = Tour::new(&mut report, None).unwrap();
    tour.recordings(Some(&shared), &[item.clone(), missing]).unwrap();
    let text = std::fs::read_to_string(tour.report.out.join("references.csv")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2 + LADDER.len());
    assert!(lines[0].starts_with("recording,instrument,key,source,velocity,dynamic,attack_ms"));
    assert!(lines[1].contains(",recording,,ff,") && lines[7].contains(",voice,127,,"));
    // The row that the tour wrote. The recording is read from its onset,
    // past the silence before it: its first 80 ms hold the tone.
    assert!((number(lines[1], 7) - 261.63).abs() < 8.0 && (number(lines[1], 8) - 261.63).abs() < 5.0);
    let case = &tour.report.cases[0];
    assert_eq!(case["group"], "Against a recording");
    assert_eq!(case["tracks"].as_array().unwrap().len(), 1 + HEARD.len());
    assert!(case["note"].as_str().unwrap().contains(&item.credit));
    assert_eq!(tour.report.info["references"]["missing"], json!(["absent.wav"]));
    assert!(tour.report.info["skipped"][0].as_str().unwrap().contains("1 of 2"));
    assert_eq!(tour.report.info["references"]["used"], json!(["made-up.wav"]));
    assert!(tour.index.is_empty() && tour.report.cases.len() == 1);
}

/// Both bass drums keep their own settings across the ladder. A third
/// recording of the same drum still gets the usual one.
#[test]
fn each_bass_drum_gets_its_own_stroke() {
    let temp = TempDir::new("cli-review-bass-drums");
    let mut report = report(&temp);
    let mut tour = Tour::new(&mut report, None).unwrap();
    let mut item = written(temp.path(), "bass.wav", 40.0, 0.45, |t| (-5.0 * t).exp());
    item.module = "drum".into();
    item.voice = "Bass drum".into();
    for (id, setting, control) in [
        ("vcsl-bass-drum", "Damp at 50%", r#""damp":0.5"#),
        ("vcsl-bass-drum-concert", "Ring at 3", r#""ring":3.0"#),
    ] {
        item.id = id.into();
        tour.against_recording(temp.path(), &item, &mut Vec::new(), &mut super::tuning::Table::new())
            .unwrap();
        let case = tour.report.cases.last().unwrap();
        assert!(case["note"].as_str().unwrap().contains(setting));
        let tracks = case["tracks"].as_array().unwrap();
        assert_eq!(tracks.len(), HEARD.len() + 1);
        for track in &tracks[1..] {
            let patch = track["source"]["patch"].as_str().unwrap();
            assert!(patch.contains(control), "{patch}");
            assert!(!patch.contains(r#"1,"pitch""#));
        }
    }
    let (other, note) = stroke("other");
    assert_eq!(other.params, Play::default().params);
    assert!(note.is_empty());
}

/// A bowed recording is answered with a note held as long as its own, and
/// the note under the case gives the voice's softest velocity first.
#[test]
fn a_bowed_voice_holds_as_long_as_the_recording() {
    let temp = TempDir::new("cli-review-bowed-reference");
    let shared = temp.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    let mut item = written(&shared, "held.wav", 659.26, 0.7, |_| 1.0);
    (item.module, item.voice, item.key) = ("bowed-string".into(), "Violin".into(), 76);
    let mut report = report(&temp);
    let mut tour = Tour::new(&mut report, None).unwrap();
    tour.recordings(Some(&shared), &[item]).unwrap();
    let case = &tour.report.cases[0];
    let held = case["tracks"][1]["source"]["events"][0][3].as_f64().unwrap();
    assert!((held - 700.0).abs() < 15.0, "{held}");
    let text = std::fs::read_to_string(tour.report.out.join("references.csv")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let (soft, hard) = (number(lines[2], 8), number(lines[7], 8));
    assert!(format!("{soft:.0}") != format!("{hard:.0}"));
    let note = case["note"].as_str().unwrap();
    assert!(note.contains(&format!("voice {soft:.0} Hz at velocity 20 and {hard:.0} Hz at 127")));
}

/// A two-partial note 40 cents sharp. The normal case still uses the
/// original key. A second case must contain an independently measured
/// performance of the same recording, gate and MIDI note.
#[test]
fn a_pitch_match_is_a_measured_second_performance() {
    let temp = TempDir::new("cli-review-bend");
    let shared = temp.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    let hz = 440.0 * 2.0_f64.powf(40.0 / 1200.0);
    let mut item = written(&shared, "sharp.wav", hz, 0.6, |t| {
        0.56 + 0.34 * (std::f64::consts::TAU * hz * t).cos()
    });
    (item.module, item.voice, item.key) = ("bowed-string".into(), "Violin".into(), 69);
    let mut report = report(&temp);
    let mut tour = Tour::new(&mut report, None).unwrap();
    tour.recordings(Some(&shared), &[item]).unwrap();
    let table = std::fs::read_to_string(tour.report.out.join("pitch.csv")).unwrap();
    assert_eq!(tour.report.cases.len(), 2, "{table}");
    let normal = &tour.report.cases[0];
    let other = &tour.report.cases[1];
    assert_eq!(normal["group"], "Against a recording");
    assert_eq!(other["group"], "At the recorded pitch");
    assert_ne!(normal["title"], other["title"]);
    assert_eq!(normal["tracks"][0]["source"], other["tracks"][0]["source"]);
    assert_eq!(normal["tracks"].as_array().unwrap().len(), 4);
    assert!(normal["tracks"][1]["source"].get("initial_pitch_bend").is_none());
    let tracks = other["tracks"].as_array().unwrap();
    assert!(tracks.len() >= 2);
    for track in &tracks[1..] {
        let source = &track["source"];
        let result = source["intonation"]["spacing_hz"].as_f64().unwrap();
        assert!(kudelma_analysis::tone::cents(result, hz).abs() <= 5.0, "{table}");
        assert!(source["initial_pitch_bend"].as_i64().unwrap() > 0);
        assert_eq!(source["events"][0][1], 69);
        assert_eq!(source["events"][0][3], normal["tracks"][1]["source"]["events"][0][3]);
    }
    for source in ["recording", "key", "bend"] {
        assert!(table.lines().skip(1).any(|line| line.split(',').nth(3) == Some(source)));
    }
    let original = std::fs::read_to_string(tour.report.out.join("references.csv")).unwrap();
    assert_eq!(original.lines().count(), 8);
}

/// A clear note an octave below its label still has a useful pitch.
/// A reference with a lone spectral line has no dependable spacing.
/// Neither gives a plausible pair for listening at a corrected pitch.
#[test]
fn an_octave_error_and_a_lone_peak_stay_in_the_original_group() {
    let temp = TempDir::new("cli-review-mislabelled");
    let shared = temp.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    let mut low = written(&shared, "octave.wav", 220.0, 0.6, |t| {
        0.56 + 0.34 * (std::f64::consts::TAU * 220.0 * t).cos()
    });
    let mut bare = written(&shared, "bare.wav", 440.0, 0.6, |_| 0.7);
    for item in [&mut low, &mut bare] {
        item.id = item.file.clone();
        (item.module, item.voice, item.key) = ("bowed-string".into(), "Viola".into(), 69);
    }
    let mut report = report(&temp);
    let mut tour = Tour::new(&mut report, None).unwrap();
    tour.recordings(Some(&shared), &[low, bare]).unwrap();
    let cases = &tour.report.cases;
    assert_eq!(cases.len(), 2);
    assert!(cases.iter().all(|c| c["group"] == "Against a recording"));
    let first = &cases[0]["tracks"][0]["source"]["intonation"];
    assert!((first["spacing_hz"].as_f64().unwrap() - 220.0).abs() < 0.1);
    assert!(cases[1]["tracks"][0]["source"]["intonation"]["spacing_hz"].is_null());
    let table = std::fs::read_to_string(tour.report.out.join("pitch.csv")).unwrap();
    assert_eq!(table.lines().count(), 9);
    assert!(table.lines().skip(1).all(|line| !line.contains(",bend,")));
}

/// A folder that is named and is not there stops the tour: it is not read
/// as a folder with every recording missing.
#[test]
fn a_folder_that_is_not_there_stops_the_tour() {
    let temp = TempDir::new("cli-review-absent-references");
    let mut report = report(&temp);
    let mut tour = Tour::new(&mut report, None).unwrap();
    let error = tour
        .recordings(Some(&temp.path().join("absent")), &recordings())
        .unwrap_err()
        .to_string();
    assert!(error.contains("not a folder of recordings"));
}

/// A file that is not the listed one stops the tour.
#[test]
fn a_changed_recording_stops_the_tour() {
    let temp = TempDir::new("cli-review-changed");
    let shared = temp.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    let mut item = made_up(&shared);
    item.sha256 = "0".repeat(64);
    let mut report = report(&temp);
    let mut tour = Tour::new(&mut report, None).unwrap();
    let error = tour.recordings(Some(&shared), &[item]).unwrap_err().to_string();
    assert!(error.contains("not the listed recording"));
}

/// A recording is placed below, inside, or above the voice's own range,
/// and not at all when either was not measured.
#[test]
fn a_recording_is_placed_against_the_range_of_the_voice() {
    let voice = [Some(100.0), None, Some(300.0)];
    assert!(placed(Some(50.0), &voice).contains("below"));
    assert!(placed(Some(200.0), &voice).contains("inside"));
    assert!(placed(Some(400.0), &voice).contains("above"));
    assert_eq!(placed(None, &voice), "cannot be placed");
    assert_eq!(placed(Some(1.0), &[None]), "cannot be placed");
}

/// An unpitched VCSL gesture carries its room caveat without claiming a pitch.
#[test]
fn a_vcsl_shake_has_no_pitch_and_names_its_limits() {
    let temp = TempDir::new("cli-review-vcsl");
    let shared = temp.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    let mut item = made_up(&shared);
    item.id = "vcsl-shaker".into();
    item.module = "shaker".into();
    item.voice = "Shaker".into();
    item.dynamic = "medium shake".into();
    let mut report = report(&temp);
    let mut tour = Tour::new(&mut report, None).unwrap();
    tour.recordings(Some(&shared), &[item]).unwrap();
    let case = &tour.report.cases[0];
    assert!(case["hz"].is_null());
    assert!(
        case["note"]
            .as_str()
            .unwrap()
            .contains("Room, microphone and processing")
    );
    assert!(case["note"].as_str().unwrap().contains("A filename's pitch is a label"));
}
