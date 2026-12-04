//! A restore that waits for the look at its audio (autosave.md, The offer at start, and
//! module-data.md, Before a patch opens).

use super::audio::{add_audio, boot, crash_with_audio, frames, keep};
use super::*;
use crate::dialogs::fake::{HeldWork, hold_work};
use crate::question::{AfterDiscard, Answer as Pressed, Message as QuestionMessage};
use std::path::Path;

/// What is said of a copy that New, or another patch, took the place of.
const KEPT: &str = "The unsaved changes were not restored. They are kept for the next start.";

/// A crashed session with audio that was never saved. Its folder.
fn crash(tmp: &Path) -> PathBuf {
    let mut app = boot(tmp, None, Choice::NotNow);
    add_audio(&mut app, tmp);
    keep(&mut app)
}

/// An app whose player chose Restore, with the look at the copy's audio held back.
fn restoring(tmp: &Path) -> (App, HeldWork) {
    let held = hold_work();
    let app = boot(tmp, None, Choice::Restore);
    assert_eq!(held.len(), 1, "the look");
    assert!(app.checks.open_waits());
    assert_eq!(app.title(), "Untitled - LoomDSP");
    (app, held)
}

/// Whether a start now is offered a copy.
fn is_offered(tmp: &Path) -> bool {
    let mut prompt = Answer::new(Choice::NotNow);
    let args = Args {
        recovery_dir: Some(tmp.join("recovery")),
        test_modules: true,
        ..tests::app_args()
    };
    let mut app = App::boot(args, &mut prompt);
    app.run_files.finish();
    !prompt.asked.is_empty()
}

/// The window goes on while the audio of a copy is looked at, and then the copy opens.
#[test]
fn a_restore_does_not_hold_the_window() {
    let tmp = TempDir::new("restoring-window");
    crash(&tmp);
    let (mut app, held) = restoring(&tmp);
    assert_eq!(app.alerts.status(), r#"Checking "Untitled". Press Escape to cancel."#);
    assert!(app.run_held_work(0));
    while app.run_held_work(0) {}
    assert_eq!(frames(&app), Some(4800));
    assert!(
        app.alerts.status().contains("Restored unsaved changes"),
        "{}",
        app.alerts.status()
    );
    drop(held);
    app.run_files.finish();
}

/// A copy with no audio opens at once, as a patch with none does.
#[test]
fn a_copy_with_no_audio_opens_at_once() {
    let setup = Setup::new("restoring-no-audio");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    edit_and_keep(&mut app);
    drop(app);
    let held = hold_work();
    let mut app = setup.boot(None, &mut Answer::new(Choice::Restore));
    assert!(!app.checks.open_waits());
    assert_eq!(app.title(), "* drone.ron - LoomDSP");
    drop(held);
    app.run_files.finish();
}

/// The song is looked at again when the copy opens: one that changed while the copy
/// waited is not its current file.
#[test]
fn a_song_that_changes_meanwhile_is_not_the_current_file() {
    let tmp = TempDir::new("restoring-song");
    crash_with_audio(&tmp);
    let (mut app, held) = restoring(&tmp);
    fs::write(tmp.join("Song.ron"), "Patch(version: 1) // by another program").unwrap();
    while app.run_held_work(0) {}
    drop(held);
    assert_eq!(app.session.document.file(), None);
    assert!(
        app.alerts.status().contains("Restored unsaved changes"),
        "{}",
        app.alerts.status()
    );
    app.run_files.finish();
}

/// The files of the song are known as they were at the Restore. One that another program
/// changes while the copy waits is not this app's to delete.
#[test]
fn a_file_changed_while_the_copy_waits_stays() {
    let tmp = TempDir::new("restoring-file");
    crash_with_audio(&tmp);
    let old = tmp.join("Song.audio/a-6-audio.1.flac");
    let (mut app, held) = restoring(&tmp);
    fs::write(&old, "of another program").unwrap();
    while app.run_held_work(0) {}
    drop(held);
    assert!(app.save_now(), "{}", app.alerts.status());
    assert_eq!(fs::read_to_string(&old).unwrap(), "of another program");
    app.run_files.finish();
}

/// A second start is not offered the copy that the first one looks at.
#[test]
fn a_copy_that_waits_stays_locked() {
    let tmp = TempDir::new("restoring-locked");
    crash(&tmp);
    let (mut app, held) = restoring(&tmp);
    assert!(!is_offered(&tmp));
    drop(held);
    app.run_files.finish();
}

/// A look without an end is a failed restore, which keeps the copy.
#[test]
fn a_look_without_an_end_keeps_the_copy() {
    let tmp = TempDir::new("restoring-long");
    let crashed = crash(&tmp);
    let (mut app, held) = restoring(&tmp);
    let limit = app.check_deadline().expect("the 30 seconds").message;
    let _ = app.send(limit);
    assert_eq!(
        restore_error(&app),
        format!(
            "Could not restore the unsaved changes: checking its audio took too long. The copy is kept at {}.",
            crashed.join("patch.ron").display()
        )
    );
    assert!(app.recovery_offer.is_none(), "it is not asked again at once");
    drop(held);
    app.run_files.finish();
    assert!(is_offered(&tmp));
}

/// New, and another patch that opens, take the place of a copy that waits, and say so.
/// The copy is offered at the next start.
#[test]
fn what_is_newer_keeps_the_copy() {
    let song = TempDir::new("restoring-newer-song");
    let path = song.join("Plain.ron");
    fs::write(&path, "Patch(version: 1)").unwrap();
    for path in [None, Some(path)] {
        let tmp = TempDir::new("restoring-newer");
        crash(&tmp);
        let (mut app, held) = restoring(&tmp);
        match &path {
            None => app.after_discard(AfterDiscard::New),
            Some(path) => assert!(app.open_path(path)),
        }
        let _ = app.send(Message::Tick);
        assert!(app.alerts.status().ends_with(KEPT), "{}", app.alerts.status());
        assert!(!app.checks.open_waits());
        drop(held);
        app.run_files.finish();
        drop(app);
        assert!(is_offered(&tmp));
    }
}

/// Escape while the copy waits is Cancel: the recovery question comes again, and the copy
/// stays.
#[test]
fn escape_while_the_copy_waits_asks_again() {
    let tmp = TempDir::new("restoring-escape");
    crash(&tmp);
    let (mut app, held) = restoring(&tmp);
    let escape = crate::ui_test::key_pressed(loom_ui_core::Key::Escape, false);
    let loom_ui_core::Event::Key(escape) = escape else {
        unreachable!("a key")
    };
    let _ = app.send(Message::Key(escape));
    assert_eq!(app.alerts.status(), "The unsaved changes were not restored yet.");
    assert!(app.recovery_offer.is_some());
    assert!(!app.checks.open_waits());
    assert!(!is_offered(&tmp), "the copy is still locked");
    drop(held);
    app.run_files.finish();
    drop(app);
    assert!(is_offered(&tmp));
}

/// Quit while the copy waits: the next start offers it again.
#[test]
fn quit_while_the_copy_waits_keeps_it() {
    let tmp = TempDir::new("restoring-quit");
    crash(&tmp);
    let (mut app, held) = restoring(&tmp);
    let _ = app.send(Message::File(FileAction::Close));
    assert!(app.quit);
    drop(held);
    app.run_files.finish();
    drop(app);
    assert!(is_offered(&tmp));
}

/// The player who edits the empty patch while the copy waits is asked about that. Cancel
/// goes back to the recovery question.
#[test]
fn an_edit_while_the_copy_waits_is_asked_about() {
    let tmp = TempDir::new("restoring-edit");
    crash(&tmp);
    let (mut app, held) = restoring(&tmp);
    app.edit(|app| {
        app.session.controller.add_module("loom.filter.svf").unwrap();
        app.commit();
    });
    assert!(app.run_held_work(0));
    assert!(app.overlays.question.is_some());
    let _ = app.send(Message::Question(QuestionMessage::Answer(Pressed::Cancel)));
    assert_eq!(app.alerts.status(), "The unsaved changes were not restored yet.");
    assert!(app.recovery_offer.is_some());
    let _ = app.send(Message::AskRecovery);
    drop(held);
    app.run_files.finish();
    drop(app);
    assert!(is_offered(&tmp));
}

/// A copy with large audio asks after Restore, and nothing of it is read before the
/// answer. Cancel goes back to the recovery question, and the copy stays. A yes restores.
#[test]
fn a_copy_with_large_audio_asks() {
    let tmp = TempDir::new("restoring-large");
    let audio = crash(&tmp).join("patch.audio/a-6-audio.1.flac");
    let audio = fs::OpenOptions::new().write(true).open(audio).unwrap();
    let length = audio.metadata().unwrap().len();
    audio.set_len(70_000_000).unwrap();
    let (mut app, held) = restoring(&tmp);
    let asked = |app: &App| {
        let question = app.overlays.question.as_ref().expect("it asks");
        assert_eq!(question.model().title, "Restore \"Untitled\" with large audio?");
    };
    while app.run_held_work(0) {}
    asked(&app);
    assert_eq!(frames(&app), None);
    let _ = app.send(Message::Question(QuestionMessage::Answer(Pressed::Cancel)));
    assert_eq!(app.alerts.status(), "The unsaved changes were not restored yet.");
    assert!(app.recovery_offer.is_some(), "the recovery question comes again");
    assert!(!is_offered(&tmp), "and the copy is still locked");

    // As it was, so it loads. Now it is large for this app.
    audio.set_len(length).unwrap();
    app.session.audio.store.limits.ask_files = 0;
    let offer = app.recovery_offer.take().unwrap();
    app.recovery_answered(offer, Choice::Restore);
    let _ = app.send(Message::Tick);
    while app.run_held_work(0) {}
    asked(&app);
    let _ = app.send(Message::Question(QuestionMessage::Answer(Pressed::OpenAnyway)));
    while app.run_held_work(0) {}
    assert_eq!(frames(&app), Some(4800), "{}", app.alerts.status());
    assert!(app.alerts.status().contains("Restored"), "{}", app.alerts.status());
    drop(held);
    app.run_files.finish();
}
