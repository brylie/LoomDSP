//! The audio of a patch in its recovery copy (autosave.md, Audio in the
//! recovery copy).

use super::*;
use crate::dialogs::fake::{HeldWork, hold_work};
use crate::recovery::tests::sessions;
use loom_core::ModuleId;
use loom_host_desktop::audio_file::{FILES, Limit, size_text};
use std::path::Path;
use std::sync::Arc;

/// The app with the test modules, in `dir`'s recovery folder.
pub(super) fn boot(dir: &Path, patch: Option<PathBuf>, choice: Choice) -> App {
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
pub(super) fn kick(dir: &Path) -> PathBuf {
    let path = dir.join("kick.wav");
    let audio = loom_analysis::Audio {
        sample_rate: 48_000,
        channels: vec![vec![0.25; 4800]],
    };
    loom_analysis::write_wav(&path, &audio).unwrap();
    path
}

/// Adds module 6 with 100 ms of audio.
pub(super) fn add_audio(app: &mut App, dir: &Path) {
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
pub(super) fn frames(app: &App) -> Option<usize> {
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
pub(super) fn keep(app: &mut App) -> PathBuf {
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
pub(super) fn song(dir: &Path) -> PathBuf {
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
    assert_eq!(listing(&crashed.join("patch.audio")), ["a-6-audio.1.flac"]);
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

/// A front panel that was never saved comes back with the audio beside it.
#[test]
fn a_front_panel_comes_back_with_the_audio() {
    let tmp = TempDir::new("recover-panel-audio");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    app.edit(|app| {
        let svf = app.session.controller.add_module("loom.filter.multimode").unwrap();
        app.commit();
        app.expose(svf.0, 0);
    });
    let exposed = app.current_patch().exposed;
    assert_eq!(exposed.len(), 1, "{}", app.alerts.status());
    keep(&mut app);
    drop(app);

    let app = boot(&tmp, None, Choice::Restore);
    assert_eq!(frames(&app), Some(4800));
    assert_eq!(app.current_patch().exposed, exposed);
}

/// The copy does not depend on the song's own audio folder: the song can lose
/// a file between Not Now and a later Restore.
#[test]
fn not_now_keeps_audio_the_song_later_loses() {
    let tmp = TempDir::new("recover-later");
    let path = song(&tmp);
    let mut app = boot(&tmp, Some(path.clone()), Choice::NotNow);
    app.session.controller.add_module("loom.filter.multimode").unwrap();
    app.commit();
    keep(&mut app);
    drop(app);

    let mut app = boot(&tmp, Some(path.clone()), Choice::NotNow);
    delete_module(&mut app);
    app.session.edits.history.clear();
    assert!(app.save_now());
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
    let file = dir.join("patch.audio/a-6-audio.1.flac");
    let first = recovery::Stamp::of(&file).unwrap();
    app.session.controller.add_module("loom.filter.multimode").unwrap();
    app.commit();
    keep(&mut app);
    assert_eq!(recovery::Stamp::of(&file), Some(first));
    assert_eq!(listing(&dir.join("patch.audio")).len(), 1);
    // A save leaves it, so the next edit need not write it again.
    assert!(app.write_to(tmp.join("Song.ron")));
    keep(&mut app);
    assert_eq!(listing(&dir), ["lock", "patch.audio"]);
    app.session.controller.add_module("loom.filter.multimode").unwrap();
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
    app.session.controller.add_module("loom.filter.multimode").unwrap();
    app.commit();
    keep(&mut app);
    assert_eq!(listing(&dir), ["info.ron", "lock", "patch.ron"]);
}

/// The audio of a patch that is replaced while its recovery copy is written is let go
/// when the copy is done.
#[test]
fn a_copy_that_is_written_lets_its_audio_go() {
    let tmp = TempDir::new("recover-let-go");
    let plain = tmp.join("Plain.ron");
    fs::write(&plain, "Patch(version: 1)").unwrap();
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    let node = app.session.controller.graph().node(ModuleId(6)).unwrap();
    let buffer = node.data(0).and_then(|data| data.buffer()).expect("its audio");
    let audio = Arc::downgrade(buffer.source());
    let t0 = Instant::now();
    app.autosave(t0);
    app.autosave(t0 + recovery::QUIET);
    assert!(app.open_for_command(&plain));
    settle(&mut app, t0 + recovery::QUIET, |_| audio.strong_count() == 0);
    app.run_files.finish();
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
    let file = tmp.join("Song.audio/a-6-audio.1.flac");
    let samples = fs::read(&file).unwrap();
    let crashed = crash_without_audio(&tmp, &path, |app| {
        app.session.controller.add_module("loom.filter.multimode").unwrap();
        app.commit();
    });
    let copy = fs::read_to_string(crashed.join("patch.ron")).unwrap();
    assert!(copy.contains("Song.audio/a-6-audio.1.flac"), "{copy}");

    let mut app = boot(&tmp, None, Choice::Restore);
    assert_eq!(frames(&app), None);
    let missing = "Missing audio for \"Test Data\": \"Song.audio/a-6-audio.1.flac\"";
    assert!(app.alerts.status().contains(missing), "{}", app.alerts.status());
    assert!(app.save_now());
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
    let file = tmp.join("Song.audio/a-6-audio.1.flac");
    let samples = fs::read(&file).unwrap();
    let other = tmp.join("kick.wav");
    crash_without_audio(&tmp, &path, |app| {
        app.audio_chosen(ModuleId(6), 0, other);
        let _ = app.send(Message::Tick);
    });
    let mut app = boot(&tmp, None, Choice::Restore);
    let missing = "Missing audio for \"Test Data\": \"patch.audio/a-6-audio.0.flac\"";
    assert!(app.alerts.status().contains(missing), "{}", app.alerts.status());
    assert!(app.save_now());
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
            fs::write(crashed.join("patch.audio/a-7-audio.1.flac"), "RIFF").unwrap();
        }
        let mut app = boot(&tmp, None, Choice::Restore);
        assert!(app.save_now());
        let names = listing(&tmp.join("Song.audio"));
        assert_eq!(names.contains(&"a-6-audio.1.flac".to_string()), lost, "{names:?}");
        app.run_files.finish();
    }
}

/// A song whose crashed session took module 6 out, and has audio of its own in
/// module 7. A whole copy may delete module 6's file.
pub(super) fn crash_with_audio(tmp: &Path) -> PathBuf {
    let path = song(tmp);
    let mut app = boot(tmp, Some(path), Choice::NotNow);
    app.session
        .controller
        .add_module_with_id(ModuleId(7), "test.data")
        .unwrap();
    app.commit();
    app.audio_chosen(ModuleId(7), 0, kick(tmp));
    let _ = app.send(Message::Tick);
    delete_module(&mut app);
    keep(&mut app)
}

/// A restore reads whole files off the UI thread. A save before that check ends
/// deletes nothing, and one after it cleans up.
#[test]
fn a_save_before_the_check_deletes_nothing() {
    let tmp = TempDir::new("recover-unchecked");
    crash_with_audio(&tmp);
    let old = tmp.join("Song.audio/a-6-audio.1.flac");
    let held = hold_work();
    let mut app = boot(&tmp, None, Choice::Restore);
    assert!(app.run_held_work(0), "the look");
    assert!(!app.save_now(), "its audio is copied first");
    assert!(app.run_held_work(held.len() - 1));
    assert!(app.alerts.status().starts_with("saved"), "{}", app.alerts.status());
    assert!(old.exists(), "before the check");
    while app.run_held_work(0) {}
    drop(held);
    assert!(app.save_now(), "{}", app.alerts.status());
    assert!(!old.exists(), "after the check");
    app.run_files.finish();
}

/// What the check finds counts, not what was there at the restore.
#[test]
fn a_copy_damaged_before_its_check_may_not_clean_up() {
    let tmp = TempDir::new("recover-check-damaged");
    let crashed = crash_with_audio(&tmp);
    let old = tmp.join("Song.audio/a-6-audio.1.flac");
    let held = hold_work();
    let mut app = boot(&tmp, None, Choice::Restore);
    assert!(app.run_held_work(0), "the look");
    fs::write(crashed.join("patch.audio/a-7-audio.1.flac"), "RIFF").unwrap();
    while app.run_held_work(0) {}
    drop(held);
    assert!(app.save_now(), "{}", app.alerts.status());
    assert!(old.exists());
    app.run_files.finish();
}

/// The song's files are known as they were at the restore. One that another
/// program changes during the check is not this patch's, and stays.
#[test]
fn a_file_changed_during_the_check_stays() {
    let tmp = TempDir::new("recover-check-changed");
    crash_with_audio(&tmp);
    let old = tmp.join("Song.audio/a-6-audio.1.flac");
    let held = hold_work();
    let mut app = boot(&tmp, None, Choice::Restore);
    assert!(app.run_held_work(0), "the look");
    fs::write(&old, "of another program").unwrap();
    while app.run_held_work(0) {}
    drop(held);
    assert!(app.save_now(), "{}", app.alerts.status());
    assert_eq!(fs::read_to_string(&old).unwrap(), "of another program");
    app.run_files.finish();
}

/// The recovered copy stays until its check ends, also when the new session has
/// a copy of its own by then.
#[test]
fn the_recovered_copy_stays_until_its_check_ends() {
    let tmp = TempDir::new("recover-check-copy");
    let crashed = crash_with_audio(&tmp);
    let held = hold_work();
    let mut app = boot(&tmp, None, Choice::Restore);
    assert!(app.run_held_work(0), "the look");
    assert_eq!(held.len(), 2, "the check, and the audio of the slot");
    assert!(app.run_held_work(1));
    let node = app.session.controller.graph().node(ModuleId(7)).unwrap();
    assert!(node.data(0).unwrap().buffer().is_some(), "the slot has its audio");
    let new = keep(&mut app);
    assert_eq!(listing(&new.join("patch.audio")), ["a-7-audio.1.flac"]);
    assert!(crashed.exists(), "before the check");
    while app.run_held_work(0) {}
    drop(held);
    keep(&mut app);
    assert!(!crashed.exists(), "after the check");
    app.run_files.finish();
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
    fs::write(crashed.join("patch.audio/a-6-audio.1.flac"), "from a later version").unwrap();

    let mut app = boot(&tmp, None, Choice::Restore);
    assert_eq!(frames(&app), None);
    let dir = keep(&mut app);
    let copy = fs::read_to_string(dir.join("patch.audio/a-6-audio.1.flac")).unwrap();
    assert_eq!(copy, "from a later version");
    assert!(crashed.exists(), "the open patch names a file in it");
    for name in ["Song", "Again"] {
        assert!(app.write_to(tmp.join(format!("{name}.ron"))));
        let saved = tmp.join(format!("{name}.audio/a-6-audio.1.flac"));
        assert_eq!(fs::read_to_string(saved).unwrap(), "from a later version");
    }
    app.run_files.finish();
    assert_eq!(sessions(&tmp.join("recovery")), Vec::<PathBuf>::new());
}

/// A recovery copy that holds more audio than a patch can have is not restored, and
/// nothing is asked. It is kept, and the message says where.
#[test]
fn a_copy_past_a_limit_is_kept() {
    let tmp = TempDir::new("recover-past");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    let crashed = keep(&mut app);
    drop(app);
    let file = crashed.join("patch.audio/a-6-audio.1.flac");
    let long = fs::OpenOptions::new().write(true).open(&file).unwrap();
    long.set_len(FILES + 1).unwrap();

    let mut app = boot(&tmp, None, Choice::Restore);
    let error = super::restore_error(&app);
    assert_eq!(
        error,
        format!(
            "Could not restore the unsaved changes: {}. The copy is kept at {}.",
            Limit::Files.of_opened(),
            crashed.join("patch.ron").display()
        )
    );
    assert_eq!(app.title(), "Untitled - LoomDSP");
    let shown = app.overlays.question.as_ref().map(|question| question.kind());
    assert!(
        matches!(shown, Some(crate::question::Kind::Error { .. })),
        "only the error shows"
    );
    app.run_files.finish();
    assert!(file.is_file());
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
    let file = crashed.join("patch.audio/a-6-audio.1.flac");

    let (mut app, load) = restore_unloaded(&tmp);
    too_large_to_copy(&file);
    drop(load);
    keep(&mut app);
    assert!(app.write_to(tmp.join("Song.ron")));
    let path = tmp.join("Song.ron");
    let said = format!(
        "saved {}. \"patch.audio/a-6-audio.1.flac\" was not copied: it is larger than {}",
        path.display(),
        size_text(FILES)
    );
    assert!(app.alerts.status().starts_with(&said), "{}", app.alerts.status());
    keep(&mut app);
    app.run_files.finish();
    assert!(file.is_file());
    warns_of_an_only_copy(&tmp);
    assert!(file.is_file());
}

/// Checks that the next start says what Discard costs.
fn warns_of_an_only_copy(tmp: &Path) {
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
}

/// The folder with the only copy of a file outlives the next patch, whatever
/// that patch saves.
#[test]
fn a_save_of_another_patch_keeps_the_only_copy() {
    let tmp = TempDir::new("recover-left-other");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    let crashed = keep(&mut app);
    drop(app);
    let file = crashed.join("patch.audio/a-6-audio.1.flac");

    let (mut app, load) = restore_unloaded(&tmp);
    too_large_to_copy(&file);
    drop(load);
    keep(&mut app);
    assert!(app.write_to(tmp.join("Song.ron")));
    assert!(app.replace_with_empty_patch());
    app.session.controller.add_module("loom.filter.multimode").unwrap();
    app.commit();
    keep(&mut app);
    assert!(app.write_to(tmp.join("Other.ron")));
    keep(&mut app);
    app.run_files.finish();
    assert!(file.is_file());
    warns_of_an_only_copy(&tmp);
    assert!(file.is_file());
}

/// Makes `file` one that is no audio, and larger than a save copies.
fn too_large_to_copy(file: &Path) {
    fs::write(file, "from a later version").unwrap();
    let long = fs::OpenOptions::new().write(true).open(file).unwrap();
    long.set_len(FILES + 1).unwrap();
}

/// Restores the copy in `tmp`, and gives back what holds the load of its audio.
fn restore_unloaded(tmp: &Path) -> (App, HeldWork) {
    let mut app = App::new(Args {
        recovery_dir: Some(tmp.join("recovery")),
        test_modules: true,
        ..tests::app_args()
    });
    let offer = app.recovery_offer.take().expect("a copy is offered");
    let held = hold_work();
    app.recovery_answered(offer, Choice::Restore);
    let _ = app.send(Message::Tick);
    assert!(app.run_held_work(0), "the look");
    assert_eq!(frames(&app), None);
    (app, held)
}

/// A Save that cannot bring audio along deletes nothing: the song's own
/// audio may be all there is.
#[test]
fn a_save_that_leaves_audio_behind_deletes_nothing() {
    let tmp = TempDir::new("recover-left-own");
    let path = song(&tmp);
    let file = tmp.join("Song.audio/a-6-audio.1.flac");
    let samples = fs::read(&file).unwrap();
    let mut app = boot(&tmp, Some(path.clone()), Choice::NotNow);
    app.session.controller.add_module("loom.filter.multimode").unwrap();
    app.commit();
    let crashed = keep(&mut app);
    drop(app);

    // A whole copy, whose audio goes bad before it is loaded.
    let (mut app, load) = restore_unloaded(&tmp);
    too_large_to_copy(&crashed.join("patch.audio/a-6-audio.1.flac"));
    drop(load);
    assert!(app.save_now());
    assert!(
        app.alerts.status().contains("was not copied"),
        "{}",
        app.alerts.status()
    );
    assert_eq!(fs::read(&file).unwrap(), samples);
    app.run_files.finish();
}

/// What autosave says never replaces a Save's warning of audio it left behind.
#[test]
fn an_autosave_note_comes_after_a_save_s_warning() {
    let tmp = TempDir::new("recover-note");
    let mut app = boot(&tmp, None, Choice::NotNow);
    let saved = format!(
        "saved Song.ron. \"Song.audio/a.flac\" was not copied: it is larger than {}",
        size_text(FILES)
    );
    app.alerts.warn(saved.clone());
    app.autosave_report(recovery::Report::Note(
        "Autosave could not copy Song.audio/a.flac.".to_string(),
    ));
    let both = format!("{saved}. Autosave could not copy Song.audio/a.flac.");
    assert_eq!(app.alerts.status(), both);
    app.run_files.finish();
}

/// Audio of a restored copy is in the new copy once, however early that was
/// written, and an edit with no room for more keeps it.
#[test]
fn restored_audio_is_copied_once() {
    let tmp = TempDir::new("recover-restored-once");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    keep(&mut app);
    drop(app);

    // The first copy is written before the audio is loaded.
    let (mut app, load) = restore_unloaded(&tmp);
    let dir = keep(&mut app);
    assert_eq!(frames(&app), None);
    let file = dir.join("patch.audio/a-6-audio.1.flac");
    let first = recovery::Stamp::of(&file).unwrap();
    while app.run_held_work(0) {}
    drop(load);
    assert_eq!(frames(&app), Some(4800), "{}", app.alerts.status());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.join("patch.audio"), fs::Permissions::from_mode(0o555)).unwrap();
    }
    app.session.controller.add_module("loom.filter.multimode").unwrap();
    app.commit();
    keep(&mut app);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.join("patch.audio"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert_eq!(listing(&dir.join("patch.audio")), ["a-6-audio.1.flac"]);
    assert_eq!(recovery::Stamp::of(&file), Some(first));
    let copy = fs::read_to_string(dir.join("patch.ron")).unwrap();
    assert!(copy.contains("patch.audio/a-6-audio.1.flac"), "{copy}");
    let info = fs::read_to_string(dir.join("info.ron")).unwrap();
    assert!(info.contains("complete: true"), "{info}");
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
    assert!(app.alerts.status().ends_with(line), "{}", app.alerts.status());
    app.alerts.say("");
    app.session.controller.add_module("loom.filter.multimode").unwrap();
    app.commit();
    keep(&mut app);
    assert!(!app.alerts.status().contains(line), "{}", app.alerts.status());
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
    fs::write(dir.join("patch.audio/kick.flac"), "mine").unwrap();
    fs::write(dir.join(".patch.ron.123.tmp"), "half a patch").unwrap();
    app.run_files.finish();
    assert_eq!(listing(&dir), ["notes.txt", "patch.audio"]);
    assert_eq!(listing(&dir.join("patch.audio")), ["kick.flac"]);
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
    app.session.controller.add_module("loom.filter.multimode").unwrap();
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

/// Adds module 9, which this build does not have, with more text than a patch
/// file can hold.
fn grow_too_large(app: &mut App) {
    let room = loom_host_desktop::patch_file::MAX_PATCH_BYTES as usize;
    let long = loom_core::RawData {
        text: format!("Later({})", " ".repeat(room)),
        ..Default::default()
    };
    let unknown = loom_core::UnknownModule {
        kind: "future.thing@1".into(),
        params: std::collections::BTreeMap::new(),
        ranges: std::collections::BTreeMap::new(),
        data: [("x".to_string(), long)].into(),
        inputs: Vec::new(),
        outputs: Vec::new(),
        parameters: Vec::new(),
    };
    app.edit(|app| {
        let added = app.session.controller.add_unknown_with_id(ModuleId(9), unknown);
        added.unwrap();
        app.commit();
    });
}

/// A patch that is too large is not saved: the player reads why, the patch is
/// still unsaved, and the file and its audio are as they were.
#[test]
fn a_patch_that_is_too_large_is_not_saved() {
    let tmp = TempDir::new("save-too-large");
    let path = song(&tmp);
    let before = (fs::read(&path).unwrap(), listing(&tmp.join("Song.audio")));
    let mut app = boot(&tmp, Some(path.clone()), Choice::NotNow);
    app.audio_chosen(ModuleId(6), 0, kick(&tmp));
    let _ = app.send(Message::Tick);
    grow_too_large(&mut app);
    assert!(!app.write_to(path.clone()));
    assert_eq!(
        app.alerts.status(),
        "Could not save \"Song.ron\": its file would be larger than 64 MB. Your changes are not saved."
    );
    assert!(app.unsaved());
    assert_eq!((fs::read(&path).unwrap(), listing(&tmp.join("Song.audio"))), before);
    // The size is looked at before any audio is written: here, none could be.
    fs::write(tmp.join("Other.audio"), "not a folder").unwrap();
    assert!(!app.write_to(tmp.join("Other.ron")));
    let status = app.alerts.status();
    assert!(status.contains("larger than 64 MB"), "{status}");
    app.run_files.finish();
}

/// Autosave of a patch that is too large writes no audio, says why once, does
/// not say that Save helps, and waits until the patch changes.
#[test]
fn autosave_of_a_patch_that_is_too_large_is_tried_once() {
    let tmp = TempDir::new("autosave-too-large");
    let mut app = boot(&tmp, None, Choice::NotNow);
    add_audio(&mut app, &tmp);
    grow_too_large(&mut app);
    // A file that comes into the folder, or goes, changes its time.
    let audio = folder(&app).join("patch.audio");
    fs::create_dir(&audio).unwrap();
    let changed = || fs::metadata(&audio).unwrap().modified().unwrap();
    let before = changed();
    let dir = keep(&mut app);
    assert_eq!(changed(), before, "no audio was written");
    assert_eq!(
        app.alerts.status(),
        "Autosave failed: the patch is too large to save or autosave, because its file would be larger than 64 MB. Your changes are not protected against a crash."
    );
    assert!(!dir.join("patch.ron").exists());
    let jobs = app.run_files.recovery().unwrap().jobs();
    app.autosave(Instant::now() + recovery::RETRY * 3);
    assert_eq!(app.run_files.recovery().unwrap().jobs(), jobs, "not tried again");
    // Undo makes it small enough.
    let _ = app.send(Message::Undo);
    keep(&mut app);
    assert!(dir.join("patch.ron").is_file());
    assert_eq!(listing(&dir.join("patch.audio")), ["a-6-audio.1.flac"]);
    assert!(
        app.alerts.status().ends_with(recovery::AUTOSAVE_WORKS),
        "{}",
        app.alerts.status()
    );
    app.run_files.finish();
}

/// A patch that opens, but would be too large as it is saved, says so when it
/// opens.
#[test]
fn a_patch_too_large_to_save_says_so_at_open() {
    let tmp = TempDir::new("open-too-large");
    let mut app = boot(&tmp, None, Choice::NotNow);
    grow_too_large(&mut app);
    let large = Box::new(app.current_patch());
    assert!(app.replace(Source::Recovered(large)));
    let note = app.session.document.load_notes().last().unwrap();
    assert_eq!(note.level(), loom_patch::LoadLevel::Warning);
    assert_eq!(
        note.to_string(),
        "the patch is too large to save, because its file would be larger than 64 MB. Make it smaller to save your changes."
    );
    app.run_files.finish();
}
