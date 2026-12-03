//! The audio of a patch in its recovery copy (autosave.md, Audio in the
//! recovery copy).

use super::*;
use crate::recovery::tests::sessions;
use loom_core::ModuleId;
use std::path::Path;

/// The app with the test modules, in `dir`'s recovery folder.
fn boot(dir: &Path, patch: Option<PathBuf>, choice: Choice) -> App {
    let args = Args {
        patch,
        recovery_dir: Some(dir.join("recovery")),
        test_modules: true,
        ..tests::app_args()
    };
    let mut app = App::boot(args, &mut Answer::new(choice));
    let _ = app.send(Message::Tick);
    app
}

/// A WAV file of 100 ms.
fn kick(dir: &Path) -> PathBuf {
    let path = dir.join("kick.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    for _ in 0..4800 {
        wav.write_sample(0.25_f32).unwrap();
    }
    wav.finalize().unwrap();
    path
}

/// Adds module 6 with 100 ms of audio.
fn add_audio(app: &mut App, dir: &Path) {
    app.session
        .controller
        .add_module_with_id(ModuleId(6), "test.data")
        .unwrap();
    app.commit();
    app.audio_chosen(ModuleId(6), 0, kick(dir));
    let _ = app.send(Message::Tick);
    assert_eq!(frames(app), Some(4800), "{}", app.alerts.status());
}

/// The length of module 6's audio.
fn frames(app: &App) -> Option<usize> {
    let node = app.session.controller.graph().node(ModuleId(6))?;
    Some(node.data(0)?.buffer()?.frames())
}

/// Takes module 6 out of the patch.
fn delete_module(app: &mut App) {
    app.edit(|app| {
        app.session.controller.remove_module(ModuleId(6)).unwrap();
        app.commit();
    });
}

/// Waits for a copy that is not older than the patch. Returns its folder.
fn keep(app: &mut App) -> PathBuf {
    let dir = folder(app);
    let t0 = Instant::now();
    app.autosave(t0);
    settle(app, t0 + recovery::QUIET, |app| app.session.document.is_settled());
    dir
}

/// The names in a folder, in order.
fn listing(dir: &Path) -> Vec<String> {
    let names = fs::read_dir(dir).unwrap().flatten();
    let mut names: Vec<String> = names.map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// A song in a file, whose module 6 has audio.
fn song(dir: &Path) -> PathBuf {
    let path = dir.join("Song.ron");
    let mut app = boot(dir, None, Choice::NotNow);
    add_audio(&mut app, dir);
    assert!(app.write_to(path.clone()));
    app.run_files.finish();
    path
}

/// Audio that was never saved survives a crash, in memory and in the copy's
/// own folder.
#[test]
fn audio_never_saved_comes_back() {
    let tmp = TempDir::new("recover-audio");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    let crashed = keep(&mut app);
    assert_eq!(listing(&crashed.join("patch.audio")), ["a-6-audio.1.wav"]);
    drop(app);

    let mut app = boot(&tmp, None, Choice::Restore);
    assert_eq!(frames(&app), Some(4800));
    let dir = keep(&mut app);
    assert!(!crashed.exists(), "its own copy has the audio");
    assert_eq!(listing(&dir.join("patch.audio")).len(), 1);
    // A clean exit leaves nothing.
    app.run_files.finish();
    assert_eq!(sessions(&tmp.join("recovery")), Vec::<PathBuf>::new());
}

/// The copy does not depend on the song's own audio folder: the song can lose
/// a file between Not Now and a later Restore.
#[test]
fn not_now_keeps_audio_the_song_later_loses() {
    let tmp = TempDir::new("recover-later");
    let path = song(&tmp);
    let mut app = boot(&tmp, Some(path.clone()), Choice::NotNow);
    app.session.controller.add_module("loom.filter.svf").unwrap();
    app.commit();
    keep(&mut app);
    drop(app);

    let mut app = boot(&tmp, Some(path.clone()), Choice::NotNow);
    delete_module(&mut app);
    assert!(app.save());
    assert!(!tmp.join("Song.audio").exists());
    app.run_files.finish();

    let app = boot(&tmp, None, Choice::Restore);
    assert_eq!(frames(&app), Some(4800));
}

/// Audio is written once, however often the copy is, and goes when no saved
/// patch is ahead of its file.
#[test]
fn audio_is_written_once() {
    let tmp = TempDir::new("recover-once");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    let dir = keep(&mut app);
    let file = dir.join("patch.audio/a-6-audio.1.wav");
    let first = recovery::Stamp::of(&file).unwrap();
    app.session.controller.add_module("loom.filter.svf").unwrap();
    app.commit();
    keep(&mut app);
    assert_eq!(recovery::Stamp::of(&file), Some(first));
    assert_eq!(listing(&dir.join("patch.audio")).len(), 1);
    // A save leaves it, so the next edit need not write it again.
    assert!(app.write_to(tmp.join("Song.ron")));
    keep(&mut app);
    assert_eq!(listing(&dir), ["lock", "patch.audio"]);
    app.session.controller.add_module("loom.filter.svf").unwrap();
    app.commit();
    keep(&mut app);
    assert_eq!(recovery::Stamp::of(&file), Some(first));
    assert!(dir.join("patch.ron").is_file());
    // Another patch has no use for it.
    assert!(app.replace_with_empty_patch());
    keep(&mut app);
    assert_eq!(listing(&dir), ["lock"]);
}

/// The audio of an earlier patch goes also when the next one is edited before
/// a copy was due.
#[test]
fn the_next_patch_takes_the_audio_s_place() {
    let tmp = TempDir::new("recover-next");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    let dir = keep(&mut app);
    assert!(app.replace_with_empty_patch());
    app.session.controller.add_module("loom.filter.svf").unwrap();
    app.commit();
    keep(&mut app);
    assert_eq!(listing(&dir), ["info.ron", "lock", "patch.ron"]);
}

/// A crashed session whose copy of `path` has no audio of its own, since
/// something is in the way. `edit` is its last change.
fn crash_without_audio(tmp: &Path, path: &Path, edit: impl FnOnce(&mut App)) -> PathBuf {
    let mut app = boot(tmp, Some(path.to_path_buf()), Choice::NotNow);
    let dir = folder(&app);
    fs::write(dir.join("patch.audio"), "in the way").unwrap();
    edit(&mut app);
    keep(&mut app);
    let info = fs::read_to_string(dir.join("info.ron")).unwrap();
    assert!(info.contains("complete: false"), "{info}");
    dir
}

/// A copy that could not take the song's audio along names the song's own
/// file. A restore says that it is missing, and the next Save deletes nothing.
#[test]
fn a_copy_without_audio_never_costs_the_song_its_own() {
    let tmp = TempDir::new("recover-incomplete");
    let path = song(&tmp);
    let file = tmp.join("Song.audio/a-6-audio.1.wav");
    let samples = fs::read(&file).unwrap();
    let crashed = crash_without_audio(&tmp, &path, |app| {
        app.session.controller.add_module("loom.filter.svf").unwrap();
        app.commit();
    });
    let copy = fs::read_to_string(crashed.join("patch.ron")).unwrap();
    assert!(copy.contains("Song.audio/a-6-audio.1.wav"), "{copy}");

    let mut app = boot(&tmp, None, Choice::Restore);
    assert_eq!(frames(&app), None);
    let missing = "Missing audio for \"Test Data\": Song.audio/a-6-audio.1.wav";
    assert!(app.alerts.status().contains(missing), "{}", app.alerts.status());
    assert!(app.save());
    assert_eq!(fs::read(&file).unwrap(), samples);
    app.run_files.finish();
    // The name is still the song's, so it plays again.
    let app = boot(&tmp, Some(path), Choice::NotNow);
    assert_eq!(frames(&app), Some(4800));
}

/// The same for audio that was never in the song. What the song had stays too.
#[test]
fn a_copy_without_new_audio_never_costs_the_song_its_own() {
    let tmp = TempDir::new("recover-incomplete-new");
    let path = song(&tmp);
    let file = tmp.join("Song.audio/a-6-audio.1.wav");
    let samples = fs::read(&file).unwrap();
    let other = tmp.join("kick.wav");
    crash_without_audio(&tmp, &path, |app| {
        app.audio_chosen(ModuleId(6), 0, other);
        let _ = app.send(Message::Tick);
    });
    let mut app = boot(&tmp, None, Choice::Restore);
    let missing = "Missing audio for \"Test Data\": patch.audio/a-6-audio.0.wav";
    assert!(app.alerts.status().contains(missing), "{}", app.alerts.status());
    assert!(app.save());
    assert_eq!(fs::read(&file).unwrap(), samples);
}

/// A copy that has all of its audio may clean up the song's folder, as the
/// session that crashed could. One whose audio is gone since may not.
#[test]
fn a_whole_copy_may_clean_up() {
    for lost in [false, true] {
        let tmp = TempDir::new("recover-complete");
        let path = song(&tmp);
        let mut app = boot(&tmp, Some(path.clone()), Choice::NotNow);
        app.session
            .controller
            .add_module_with_id(ModuleId(7), "test.data")
            .unwrap();
        app.commit();
        app.audio_chosen(ModuleId(7), 0, kick(&tmp));
        let _ = app.send(Message::Tick);
        delete_module(&mut app);
        let crashed = keep(&mut app);
        drop(app);
        if lost {
            fs::write(crashed.join("patch.audio/a-7-audio.1.wav"), "RIFF").unwrap();
        }
        let mut app = boot(&tmp, None, Choice::Restore);
        assert!(app.save());
        let names = listing(&tmp.join("Song.audio"));
        assert_eq!(names.contains(&"a-6-audio.1.wav".to_string()), lost, "{names:?}");
        app.run_files.finish();
    }
}

/// A file this version cannot read is carried as it is: from the crashed
/// session into the new one, and from there into the song.
#[test]
fn an_unreadable_file_survives_restore_and_save() {
    let tmp = TempDir::new("recover-unreadable");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    let crashed = keep(&mut app);
    drop(app);
    fs::write(crashed.join("patch.audio/a-6-audio.1.wav"), "from a later version").unwrap();

    let mut app = boot(&tmp, None, Choice::Restore);
    assert_eq!(frames(&app), None);
    let dir = keep(&mut app);
    let copy = fs::read_to_string(dir.join("patch.audio/a-6-audio.1.wav")).unwrap();
    assert_eq!(copy, "from a later version");
    assert!(crashed.exists(), "the open patch names a file in it");
    for name in ["Song", "Again"] {
        assert!(app.write_to(tmp.join(format!("{name}.ron"))));
        let saved = tmp.join(format!("{name}.audio/a-6-audio.1.wav"));
        assert_eq!(fs::read_to_string(saved).unwrap(), "from a later version");
    }
    app.run_files.finish();
    assert_eq!(sessions(&tmp.join("recovery")), Vec::<PathBuf>::new());
}

/// When a Save cannot take a file along, the restored folder has the only
/// copy of it, and stays after a clean exit.
#[test]
fn a_file_a_save_left_behind_keeps_its_folder() {
    let tmp = TempDir::new("recover-left");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    let crashed = keep(&mut app);
    drop(app);
    let file = crashed.join("patch.audio/a-6-audio.1.wav");
    fs::write(&file, "from a later version").unwrap();
    let larger_than_is_copied = (512 << 20) + 1;
    let long = fs::OpenOptions::new().write(true).open(&file).unwrap();
    long.set_len(larger_than_is_copied).unwrap();

    let mut app = boot(&tmp, None, Choice::Restore);
    keep(&mut app);
    assert!(app.write_to(tmp.join("Song.ron")));
    let path = tmp.join("Song.ron");
    assert_eq!(
        app.alerts.status(),
        format!(
            "saved {}. patch.audio/a-6-audio.1.wav was not copied: it is larger than 512 MB",
            path.display()
        )
    );
    keep(&mut app);
    app.run_files.finish();
    assert!(file.is_file());
    // The next start says what Discard costs.
    let args = Args {
        recovery_dir: Some(tmp.join("recovery")),
        ..tests::app_args()
    };
    let mut prompt = Answer::new(Choice::NotNow);
    let app = App::boot(args, &mut prompt);
    let (_, text) = &prompt.asked[0];
    let warning = "It has audio that could not be saved anywhere else. Discard deletes that audio.";
    assert!(text.ends_with(warning), "{text}");
    drop(app);
    assert!(file.is_file());
}

/// When audio cannot be written, the patch still is, and the player is told
/// once.
#[test]
fn a_copy_without_room_for_audio_says_so_once() {
    let tmp = TempDir::new("recover-blocked");
    let mut app = boot(&tmp, None, Choice::NotNow);
    let dir = folder(&app);
    fs::write(dir.join("patch.audio"), "not a folder").unwrap();
    add_audio(&mut app, &tmp);
    keep(&mut app);
    assert!(dir.join("patch.ron").is_file());
    let line = "Autosave could not write all of the audio. Save to keep it.";
    assert_eq!(app.alerts.status(), line);
    app.alerts.say("");
    app.session.controller.add_module("loom.filter.svf").unwrap();
    app.commit();
    keep(&mut app);
    assert_ne!(app.alerts.status(), line);
}

/// The folder of a session is never deleted as a whole: a file the player put
/// there stays, and what the app wrote goes.
#[test]
fn a_file_of_the_player_s_stays() {
    let tmp = TempDir::new("recover-players");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    let dir = keep(&mut app);
    fs::write(dir.join("notes.txt"), "mine").unwrap();
    fs::write(dir.join("patch.audio/kick.wav"), "mine").unwrap();
    fs::write(dir.join(".patch.ron.123.tmp"), "half a patch").unwrap();
    app.run_files.finish();
    assert_eq!(listing(&dir), ["notes.txt", "patch.audio"]);
    assert_eq!(listing(&dir.join("patch.audio")), ["kick.wav"]);
    // The next start finds no copy there, and leaves them too.
    let app = boot(&tmp, None, Choice::Discard);
    assert_eq!(listing(&dir), ["notes.txt", "patch.audio"]);
    drop(app);
}

/// Autosave compares patches, and keeps no audio in memory to do it.
#[test]
fn autosave_keeps_no_audio_in_memory() {
    let tmp = TempDir::new("recover-memory");
    let path = song(&tmp);
    let mut app = boot(&tmp, Some(path), Choice::NotNow);
    app.session.controller.add_module("loom.filter.svf").unwrap();
    app.commit();
    keep(&mut app);
    let audio = {
        let node = app.session.controller.graph().node(ModuleId(6)).unwrap();
        std::sync::Arc::downgrade(node.data(0).unwrap().buffer().unwrap())
    };
    let patch = app.current_patch();
    assert!(patch == patch.clone().let_go_of_audio());
    assert!(patch.clone().let_go_of_audio() == patch);
    drop(patch);
    delete_module(&mut app);
    app.session.edits.history.clear();
    keep(&mut app);
    for _ in 0..4 {
        app.process(512);
        let _ = app.send(Message::Tick);
    }
    assert_eq!(audio.strong_count(), 0);
}
