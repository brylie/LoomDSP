//! Saves that wait (module-data.md, A save that waits). Work is held, and time is
//! the harness's, so no test waits for either.

use super::*;
use crate::FileAction;
use crate::audio_data::tests::{app_with_library, app_with_module, kick, load, sampler, sampler_host, write_wav};
use crate::dialogs::fake::{HeldWork, hold_work};
use crate::files::fake;
use crate::question::{Answer, Message as QuestionMessage};
use crate::ui_test::Ui;
use loom_canvas::CanvasEvent;
use loom_core::ModuleId;
use loom_test::TempDir;
use loom_ui_core::Point;

/// A window whose patch has a module with audio that no file has yet, and work that
/// is held from here on.
fn song(dir: &TempDir) -> (Ui, ModuleId, HeldWork) {
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(dir));
    (Ui::with_app(app), module, hold_work())
}

/// As [`song`], saved as `Song.ron`, so that nothing is unsaved.
fn saved_song(dir: &TempDir) -> (Ui, ModuleId, HeldWork) {
    let (mut ui, module, held) = song(dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    finish(&mut ui);
    assert!(!ui.app().unsaved());
    (ui, module, held)
}

/// Runs all work, and the messages of it.
fn finish(ui: &mut Ui) {
    while ui.run_held_work(0) {}
}

/// Save, as the toolbar sends it.
fn save(ui: &mut Ui) {
    ui.send(Message::File(FileAction::Save));
}

/// Save As, with the dialog answered.
fn save_as(ui: &mut Ui, path: Option<PathBuf>) {
    fake::answer_save(path);
    ui.send(Message::File(FileAction::SaveAs));
}

/// Quit.
fn close(ui: &mut Ui) {
    ui.send(Message::File(FileAction::Close));
}

/// Opens a file, as the recent list does.
fn open(ui: &mut Ui, path: &Path) {
    ui.app_mut().open_path(path);
    ui.send(Message::Tick);
}

/// Answers the open question.
fn answer(ui: &mut Ui, answer: Answer) {
    assert!(ui.app().overlays.question.is_some(), "{}", status(ui));
    ui.send(Message::Question(QuestionMessage::Answer(answer)));
}

/// Adds a filter, as one undo step.
fn edit(ui: &mut Ui) -> ModuleId {
    let svf = loom_modules::registry().resolve("loom.filter.multimode").unwrap();
    let app = ui.app_mut();
    let before: Vec<ModuleId> = app.session.controller.graph().nodes().map(|(id, _)| id).collect();
    app.add_module(svf, Point::new(300.0, 300.0));
    let mut now = app.session.controller.graph().nodes().map(|(id, _)| id);
    now.find(|id| !before.contains(id)).unwrap()
}

/// The status bar.
fn status(ui: &Ui) -> &str {
    ui.app().alerts.status()
}

/// The kept problem, and its question closed.
fn failed(ui: &mut Ui) -> String {
    let said = ui.app().alerts.top_kept().expect("it failed").text.clone();
    if ui.app().overlays.question.is_some() {
        answer(ui, Answer::Ok);
    }
    said
}

/// The current file.
fn file(ui: &Ui) -> Option<&Path> {
    ui.app().session.document.file()
}

/// The names in a folder, sorted.
fn names(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Loads a sound of `value`, at once, though work is held.
fn load_held(ui: &mut Ui, held: &HeldWork, dir: &TempDir, module: ModuleId, value: f32) {
    let path = dir.join(format!("{value}.wav"));
    write_wav(&path, 1, 48_000, 480, value);
    ui.app_mut().audio_chosen(module, 0, path);
    ui.send(Message::Tick);
    assert!(ui.run_held_work(held.len() - 1));
}

/// A save with audio to write says so, and the patch can be edited meanwhile: the
/// file has the patch as it is at the end. The mark, the title, and the current file
/// change at the write, and an edit after it sets the mark again.
#[test]
fn a_save_writes_the_patch_as_it_is_at_the_end() {
    let dir = TempDir::new("wait-edit");
    let path = dir.join("Song.ron");
    let (mut ui, _, held) = song(&dir);
    save_as(&mut ui, Some(path.clone()));
    assert_eq!(status(&ui), "Saving \"Song.ron\"");
    assert_eq!(held.len(), 1);
    edit(&mut ui);
    assert!(ui.app().unsaved() && file(&ui).is_none() && !path.exists());
    assert!(ui.run_held_work(0));
    assert_eq!(status(&ui), format!("saved {}", path.display()));
    assert_eq!(file(&ui), Some(&*path));
    assert!(!ui.app().unsaved());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("loom.filter.multimode"), "{text}");
    assert_eq!(names(&dir.join("Song.audio")).len(), 1);
    edit(&mut ui);
    assert!(ui.app().unsaved());

    // All of its audio is in its folder now, so the next one writes at once.
    save(&mut ui);
    assert_eq!(held.len(), 0);
    assert!(!ui.app().unsaved());
}

/// Recent lists a file at the write, and not before.
#[test]
fn recent_changes_at_the_write() {
    let dir = TempDir::new("wait-recent");
    let (mut ui, _, _held) = song(&dir);
    let before = ui.app().rig.recent.files().to_vec();
    save_as(&mut ui, Some(dir.join("Song.ron")));
    assert_eq!(ui.app().rig.recent.files(), before);
    finish(&mut ui);
    assert_eq!(ui.app().rig.recent.files()[0], dir.join("Song.ron"));
}

/// Both lines of a save that waits are heard.
#[test]
fn a_screen_reader_hears_a_save() {
    let dir = TempDir::new("wait-heard");
    let (mut ui, _, _held) = song(&dir);
    let heard = |ui: &Ui| ui.app().alerts.spoken();
    let start = heard(&ui);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    let saving = heard(&ui);
    assert_ne!(saving, start);
    finish(&mut ui);
    assert_ne!(heard(&ui), saving);
}

/// A drag at the end of the work is waited for, and is in the file.
#[test]
fn a_drag_is_waited_for() {
    let dir = TempDir::new("wait-drag");
    let path = dir.join("Song.ron");
    let (mut ui, _, _held) = song(&dir);
    save_as(&mut ui, Some(path.clone()));
    ui.send(Message::Canvas(CanvasEvent::GestureStart));
    assert!(ui.run_held_work(0));
    assert_eq!(status(&ui), "Saving \"Song.ron\" when the drag ends");
    ui.send(Message::Tick);
    assert!(!path.exists());
    ui.send(Message::Canvas(CanvasEvent::GestureEnd));
    assert!(path.is_file());
    assert_eq!(status(&ui), format!("saved {}", path.display()));
}

/// A second Save joins the first, also a Save As of a patch with no name, with no
/// second dialog.
#[test]
fn a_second_save_joins_the_first() {
    let dir = TempDir::new("wait-join");
    let (mut ui, _, held) = song(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    fake::no_dialogs();
    save(&mut ui);
    assert_eq!(held.len(), 1);
    assert_eq!(status(&ui), "Saving \"Song.ron\"");
    finish(&mut ui);
    assert_eq!(file(&ui), Some(&*dir.join("Song.ron")));
}

/// A Save As takes the place of the save that waits once its file is chosen, and a
/// Quit that waited goes on after it. Cancel in its dialog leaves the first.
#[test]
fn save_as_takes_the_place_of_the_first() {
    let dir = TempDir::new("wait-as");
    let (mut ui, module, held) = saved_song(&dir);
    let before = std::fs::read(dir.join("Song.ron")).unwrap();
    load_held(&mut ui, &held, &dir, module, 0.5);
    close(&mut ui);
    answer(&mut ui, Answer::Save);
    assert_eq!(status(&ui), "Saving \"Song.ron\", then quitting");
    save_as(&mut ui, None);
    assert_eq!(held.len(), 1);
    assert!(ui.app().saves.patch_waits());

    save_as(&mut ui, Some(dir.join("Copy.ron")));
    assert_eq!(status(&ui), "Saving \"Copy.ron\", then quitting");
    assert_eq!(held.len(), 2);
    assert!(ui.run_held_work(0), "the first");
    assert_eq!(names(&dir.join("Song.audio")).len(), 1, "nothing of it is left");
    assert!(!ui.exited());
    assert!(ui.run_held_work(0));
    assert!(ui.exited());
    assert!(dir.join("Copy.ron").is_file());
    assert_eq!(std::fs::read(dir.join("Song.ron")).unwrap(), before);
}

/// Quit, New, and Open during the wait ask, also on a clean patch, whose title has no
/// mark. Cancel and Escape go back, and the save goes on without them.
#[test]
fn what_drops_the_patch_asks_during_the_wait() {
    for escape in [false, true] {
        let dir = TempDir::new("wait-cancel");
        let (mut ui, _, _held) = saved_song(&dir);
        save_as(&mut ui, Some(dir.join("Copy.ron")));
        for action in [FileAction::Close, FileAction::New, FileAction::Open] {
            assert!(!ui.app().unsaved());
            assert!(!ui.app().title().starts_with('*'));
            ui.send(Message::File(action));
            if escape {
                ui.send(Message::Question(QuestionMessage::Escape));
            } else {
                answer(&mut ui, Answer::Cancel);
            }
            assert!(ui.app().overlays.question.is_none());
        }
        finish(&mut ui);
        assert!(!ui.exited());
        assert_eq!(file(&ui), Some(&*dir.join("Copy.ron")));
    }
}

/// Cancel also takes back a Quit that waited already.
#[test]
fn cancel_takes_back_what_waited() {
    let dir = TempDir::new("wait-back");
    let (mut ui, _, _held) = song(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    close(&mut ui);
    answer(&mut ui, Answer::Save);
    assert_eq!(status(&ui), "Saving \"Song.ron\", then quitting");
    close(&mut ui);
    answer(&mut ui, Answer::Cancel);
    assert_eq!(status(&ui), "Saving \"Song.ron\"");
    finish(&mut ui);
    assert!(!ui.exited());
}

/// Save in that question waits for the save that is under way, and then goes on. It
/// does not while the question is open.
#[test]
fn save_goes_on_after_the_wait() {
    let dir = TempDir::new("wait-next");
    std::fs::write(dir.join("Choir.ron"), "Patch(version: 1)").unwrap();
    let path = dir.join("Song.ron");

    let (mut ui, _, held) = song(&dir);
    save_as(&mut ui, Some(path.clone()));
    close(&mut ui);
    answer(&mut ui, Answer::Save);
    assert_eq!(held.len(), 1);
    close(&mut ui);
    assert!(ui.run_held_work(0));
    assert!(!path.exists(), "the question is open");
    answer(&mut ui, Answer::Save);
    assert!(path.is_file());
    assert!(ui.exited());
    drop(held);

    let (mut ui, _, held) = song(&dir);
    save_as(&mut ui, Some(dir.join("Other.ron")));
    open(&mut ui, &dir.join("Choir.ron"));
    answer(&mut ui, Answer::Save);
    assert_eq!(status(&ui), "Saving \"Other.ron\", then opening \"Choir.ron\"");
    finish(&mut ui);
    assert!(dir.join("Other.ron").is_file());
    assert_eq!(file(&ui), Some(&*dir.join("Choir.ron")));
    drop(held);

    let (mut ui, _, _held) = song(&dir);
    save_as(&mut ui, Some(dir.join("Third.ron")));
    ui.send(Message::File(FileAction::New));
    answer(&mut ui, Answer::Save);
    assert_eq!(status(&ui), "Saving \"Third.ron\", then opening a new patch");
    finish(&mut ui);
    assert!(dir.join("Third.ron").is_file());
    assert_eq!(file(&ui), None);
    assert_eq!(status(&ui), "new patch");
}

/// Don't Save writes nothing, goes on at once, and leaves no temporary file and no
/// folder that was made for one.
#[test]
fn dont_save_leaves_nothing() {
    let dir = TempDir::new("wait-dont");
    std::fs::write(dir.join("Choir.ron"), "Patch(version: 1)").unwrap();
    let listed = names(&dir.0);
    for opens in [false, true] {
        for runs_first in [false, true] {
            let (mut ui, _, held) = song(&dir);
            save_as(&mut ui, Some(dir.join("Song.ron")));
            if runs_first {
                // Its file is made, and waits for a drag.
                ui.send(Message::Canvas(CanvasEvent::GestureStart));
                assert!(ui.run_held_work(0));
                assert_eq!(names(&dir.join("Song.audio")).len(), 1);
            }
            if opens {
                open(&mut ui, &dir.join("Choir.ron"));
            } else {
                ui.send(Message::File(FileAction::New));
            }
            answer(&mut ui, Answer::DontSave);
            let opened = opens.then(|| dir.join("Choir.ron"));
            assert_eq!(file(&ui), opened.as_deref());
            finish(&mut ui);
            assert!(!ui.app().saves.patch_waits());
            drop(held);
            let left: Vec<String> = names(&dir.0).into_iter().filter(|n| n != "kick.wav").collect();
            assert_eq!(left, listed, "opens: {opens}, runs first: {runs_first}");
        }
    }
}

/// Quit waits for work that it stopped, and no longer than 2 seconds.
#[test]
fn quit_waits_two_seconds_for_what_it_stopped() {
    let dir = TempDir::new("wait-stop");
    let (mut ui, _, held) = song(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    close(&mut ui);
    answer(&mut ui, Answer::DontSave);
    assert!(!ui.exited());
    ui.wake_after(Duration::from_millis(1_900));
    assert!(!ui.exited());
    assert!(ui.run_held_work(0));
    assert!(ui.exited(), "the work ended");
    assert_eq!(names(&dir.0), ["kick.wav"]);
    drop(held);

    let (mut ui, _, _held) = song(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    close(&mut ui);
    answer(&mut ui, Answer::DontSave);
    ui.wake_after(Duration::from_millis(1_900));
    assert!(!ui.exited());
    ui.wake_after(Duration::from_millis(200));
    assert!(ui.exited());
}

/// A save that fails says what did not go on, and leaves the old file, with its audio,
/// and the patch unsaved.
#[test]
fn a_save_that_fails_says_what_did_not_happen() {
    let dir = TempDir::new("wait-fail");
    std::fs::write(dir.join("Choir.ron"), "Patch(version: 1)").unwrap();
    let (mut ui, module, held) = saved_song(&dir);
    let before = std::fs::read(dir.join("Song.ron")).unwrap();
    let audio = names(&dir.join("Song.audio"));
    load_held(&mut ui, &held, &dir, module, 0.5);
    let blocked = dir.join("Song.audio");
    let aside = dir.join("aside");
    for (action, end) in [
        (None, " Your changes are not saved."),
        (Some(FileAction::Close), " LoomDSP did not quit."),
        (Some(FileAction::New), " No new patch was opened."),
        (Some(FileAction::Open), " \"Choir.ron\" was not opened."),
    ] {
        match action {
            None => save(&mut ui),
            Some(FileAction::Open) => open(&mut ui, &dir.join("Choir.ron")),
            Some(action) => ui.send(Message::File(action)),
        }
        if action.is_some() {
            answer(&mut ui, Answer::Save);
        }
        std::fs::rename(&blocked, &aside).unwrap();
        std::fs::write(&blocked, "in the way").unwrap();
        finish(&mut ui);
        let why = "could not save audio to Song.audio: something that is not a folder has its name";
        let said = failed(&mut ui);
        assert!(
            said.starts_with(&format!("Could not save \"Song.ron\": {why}. ")),
            "{said}"
        );
        assert!(said.ends_with(end), "{said}");
        assert!(!ui.exited() && ui.app().unsaved());
        assert_eq!(file(&ui), Some(&*dir.join("Song.ron")));
        std::fs::remove_file(&blocked).unwrap();
        std::fs::rename(&aside, &blocked).unwrap();
        assert_eq!(std::fs::read(dir.join("Song.ron")).unwrap(), before);
        assert_eq!(names(&blocked), audio);
    }
}

/// An example, and a patch that has no file yet, wait for a save too, and the messages
/// name them.
#[test]
fn what_has_no_file_waits_too() {
    for fails in [false, true] {
        let dir = TempDir::new("wait-no-file");
        let (mut ui, _, _held) = song(&dir);
        save_as(&mut ui, Some(dir.join("Song.ron")));
        let example = Patch::from_ron("Patch(version: 1, metadata: (name: \"Drone\"))").unwrap();
        ui.app_mut()
            .begin_open(crate::whole_audio::Opens::Example(Box::new(example)), true);
        let asked = ui.app().overlays.question.as_ref().unwrap().model().title;
        assert_eq!(asked, "Save changes to \"Untitled\" before opening \"Drone\"?");
        ui.send(Message::Tick);
        answer(&mut ui, Answer::Save);
        assert_eq!(status(&ui), "Saving \"Song.ron\", then opening an example");
        if fails {
            std::fs::write(dir.join("Song.audio"), "in the way").unwrap();
            finish(&mut ui);
            let said = failed(&mut ui);
            assert!(said.ends_with("\"Drone\" was not opened."), "{said}");
            assert!(ui.app().unsaved());
        } else {
            finish(&mut ui);
            assert!(dir.join("Song.ron").is_file());
            assert_eq!(ui.app().session.document.name(), "Drone");
        }
    }
}

/// A patch file that cannot be written takes the audio back, and no Quit follows.
#[test]
fn a_patch_that_cannot_be_written_leaves_nothing() {
    let dir = TempDir::new("wait-write");
    let (mut ui, _, _held) = song(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    close(&mut ui);
    answer(&mut ui, Answer::Save);
    // A folder has its name by then, though not the one that was chosen.
    std::fs::create_dir(dir.join("Song.ron")).unwrap();
    finish(&mut ui);
    let said = failed(&mut ui);
    assert!(said.ends_with("LoomDSP did not quit."), "{said}");
    assert!(!ui.exited());
    assert_eq!(names(&dir.0), ["Song.ron", "kick.wav"]);
}

/// A draft that is typed during the wait is not in the file, and the patch stays
/// unsaved for it. When Quit waits it commits at the write.
#[test]
fn a_draft_typed_during_the_wait() {
    let dir = TempDir::new("wait-draft");
    let type_tag = |ui: &mut Ui| {
        ui.send(Message::Canvas(CanvasEvent::Select(Vec::new())));
        let _ = ui.redraw();
        ui.focus(&crate::patch_info::tags_part());
        let _ = ui.typewrite("drafted");
        assert!(ui.app().has_draft());
    };
    let path = dir.join("Song.ron");
    let (mut ui, _, held) = song(&dir);
    save_as(&mut ui, Some(path.clone()));
    type_tag(&mut ui);
    finish(&mut ui);
    assert!(!std::fs::read_to_string(&path).unwrap().contains("drafted"));
    assert!(ui.app().unsaved() && ui.app().has_draft());
    drop(held);

    let path = dir.join("Other.ron");
    let (mut ui, _, _held) = song(&dir);
    save_as(&mut ui, Some(path.clone()));
    close(&mut ui);
    answer(&mut ui, Answer::Save);
    type_tag(&mut ui);
    finish(&mut ui);
    assert!(std::fs::read_to_string(&path).unwrap().contains("drafted"));
    assert!(ui.exited());
}

/// A draft that cannot commit stops the save and the Quit that waits for it, and its
/// field has the focus.
#[test]
fn a_draft_that_cannot_commit_stops_quit() {
    let dir = TempDir::new("wait-bad-draft");
    let (mut ui, _, _held) = song(&dir);
    let filter = edit(&mut ui).0;
    save_as(&mut ui, Some(dir.join("Song.ron")));
    close(&mut ui);
    answer(&mut ui, Answer::Save);
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(filter)));
    let at = ui.value_field(filter, 0);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.typewrite("abc");
    assert!(ui.app().session.value_draft.is_some());
    finish(&mut ui);
    assert!(!ui.exited());
    assert!(status(&ui).starts_with("Patch not saved: "), "{}", status(&ui));
    assert!(status(&ui).ends_with(". LoomDSP did not quit."), "{}", status(&ui));
    assert_eq!(ui.focused_field(), ui.app().value_field_part(filter, 0));
    assert_eq!(names(&dir.0), ["kick.wav"]);
}

/// A missing file is written again, and one that another program changed is kept.
/// Both are said, and are warnings.
#[test]
fn lost_files_are_said() {
    let dir = TempDir::new("wait-lost");
    let (mut ui, module, held) = saved_song(&dir);
    let folder = dir.join("Song.audio");
    let name = |number: u32| format!("a-{}-audio.{number}.flac", module.0);
    std::fs::remove_file(folder.join(name(1))).unwrap();
    save(&mut ui);
    assert_eq!(status(&ui), "Saving \"Song.ron\"");
    assert_eq!(held.len(), 1);
    finish(&mut ui);
    assert_eq!(
        status(&ui),
        format!(
            "Saved \"Song.ron\". \"{}\" was missing, so it was written again.",
            name(1)
        )
    );
    assert_eq!(ui.app().alerts.severity(), alerts::Severity::Warning);
    assert_eq!(names(&folder), [name(1)]);

    std::fs::write(folder.join(name(1)), "theirs").unwrap();
    save(&mut ui);
    finish(&mut ui);
    assert_eq!(
        status(&ui),
        format!(
            "Saved \"Song.ron\". Another program changed \"{}\", so this patch keeps its audio in \"{}\".",
            name(1),
            name(2)
        )
    );
    assert_eq!(std::fs::read(folder.join(name(1))).unwrap(), b"theirs");
}

/// The sentences for several files, with those on changed files first.
#[test]
fn several_lost_files_are_one_sentence() {
    let pair = || ("a".to_string(), "b".to_string());
    let saved = Saved {
        changed: vec![pair(), pair()],
        missing: vec!["c".to_string(), "d".to_string()],
        ..Saved::default()
    };
    assert_eq!(
        said_of_lost(&saved),
        [
            "Another program changed 2 audio files, so this patch keeps its audio in new files.",
            "2 audio files were missing, so they were written again."
        ]
    );
}

/// Audio that comes during the wait goes round again, at most twice. After that the
/// save fails, and nothing of it is left.
#[test]
fn the_work_goes_round_twice() {
    for more in 1..=3_u8 {
        let dir = TempDir::new("wait-rounds");
        let path = dir.join("Song.ron");
        let (mut ui, module, held) = song(&dir);
        save_as(&mut ui, Some(path.clone()));
        for load in 1..=more {
            load_held(&mut ui, &held, &dir, module, f32::from(load) / 10.0);
            assert_eq!(held.len(), 1);
            assert!(ui.run_held_work(0));
            assert!(!path.exists());
        }
        finish(&mut ui);
        if more <= MOST_ROUNDS {
            assert_eq!(status(&ui), format!("saved {}", path.display()));
            assert_eq!(names(&dir.join("Song.audio")).len(), 1);
        } else {
            assert_eq!(
                failed(&mut ui),
                "Could not save \"Song.ron\": its audio changed while it was being saved. Save again."
            );
            assert!(!path.exists() && !dir.join("Song.audio").exists());
        }
    }
}

/// An undo during the wait, and a duplicate, go round again too.
#[test]
fn an_undo_and_a_duplicate_go_round() {
    let dir = TempDir::new("wait-undo");
    let (mut ui, module, held) = song(&dir);
    load_held(&mut ui, &held, &dir, module, 0.5);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    ui.send(Message::Undo);
    assert!(ui.run_held_work(0));
    assert_eq!(held.len(), 1);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![module.0])));
    ui.app_mut().duplicate();
    ui.send(Message::Tick);
    finish(&mut ui);
    assert!(status(&ui).starts_with("saved"), "{}", status(&ui));
    assert_eq!(names(&dir.join("Song.audio")).len(), 2);
}

/// A Save As to a file that changed, or that came up, since it was chosen fails, and
/// leaves that file. What waits for it does not go on.
#[test]
fn a_save_as_leaves_a_file_that_changed() {
    for was_there in [false, true] {
        let dir = TempDir::new("wait-target");
        let path = dir.join("Song.ron");
        if was_there {
            std::fs::write(&path, "old").unwrap();
        }
        let (mut ui, _, _held) = song(&dir);
        save_as(&mut ui, Some(path.clone()));
        close(&mut ui);
        answer(&mut ui, Answer::Save);
        std::fs::write(&path, "of another program").unwrap();
        finish(&mut ui);
        assert_eq!(
            failed(&mut ui),
            "Could not save \"Song.ron\": it changed on the disk meanwhile. Save again. LoomDSP did not quit."
        );
        assert!(!ui.exited() && file(&ui).is_none());
        assert_eq!(std::fs::read(&path).unwrap(), b"of another program");
        assert!(!dir.join("Song.audio").exists());
    }
}

/// So does a save to the library, whose file came up since it was chosen.
#[test]
fn a_save_to_the_library_leaves_a_file_that_changed() {
    let dir = TempDir::new("wait-library-target");
    let path = dir.join("Voice.ron");
    let (mut ui, _held) = with_subpatch(&dir);
    to_library(&mut ui, path.clone());
    std::fs::write(&path, "of another program").unwrap();
    finish(&mut ui);
    let why = failed(&mut ui);
    assert!(why.ends_with("it changed on the disk meanwhile. Save again."), "{why}");
    assert_eq!(std::fs::read(&path).unwrap(), b"of another program");
    assert!(!dir.join("Voice.audio").exists());
}

/// A patch that another takes the place of takes its save along.
#[test]
fn a_replaced_patch_stops_its_save() {
    let dir = TempDir::new("wait-replaced");
    let (mut ui, _, _held) = song(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    assert!(ui.app_mut().replace_with_empty_patch());
    finish(&mut ui);
    assert!(!ui.app().saves.patch_waits());
    assert_eq!(names(&dir.0), ["kick.wav"]);
}

/// A save to the library of the sub-patch, to `name`.
fn to_library(ui: &mut Ui, path: PathBuf) {
    fake::answer_save(Some(path));
    ui.send(Message::SaveToLibrary(2));
}

/// A window whose patch has a sub-patch with audio, and held work.
fn with_subpatch(dir: &TempDir) -> (Ui, HeldWork) {
    let mut app = app_with_library(&sampler_host(false, 1), &dir.0);
    let module = sampler(&app);
    load(&mut app, module, 0, &kick(dir));
    (Ui::with_app(app), hold_work())
}

/// Saves to the library go one after the other, each with the sub-patch as it was at
/// its press. New leaves them, and a later save of the patch does not wait for them.
#[test]
fn saves_to_the_library_go_in_order() {
    let dir = TempDir::new("wait-library");
    let (mut ui, held) = with_subpatch(&dir);
    let (first, second) = (dir.join("First.ron"), dir.join("Second.ron"));
    to_library(&mut ui, first.clone());
    assert_eq!(status(&ui), "Saving \"Sampler\"");
    let module = sampler(ui.app());
    load_held(&mut ui, &held, &dir, module, 0.5);
    to_library(&mut ui, second.clone());
    assert_eq!(held.len(), 1, "one at a time");

    // The patch's own does not wait.
    save_as(&mut ui, Some(dir.join("Song.ron")));
    assert_eq!(held.len(), 2);
    assert!(ui.run_held_work(1));
    assert!(dir.join("Song.ron").is_file());
    assert!(!first.exists());

    ui.send(Message::File(FileAction::New));
    assert_eq!(file(&ui), None);
    assert!(ui.run_held_work(0));
    assert!(first.is_file() && !second.exists());
    assert!(ui.run_held_work(0));
    assert!(second.is_file());
    assert_eq!(status(&ui), format!("saved Sampler to {}", second.display()));
    // Each has the audio of its press: 1.2 s in stereo, and 10 ms.
    let size = |name: &str| {
        let folder = dir.join(name);
        std::fs::metadata(folder.join(&names(&folder)[0])).unwrap().len()
    };
    assert_ne!(size("First.audio"), size("Second.audio"));
}

/// A save to the library goes after a save of the patch that waits already.
#[test]
fn the_library_goes_after_the_patch() {
    let dir = TempDir::new("wait-library-after");
    let (mut ui, held) = with_subpatch(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    to_library(&mut ui, dir.join("First.ron"));
    assert_eq!(held.len(), 1);
    // A Save As in its place is the same save.
    save_as(&mut ui, Some(dir.join("Other.ron")));
    assert!(ui.run_held_work(0));
    assert_eq!(held.len(), 1);
    assert!(ui.run_held_work(0));
    assert!(dir.join("Other.ron").is_file() && !dir.join("First.ron").exists());
    assert!(ui.run_held_work(0));
    assert!(dir.join("First.ron").is_file());

    // And when that one was stopped.
    save_as(&mut ui, Some(dir.join("Third.ron")));
    to_library(&mut ui, dir.join("Second.ron"));
    ui.send(Message::File(FileAction::New));
    answer(&mut ui, Answer::DontSave);
    finish(&mut ui);
    assert!(dir.join("Second.ron").is_file() && !dir.join("Third.ron").exists());
}

/// An old file of an item in the library goes when the item is saved again.
#[test]
fn the_library_is_cleaned_up() {
    let dir = TempDir::new("wait-library-clean");
    let (mut ui, held) = with_subpatch(&dir);
    let item = dir.join("First.ron");
    to_library(&mut ui, item.clone());
    finish(&mut ui);
    let old = names(&dir.join("First.audio"));
    let module = sampler(ui.app());
    load_held(&mut ui, &held, &dir, module, 0.5);
    ui.app_mut().session.edits.history.clear();
    to_library(&mut ui, item);
    finish(&mut ui);
    let new = names(&dir.join("First.audio"));
    assert_eq!(new.len(), 1);
    assert_ne!(new, old);
}

/// Quit waits for the library. A second one asks, Cancel goes back, and Quit anyway
/// quits.
#[test]
fn quit_waits_for_the_library() {
    let dir = TempDir::new("wait-library-quit");
    let (mut ui, held) = with_subpatch(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    finish(&mut ui);
    to_library(&mut ui, dir.join("First.ron"));
    close(&mut ui);
    assert_eq!(status(&ui), "Saving \"Sampler\", then quitting");
    assert!(!ui.exited());
    close(&mut ui);
    let model = ui.app().overlays.question.as_ref().unwrap().model();
    assert_eq!(model.title, "Quit anyway?");
    assert_eq!(model.text, "\"Sampler\" is still being saved to the library.");
    assert_eq!(model.buttons, ["cancel", "quit-anyway"]);
    assert_eq!((model.highlight, model.primary), ("cancel", "cancel"));
    answer(&mut ui, Answer::Cancel);
    assert_eq!(status(&ui), "Saving \"Sampler\"");
    // Escape is Cancel.
    close(&mut ui);
    close(&mut ui);
    ui.send(Message::Question(QuestionMessage::Escape));
    assert_eq!(status(&ui), "Saving \"Sampler\"");
    assert!(!ui.exited());

    close(&mut ui);
    finish(&mut ui);
    assert!(dir.join("First.ron").is_file());
    assert!(ui.exited());
    drop(held);

    let (mut ui, _held) = with_subpatch(&dir);
    save_as(&mut ui, Some(dir.join("Song2.ron")));
    finish(&mut ui);
    to_library(&mut ui, dir.join("Second.ron"));
    close(&mut ui);
    close(&mut ui);
    answer(&mut ui, Answer::QuitAnyway);
    assert!(!ui.exited(), "its work is stopped first");
    finish(&mut ui);
    assert!(ui.exited());
    assert!(!dir.join("Second.ron").exists() && !dir.join("Second.audio").exists());
}

/// The question whether to quit anyway goes when there is nothing to wait for.
#[test]
fn the_question_goes_with_its_reason() {
    let dir = TempDir::new("wait-library-question");
    let (mut ui, _held) = with_subpatch(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    finish(&mut ui);
    to_library(&mut ui, dir.join("First.ron"));
    close(&mut ui);
    close(&mut ui);
    finish(&mut ui);
    assert!(ui.exited());
}

/// A patch that was edited since Quit, or is another one, is asked about before the
/// Quit that waited for the library goes on.
#[test]
fn an_edit_during_a_waiting_quit_asks() {
    let dir = TempDir::new("wait-library-edit");
    let (mut ui, _held) = with_subpatch(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    finish(&mut ui);
    to_library(&mut ui, dir.join("First.ron"));
    close(&mut ui);
    edit(&mut ui);
    finish(&mut ui);
    assert!(!ui.exited());
    answer(&mut ui, Answer::DontSave);
    assert!(ui.exited());
}

/// A save to the library that fails says so, and that LoomDSP did not quit.
#[test]
fn a_library_save_that_fails_stops_quit() {
    let dir = TempDir::new("wait-library-fail");
    let (mut ui, _held) = with_subpatch(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    finish(&mut ui);
    to_library(&mut ui, dir.join("First.ron"));
    close(&mut ui);
    std::fs::write(dir.join("First.audio"), "in the way").unwrap();
    finish(&mut ui);
    let said = failed(&mut ui);
    assert!(said.starts_with("Could not save Sampler to "), "{said}");
    assert!(said.ends_with("LoomDSP did not quit."), "{said}");
    assert!(!ui.exited() && !dir.join("First.ron").exists());
}

/// The sub-patch of a window, as a library file.
fn library_file(ui: &Ui) -> Patch {
    let session = &ui.app().session;
    let hierarchy = &session.hierarchy;
    hierarchy
        .definition_file(session.controller.graph(), ui.app().layout_fn(), ModuleId(2))
        .unwrap()
}

/// Loads that end one by one during a Save As of a patch that was just opened do not
/// count as changes: there are only so many.
#[test]
fn loads_of_the_opened_patch_do_not_count() {
    let dir = TempDir::new("wait-loads");
    let path = dir.join("Song.ron");
    let (mut app, first) = app_with_module();
    let ids = [first, first, first, first].map(|_| app.session.controller.add_module("test.data").unwrap());
    app.commit();
    for (index, id) in ids.into_iter().enumerate() {
        let wav = dir.join(format!("{index}.wav"));
        write_wav(&wav, 1, 48_000, 480, 0.1 + 0.13 * index as f32);
        load(&mut app, id, 0, &wav);
    }
    assert!(app.write_to(path.clone()), "{}", app.alerts.status());
    let files = names(&dir.join("Song.audio"));
    assert_eq!(files.len(), 4);

    let folder = dir.join("Song.audio");
    let whole: Vec<Vec<u8>> = files
        .iter()
        .map(|file| std::fs::read(folder.join(file)).unwrap())
        .collect();

    let mut ui = Ui::with_app(app);
    let held = hold_work();
    ui.app_mut().open_path(&path);
    ui.send(Message::Tick);
    assert!(ui.run_held_work(0), "the look");
    assert_eq!(held.len(), 1, "one load at a time");
    let copy = dir.join("Copy.ron");
    save_as(&mut ui, Some(copy.clone()));
    for (index, file) in files.iter().enumerate() {
        // Not what the first round copies, so its audio is made too.
        std::fs::write(folder.join(file), &whole[(index + 1) % whole.len()]).unwrap();
        assert!(ui.run_held_work(0), "a load");
        std::fs::write(folder.join(file), &whole[index]).unwrap();
        assert!(ui.run_held_work(0), "a round");
        assert!(ui.app().saves.patch_waits(), "{}", status(&ui));
    }
    finish(&mut ui);
    assert_eq!(status(&ui), format!("saved {}", copy.display()));
    assert_eq!(names(&dir.join("Copy.audio")).len(), 4);
}

/// A Save As to the library's names: a save that waits for a name keeps it. The next
/// dialog suggests another, one that is picked anyway is asked about, and then both
/// are written, the later one last.
#[test]
fn two_saves_to_one_library_name() {
    let dir = TempDir::new("wait-library-twice");
    let path = dir.join("Sampler.ron");
    for picked in ["Sampler.ron", "sampler.ron", "sampler"] {
        let (mut ui, held) = with_subpatch(&dir);
        let _ = fake::asked();
        to_library(&mut ui, path.clone());
        let module = sampler(ui.app());
        load_held(&mut ui, &held, &dir, module, 0.5);
        to_library(&mut ui, dir.join(picked));
        let start = |name: &str| fake::Asked::Save(Some(dir.join(name)));
        assert_eq!(
            fake::asked(),
            [start("Sampler.ron"), start("Sampler 2.ron")],
            "{picked}"
        );
        let model = ui.app().overlays.question.as_ref().unwrap().model();
        assert!(model.title.starts_with("Replace \""), "{}", model.title);
        let name = Path::new(picked).with_extension("ron");
        let expected = format!("\"{}\" is still being saved. Replace it?", name.display());
        assert_eq!(model.text, expected);
        answer(&mut ui, Answer::Replace);
        // A disk that tells capitals apart has two files.
        let size = |folder: PathBuf| {
            let files = names(&folder);
            std::fs::metadata(folder.join(files.last().unwrap())).unwrap().len()
        };
        assert!(ui.run_held_work(0));
        let first = size(dir.join("Sampler.audio"));
        finish(&mut ui);
        assert!(status(&ui).starts_with("saved Sampler to "), "{}", status(&ui));
        let later = size(dir.join(picked).with_extension("audio"));
        assert_ne!(later, first, "1.2 s in stereo, and 10 ms");
        drop(held);
        for name in ["Sampler.ron", "sampler.ron"] {
            let _ = std::fs::remove_file(dir.join(name));
        }
        for name in ["Sampler.audio", "sampler.audio"] {
            let _ = std::fs::remove_dir_all(dir.join(name));
        }
    }
}

/// Save As asks before a name that a save to the library will write, and the save of
/// the patch leaves a file of another program between the two.
#[test]
fn a_save_as_to_a_library_name_asks() {
    for changed in [false, true] {
        let dir = TempDir::new("wait-library-name");
        let path = dir.join("Voice.ron");
        let (mut ui, _held) = with_subpatch(&dir);
        to_library(&mut ui, path.clone());
        save_as(&mut ui, Some(path.clone()));
        answer(&mut ui, Answer::Replace);
        assert_eq!(file(&ui), Some(&*dir.join("Host.ron")));
        assert!(ui.run_held_work(0), "the library's");
        assert!(path.is_file());
        if changed {
            std::fs::write(&path, "of another program").unwrap();
        }
        finish(&mut ui);
        if changed {
            let why = failed(&mut ui);
            assert!(why.ends_with("it changed on the disk meanwhile. Save again."), "{why}");
            assert_eq!(std::fs::read(&path).unwrap(), b"of another program");
        } else {
            assert_eq!(file(&ui), Some(&*path), "{}", status(&ui));
        }
    }
}

/// A question that is open while the file is written knows it too.
#[test]
fn a_question_knows_the_file_that_was_written() {
    let dir = TempDir::new("wait-library-asked");
    let path = dir.join("Voice.ron");
    let (mut ui, held) = with_subpatch(&dir);
    to_library(&mut ui, path.clone());
    let module = sampler(ui.app());
    load_held(&mut ui, &held, &dir, module, 0.5);
    to_library(&mut ui, path.clone());
    let text = |ui: &Ui| ui.app().overlays.question.as_ref().unwrap().model().text;
    assert_eq!(text(&ui), "\"Voice.ron\" is still being saved. Replace it?");
    assert!(ui.run_held_work(0));
    assert!(path.is_file());
    assert_eq!(text(&ui), "A file with this name already exists. Saving replaces it.");
    answer(&mut ui, Answer::Replace);
    finish(&mut ui);
    assert!(status(&ui).starts_with("saved Sampler to "), "{}", status(&ui));
}

/// A save of a linked item, whose file was not chosen now, does not put older work
/// back when a later save wrote that file. One that is asked for again is newer.
#[test]
fn an_older_library_save_leaves_a_newer_file() {
    for again in [false, true] {
        let dir = TempDir::new("wait-library-older");
        let path = dir.join("Voice.ron");
        let (mut ui, _held) = with_subpatch(&dir);
        std::fs::write(&path, "Patch(version: 1)").unwrap();
        let linked = library_file(&ui);
        let target = || Target::known(path.clone());
        ui.app_mut()
            .save_library_file(linked.clone(), target(), "Voice".to_string());
        ui.send(Message::Tick);
        // The item's own file is opened, edited, and saved at once.
        open(&mut ui, &path);
        if ui.app().overlays.question.is_some() {
            answer(&mut ui, Answer::DontSave);
        }
        assert_eq!(file(&ui), Some(&*path), "{}", status(&ui));
        edit(&mut ui);
        save(&mut ui);
        let newer = std::fs::read(&path).unwrap();
        assert_ne!(newer, b"Patch(version: 1)");
        if again {
            ui.app_mut().save_library_file(linked, target(), "Voice".to_string());
            ui.send(Message::Tick);
        }
        assert_eq!(ui.app().saves.library.len(), 1);
        finish(&mut ui);
        if again {
            assert!(status(&ui).starts_with("saved Voice to "), "{}", status(&ui));
            assert_ne!(std::fs::read(&path).unwrap(), newer);
        } else {
            let why = failed(&mut ui);
            assert!(why.ends_with("it changed on the disk meanwhile. Save again."), "{why}");
            assert_eq!(std::fs::read(&path).unwrap(), newer);
            assert!(!dir.join("Voice.audio").exists());
        }
    }
}

/// A save to the library that is asked for again, while a save of the patch to the
/// same file waits, is the newer of the two.
#[test]
fn a_library_save_asked_for_again_is_newer() {
    let dir = TempDir::new("wait-library-again");
    let path = dir.join("Voice.ron");
    let (mut ui, held) = with_subpatch(&dir);
    std::fs::write(&path, "Patch(version: 1)").unwrap();
    let linked = library_file(&ui);
    let ask = |ui: &mut Ui| {
        let target = Target::known(path.clone());
        assert!(
            ui.app_mut()
                .save_library_file(linked.clone(), target, "Voice".to_string())
        );
        ui.send(Message::Tick);
    };
    ask(&mut ui);
    save_as(&mut ui, Some(path.clone()));
    if ui.app().overlays.question.is_some() {
        answer(&mut ui, Answer::Replace);
    }
    assert_eq!(held.len(), 2);
    ask(&mut ui);
    assert_eq!(ui.app().saves.library.len(), 1, "one save");
    // The patch's work ends first.
    assert!(ui.run_held_work(1));
    assert_eq!(file(&ui), Some(&*path), "{}", status(&ui));
    let of_patch = std::fs::read(&path).unwrap();
    finish(&mut ui);
    assert!(status(&ui).starts_with("saved Voice to "), "{}", status(&ui));
    assert_ne!(std::fs::read(&path).unwrap(), of_patch);
}

/// Of a Quit that waits for the library and an open that waits for its check, the newer
/// one goes on.
#[test]
fn a_quit_and_a_checked_open_give_way_to_the_newer() {
    for open_is_newer in [true, false] {
        let dir = crate::whole_audio::tests::library("wait-quit-check");
        let linked = dir.join("Linked.ron");
        let (mut ui, held) = with_subpatch(&dir);
        save_as(&mut ui, Some(dir.join("Song.ron")));
        finish(&mut ui);
        to_library(&mut ui, dir.join("First.ron"));
        assert_eq!(held.len(), 1);
        if open_is_newer {
            close(&mut ui);
            open(&mut ui, &linked);
        } else {
            open(&mut ui, &linked);
            close(&mut ui);
            assert!(status(&ui).contains("\"Linked.ron\" was not opened"), "{}", status(&ui));
        }
        // The library's save ends first.
        assert!(ui.run_held_work(0));
        assert!(dir.join("First.ron").is_file());
        assert_eq!(ui.exited(), !open_is_newer);
        finish(&mut ui);
        assert_eq!(ui.exited(), !open_is_newer);
        assert_eq!(file(&ui) == Some(&*linked), open_is_newer, "{}", status(&ui));
    }
}

/// So does a save that waits for the credit question.
#[test]
fn the_credit_question_knows_the_file_that_was_written() {
    use crate::dialogs::{DialogAnswer, Waiting};
    let dir = TempDir::new("wait-library-credit");
    let path = dir.join("Voice.ron");
    let (mut ui, _held) = with_subpatch(&dir);
    to_library(&mut ui, path.clone());
    let waiting = Waiting::Credit {
        name: "Ana".to_string(),
        target: Target::chosen(path.clone()),
        next: None,
    };
    let question = crate::files::author_question("Ana", &["Bo".to_string()]).unwrap();
    assert!(ui.app_mut().ask_question(waiting, question));
    let _ = std::mem::take(&mut ui.app_mut().effects);
    assert!(ui.run_held_work(0));
    assert!(path.is_file());
    ui.send(Message::Dialog(DialogAnswer::Choice(None)));
    finish(&mut ui);
    assert_eq!(file(&ui), Some(&*path), "{}", status(&ui));
}

/// At most 16 saves to the library wait, and one more is refused. The same sub-patch
/// to the same file again is one save.
#[test]
fn at_most_sixteen_saves_to_the_library_wait() {
    let dir = TempDir::new("wait-library-most");
    let (mut ui, _held) = with_subpatch(&dir);
    let file = library_file(&ui);
    let to = |ui: &mut Ui, name: &str| {
        let target = Target::chosen(dir.join(name));
        ui.app_mut()
            .save_library_file(file.clone(), target, "Sampler".to_string())
    };
    for index in 0..MOST_WAIT {
        assert!(to(&mut ui, &format!("{index}.ron")));
    }
    assert!(to(&mut ui, "3.ron"), "one save");
    assert_eq!(ui.app().saves.library.len(), MOST_WAIT);
    assert!(!to(&mut ui, "one more.ron"));
    let expected = format!(
        "Could not save Sampler to \"{}\": 16 saves to the library wait already. Save again later.",
        dir.join("one more.ron").display()
    );
    assert_eq!(failed(&mut ui), expected);
    finish(&mut ui);
    assert!(dir.join("15.ron").is_file() && !dir.join("one more.ron").exists());
}

/// A new patch, one that is opened, and one that is restored take back a Quit that
/// waits for the library.
#[test]
fn another_patch_takes_back_a_waiting_quit() {
    for how in ["new", "open", "restore"] {
        let dir = TempDir::new("wait-quit-taken");
        std::fs::write(dir.join("Choir.ron"), "Patch(version: 1)").unwrap();
        let (mut ui, _held) = with_subpatch(&dir);
        save_as(&mut ui, Some(dir.join("Song.ron")));
        finish(&mut ui);
        to_library(&mut ui, dir.join("First.ron"));
        close(&mut ui);
        match how {
            "new" => ui.send(Message::File(FileAction::New)),
            "open" => open(&mut ui, &dir.join("Choir.ron")),
            _ => {
                // As the answer to the recovery question does.
                let patch = Patch::from_ron("Patch(version: 1)").unwrap();
                ui.app_mut()
                    .try_replace(crate::Source::Recovered(Box::new(patch)))
                    .unwrap();
                ui.send(Message::Tick);
            }
        }
        finish(&mut ui);
        assert!(dir.join("First.ron").is_file());
        assert!(!ui.exited() && ui.app().overlays.question.is_none());
        assert_eq!(
            status(&ui),
            format!("saved Sampler to {}", dir.join("First.ron").display())
        );
    }
}

/// The question whether to quit anyway names what is saved now, and goes when Quit is
/// taken back.
#[test]
fn the_question_names_what_is_saved() {
    for fails in [false, true] {
        let dir = TempDir::new("wait-question-name");
        let (mut ui, _held) = with_subpatch(&dir);
        save_as(&mut ui, Some(dir.join("Song.ron")));
        finish(&mut ui);
        let file = library_file(&ui);
        for name in ["First", "Second"] {
            let target = Target::chosen(dir.join(format!("{name}.ron")));
            ui.app_mut().save_library_file(file.clone(), target, name.to_string());
        }
        ui.send(Message::Tick);
        close(&mut ui);
        close(&mut ui);
        let text = |ui: &Ui| ui.app().overlays.question.as_ref().unwrap().model().text;
        assert_eq!(text(&ui), "\"First\" is still being saved to the library.");
        if fails {
            std::fs::write(dir.join("First.audio"), "in the way").unwrap();
        }
        assert!(ui.run_held_work(0));
        if fails {
            assert!(failed(&mut ui).ends_with("LoomDSP did not quit."));
            assert!(ui.app().overlays.question.is_none());
            finish(&mut ui);
            assert!(dir.join("Second.ron").is_file() && !ui.exited());
        } else {
            assert_eq!(text(&ui), "\"Second\" is still being saved to the library.");
            finish(&mut ui);
            assert!(ui.exited());
        }
    }
}

/// A file picked in the Open dialog does not stop a save that waits: the question
/// comes first.
#[test]
fn a_file_picked_during_a_save_asks() {
    use crate::dialogs::{DialogAnswer, Waiting};
    let dir = TempDir::new("wait-open-dialog");
    let choir = dir.join("Choir.ron");
    std::fs::write(&choir, "Patch(version: 1)").unwrap();
    let (mut ui, _, _held) = song(&dir);
    save_as(&mut ui, Some(dir.join("Song.ron")));
    // Its dialog was open before the save.
    ui.app_mut()
        .ask_file(Waiting::Open, crate::files::open_request(None, None));
    let _ = std::mem::take(&mut ui.app_mut().effects);
    ui.send(Message::Dialog(DialogAnswer::File(Some(choir.clone()))));
    assert!(ui.app().saves.patch_waits());
    answer(&mut ui, Answer::Save);
    assert_eq!(status(&ui), "Saving \"Song.ron\", then opening \"Choir.ron\"");
    finish(&mut ui);
    assert!(dir.join("Song.ron").is_file());
    assert_eq!(file(&ui), Some(&*choir));
}

/// A bug in the work fails the save, and the next save works.
#[test]
fn work_that_panics_fails_the_save() {
    let dir = TempDir::new("wait-panic");
    let path = dir.join("Song.ron");
    let (mut ui, _, _held) = song(&dir);
    ui.app_mut().saves.panics = true;
    save_as(&mut ui, Some(path.clone()));
    finish(&mut ui);
    assert_eq!(
        failed(&mut ui),
        "Could not save \"Song.ron\": could not save audio to Song.audio: LoomDSP could not make the file. \
         Your changes are not saved."
    );
    ui.app_mut().saves.panics = false;
    save_as(&mut ui, Some(path.clone()));
    finish(&mut ui);
    assert_eq!(status(&ui), format!("saved {}", path.display()));
    assert!(path.is_file());
}

/// A save whose files would be larger than those of one patch is refused, and
/// says what helps. With less audio it works.
#[test]
fn a_save_of_too_much_audio_says_what_helps() {
    let dir = TempDir::new("wait-too-much");
    let path = dir.join("Song.ron");
    let (mut ui, _, _held) = song(&dir);
    let usual = std::mem::replace(&mut ui.app_mut().session.audio.store.limits.files, 1);
    save_as(&mut ui, Some(path.clone()));
    finish(&mut ui);
    let most = loom_host_desktop::audio_file::size_text(loom_host_desktop::audio_file::FILES);
    assert_eq!(
        failed(&mut ui),
        format!(
            "Could not save \"Song.ron\": its audio files would be larger than {most}. \
             Your changes are not saved. Remove some audio, then save again."
        )
    );
    assert!(!path.exists() && !dir.join("Song.audio").exists());
    ui.app_mut().session.audio.store.limits.files = usual;
    save_as(&mut ui, Some(path.clone()));
    finish(&mut ui);
    assert_eq!(status(&ui), format!("saved {}", path.display()));
}
