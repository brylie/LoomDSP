//! Tests of the tour's fixed inputs and of one voice through the engine.

use super::*;
use kudelma_analysis::review::signals::largest;
use kudelma_test::TempDir;

/// A report that writes into `out`.
fn report(out: &Path) -> Report {
    Report::new(out.to_path_buf(), "tour", json!({ "commit": "test" }))
}

/// The tour plays 36 instruments, and the second note of the phrase is the
/// loud repeat of the home key.
#[test]
fn the_tour_plays_every_instrument_one_phrase() {
    assert_eq!(families().iter().map(|(_, voices)| voices.len()).sum::<usize>(), 36);
    assert_eq!(phrase(60, true)[1], vec![700, 60, 115, 190]);
    assert_eq!(phrase(60, true)[4][3], 4000);
    assert_eq!(phrase(60, false)[4][3], 420);
    assert_eq!(slug("Güiro"), "güiro");
    assert_eq!(slug("Viola da gamba"), "viola-da-gamba");
    assert_eq!(heading("six-drums-and-sleigh-bells"), "Six drums and sleigh bells");
}

/// A drum is not given the MIDI pitch, a string is, and the wheel adds its
/// controller and three modulations.
#[test]
fn the_voice_patch_follows_the_instrument() {
    let drum = patch("drum", "Tom", &Play::default());
    assert!(!drum.contains("\"pitch\"") && drum.contains("\"instrument\":\"Tom\""));
    let play = Play {
        params: json!({ "speed": 0.145 }),
        wheel: WHEEL.to_vec(),
        mode: "Retrigger",
        port: "turn",
        ..Play::default()
    };
    let bowed = patch(BOW, "Viola", &play);
    assert!(bowed.contains("(1,\"pitch\")") && bowed.contains("\"speed\":0.145"));
    assert!(bowed.contains("midi-controller@1") && bowed.matches("PatchModulation").count() == 3);
    assert!(bowed.contains("{\"mode\":\"Retrigger\"}") && bowed.contains("from: (2,\"turn\")"));
}

/// A note becomes a note on and a note off, a control change one event, and
/// all are put in order of time. Bad MIDI data is refused.
#[test]
fn events_become_midi_in_order() {
    let events = schedule(&[vec![500, 60, 100, 100], vec![100, 1, 64]]).unwrap();
    assert_eq!(
        events.iter().map(|e| e.0).collect::<Vec<_>>(),
        vec![4800, 24_000, 28_800]
    );
    assert!(schedule(&[vec![0, 200, 1]]).is_err());
    assert!(schedule(&[vec![0, 60]]).is_err());
    assert!(schedule(&[vec![0, 60, 1, 2, 3]]).is_err());
}

/// One voice plays through the real engine: a marimba note is heard, is the
/// length asked for, and is the same on a second run.
#[test]
fn one_voice_plays_through_the_engine() {
    let temp = TempDir::new("cli-review-voice");
    let mut report = report(temp.path());
    let mut tour = Tour::new(&mut report, None).unwrap();
    let events = vec![vec![10, 60, 100, 100]];
    let (x, meta) = tour.play(BARS, "Marimba", &events, 200, &Play::default()).unwrap();
    assert_eq!(x.len(), 9600);
    assert!(largest(&x) > 0.01);
    assert_eq!(meta["safety"], "default");
    assert_eq!(meta["events"], json!([[10, 60, 100, 100]]));
    let (again, _) = tour.play(BARS, "Marimba", &events, 200, &Play::default()).unwrap();
    assert_eq!(x, again);
    assert!(
        tour.play(BARS, "No such instrument", &events, 200, &Play::default())
            .is_err()
    );
}

/// The ladder plays one note at each of six velocities, and a harder
/// marimba strike is louder at every step. Each note is also compared
/// with itself inside the take.
#[test]
fn a_harder_strike_is_louder_at_every_step() {
    let temp = TempDir::new("cli-review-ladder");
    let mut report = report(temp.path());
    let mut tour = Tour::new(&mut report, None).unwrap();
    let (x, meta, steps) = tour.ladder(BARS, "Marimba", 60).unwrap();
    assert_eq!(x.len(), 6 * 48_000);
    assert_eq!(meta["events"][5], json!([5100, 60, 127, 190]));
    assert_eq!(steps.len(), LADDER.len());
    assert!(
        steps
            .windows(2)
            .all(|pair| pair[1].level > pair[0].level && pair[1].peak > pair[0].peak)
    );
    assert!(steps[5].level - steps[0].level > 6.0);
    // The first note of the take is the note from rest, and a marimba bar
    // carries little from one note to the next.
    assert!(steps[0].carried == 0.0 && steps.iter().all(|step| step.carried.abs() < 1.5));
    assert!(
        steps
            .iter()
            .all(|step| step.brightness.is_some() && step.flatness.is_some() && step.attack.is_some())
    );
}

/// A singing bowl rings on under the next note, so its notes in the take
/// are louder than from rest, and the change furthest from zero keeps its
/// sign in either direction.
#[test]
fn a_voice_that_rings_on_is_louder_in_sequence() {
    let temp = TempDir::new("cli-review-carried");
    let mut report = report(temp.path());
    let mut tour = Tour::new(&mut report, None).unwrap();
    let (_, _, steps) = tour.ladder(BELLS, "Singing bowl", 55).unwrap();
    assert!(steps[0].carried == 0.0 && steps[5].carried > 1.0);
    assert!(furthest_from_rest(&steps) > 1.0);
    let with = |carried: [f64; 3]| carried.map(|carried| Step { carried, ..steps[0] });
    assert!((furthest_from_rest(&with([0.5, -8.0, 2.0])) + 8.0).abs() < 1e-12);
    assert!((furthest_from_rest(&with([0.5, -2.0, 6.0])) - 6.0).abs() < 1e-12);
    assert!(furthest_from_rest(&[]) == 0.0);
}

/// A kept sound is written with its hash, and a later tour refuses an
/// earlier sound whose file no longer matches its index.
#[test]
fn an_earlier_tour_is_checked_by_hash() {
    let temp = TempDir::new("cli-review-prior");
    let (old, new) = (temp.path().join("old"), temp.path().join("new"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir_all(&new).unwrap();
    let x: Vec<f64> = (0..RATE).map(|i| i as f64 / RATE as f64).collect();
    {
        let mut first = report(&old);
        let mut tour = Tour::new(&mut first, None).unwrap();
        tour.add(
            "test",
            Sound::mono(x.clone()),
            json!({ "patch": "a" }),
            Case {
                title: "t".into(),
                ..Case::default()
            },
        )
        .unwrap();
        let index = std::mem::take(&mut tour.index);
        save(
            &old.join("tour.json"),
            &json!({ "revision": { "commit": "old" }, "tracks": index }),
        )
        .unwrap();
        assert_eq!(first.cases[0]["tracks"].as_array().unwrap().len(), 1);
    }
    let mut second = report(&new);
    let mut tour = Tour::new(&mut second, Some(&old)).unwrap();
    let case = || Case {
        title: "t".into(),
        ..Case::default()
    };
    tour.add("test", Sound::mono(x.clone()), json!({ "patch": "b" }), case())
        .unwrap();
    tour.add("other", Sound::mono(x.clone()), json!({}), case()).unwrap();
    // The earlier file is changed after its index was written.
    write_sound(&old.join("audio/test.wav"), &Sound::mono(vec![0.5; 4800])).unwrap();
    let error = tour.add("test", Sound::mono(x), json!({}), case()).unwrap_err();
    assert!(error.to_string().contains("prior audio hash"), "{error}");
    assert_eq!(second.info["against"]["commit"], "old");
    let tracks = second.cases[0]["tracks"].as_array().unwrap();
    assert_eq!(
        (tracks[0]["label"].as_str(), tracks[1]["label"].as_str()),
        (Some("Current"), Some("Previous"))
    );
    assert_eq!(second.cases[0]["note"], " Inputs changed between runs.");
    assert_eq!(second.cases[1]["tracks"].as_array().unwrap().len(), 1);
}
