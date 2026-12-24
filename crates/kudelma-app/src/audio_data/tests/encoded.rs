//! Audio that is encoded once, when it is loaded (module-data.md, Saving).

use super::clipboard::{paste, taken};
use super::*;
use crate::dialogs::fake::hold_work;
use kudelma_host_desktop::audio_folder::Encoded;

/// The files in the audio folder of `Song.ron`, each with what is in it.
fn files(dir: &Path) -> Vec<Vec<u8>> {
    let Ok(entries) = std::fs::read_dir(dir.join("Song.audio")) else {
        return Vec::new();
    };
    entries.map(|e| std::fs::read(e.unwrap().path()).unwrap()).collect()
}

/// The bytes that are held for the audio in a slot.
fn bytes(app: &App, module: ModuleId) -> Option<Arc<Encoded>> {
    let audio = buffer(app, module, 0)?;
    app.session.audio.store.encoded().of(audio.source())
}

/// The memory that the audio in a slot takes, with its encoded bytes.
pub(super) fn size(app: &App, module: ModuleId) -> usize {
    let audio = buffer(app, module, 0).unwrap();
    audio.bytes() + bytes(app, module).unwrap().len()
}

/// Picked audio is in its slot only once it is encoded, also when a save comes
/// during the load. The next save writes those bytes, and they go.
#[test]
fn a_save_writes_what_the_load_encoded() {
    let dir = TempDir::new("audio-encoded");
    let song = dir.join("Song.ron");
    let (mut app, module) = app_with_module();
    let held = hold_work();
    load(&mut app, module, 0, &kick(&dir));
    assert_eq!(held.len(), 1);
    assert!(app.write_to(song.clone()));
    assert_eq!(buffer(&app, module, 0), None);
    assert_eq!(files(&dir), Vec::<Vec<u8>>::new());

    assert!(app.run_held_work(0));
    let bytes_held = bytes(&app, module).expect("the load encoded it");
    assert!(!app.write_to(song), "it waits");
    assert!(app.run_held_work(0));
    assert_eq!(files(&dir), [bytes_held.to_vec()]);
    assert_eq!(bytes(&app, module), None, "its file has it");
}

/// A file whose audio the last copy holds stays also when its patch was opened again
/// since: the copy was made in another session of the same file.
#[test]
fn a_file_stays_for_a_copy_of_before() {
    let dir = TempDir::new("audio-encoded-reopened");
    let song = dir.join("Song.ron");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    assert!(app.write_to(song.clone()));
    let first = files(&dir);
    app.session.selection = [module.0].into();
    let text = taken(&mut app, App::copy);

    assert!(app.replace_with_empty_patch());
    app.open_path(&song);
    let _ = app.send(crate::Message::Tick);
    assert_eq!(app.session.document.file(), Some(&*song));
    let module = app.session.controller.graph().nodes().find(|(id, _)| *id == module);
    let module = module.expect("opened again").0;
    app.edit(|app| {
        app.delete_modules(&[module.0]);
    });
    app.session.edits.history.clear();
    assert!(app.write_to(song.clone()));
    assert_eq!(files(&dir), first, "the last copy holds its audio");

    let back = paste(&mut app, &text);
    assert_eq!(bytes(&app, back), None);
    assert!(app.write_to(song.clone()));
    assert_eq!(buffer(&app, back, 0).unwrap().frames(), 57_600);

    // Once the copy is another one, the next save deletes what nothing uses.
    app.copied.audio = None;
    app.edit(|app| {
        app.delete_modules(&[back.0]);
    });
    app.session.edits.history.clear();
    assert!(app.write_to(song));
    assert_eq!(files(&dir), Vec::<Vec<u8>>::new());
}

/// A load that is stopped while it waits leaves no audio and no bytes behind.
#[test]
fn a_stopped_load_leaves_nothing() {
    let dir = TempDir::new("audio-encoded-stop");
    let (mut app, module) = app_with_module();
    let _held = hold_work();
    load(&mut app, module, 0, &kick(&dir));
    app.session.audio.stop();
    assert!(app.run_held_work(0));
    assert_eq!(buffer(&app, module, 0), None);
    assert_eq!(undo_name(&app), None);
}

/// The bytes of audio that the last copy holds outlive New, and a save of
/// another patch writes them.
#[test]
fn a_paste_in_a_new_patch_has_its_bytes() {
    let dir = TempDir::new("audio-encoded-paste");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let first = bytes(&app, module).unwrap();
    app.session.selection = [module.0].into();
    let text = taken(&mut app, App::copy);
    assert!(app.replace(Source::Empty));
    let pasted = paste(&mut app, &text);
    let second = bytes(&app, pasted).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert!(app.write_to(dir.join("Song.ron")));
    assert_eq!(files(&dir), [first.to_vec()]);
}

/// The bytes go with their audio.
#[test]
fn the_bytes_go_with_their_audio() {
    let dir = TempDir::new("audio-encoded-gone");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let gone = Arc::downgrade(&bytes(&app, module).unwrap());
    assert!(gone.upgrade().is_some());
    assert!(app.replace(Source::Empty));
    let _ = app.send(AppMessage::Tick);
    assert!(gone.upgrade().is_none());
}

/// The bytes count in what the history and the last copy may hold.
#[test]
fn the_bytes_count_with_their_audio() {
    let dir = TempDir::new("audio-encoded-size");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let size = size(&app, module);
    app.session.selection = [module.0].into();
    app.copied.most = size - 1;
    taken(&mut app, App::copy);
    assert_eq!(app.copied.audio, None);
    app.copied.most = size;
    taken(&mut app, App::copy);
    assert!(app.copied.audio.is_some());
    app.copied.audio = None;

    // The history alone holds the first two of three loads.
    load(&mut app, module, 0, &kick(&dir));
    let keeps_both = |app: &mut App, limit| {
        app.session.audio.limited = None;
        app.limit_undo_audio(limit);
        !app.alerts.status().contains("Undo memory")
    };
    load(&mut app, module, 0, &kick(&dir));
    assert!(keeps_both(&mut app, 2 * size));
    assert!(!keeps_both(&mut app, 2 * size - 1));
}

/// A file whose audio the history, or the last copy, holds in memory stays, and
/// the save after the undo finds it. A later save deletes it when neither does.
#[test]
fn a_file_stays_while_its_audio_may_come_back() {
    for by_copy in [false, true] {
        let dir = TempDir::new("audio-encoded-held");
        let song = dir.join("Song.ron");
        let (mut app, module) = app_with_module();
        load(&mut app, module, 0, &kick(&dir));
        assert!(app.write_to(song.clone()));
        let first = files(&dir);
        let time = || {
            let file = std::fs::read_dir(dir.join("Song.audio")).unwrap().next();
            file.unwrap().unwrap().metadata().unwrap().modified().unwrap()
        };
        let written = time();
        app.session.selection = [module.0].into();
        let text = taken(&mut app, App::copy);
        if !by_copy {
            app.copied.audio = None;
        }
        app.edit(|app| {
            app.delete_modules(&[module.0]);
        });
        if by_copy {
            app.session.edits.history.clear();
        }
        assert!(app.write_to(song.clone()));
        assert_eq!(files(&dir), first, "by_copy: {by_copy}");

        let back = if by_copy {
            paste(&mut app, &text)
        } else {
            app.undo();
            module
        };
        assert_eq!(bytes(&app, back), None);
        assert!(app.write_to(song.clone()));
        if !by_copy {
            assert_eq!((files(&dir), time()), (first, written), "nothing was written");
        }

        app.edit(|app| {
            app.delete_modules(&[back.0]);
        });
        app.session.edits.history.clear();
        app.copied.audio = None;
        assert!(app.write_to(song));
        assert_eq!(files(&dir), Vec::<Vec<u8>>::new());
    }
}
