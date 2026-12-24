//! What the player reads and hears about audio (module-data.md, Loading audio
//! into a slot).

use super::*;
use crate::alerts::Severity;

/// A missing file is said after what the patch lost when it loaded, so neither
/// hides the other.
#[test]
fn a_missing_file_does_not_hide_a_load_warning() {
    let dir = TempDir::new("audio-warnings");
    let path = saved_song(&dir, "Song.ron");
    std::fs::remove_file(dir.join("Song.audio/a-6-audio.1.flac")).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let refused = "modules: [PatchModule(id: 9, kind: \"test.data@1\", data: {\"audio\": Buffer(file: \"../x.wav\")}),";
    std::fs::write(&path, text.replacen("modules: [", refused, 1)).unwrap();
    let mut app = app();
    app.open_path(&path);
    let _ = app.send(AppMessage::Tick);
    assert_eq!(app.session.document.file(), Some(&*path), "{}", app.alerts.status());
    let status = app.alerts.status().to_string();
    assert!(status.contains("Saving the patch loses it"), "{status}");
    assert!(
        status.ends_with("Missing audio for \"Test Data 6\": \"Song.audio/a-6-audio.1.flac\""),
        "{status}"
    );
    assert_eq!(app.alerts.severity(), Severity::Warning);
}

/// Slice points the audio has no place for are said when the patch opens.
#[test]
fn slice_points_left_out_are_said_on_open() {
    let dir = TempDir::new("audio-slices");
    let path = saved_song(&dir, "Song.ron");
    let text = std::fs::read_to_string(&path).unwrap();
    let name = "\"Song.audio/a-6-audio.1.flac\"";
    assert!(text.contains(name), "{text}");
    std::fs::write(&path, text.replace(name, &format!("{name}, slices: [10, 9000000]"))).unwrap();
    let mut app = app();
    app.open_path(&path);
    let _ = app.send(AppMessage::Tick);
    assert_eq!(app.session.document.file(), Some(&*path), "{}", app.alerts.status());
    let opened = format!("opened {}", path.display());
    assert_eq!(
        app.alerts.status(),
        format!("{opened}. \"Song.audio/a-6-audio.1.flac\": 1 slice point was left out")
    );
    assert_eq!(app.alerts.severity(), Severity::Warning);
    assert_eq!(buffer(&app, ModuleId(6), 0).unwrap().source_slices(), [10]);
}

/// Many notes show the first three, and how many more there are.
#[test]
fn many_notes_stay_short() {
    let notes: Vec<String> = ["a", "b", "c", "d", "e"].map(String::from).to_vec();
    assert_eq!(join_notes(&notes[..1]), "a");
    assert_eq!(join_notes(&notes[..3]), "a; b; c");
    assert_eq!(join_notes(&notes), "a; b; c; and 2 more");
}

/// Opening says that audio loads, and when it is in, after the opening message.
/// A screen reader hears both.
#[test]
fn opening_says_when_the_audio_is_in() {
    let dir = TempDir::new("audio-open-says");
    let path = saved_song(&dir, "Song.ron");
    let mut ui = Ui::with_app(app());
    let opened = format!("opened {}", path.display());
    let app = ui.app_mut();
    app.open_path(&path);
    let look = held_work(app, AppMessage::Tick).remove(0);
    let (sender, looked) = std::sync::mpsc::channel();
    look.run(&kudelma_ui::Waker::new(sender, Arc::new(|| {})));
    let mut jobs = held_work(app, looked.recv().unwrap());
    jobs.extend(held_work(app, AppMessage::Tick));
    assert_eq!(spoken(&mut ui).unwrap().0, format!("{opened}. Loading audio"));
    run(ui.app_mut(), jobs);
    assert_eq!(spoken(&mut ui).unwrap().0, format!("{opened}. Audio loaded"));
    assert_eq!(ui.app().alerts.severity(), Severity::Normal);
}

/// A screen reader hears a load begin and end, also a second time with the same
/// words. One that changed the audio is a warning.
#[test]
fn a_screen_reader_hears_a_load() {
    let dir = TempDir::new("audio-spoken");
    let (app, module) = app_with_module();
    let mut ui = Ui::with_app(app);
    let mut numbers = Vec::new();
    for _ in 0..2 {
        let jobs = start_load(ui.app_mut(), module, 0, &kick(&dir));
        assert_eq!(spoken(&mut ui).unwrap().0, "Loading \"kick.wav\"");
        run(ui.app_mut(), jobs);
        let (text, number) = spoken(&mut ui).unwrap();
        assert_eq!(
            text,
            "Loaded \"kick.wav\" into \"Test Data\": 1.20 s, stereo, kept as 24 bits"
        );
        numbers.push(number);
    }
    assert_ne!(numbers[0], numbers[1], "the same words are spoken again");
    assert_eq!(ui.app().alerts.severity(), Severity::Normal);

    // Longer than the slot, stereo into mono, and a sample that is no number.
    let long = dir.join("long.wav");
    write_wav(&long, 1, 8_000, 88_000, 0.5);
    let bad = dir.join("bad.wav");
    write_wav(&bad, 1, 48_000, 256, f32::NAN);
    let stereo = dir.join("table.wav");
    write_wav(&stereo, 2, 48_000, 256, 0.5);
    for (path, slot, said) in [
        (&long, 0, "kept the first 2.0 s of 11.0 s, kept as 24 bits"),
        (&stereo, 1, "mixed to mono, kept as 24 bits"),
        (&bad, 0, "256 bad samples were silenced, kept as 24 bits"),
    ] {
        load(ui.app_mut(), module, slot, path);
        let (text, _) = spoken(&mut ui).unwrap();
        assert!(text.starts_with("Warning: Loaded ") && text.ends_with(said), "{text}");
    }
}

/// A copy that leaves audio out is a warning that a screen reader hears, and
/// one that leaves nothing out is not.
#[test]
fn a_copy_without_audio_is_a_warning() {
    let dir = TempDir::new("audio-copy-spoken");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    app.session.selection = [module.0].into();
    let mut ui = Ui::with_app(app);
    ui.app_mut().copied.most = 0;
    super::clipboard::taken(ui.app_mut(), App::copy);
    let (text, _) = spoken(&mut ui).unwrap();
    assert_eq!(
        text,
        "Warning: Copied Test Data without its audio: it is more than 0 MB"
    );
    ui.app_mut().duplicate();
    assert_eq!(ui.app().alerts.status(), "Duplicated Test Data");
    assert_eq!(ui.app().alerts.severity(), Severity::Normal);
}

/// With several files picked, what is said of one stays while the next ones
/// load, so a failure is not missed.
#[test]
fn a_failed_load_is_said_beside_the_next() {
    let dir = TempDir::new("audio-in-a-row");
    let (mut app, module) = app_with_module();
    let bad = dir.join("bad.wav");
    std::fs::write(&bad, "no audio").unwrap();
    let mut jobs = start_load(&mut app, module, 0, &bad);
    jobs.extend(start_load(&mut app, module, 0, &kick(&dir)));
    let waits = start_load(&mut app, module, 1, &kick(&dir));
    assert!(waits.is_empty(), "one at a time");
    run(&mut app, jobs);
    let failed = "Could not load \"bad.wav\": it is not an audio file Kudelma can read; use FLAC, or WAV with 8 to 32 bits or 32-bit float";
    let status = app.alerts.status().to_string();
    assert!(
        status.starts_with(&format!("{failed}. Loaded \"kick.wav\"")),
        "{status}"
    );
    assert_eq!(app.alerts.severity(), Severity::Warning);
    // The next one on its own has the line to itself.
    load(&mut app, module, 1, &kick(&dir));
    assert!(
        app.alerts.status().starts_with("Loaded \"kick.wav\""),
        "{}",
        app.alerts.status()
    );
}
