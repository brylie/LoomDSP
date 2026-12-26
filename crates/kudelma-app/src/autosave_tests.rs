//! The app's side of autosave and crash recovery (`docs/design/autosave.md`):
//! real `App`s in a temporary recovery folder, with a fake clock and fake
//! dialogs. A dropped app stands in for a crash: it leaves its folder and
//! frees its lock.

mod audio;
mod restoring;

use super::*;
use crate::recovery::tests::sessions;
use crate::recovery::{Choice, Orphan, Prompt};
use kudelma_core::param_index;
use kudelma_modules::filter;
use kudelma_test::TempDir;
use std::fs;
use std::time::Duration;

/// Answers the start-up offer and records what was shown.
struct Answer {
    choice: Choice,
    asked: Vec<(String, String)>,
}

impl Answer {
    fn new(choice: Choice) -> Self {
        Self {
            choice,
            asked: Vec::new(),
        }
    }
}

/// The deadline of what waits for a look or a check, with the app's clock at it, so
/// that it is due.
fn at_the_deadline(app: &mut App) -> crate::Message {
    let deadline = app.check_deadline().expect("the 30 seconds");
    app.clock = crate::clock::Clock::stepped(deadline.at);
    deadline.message
}

/// The error a failed restore shows in the window, which it also keeps in
/// the status line.
fn restore_error(app: &App) -> String {
    let snapshot = app.ui_snapshot();
    assert!(
        snapshot.errors.iter().any(|e| e.cause == alerts::Cause::File),
        "kept as a file error: {:?}",
        snapshot.errors
    );
    let shown = snapshot.question.expect("the error shows in the window");
    assert!(
        app.alerts.status().starts_with("Could not restore"),
        "{}",
        app.alerts.status()
    );
    shown.text
}

impl Prompt for Answer {
    fn ask(&mut self, orphan: &Orphan) -> Choice {
        self.asked.push(orphan.question());
        self.choice
    }
}

/// A recovery folder and a copy of an example patch to work on.
struct Setup {
    tmp: TempDir,
}

impl Setup {
    fn new(label: &str) -> Self {
        let tmp = TempDir::new(label);
        let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron");
        fs::copy(example, tmp.0.join("drone.ron")).unwrap();
        Self { tmp }
    }

    fn root(&self) -> PathBuf {
        self.tmp.0.join("recovery")
    }

    fn file(&self) -> PathBuf {
        self.tmp.0.join("drone.ron")
    }

    fn args(&self, patch: Option<PathBuf>) -> Args {
        Args {
            patch,
            recovery_dir: Some(self.root()),
            ..tests::app_args()
        }
    }

    fn boot(&self, patch: Option<PathBuf>, prompt: &mut Answer) -> App {
        App::boot(self.args(patch), prompt)
    }
}

fn folder(app: &App) -> PathBuf {
    app.run_files.recovery().expect("autosave is on").dir().to_path_buf()
}

/// Calls the autosave tick at `now` until `done` holds, so the writer's
/// reports are read. Fails after 5 s.
fn settle(app: &mut App, now: Instant, mut done: impl FnMut(&App) -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    while !done(app) {
        assert!(Instant::now() < until, "timed out");
        app.autosave(now);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Turns the filter's cutoff, as a slider would.
fn turn_knob(app: &mut App, position: f32) {
    let _ = app.send(Message::Inspector(crate::inspector::Message::Param {
        module: 4,
        index: 0,
        position,
    }));
    let _ = app.send(Message::SliderReleased);
}

/// Turns a knob to `position` and waits for the copy. Returns the session
/// folder.
fn edit_and_keep_at(app: &mut App, position: f32) -> PathBuf {
    let dir = folder(app);
    let t0 = Instant::now();
    app.autosave(t0);
    turn_knob(app, position);
    app.autosave(t0 + recovery::TICK);
    settle(app, t0 + recovery::TICK + recovery::QUIET, |_| {
        dir.join("info.ron").is_file()
    });
    dir
}

fn edit_and_keep(app: &mut App) -> PathBuf {
    edit_and_keep_at(app, 0.8)
}

/// A knob turn is copied 2 s after it is first seen, not before, and the
/// copy holds the new value.
#[test]
fn a_knob_turn_is_copied_after_two_seconds() {
    let setup = Setup::new("knob");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let dir = folder(&app);
    let t0 = Instant::now();
    app.autosave(t0);
    turn_knob(&mut app, 0.8);
    let seen = t0 + recovery::TICK;
    app.autosave(seen);
    app.autosave(seen + Duration::from_millis(1500));
    std::thread::sleep(Duration::from_millis(50));
    app.autosave(seen + Duration::from_millis(1500));
    assert!(!dir.join("patch.ron").exists(), "not before 2 s");
    settle(&mut app, seen + recovery::QUIET, |_| dir.join("info.ron").is_file());
    let copy = crate::patch_file::load(dir.join("patch.ron")).unwrap();
    assert_eq!(copy, app.current_patch(), "the copy holds the new value");
    let info: recovery::Info = ron::from_str(&fs::read_to_string(dir.join("info.ron")).unwrap()).unwrap();
    assert_eq!(info.file.as_deref(), Some(setup.file().as_path()));
}

/// Selection, notes, and the transport are not in the patch: no copy.
#[test]
fn selection_and_notes_make_no_copy() {
    let setup = Setup::new("noise");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let dir = folder(&app);
    let t0 = Instant::now();
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(4)));
    let _ = app.send(Message::HoldNote);
    let _ = app.send(Message::HoldNote);
    for i in 0..40 {
        app.autosave(t0 + recovery::TICK * i);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!dir.join("patch.ron").exists());
}

/// Saving deletes the copy; so does undoing back to the saved patch.
#[test]
fn saving_or_undoing_deletes_the_copy() {
    let setup = Setup::new("save");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let dir = edit_and_keep(&mut app);
    let _ = app.send(Message::File(crate::FileAction::Save));
    settle(&mut app, Instant::now(), |_| !dir.join("patch.ron").exists());
    assert!(!dir.join("info.ron").exists());

    let dir = edit_and_keep_at(&mut app, 0.3);
    let _ = app.send(Message::Undo);
    assert!(!app.unsaved());
    settle(&mut app, Instant::now() + Duration::from_secs(60), |_| {
        !dir.join("patch.ron").exists()
    });
}

/// A clean exit deletes the session folder.
#[test]
fn a_clean_exit_deletes_the_folder() {
    let setup = Setup::new("exit");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let dir = folder(&app);
    let _ = app.send(Message::File(crate::FileAction::Close));
    assert!(!app.run_files.autosave_on());
    assert!(!dir.exists());
    assert!(sessions(&setup.root()).is_empty());
}

/// After a crash, the next start offers the copy with its file name and
/// time. Discard deletes it.
#[test]
fn the_offer_names_the_file_and_discard_deletes() {
    let setup = Setup::new("offer");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let crashed = edit_and_keep(&mut app);
    drop(app);

    let mut answer = Answer::new(Choice::Discard);
    let app = setup.boot(None, &mut answer);
    let [(title, text)] = answer.asked.as_slice() else {
        panic!("asked once: {:?}", answer.asked)
    };
    assert_eq!(title, "Restore unsaved changes to \"drone.ron\"?");
    assert!(text.contains("A copy of your unsaved changes from "), "{text}");
    assert!(!crashed.exists(), "discarded");
    assert_eq!(app.title(), "Untitled - Kudelma", "the app starts as usual");
}

/// Not Now keeps the copy, and the same question comes at the next start.
#[test]
fn not_now_asks_again_next_time() {
    let setup = Setup::new("notnow");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let crashed = edit_and_keep(&mut app);
    drop(app);
    let before = fs::read_to_string(crashed.join("patch.ron")).unwrap();

    let mut answer = Answer::new(Choice::NotNow);
    drop(setup.boot(None, &mut answer));
    assert_eq!(answer.asked.len(), 1);
    assert_eq!(
        fs::read_to_string(crashed.join("patch.ron")).unwrap(),
        before,
        "unchanged"
    );

    let mut again = Answer::new(Choice::NotNow);
    drop(setup.boot(None, &mut again));
    assert_eq!(again.asked, answer.asked, "asked again");
}

/// No dialog program: the copy is kept and the status bar says where.
#[test]
fn no_dialog_keeps_the_copy() {
    let setup = Setup::new("nodialog");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let crashed = edit_and_keep(&mut app);
    drop(app);
    files::fake::no_dialogs();
    let app = setup.boot(None, &mut Answer::new(Choice::NotNow));
    assert!(crashed.join("patch.ron").exists());
    assert!(
        app.alerts
            .status()
            .starts_with("Unsaved changes from a crash were kept. Install zenity or kdialog"),
        "{}",
        app.alerts.status()
    );
}

/// Restore with the file unchanged: the file stays current, the patch is
/// marked unsaved, and the old folder goes once the new copy is on disk.
#[test]
fn restore_keeps_an_unchanged_file() {
    let setup = Setup::new("restore");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let crashed = edit_and_keep(&mut app);
    let edited = app.current_patch();
    drop(app);

    let mut app = setup.boot(None, &mut Answer::new(Choice::Restore));
    assert_eq!(app.session.document.file(), Some(setup.file().as_path()));
    assert_eq!(app.title(), "* drone.ron - Kudelma");
    assert_eq!(app.current_patch(), edited, "the edit is back");
    assert!(
        app.alerts.status().starts_with("Restored unsaved changes from "),
        "{}",
        app.alerts.status()
    );
    let dir = folder(&app);
    settle(&mut app, Instant::now(), |_| !crashed.exists());
    assert!(dir.join("patch.ron").is_file(), "the new copy was written first");
}

/// Restore after the file changed: no current file, a "(recovered)"
/// title, and the file is not touched.
#[test]
fn restore_after_the_file_changed_leaves_it_alone() {
    let setup = Setup::new("changed");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    edit_and_keep(&mut app);
    drop(app);
    let file = setup.file();
    fs::write(&file, fs::read_to_string(&file).unwrap() + "// edited elsewhere\n").unwrap();
    let saved = fs::read(&file).unwrap();

    let mut answer = Answer::new(Choice::Restore);
    let app = setup.boot(None, &mut answer);
    assert!(
        answer.asked[0]
            .1
            .contains("\"drone.ron\" has changed since this copy was taken.")
    );
    assert!(app.session.document.file().is_none());
    assert_eq!(app.title(), "* drone (recovered) - Kudelma");
    assert_eq!(fs::read(&file).unwrap(), saved);
}

/// A patch never saved comes back as Untitled, marked unsaved.
#[test]
fn restore_of_a_never_saved_patch_is_untitled() {
    let setup = Setup::new("untitled");
    let mut app = setup.boot(None, &mut Answer::new(Choice::NotNow));
    let dir = folder(&app);
    let filter = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    let t0 = Instant::now();
    app.autosave(t0);
    settle(&mut app, t0 + recovery::QUIET, |_| dir.join("info.ron").is_file());
    drop(app);

    let app = setup.boot(None, &mut Answer::new(Choice::Restore));
    assert!(app.session.document.file().is_none());
    assert_eq!(app.title(), "* Untitled - Kudelma");
    assert!(app.session.controller.graph().node(filter).is_some());
}

/// A copy that does not load: the error shows, the app starts empty, and
/// the folder is kept as it was.
#[test]
fn a_broken_copy_is_kept() {
    let setup = Setup::new("broken");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let crashed = edit_and_keep(&mut app);
    drop(app);
    fs::write(crashed.join("patch.ron"), "not a patch").unwrap();

    let mut answer = Answer::new(Choice::Restore);
    let app = setup.boot(Some(setup.file()), &mut answer);
    // The window is open by the time it answers, so the error shows in it.
    let error = restore_error(&app);
    assert!(error.starts_with("Could not restore the unsaved changes: "), "{error}");
    assert!(error.contains("The copy is kept at "), "{error}");
    assert_eq!(
        app.session.controller.graph().nodes().count(),
        1,
        "starts empty, but for its Transport"
    );
    assert_eq!(fs::read_to_string(crashed.join("patch.ron")).unwrap(), "not a patch");
}

/// A copy that reads but does not load into the engine (here, an unknown
/// parameter on a known module) is a failed restore: the error shows and the copy stays,
/// also after autosave has run.
#[test]
fn a_copy_that_does_not_load_is_kept() {
    let setup = Setup::new("noload");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let crashed = edit_and_keep(&mut app);
    drop(app);
    let unknown = r#"Patch(version: 1, metadata: Metadata(name: "x"), modules: [PatchModule(id: 1, kind: "core.osc.oscillator@1", params: {"missing": 1.0})])"#;
    fs::write(crashed.join("patch.ron"), unknown).unwrap();
    assert!(Patch::from_ron(unknown).is_ok(), "the copy reads");

    let mut answer = Answer::new(Choice::Restore);
    let mut app = setup.boot(None, &mut answer);
    assert!(restore_error(&app).starts_with("Could not restore the unsaved changes: "));
    assert_eq!(
        app.title(),
        "Untitled - Kudelma",
        "starts empty, not marked as restored"
    );
    let t0 = Instant::now();
    for i in 0..10 {
        app.autosave(t0 + recovery::QUIET * i);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(fs::read_to_string(crashed.join("patch.ron")).unwrap(), unknown, "kept");
}

/// Restore retains its unknown-module warning and details such as adjusted control ranges.
#[test]
fn restore_reports_unknown_modules() {
    let setup = Setup::new("unknown-module");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let crashed = edit_and_keep(&mut app);
    drop(app);
    fs::write(
        crashed.join("patch.ron"),
        r#"Patch(version: 1, metadata: Metadata(name: "x"), modules: [
            PatchModule(id: 1, kind: "future.effect@1"),
            PatchModule(id: 2, kind: "core.level.depth-offset@1", params: {"depth": 5.0}, ranges: {"depth": (-0.1, 0.1)}),
        ])"#,
    )
    .unwrap();
    let mut answer = Answer::new(Choice::Restore);
    let mut app = setup.boot(None, &mut answer);
    assert!(app.overlays.question.is_none(), "no error shows");
    assert!(
        app.alerts.status().contains("future.effect@1"),
        "{}",
        app.alerts.status()
    );
    assert!(
        app.alerts.status().contains("does not hold its value"),
        "{}",
        app.alerts.status()
    );
    assert!(app.alerts.status().contains("no Transport"), "{}", app.alerts.status());
    let message = app.alerts.status().to_string();
    let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::Move {
        ids: vec![1],
        delta: kudelma_ui_core::Vector::new(12.0, 0.0),
    }));
    assert_eq!(app.alerts.status(), message);
}

/// Save As after restoring a copy whose file changed starts next to that
/// file, under a name that does not replace it.
#[test]
fn save_as_after_a_changed_restore_starts_in_the_folder() {
    let setup = Setup::new("hint");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    edit_and_keep(&mut app);
    drop(app);
    fs::remove_file(setup.file()).unwrap();
    let app = setup.boot(None, &mut Answer::new(Choice::Restore));
    assert!(app.session.document.file().is_none());
    assert_eq!(
        app.session.document.save_hint(),
        Some(setup.tmp.0.join("drone (recovered).ron").as_path())
    );
}

/// Restore wins over a patch given on the command line, and says so.
#[test]
fn restore_replaces_the_command_line_patch() {
    let setup = Setup::new("cmdline");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    edit_and_keep(&mut app);
    let edited = app.current_patch();
    drop(app);
    let app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::Restore));
    assert_eq!(app.current_patch(), edited);
    assert!(
        app.alerts.status().ends_with("\"drone.ron\" was not opened."),
        "{}",
        app.alerts.status()
    );
}

/// Runs nobody watches neither ask nor touch the folder.
#[test]
fn unattended_runs_leave_recovery_alone() {
    let setup = Setup::new("unattended");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let crashed = edit_and_keep(&mut app);
    drop(app);
    let before = fs::read_to_string(crashed.join("patch.ron")).unwrap();
    let runs = [
        Args {
            no_recovery: true,
            recovery_dir: None,
            ..setup.args(None)
        },
        Args {
            control: control::Options {
                control_script: Some(setup.tmp.0.join("script.jsonl")),
                ..Default::default()
            },
            ..setup.args(None)
        },
        Args {
            bench: bench::Options {
                measure_idle: true,
                ..Default::default()
            },
            ..setup.args(None)
        },
    ];
    for args in runs {
        let mut answer = Answer::new(Choice::Discard);
        let app = App::boot(args, &mut answer);
        assert!(answer.asked.is_empty());
        assert!(!app.run_files.autosave_on());
    }
    assert_eq!(fs::read_to_string(crashed.join("patch.ron")).unwrap(), before);
    assert_eq!(sessions(&setup.root()), [crashed]);
}

/// Autosave writes a complete copy of a large generated patch.
#[test]
fn autosave_copies_a_large_patch() {
    let root = TempDir::new("large-autosave");
    let mut app = App::boot(
        Args {
            generate: Some(300),
            recovery_dir: Some(root.0.clone()),
            ..tests::app_args()
        },
        &mut Answer::new(Choice::NotNow),
    );
    let dir = folder(&app);
    let (filter, _) = app
        .session
        .controller
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == filter::SVF.id)
        .expect("the generated patch has a filter");
    let index = param_index!(filter::SVF, "cutoff");
    let _ = app.send(Message::Inspector(crate::inspector::Message::ParamValue {
        module: filter.0,
        index,
        value: 2_500.0,
    }));
    let _ = app.send(Message::SliderReleased);
    let now = Instant::now();
    app.autosave(now);
    settle(&mut app, now + recovery::QUIET, |_| dir.join("info.ron").is_file());
    let copy = crate::patch_file::load(dir.join("patch.ron")).unwrap();
    assert_eq!(copy.modules.len(), 299);
    assert_eq!(copy, app.current_patch());
}

/// A failed autosave stays on screen as a warning beside later messages, also
/// across a new patch, until autosave works again. It opens no question.
#[test]
fn a_failed_autosave_stays_as_a_warning_until_it_works() {
    let setup = Setup::new("failed");
    let mut prompt = Answer::new(Choice::NotNow);
    let mut app = setup.boot(Some(setup.file()), &mut prompt);
    app.autosave_report(recovery::Report::Failed("Autosave failed: disk full.".to_string()));
    assert_eq!(app.alerts.severity(), alerts::Severity::Warning);
    assert!(app.overlays.question.is_none(), "it must not interrupt playing");

    app.alerts.say("Something newer");
    let snapshot = app.ui_snapshot();
    assert_eq!(snapshot.status, "Something newer");
    assert_eq!(snapshot.errors.len(), 1);
    assert_eq!(snapshot.errors[0].cause, alerts::Cause::Autosave);
    assert_eq!(snapshot.errors[0].severity, alerts::Severity::Warning);

    let _ = app.send(Message::File(FileAction::New));
    assert_eq!(app.alerts.kept().len(), 1, "a new patch does not fix the disk");

    app.autosave_report(recovery::Report::Works);
    assert!(app.alerts.kept().is_empty());
    assert_eq!(app.alerts.status(), recovery::AUTOSAVE_WORKS);
    assert_eq!(app.alerts.severity(), alerts::Severity::Normal);
}

/// The × removes the warning, and it comes back only with a new failure.
#[test]
fn a_failed_autosave_can_be_dismissed() {
    let setup = Setup::new("dismiss");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    app.autosave_report(recovery::Report::Failed("Autosave failed: disk full.".to_string()));
    let _ = app.send(Message::DismissError(alerts::Cause::Autosave));
    assert!(app.alerts.kept().is_empty());
    assert_eq!(app.alerts.status(), "");
}

/// A note about an old copy is a plain warning, and does not end a failure.
#[test]
fn an_autosave_note_is_not_kept() {
    let setup = Setup::new("note");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    app.autosave_report(recovery::Report::Note("Could not delete the old copy".to_string()));
    assert!(app.alerts.kept().is_empty());
    assert_eq!(app.alerts.severity(), alerts::Severity::Warning);

    app.autosave_report(recovery::Report::Failed("Autosave failed: disk full.".to_string()));
    app.autosave_report(recovery::Report::Note("Could not delete the old copy".to_string()));
    assert_eq!(app.alerts.kept().len(), 1);
}

/// With no recovery folder, the app starts and keeps the warning on screen.
#[test]
fn autosave_that_is_off_stays_as_a_warning() {
    let setup = Setup::new("off");
    // A file where the folder should be, so the folder cannot be created.
    fs::write(setup.root(), "").unwrap();
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    assert!(!app.run_files.autosave_on());
    let kept = app.alerts.kept_field().expect("the warning shows");
    assert_eq!(
        (kept.cause, kept.severity),
        (alerts::Cause::Autosave, alerts::Severity::Warning)
    );
    assert!(kept.text.starts_with("Autosave is off: "), "{}", kept.text);

    app.alerts.say("Something newer");
    assert_eq!(app.alerts.kept().len(), 1);
}

/// The recovery question comes once the window is open, not before: the
/// app starts with an empty patch and a deadline due at once, the question
/// is an effect of that deadline's turn, and the patch the command line
/// asked for opens only on the answer (autosave.md, Crash recovery).
#[test]
fn the_recovery_question_waits_for_the_window() {
    use kudelma_ui::{Context, Effect, Waker, WindowState};
    let setup = Setup::new("after-window");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let crashed = edit_and_keep(&mut app);
    drop(app);

    let mut app = App::new(setup.args(Some(setup.file())));
    assert!(
        app.session.document.file().is_none(),
        "nothing opens while the copy waits"
    );
    let deadline = app.next_deadline().expect("the question is due");
    assert!(deadline.at <= Instant::now());
    assert!(matches!(deadline.message, Message::AskRecovery));

    let (sender, _queue) = std::sync::mpsc::channel();
    let waker = Waker::new(sender, std::sync::Arc::new(|| {}));
    let window = WindowState::new(kudelma_ui_core::Size::new(800.0, 600.0));
    let cx = Context::new(Instant::now(), &waker, None, window);
    let effects: Vec<_> = app.update(Message::AskRecovery, &cx).into_iter().collect();
    let [Effect::Ask { question, .. }] = effects.as_slice() else {
        panic!("one question: {effects:?}")
    };
    assert_eq!(question.buttons, ["Restore", "Discard", "Not Now"]);
    assert!(app.next_deadline().is_none(), "asked once");

    let _ = app.update(Message::Dialog(crate::dialogs::DialogAnswer::Choice(Some(2))), &cx);
    assert_eq!(
        app.session.document.file(),
        Some(setup.file().as_path()),
        "Not Now opens the patch"
    );
    assert!(crashed.join("patch.ron").exists(), "the copy is kept");
}

/// A draft being typed is not a change autosave sees: alone, it starts no
/// copy (autosave.md; files.md, Text still being typed).
#[test]
fn a_draft_alone_makes_no_copy() {
    let setup = Setup::new("draft-alone");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let dir = folder(&app);
    app.type_value_draft(4, 0, "1234".into());
    assert!(app.unsaved(), "the draft marks the title");
    let t0 = Instant::now();
    for i in 0..40 {
        app.autosave(t0 + recovery::TICK * i);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!dir.join("patch.ron").exists(), "no copy for a draft");
    assert!(app.session.value_draft.is_some(), "autosave committed nothing");
}

/// A copy written for another change while a draft is open holds the
/// committed patch only: the draft is not in it, and is still open.
#[test]
fn a_copy_leaves_an_open_draft_out() {
    let setup = Setup::new("draft-copy");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    // The cutoff's value field is the inspector's for the selected module.
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(4)));
    app.type_value_draft(4, 1, "0.5".into());
    let dir = edit_and_keep_at(&mut app, 0.8);
    let copy = crate::patch_file::load(dir.join("patch.ron")).unwrap();
    assert_eq!(copy, app.current_patch(), "the copy holds the committed patch");
    let resonance = copy
        .modules
        .iter()
        .find(|m| m.id == 4)
        .and_then(|m| m.params.get("resonance").and_then(kudelma_core::SavedValue::number));
    assert_eq!(resonance, Some(0.195737), "not the 0.5 being typed");
    assert!(app.session.value_draft.is_some(), "the draft is still open");
}

/// While no output device plays, the app polls for one four times a second
/// (`AudioPoll`), and a pickup mark checks itself (`MidiGhosts`). Neither
/// changes the patch, so once the copy matches the patch autosave settles
/// and its timer stops, as in any idle app (#1097, #90).
#[test]
fn polling_for_a_lost_device_lets_autosave_go_idle() {
    use crate::devices::fake::{Fake, Shared};
    use crate::timers::Timer;
    use std::rc::Rc;
    let setup = Setup::new("audio-lost");
    let args = Args {
        no_audio: false,
        devices: devices::Options {
            preferences: Some(setup.tmp.0.join(crate::preferences::FILE_NAME)),
            ..devices::Options::default()
        },
        ..setup.args(None)
    };
    // A host with no output device: the stream cannot play.
    let mut app = App::boot_with(args, Rc::new(Shared(Rc::new(Fake::new(&[], &[])))));
    app.no_watcher_threads = true;
    let _ = app.send(Message::StartWatching);
    assert!(!app.session.engine.stream.is_playing(), "no device plays");
    assert!(app.timers.due(Timer::AudioPoll).is_some(), "the app polls for a device");
    let now = Instant::now();
    settle(&mut app, now, |app| !app.run_files.autosave_due(&app.session.document));
    for _ in 0..4 {
        let _ = app.send(Message::AudioPoll);
        let _ = app.send(Message::MidiGhosts);
    }
    assert!(!app.session.engine.stream.is_playing(), "still no device");
    assert!(
        !app.run_files.autosave_due(&app.session.document),
        "polling changed no patch, so no copy is due"
    );
    assert_eq!(app.timers.due(Timer::Autosave), None, "the autosave timer is off");
}

/// Focus leaving a value field commits its draft into the patch, so the
/// move of focus is a message that can change the patch: autosave looks
/// again and copies the committed value (#900, #1097).
#[test]
fn focus_leaving_a_field_lets_autosave_copy_its_draft() {
    let setup = Setup::new("draft-focus");
    let mut app = setup.boot(Some(setup.file()), &mut Answer::new(Choice::NotNow));
    let dir = folder(&app);
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(4)));
    app.type_value_draft(4, 1, "0.5".into());
    let t0 = Instant::now();
    settle(&mut app, t0, |app| !app.run_files.autosave_due(&app.session.document));
    assert!(!dir.join("patch.ron").exists(), "no copy for a draft");
    let _ = app.send(Message::FocusMoved(None));
    assert!(
        app.session.value_draft.is_none(),
        "leaving the field committed the draft"
    );
    assert!(
        app.run_files.autosave_due(&app.session.document),
        "the committed draft is a change autosave looks at"
    );
    let seen = t0 + recovery::TICK;
    app.autosave(seen);
    settle(&mut app, seen + recovery::QUIET, |_| dir.join("info.ron").is_file());
    let copy = crate::patch_file::load(dir.join("patch.ron")).unwrap();
    let resonance = copy
        .modules
        .iter()
        .find(|m| m.id == 4)
        .and_then(|m| m.params.get("resonance").and_then(kudelma_core::SavedValue::number));
    assert_eq!(resonance, Some(0.5), "the copy holds the committed draft");
}
