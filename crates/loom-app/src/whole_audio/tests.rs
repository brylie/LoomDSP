use super::*;
use crate::Message as AppMessage;
use crate::audio_data::tests::{
    SAMPLER, app_with_library, buffer, kick, load, sampler, sampler_host, spoken, write_wav,
};
use crate::dialogs::fake::{held_work, hold_work};
use crate::files::fake;
use crate::question::{AfterDiscard, Answer, Message as QuestionMessage};
use crate::terminal;
use crate::ui_test::Ui;
use loom_canvas::CanvasEvent;
use loom_test::TempDir;
use loom_ui_core::Point;

/// Frames of the item's audio.
const FRAMES: usize = 57_600;

/// A library with an item `Sampler` that has audio, a patch `Linked.ron` that
/// links it, and the same patch as an item, `Outer`.
pub(crate) fn library(name: &str) -> TempDir {
    let dir = TempDir::new(name);
    std::fs::write(dir.join("Sampler.ron"), SAMPLER).unwrap();
    let audio = kick(&dir);
    save_item(&dir, &audio);
    for file in ["Linked.ron", "Outer.ron"] {
        std::fs::write(dir.join(file), sampler_host(true, 1)).unwrap();
    }
    dir
}

/// Saves the item `Sampler` again, with the audio at `audio`.
fn save_item(dir: &TempDir, audio: &Path) {
    let mut app = app_with_library(&sampler_host(false, 1), &dir.0);
    let module = sampler(&app);
    load(&mut app, module, 0, audio);
    fake::answer_save(Some(dir.join("Sampler.ron")));
    let _ = app.send(AppMessage::SaveToLibrary(2));
    assert!(app.alerts.status().starts_with("saved"), "{}", app.alerts.status());
}

/// An app with an empty patch, beside `dir`.
pub(crate) fn empty_app(dir: &TempDir) -> App {
    app_with_library("Patch(version: 1)", &dir.0)
}

/// Opens `Linked.ron` as the recent list does.
fn open(app: &mut App, dir: &TempDir) {
    app.open_path(&dir.join("Linked.ron"));
    let _ = app.send(AppMessage::Tick);
    look(app);
}

/// Runs the looks that started and are held, so what waits is now for its check.
fn look(app: &mut App) {
    while app.checks.waiting().any(|waiting| waiting.looks()) {
        assert!(app.run_held_work(held_work() - 1), "the look is the newest work");
    }
}

/// What tells the check of `waiting` to stop.
fn stop_of(waiting: Option<&Waiting>) -> Arc<AtomicBool> {
    match &waiting.expect("it waits").stage {
        Stage::Check { stop, .. } => Arc::clone(stop),
        _ => panic!("no check runs"),
    }
}

impl Waiting {
    /// Whether its look runs.
    fn looks(&self) -> bool {
        matches!(self.stage, Stage::Look { running: Some(_), .. })
    }
}

/// Whether `Linked.ron` is the open patch.
fn is_open(app: &App, dir: &TempDir) -> bool {
    app.session.document.file() == Some(&*dir.join("Linked.ron"))
}

/// Adds a module, as one undo step.
fn edit(app: &mut App) {
    let svf = loom_modules::registry().resolve("loom.filter.multimode").unwrap();
    app.add_module(svf, Point::new(300.0, 300.0));
}

/// Answers the open question.
fn answer(app: &mut App, answer: Answer) {
    assert!(app.overlays.question.is_some());
    let _ = app.send(AppMessage::Question(QuestionMessage::Answer(answer)));
    look(app);
}

/// Picks the patch at `path` in Your patches.
fn pick_in_your_patches(ui: &mut Ui, path: &Path) {
    ui.send(AppMessage::File(crate::FileAction::Browse));
    let open = ui.app().patches_open;
    let rows = vec![crate::patches::Row::read(path)];
    ui.send(AppMessage::Patches(crate::patches::Message::Found { open, rows }));
    let file = path.file_name().unwrap().to_string_lossy().into_owned();
    let browser = ui.app_mut().overlays.patches_mut().expect("it is open");
    let at = browser.model().rows.iter().position(|row| row.key.ends_with(&file));
    let pick = crate::patches::Message::Pick(at.expect("it is listed"));
    ui.send(AppMessage::Patches(pick));
}

/// The item `Outer`, as the browser lists it.
fn outer(dir: &TempDir) -> browser::LibraryItem {
    browser::LibraryItem {
        path: dir.join("Outer.ron"),
        library: "Outer.ron".to_string(),
        name: "Outer".to_string(),
        roles: Vec::new(),
        group: false,
    }
}

/// Inserts `Outer` at the middle.
fn insert(app: &mut App, dir: &TempDir) {
    app.insert_library_item(&outer(dir), false, BrowserPlacement::Pointer(Point::new(0.0, 0.0)));
    let _ = app.send(AppMessage::Tick);
    look(app);
}

/// How many tiles a level has.
fn tiles(app: &App, level: &ModulePath) -> usize {
    let patch = app.current_patch();
    if level.is_root() {
        return patch.modules.iter().filter(|module| module.subpatch.is_some()).count();
    }
    let inside = patch.subpatches.values().next().unwrap();
    inside.modules.iter().filter(|module| module.subpatch.is_some()).count()
}

/// An open whose items have audio waits for the check, and reads no audio before.
/// The open patch can be edited meanwhile.
#[test]
fn an_open_waits_for_the_check() {
    let dir = library("whole-open");
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    assert_eq!(app.alerts.status(), r#"Checking "Linked.ron". Press Escape to cancel."#);
    assert!(!is_open(&app, &dir));
    assert_eq!(held.len(), 1);
    assert!(app.run_held_work(0));
    assert!(is_open(&app, &dir), "{}", app.alerts.status());
    while app.run_held_work(0) {}
    drop(held);
    assert_eq!(buffer(&app, sampler(&app), 0).unwrap().frames(), FRAMES);
    assert_eq!(app.session.hierarchy.library_of(ModuleId(2)), Some("Sampler.ron"));
}

/// How the app starts with `Linked.ron` and this library.
fn start_args(dir: &TempDir) -> crate::Args {
    let preferences = dir.join("preferences.ron");
    let mut app = empty_app(dir);
    let mut saved = app.rig.store.saved().clone();
    saved.library = Some(dir.0.clone());
    app.rig.store = crate::preferences::Store::at(Some(preferences.clone()));
    app.rig.store.save(saved).unwrap();
    let mut args = crate::tests::app_args();
    args.test_modules = true;
    args.patch = Some(dir.join("Linked.ron"));
    args.devices.preferences = Some(preferences);
    args
}

/// A patch given at the start waits too: the app starts with an empty one.
#[test]
fn a_patch_at_the_start_waits_for_the_check() {
    let dir = library("whole-start");
    let args = start_args(&dir);
    let held = hold_work();
    let mut app = App::new(args);
    assert!(!is_open(&app, &dir));
    let _ = app.send(AppMessage::Tick);
    look(&mut app);
    assert_eq!(held.len(), 1);
    assert!(app.run_held_work(0));
    assert!(is_open(&app, &dir), "{}", app.alerts.status());
}

/// A patch that links nothing with audio opens at once.
#[test]
fn an_open_with_no_audio_waits_for_nothing() {
    let dir = library("whole-none");
    std::fs::write(dir.join("Sampler.ron"), SAMPLER).unwrap();
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    assert!(is_open(&app, &dir));
    assert_eq!(held.len(), 0);
}

/// Unsaved changes are asked about once, when the patch can open: those from before and
/// those from during the check. The answer needs no second check. Cancel leaves the
/// patch, and a later open checks again.
#[test]
fn unsaved_changes_are_asked_about_last() {
    for choice in [Answer::DontSave, Answer::Cancel] {
        let dir = library("whole-edit");
        let mut app = empty_app(&dir);
        edit(&mut app);
        let held = hold_work();
        open(&mut app, &dir);
        assert!(app.overlays.question.is_none());
        assert_eq!(held.len(), 1);
        edit(&mut app);
        assert!(app.run_held_work(0));
        assert!(!is_open(&app, &dir));
        let asked = app.overlays.question.as_ref().unwrap().model().title;
        assert_eq!(asked, "Save changes to \"Host.ron\" before opening \"Linked.ron\"?");
        answer(&mut app, choice);
        assert_eq!(is_open(&app, &dir), choice == Answer::DontSave);
        if choice == Answer::Cancel {
            assert_eq!(held.len(), 0);
            open(&mut app, &dir);
            assert_eq!(held.len(), 1, "checked again");
        }
    }
}

/// With no unsaved changes, nothing is asked.
#[test]
fn a_saved_patch_is_not_asked_about() {
    let dir = library("whole-no-edit");
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    assert!(app.run_held_work(0));
    assert!(is_open(&app, &dir));
    drop(held);
}

/// A save during the check means that the patch is read again:
/// the same file, and an item that was saved to the library.
#[test]
fn a_save_during_the_check_reads_again() {
    let dir = library("whole-save");
    let mut app = empty_app(&dir);
    open(&mut app, &dir);
    let _ = app.send(AppMessage::Tick);
    edit(&mut app);
    let before = app.session.id;
    let held = hold_work();
    open(&mut app, &dir);
    assert!(app.save(), "{}", app.alerts.status());
    let _ = app.send(AppMessage::Tick);
    assert!(app.run_held_work(1), "the save");
    assert!(app.run_held_work(0));
    assert_eq!(app.alerts.status(), r#"Checking "Linked.ron". Press Escape to cancel."#);
    assert_eq!(held.len(), 1);
    look(&mut app);
    assert_eq!(app.session.id, before, "checked again");
    assert!(app.run_held_work(0));
    assert_ne!(app.session.id, before);
    while app.run_held_work(0) {}
    drop(held);
    let kinds = app.current_patch().modules;
    assert!(
        kinds
            .iter()
            .any(|module| module.kind.starts_with("loom.filter.multimode"))
    );

    // The item, with other audio, while the patch is opened again.
    let other = dir.join("other.wav");
    write_wav(&other, 1, 48_000, 480, 0.5);
    let module = sampler(&app);
    load(&mut app, module, 0, &other);
    edit(&mut app);
    let before = app.session.id;
    let held = hold_work();
    open(&mut app, &dir);
    assert_eq!(held.len(), 1);
    fake::answer_save(Some(dir.join("Sampler.ron")));
    let _ = app.send(AppMessage::SaveToLibrary(2));
    if app.overlays.question.is_some() {
        answer(&mut app, Answer::Replace);
    }
    assert!(app.run_held_work(1), "the save");
    assert!(app.run_held_work(0));
    look(&mut app);
    assert_eq!(held.len(), 1, "checked again");
    assert!(app.run_held_work(0));
    answer(&mut app, Answer::DontSave);
    assert!(is_open(&app, &dir), "{}", app.alerts.status());
    while app.run_held_work(0) {}
    drop(held);
    assert_ne!(app.session.id, before);
    assert_eq!(buffer(&app, sampler(&app), 0).unwrap().frames(), 480);
}

/// A newer open takes the place of the one that waits. New and Quit do too, and
/// the check stops.
#[test]
fn what_is_newer_takes_its_place() {
    let dir = library("whole-newer");
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    let stop = stop_of(app.checks.open.as_ref());
    app.open_path(&dir.join("Outer.ron"));
    let _ = app.send(AppMessage::Tick);
    look(&mut app);
    assert!(stop.load(Ordering::Relaxed));
    assert_eq!(held.len(), 2);
    assert_eq!(
        app.alerts.status(),
        r#"Checking "Outer.ron". Press Escape to cancel. "Linked.ron" was not opened."#
    );
    assert!(app.run_held_work(0));
    assert!(app.checks.open_waits(), "the first answer is for nothing now");
    assert!(app.run_held_work(0));
    assert_eq!(app.session.document.file(), Some(&*dir.join("Outer.ron")));

    for next in [AfterDiscard::New, AfterDiscard::Close] {
        let mut app = empty_app(&dir);
        open(&mut app, &dir);
        let stop = stop_of(app.checks.open.as_ref());
        app.after_discard(next);
        let _ = app.send(AppMessage::Tick);
        assert!(stop.load(Ordering::Relaxed));
        assert!(!app.checks.open_waits());
    }
}

/// 100 opens in a row, with unsaved changes, leave one open that waits, one look in
/// the folder, and work that does not grow with the opens. The last one asked for is
/// the one asked about, once, and opens (module-data.md, Sizes and opening).
#[test]
fn a_hundred_opens_leave_one_that_waits() {
    let dir = library("whole-hundred");
    let mut app = empty_app(&dir);
    edit(&mut app);
    let held = hold_work();
    for n in 0..100 {
        let file = if n % 2 == 0 { "Outer.ron" } else { "Linked.ron" };
        app.open_path(&dir.join(file));
        let _ = app.send(AppMessage::Tick);
        assert_eq!(app.checks.waiting().count(), 1, "open {n}: one waits");
        assert_eq!(held.len(), 1, "open {n}: one look in the folder, and no more work");
    }
    let mut questions = 0;
    while app.run_held_work(0) {
        if app.overlays.question.is_some() {
            questions += 1;
            answer(&mut app, Answer::DontSave);
        }
    }
    assert_eq!(questions, 1);
    assert!(is_open(&app, &dir), "the last one asked for opens");
    assert!(!app.checks.open_waits());
    drop(held);
}

/// While a question is open, an open that is ready waits for its answer.
#[test]
fn an_open_waits_for_a_question() {
    let dir = library("whole-question");
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    app.overlays
        .ask(crate::question::Question::error("Another question".to_string()));
    assert!(app.run_held_work(0));
    assert!(!is_open(&app, &dir));
    answer(&mut app, Answer::Ok);
    assert!(is_open(&app, &dir));
    drop(held);
}

/// So does one with no audio.
#[test]
fn an_open_with_no_audio_waits_for_a_question_too() {
    let dir = library("whole-plain-question");
    let plain = dir.join("Plain.ron");
    std::fs::write(&plain, "Patch(version: 1)").unwrap();
    let mut app = empty_app(&dir);
    app.overlays
        .ask(crate::question::Question::error("Another question".to_string()));
    assert!(!app.open_path(&plain));
    let shown = app.overlays.question.as_ref().unwrap().model().text;
    assert_eq!(shown, "Another question");
    answer(&mut app, Answer::Ok);
    assert_eq!(app.session.document.file(), Some(&*plain));
}

/// An open that is ready waits for the end of a drag.
#[test]
fn an_open_waits_for_a_drag() {
    let dir = library("whole-open-drag");
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    let _ = app.send(AppMessage::Canvas(CanvasEvent::GestureStart));
    assert!(app.run_held_work(0));
    assert!(!is_open(&app, &dir));
    let _ = app.send(AppMessage::Canvas(CanvasEvent::GestureEnd));
    assert!(is_open(&app, &dir), "{}", app.alerts.status());
    drop(held);
}

/// Opens, adds, and swaps that wait for a check that does not end go on after 30
/// seconds. What was not read keeps the stored copy, with its message.
#[test]
fn a_check_that_does_not_end_is_not_waited_for() {
    let dir = library("whole-limit");
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    ui.app_mut().open_path(&dir.join("Linked.ron"));
    ui.deliver(AppMessage::Tick);
    assert!(ui.run_held_work(0), "the look");
    assert_eq!(held.len(), 1);
    ui.wake_after(Duration::from_millis(29_900));
    assert!(!is_open(ui.app(), &dir));
    ui.wake_after(Duration::from_millis(200));
    assert!(is_open(ui.app(), &dir));
    let notes = ui.app().session.document.load_notes();
    assert!(
        notes.iter().any(|note| note.to_string().contains("missing or damaged")),
        "{notes:?}"
    );
    // What the check finds later changes nothing.
    ui.run_held_work(0);
    assert!(is_open(ui.app(), &dir));
    drop(held);

    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    insert(ui.app_mut(), &dir);
    ui.deliver(AppMessage::Tick);
    assert_eq!(held.len(), 1, "its check");
    assert_eq!(tiles(ui.app(), &ModulePath::root()), 0);
    ui.wake_after(Duration::from_millis(30_100));
    assert_eq!(tiles(ui.app(), &ModulePath::root()), 1);
    drop(held);
}

/// Whether the `Sampler` in the patch is the one of the library: only that has audio.
fn has_audio(app: &App) -> bool {
    let insides = app.current_patch().subpatches.into_values();
    insides
        .flat_map(|inside| inside.modules)
        .any(|module| !module.data.is_empty())
}

/// A library part whose check does not end goes in after 30 seconds too, with the
/// stored copy of what it links.
#[test]
fn a_part_is_not_waited_for_either() {
    for ends in [true, false] {
        let (_dir, app) = slot_library("whole-limit-part");
        let mut ui = Ui::with_app(app);
        let held = hold_work();
        swap(ui.app_mut(), part("Part"));
        ui.deliver(AppMessage::Tick);
        ui.wake_after(Duration::from_millis(29_900));
        assert_eq!(ui.app().current_patch().subpatches.len(), 0);
        if ends {
            ui.run_held_work(0);
        } else {
            ui.wake_after(Duration::from_millis(200));
        }
        assert_eq!(ui.app().current_patch().subpatches.len(), 2);
        assert_eq!(has_audio(ui.app()), ends);
        let status = ui.app().alerts.status();
        assert_eq!(status.contains("missing or damaged"), !ends, "{status}");
        drop(held);
    }
}

/// What a check finds after its 30 seconds is not used, also when a question keeps
/// what waits for longer.
#[test]
fn what_is_found_after_the_limit_is_not_used() {
    for late in [false, true] {
        let dir = library("whole-late");
        let mut app = empty_app(&dir);
        edit(&mut app);
        let mut ui = Ui::with_app(app);
        let held = hold_work();
        insert(ui.app_mut(), &dir);
        ui.deliver(AppMessage::Tick);
        ui.app_mut().after_discard(AfterDiscard::New);
        if late {
            ui.wake_after(Duration::from_millis(30_100));
        }
        ui.run_held_work(0);
        assert_eq!(tiles(ui.app(), &ModulePath::root()), 0);
        answer(ui.app_mut(), Answer::Cancel);
        assert_eq!(tiles(ui.app(), &ModulePath::root()), 1);
        assert_eq!(has_audio(ui.app()), !late);
        drop(held);
    }
}

/// The list that goes on at the limit is its own: a check that is in the middle of a
/// file then cannot add to it, and is told to stop.
#[test]
fn the_limit_takes_what_was_found() {
    let dir = library("whole-limit-list");
    let mut app = empty_app(&dir);
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let held = hold_work();
    open(&mut app, &dir);
    let checked = |app: &App| {
        let waiting = app.checks.open.as_ref().unwrap();
        match &waiting.stage {
            Stage::Check { found, stop, .. } => (waiting.id, found.clone(), Arc::clone(stop)),
            _ => panic!("no check"),
        }
    };
    let (id, found, stop) = checked(&app);
    app.clock.advance(LIMIT);
    app.audio_check_limit(id);
    assert!(stop.load(Ordering::Relaxed));
    let file = "Sampler.audio/a-1-audio.1.flac";
    assert!(AudioCheck::filling(found.clone(), || false).is_whole(&dir.0, file));
    assert_eq!(found.get(&dir.0, file), Some(true));
    assert_eq!(checked(&app).1.get(&dir.0, file), None);
    drop(held);
}

/// A file that goes, or becomes another, while the player is asked about unsaved
/// changes does not count as whole. One that is as it was does, and is not read again.
#[test]
fn a_file_changed_since_its_check_is_not_whole() {
    for change in ["none", "gone", "another"] {
        let dir = library("whole-changed");
        let file = dir.join("Sampler.audio/a-1-audio.1.flac");
        let mut app = empty_app(&dir);
        let held = hold_work();
        open(&mut app, &dir);
        edit(&mut app);
        assert!(app.run_held_work(0));
        match change {
            "gone" => std::fs::remove_file(&file).unwrap(),
            "another" => std::fs::write(&file, "fLaC").unwrap(),
            _ => {}
        }
        answer(&mut app, Answer::DontSave);
        assert!(is_open(&app, &dir), "{}", app.alerts.status());
        let notes = app.session.document.load_notes();
        let missing = notes.iter().any(|note| note.to_string().contains("missing or damaged"));
        assert_eq!(missing, change != "none", "{notes:?}");
        assert_eq!(has_audio(&app), change == "none");
        drop(held);
    }
}

/// Autosave looks again after an item or a part that waited goes in.
#[test]
fn what_goes_in_late_is_autosaved() {
    for is_part in [false, true] {
        let (dir, mut app) = slot_library("whole-autosave");
        let held = hold_work();
        if is_part {
            swap(&mut app, part("Part"));
        } else {
            insert(&mut app, &dir);
        }
        app.session.document.settle();
        let before = app.current_patch();
        assert!(app.run_held_work(0));
        assert_ne!(app.current_patch(), before);
        assert!(!app.session.document.is_settled());
        drop(held);
    }
}

/// An added item waits for the check, then for a drag to end.
#[test]
fn an_added_item_waits_for_the_check_and_a_drag() {
    let dir = library("whole-insert");
    let mut app = empty_app(&dir);
    let held = hold_work();
    insert(&mut app, &dir);
    assert_eq!(app.alerts.status(), r#"Checking "Outer". Press Escape to cancel."#);
    assert_eq!(tiles(&app, &ModulePath::root()), 0);
    let _ = app.send(AppMessage::Canvas(CanvasEvent::GestureStart));
    assert!(app.run_held_work(0));
    assert_eq!(tiles(&app, &ModulePath::root()), 0);
    let _ = app.send(AppMessage::Canvas(CanvasEvent::GestureEnd));
    assert_eq!(tiles(&app, &ModulePath::root()), 1);
    assert!(app.alerts.status().starts_with("Inserted"), "{}", app.alerts.status());
    drop(held);
    let _ = app.send(AppMessage::Tick);
    let names = app.current_patch().subpatches.into_values();
    assert!(
        names
            .flat_map(|inside| inside.modules)
            .any(|module| module.kind == "test.data@1")
    );
}

/// An item goes to the level it was added to, also when the player went to another
/// one meanwhile and stays there. When that level is gone, it is dropped.
#[test]
fn an_added_item_goes_to_its_level() {
    for gone in [false, true] {
        let dir = library("whole-level");
        let mut app = app_with_library(&sampler_host(false, 1), &dir.0);
        let inside = app.session.hierarchy.path_of(ModuleId(2));
        app.show_level(&inside);
        let held = hold_work();
        insert(&mut app, &dir);
        app.show_level(&ModulePath::root());
        let shown = app.session.scene.modules().len();
        if gone {
            app.edit(|app| {
                app.delete_modules(&[2]);
            });
        } else {
            app.session.selection = std::collections::BTreeSet::from([2]);
        }
        assert!(app.run_held_work(0));
        assert!(app.session.level.is_root());
        if gone {
            assert_eq!(app.alerts.status(), "\"Outer\" was not added: the place for it is gone");
            assert_eq!(app.current_patch().subpatches.len(), 0);
        } else {
            assert!(app.alerts.status().starts_with("Inserted"), "{}", app.alerts.status());
            let level = |app: &App| app.current_patch().subpatches["sampler"].modules.len();
            assert_eq!(level(&app), 3);
            assert_eq!(app.session.selection, std::collections::BTreeSet::from([2]));
            assert_eq!(app.session.scene.modules().len(), shown, "the level shown");
            app.undo();
            assert_eq!(level(&app), 2);
            assert_eq!(app.session.level, inside, "undo shows where it was");
        }
        drop(held);
    }
}

/// A patch with a slot, and a part `Part` that links `Sampler`.
fn slot_library(name: &str) -> (TempDir, App) {
    let dir = library(name);
    let part = sampler_host(true, 1).replacen(
        "modules: [PatchModule(id: 2,",
        "roles: [\"loom.role.source@1\"], metadata: Metadata(name: \"Part\"), modules: [\
         PatchModule(id: 3, kind: \"loom.struct.output@1\", label: Some(\"out\")), PatchModule(id: 2,",
        1,
    );
    let part = part.trim_end().trim_end_matches(')').to_string()
        + ", cables: [PatchCable(from: (2, \"out\"), to: (3, \"in\"))])";
    std::fs::write(dir.join("Part.ron"), part).unwrap();
    let host = "Patch(version: 1, modules: [(id: 2, kind: \"loom.osc.sine@1\"), \
                (id: 9, kind: \"loom.struct.slot@1\", slot: Some(Slot(role: \"loom.role.source@1\", part: Some(2))))])";
    let app = app_with_library(host, &dir.0);
    (dir, app)
}

/// A library part waits for the check, then for a drag to end. When its slot is
/// gone, it is dropped.
#[test]
fn a_part_waits_for_the_check_and_a_drag() {
    for gone in [false, true] {
        let (_dir, mut app) = slot_library("whole-swap");
        let held = hold_work();
        swap(&mut app, part("Part"));
        assert_eq!(app.alerts.status(), r#"Checking "Part". Press Escape to cancel."#);
        assert_eq!(held.len(), 1);
        if gone {
            app.edit(|app| {
                app.delete_modules(&[9]);
            });
        } else {
            let _ = app.send(AppMessage::Canvas(CanvasEvent::GestureStart));
        }
        assert!(app.run_held_work(0));
        if gone {
            assert_eq!(app.alerts.status(), "\"Part\" was not put in: its slot is gone");
        } else {
            assert_eq!(app.current_patch().subpatches.len(), 0);
            let _ = app.send(AppMessage::Canvas(CanvasEvent::GestureEnd));
            assert_eq!(app.current_patch().subpatches.len(), 2, "{}", app.alerts.status());
        }
        drop(held);
    }
}

/// With four checks that do not end, no file of a fifth is whole.
#[test]
fn a_fifth_check_finds_nothing() {
    let dir = library("whole-five");
    let mut app = empty_app(&dir);
    let held = hold_work();
    for _ in 0..4 {
        open(&mut app, &dir);
        assert!(!is_open(&app, &dir));
    }
    assert_eq!(held.len(), 4);
    open(&mut app, &dir);
    assert!(is_open(&app, &dir), "it does not wait");
    let notes = app.session.document.load_notes();
    assert!(
        notes.iter().any(|note| note.to_string().contains("missing or damaged")),
        "{notes:?}"
    );
    // One that ends makes room.
    assert!(app.run_held_work(0));
    let mut app = app;
    app.after_discard(AfterDiscard::New);
    open(&mut app, &dir);
    assert!(app.checks.open_waits());
    drop(held);
}

/// Four checks that do not end are the most: the fifth, of a restore, finds
/// nothing whole, and nothing is cleaned up.
#[test]
fn a_fifth_check_of_a_restore_finds_nothing() {
    let dir = library("whole-five-restore");
    let mut app = empty_app(&dir);
    let hung: Vec<_> = (0..MOST_RUNNING).map(|_| Arc::clone(&app.checks.running)).collect();
    let held = hold_work();
    app.check_restored(vec![(dir.0.clone(), "Sampler.audio/a-1-audio.1.flac".to_string())]);
    let _ = app.send(AppMessage::Tick);
    assert_eq!(held.len(), 0);
    assert!(app.checks.restored.is_none());
    drop(hung);
    app.check_restored(Vec::new());
    let _ = app.send(AppMessage::Tick);
    assert_eq!(held.len(), 1);
    drop(held);
}

/// A linked item's panel and its audio come together, or neither does.
#[test]
fn a_panel_and_audio_of_an_item_come_together() {
    for whole in [true, false] {
        let dir = library("whole-panel");
        let path = dir.join("Sampler.ron");
        let mut item = crate::patch_file::load(&path).unwrap();
        item.modules
            .push(loom_patch::PatchModule::new(3, "loom.filter.multimode@2"));
        item.exposed = ron::from_str(r#"[(name: "Cutoff", module: 3, param: "cutoff")]"#).unwrap();
        let panel = r#"Panel(size: (12, 8), widgets: [Widget(kind: Knob, at: (6, 2), bind: "Cutoff")])"#;
        item.panel = Some(ron::from_str(panel).unwrap());
        std::fs::write(&path, item.to_ron().unwrap()).unwrap();
        if !whole {
            std::fs::write(dir.join("Sampler.audio/a-1-audio.1.flac"), "fLaC").unwrap();
        }
        let mut app = empty_app(&dir);
        open(&mut app, &dir);
        let _ = app.send(AppMessage::Tick);
        let sampler_now = app.current_patch().subpatches.remove("sampler").unwrap();
        assert_eq!(sampler_now.panel, item.panel.filter(|_| whole));
        assert_eq!(buffer(&app, sampler(&app), 0).is_some(), whole);
    }
}

/// The name of a file or an item is in a message with no hidden character: in the
/// window, for a screen reader, and in a reply of the control channel.
#[test]
fn names_in_messages_hide_nothing() {
    let dir = library("whole-names");
    let path = dir.join("Li\u{202e}nk\u{200b}\u{2066}e\u{feff}d\u{2028}.ron");
    std::fs::rename(dir.join("Linked.ron"), &path).unwrap();
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    ui.app_mut().open_path(&path);
    ui.deliver(AppMessage::Tick);
    let checking = r#"Checking "Linked.ron". Press Escape to cancel."#;
    assert_eq!(ui.app().alerts.status(), checking);
    assert_eq!(spoken(&mut ui).unwrap().0, checking);
    let texts = ui.shown_texts(loom_ui::Layer::Panels);
    assert!(texts.iter().any(|(text, _)| text == checking), "{texts:?}");
    let reply = serde_json::to_string(&ui.app().ui_snapshot()).unwrap();
    assert!(reply.contains(&serde_json::to_string(checking).unwrap()));
    // Once it is open, the title and the message have its name.
    while ui.run_held_work(0) {}
    drop(held);
    let snapshot = ui.app().ui_snapshot();
    assert!(snapshot.title.starts_with("Linked.ron - "), "{}", snapshot.title);
    assert!(
        ui.app().alerts.status().contains("Linked.ron"),
        "{}",
        ui.app().alerts.status()
    );

    let held = hold_work();
    let mut item = outer(&dir);
    item.name = "Ou\u{1b}ter\u{200f}".to_string();
    let place = BrowserPlacement::Pointer(Point::new(0.0, 0.0));
    ui.app_mut().insert_library_item(&item, false, place);
    assert_eq!(ui.app().alerts.status(), r#"Checking "Outer". Press Escape to cancel."#);
    drop(held);
}

/// What loaded differently is written to the terminal once, for the patch that is
/// taken, with no hidden character. The load before the check writes nothing.
#[test]
fn the_terminal_hears_of_a_patch_once() {
    let dir = library("whole-terminal");
    let item = dir.join("Sampler.ron");
    let text = std::fs::read_to_string(&item).unwrap();
    std::fs::write(&item, text.replace("\"Sampler\"", "\"Sam\u{202e}pler\u{200b}\"")).unwrap();
    let mut app = empty_app(&dir);
    let held = hold_work();
    terminal::fake::take();
    open(&mut app, &dir);
    assert_eq!(terminal::fake::take(), [""; 0], "before the check");
    while app.run_held_work(0) {}
    drop(held);
    let lines = terminal::fake::take();
    let of_library = lines.iter().filter(|line| line.contains("library")).collect::<Vec<_>>();
    assert_eq!(
        of_library,
        ["loom-app: Updated from the library: Sampler."],
        "{lines:?}"
    );
    assert_eq!(lines.iter().filter(|line| line.contains("Transport")).count(), 1);
}

/// A run that the control channel drives opens its patch before the first command,
/// with the items that its files have.
#[test]
fn a_driven_run_starts_with_its_patch() {
    let dir = library("whole-driven");
    let mut args = start_args(&dir);
    args.control.control_script = Some(dir.join("none.jsonl"));
    let held = hold_work();
    terminal::fake::take();
    let app = App::new(args);
    assert!(is_open(&app, &dir));
    assert_eq!(terminal::fake::take()[0], "loom-app: Checking Linked.ron");
    let notes = app.session.document.load_notes();
    assert!(
        notes
            .iter()
            .any(|note| note.to_string() == "Updated from the library: Sampler."),
        "{notes:?}"
    );
    drop(held);
}

/// A run that is driven waits for its check no longer than a window would, and says
/// so. Work that goes on later is told to stop.
#[test]
fn a_driven_run_waits_no_longer_either() {
    let dir = library("whole-driven-limit");
    let (go_on, wait) = std::sync::mpsc::channel::<()>();
    let (send, late) = std::sync::mpsc::channel();
    let base = dir.0.clone();
    terminal::fake::take();
    let found = check_by(&dir.join("Linked.ron"), Duration::ZERO, move |mut check| {
        let _ = wait.recv();
        let whole = check.is_whole(&base, "Sampler.audio/a-1-audio.1.flac");
        let _ = send.send(whole);
    });
    assert_eq!(
        terminal::fake::take(),
        [
            "loom-app: Checking Linked.ron",
            "loom-app: \"Linked.ron\": its library items were not checked in 0 seconds. Where that is so, the stored copy is used.",
        ]
    );
    drop(go_on);
    assert_eq!(late.recv(), Ok(false), "it stops");
    assert_eq!(
        found.get(&dir.0, "Sampler.audio/a-1-audio.1.flac"),
        None,
        "a list of its own"
    );
}

/// A driven run says it when a check did not start, and how long it waited for one
/// that did not end.
#[test]
fn a_driven_run_says_why_it_goes_on() {
    let line = |started, ended| unchecked_line("Song.ron", started, || ended, LIMIT);
    assert_eq!(
        line(false, true).as_deref(),
        Some("\"Song.ron\": the check of its library items did not start. The stored copies are used.")
    );
    assert_eq!(
        line(true, false).as_deref(),
        Some(
            "\"Song.ron\": its library items were not checked in 30 seconds. Where that is so, the stored copy is used."
        )
    );
    assert_eq!(line(true, true), None);
}

/// A patch whose stored copy does not load waits for its check too, as the library may
/// have one that does: when it is opened, and at the start.
#[test]
fn a_bad_stored_copy_waits_for_the_check() {
    for starts in [false, true] {
        let dir = library("whole-bad-copy");
        let text = sampler_host(true, 1);
        let bad = text.replace("(from: (1, \"out\")", "(from: (1, \"gone\")");
        assert_ne!(bad, text);
        std::fs::write(dir.join("Linked.ron"), bad).unwrap();
        let args = start_args(&dir);
        let held = hold_work();
        let mut app = if starts {
            let mut app = App::new(args);
            assert_eq!(app.alerts.status(), r#"Checking "Linked.ron". Press Escape to cancel."#);
            let _ = app.send(AppMessage::Tick);
            look(&mut app);
            app
        } else {
            let mut app = empty_app(&dir);
            open(&mut app, &dir);
            app
        };
        assert!(app.overlays.question.is_none(), "starts: {starts}");
        assert_eq!(held.len(), 1);
        assert!(app.run_held_work(0));
        assert!(is_open(&app, &dir), "{}", app.alerts.status());
        drop(held);
    }
}

/// Without a whole item, such a patch does not open, and says so once.
#[test]
fn a_bad_stored_copy_with_no_item_does_not_open() {
    let dir = library("whole-bad-both");
    let bad = sampler_host(true, 1).replace("(from: (1, \"out\")", "(from: (1, \"gone\")");
    std::fs::write(dir.join("Linked.ron"), bad).unwrap();
    std::fs::write(dir.join("Sampler.audio/a-1-audio.1.flac"), "fLaC").unwrap();
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    assert!(app.run_held_work(0));
    assert!(!is_open(&app, &dir));
    assert!(
        app.alerts.status().starts_with("Could not open the patch"),
        "{}",
        app.alerts.status()
    );
    assert_eq!(held.len(), 0);
}

/// What the app warned of at the start is still said once the patch has opened.
#[test]
fn the_warnings_of_the_start_stay() {
    let dir = library("whole-start-notes");
    let mut args = start_args(&dir);
    args.record = Some(dir.join("none/out.wav"));
    (args.fake_audio, args.no_audio) = (true, false);
    let held = hold_work();
    let mut app = App::new(args);
    let warned = app.alerts.status().to_string();
    let at = warned.find("Not recording").expect("the warning");
    let _ = app.send(AppMessage::Tick);
    look(&mut app);
    assert!(app.run_held_work(0));
    assert!(is_open(&app, &dir), "{}", app.alerts.status());
    assert!(app.alerts.status().contains(&warned[at..]), "{}", app.alerts.status());
    assert!(app.start_notes.is_none());
    drop(held);
}

/// Chooses a part for the slot.
fn swap(app: &mut App, to: SwapTarget) {
    let _ = app.send(AppMessage::SwapSlot { slot: 9, to });
    look(app);
}

/// The library part `name`.
fn part(name: &str) -> SwapTarget {
    SwapTarget::Library(format!("{name}.ron"))
}

/// A part that waits is dropped when the player does something newer with its slot: a
/// module, a library part, Remove part, or Dissolve slot. It is said. The same part
/// again is not.
#[test]
fn a_newer_choice_for_a_slot_wins() {
    let sine = || SwapTarget::Module("loom.osc.sine@1".to_string());
    let dropped = "\"Part\" was not put in: another choice was made for its slot.";
    for newer in [sine(), SwapTarget::Empty] {
        let (_dir, mut app) = slot_library("whole-newer-part");
        let held = hold_work();
        swap(&mut app, part("Part"));
        swap(&mut app, newer);
        assert!(app.alerts.status().ends_with(dropped), "{}", app.alerts.status());
        let before = app.current_patch();
        assert!(app.run_held_work(0));
        assert_eq!(app.current_patch(), before, "the newer one stays");
        drop(held);
    }

    let (dir, mut app) = slot_library("whole-newer-library");
    std::fs::copy(dir.join("Part.ron"), dir.join("Newer.ron")).unwrap();
    let held = hold_work();
    swap(&mut app, part("Part"));
    swap(&mut app, part("Newer"));
    assert_eq!(
        app.alerts.status(),
        format!("Checking \"Newer\". Press Escape to cancel. {dropped}")
    );
    swap(&mut app, part("Newer"));
    assert_eq!(app.alerts.status(), "Checking \"Newer\". Press Escape to cancel.");
    assert_eq!(app.checks.parts.len(), 1);
    while app.run_held_work(0) {}
    assert_eq!(app.current_patch().subpatches.len(), 2, "{}", app.alerts.status());
    drop(held);

    let (dir, mut app) = slot_library("whole-newer-unread");
    let held = hold_work();
    swap(&mut app, part("Part"));
    swap(&mut app, part("None"));
    let status = app.alerts.status();
    assert!(status.starts_with("Cannot swap"), "{status}");
    assert!(status.ends_with(dropped), "{status}");
    let before = app.current_patch();
    app.run_held_work(0);
    assert_eq!(app.current_patch(), before, "the newer one could not be read");
    // The same one again is not said.
    swap(&mut app, part("Part"));
    std::fs::remove_file(dir.join("Part.ron")).unwrap();
    swap(&mut app, part("Part"));
    let status = app.alerts.status();
    assert!(
        status.starts_with("Cannot swap") && !status.contains("not put in"),
        "{status}"
    );
    assert!(app.checks.parts.is_empty());
    drop(held);

    let (_dir, mut app) = slot_library("whole-newer-dissolve");
    let held = hold_work();
    swap(&mut app, part("Part"));
    app.dissolve_slot(9);
    let _ = app.send(AppMessage::Tick);
    let status = app.alerts.status();
    assert!(
        status.ends_with("\"Part\" was not put in: its slot is gone."),
        "{status}"
    );
    assert!(app.checks.parts.is_empty());
    drop(held);
}

/// Items wait in order, whatever check ends first, and leave an open that waits.
#[test]
fn items_wait_in_order() {
    let dir = library("whole-order");
    std::fs::copy(dir.join("Outer.ron"), dir.join("Second.ron")).unwrap();
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    insert(&mut app, &dir);
    let second = browser::LibraryItem {
        path: dir.join("Second.ron"),
        library: "Second.ron".to_string(),
        name: "Second".to_string(),
        roles: Vec::new(),
        group: false,
    };
    app.insert_library_item(&second, true, BrowserPlacement::Pointer(Point::new(0.0, 0.0)));
    let _ = app.send(AppMessage::Tick);
    look(&mut app);
    assert_eq!(held.len(), 3, "none is dropped");
    assert!(app.checks.open_waits());

    assert!(app.run_held_work(2), "the second item's");
    assert_eq!(tiles(&app, &ModulePath::root()), 0);
    assert!(app.run_held_work(1), "the first's");
    assert_eq!(tiles(&app, &ModulePath::root()), 2);
    let patch = app.current_patch();
    let order = patch.modules.iter().filter_map(|module| module.subpatch.as_ref());
    let linked: Vec<bool> = order.map(|key| patch.subpatches[key].library.is_some()).collect();
    assert_eq!(linked, [false, true], "in the order they were asked for");

    // The open asks about them.
    assert!(app.run_held_work(0));
    assert!(!is_open(&app, &dir));
    answer(&mut app, Answer::DontSave);
    assert!(is_open(&app, &dir));
    drop(held);
}

/// What waits goes with its patch, and it is said: on New, an open and an item.
#[test]
fn what_goes_with_its_patch_is_said() {
    let dir = library("whole-gone");
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    insert(&mut app, &dir);
    app.after_discard(AfterDiscard::New);
    let _ = app.send(AppMessage::Tick);
    assert_eq!(
        app.alerts.status(),
        "new patch. \"Linked.ron\" was not opened. \"Outer\" was not added: the place for it is gone."
    );
    assert!(!app.checks.open_waits() && app.checks.parts.is_empty());
    while app.run_held_work(0) {}
    assert_eq!(tiles(&app, &ModulePath::root()), 0);
    drop(held);
}

/// While a question is open, an item and a part change nothing behind it.
#[test]
fn nothing_goes_in_behind_a_question() {
    for is_part in [false, true] {
        let (dir, mut app) = slot_library("whole-behind");
        edit(&mut app);
        let held = hold_work();
        if is_part {
            swap(&mut app, part("Part"));
        } else {
            insert(&mut app, &dir);
        }
        app.after_discard(AfterDiscard::New);
        let before = app.current_patch();
        assert!(app.run_held_work(0));
        assert_eq!(app.current_patch(), before);
        answer(&mut app, Answer::Cancel);
        assert_ne!(app.current_patch(), before, "{}", app.alerts.status());
        drop(held);
    }
}

/// A look that ends just in time starts the check with 30 seconds of its own. The
/// deadline of the look, handled in the same turn after it, does not end the check.
#[test]
fn a_late_deadline_does_not_end_the_next_stage() {
    let dir = library("whole-limit-stale");
    let mut app = empty_app(&dir);
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let held = hold_work();
    app.open_path(&dir.join("Linked.ron"));
    let _ = app.send(AppMessage::Tick);
    let id = app.checks.open.as_ref().unwrap().id;
    app.clock.advance(LIMIT - Duration::from_millis(1));
    look(&mut app);
    let stop = stop_of(app.checks.open.as_ref());
    app.clock.advance(Duration::from_millis(1));
    let _ = app.send(AppMessage::AudioCheckLimit(id));
    assert!(app.checks.open_waits());
    assert!(!stop.load(Ordering::Relaxed), "the check goes on");
    app.clock.advance(LIMIT);
    let _ = app.send(AppMessage::AudioCheckLimit(id));
    assert!(stop.load(Ordering::Relaxed), "its own limit ends it");
    drop(held);
}

/// The end of the wait is for the request that it was set for.
#[test]
fn a_limit_is_for_its_own_check() {
    let dir = library("whole-limit-id");
    let mut app = empty_app(&dir);
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let held = hold_work();
    open(&mut app, &dir);
    let old = app.checks.open.as_ref().unwrap().id;
    app.open_path(&dir.join("Outer.ron"));
    let _ = app.send(AppMessage::Tick);
    app.clock.advance(LIMIT);
    let _ = app.send(AppMessage::AudioCheckLimit(old));
    assert!(app.checks.open_waits(), "the newer one still waits");
    let new = app.checks.open.as_ref().unwrap().id;
    app.clock.advance(LIMIT);
    let _ = app.send(AppMessage::AudioCheckLimit(new));
    assert!(!app.checks.open_waits());
    drop(held);
}

/// Whether the player is asked about unsaved changes before the open that waits.
fn is_asked_last(app: &App) -> bool {
    matches!(&app.checks.open, Some(open) if matches!(open.stage, Stage::Last(..)))
}

/// What a check found is good for the one question after it. A later open checks
/// again, and Cancel lets the patch go that could open.
#[test]
fn what_was_found_is_used_once() {
    let dir = library("whole-once");
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    edit(&mut app);
    assert!(app.run_held_work(0));
    assert!(is_asked_last(&app), "the question");
    answer(&mut app, Answer::DontSave);
    assert!(is_open(&app, &dir));
    assert!(!app.checks.open_waits());
    while app.run_held_work(0) {}

    open(&mut app, &dir);
    edit(&mut app);
    assert!(app.run_held_work(0));
    assert!(is_asked_last(&app));
    answer(&mut app, Answer::Cancel);
    assert!(!app.checks.open_waits());
    assert_eq!(app.alerts.status(), "\"Linked.ron\" was not opened.");
    open(&mut app, &dir);
    assert!(app.checks.open_waits(), "it is checked again");
    drop(held);
}

/// A patch that could open goes when its question goes, whatever takes that away. Its
/// question goes when the patch does.
#[test]
fn a_patch_that_could_open_goes_with_its_question() {
    let dir = library("whole-no-question");
    let mut app = empty_app(&dir);
    let held = hold_work();
    open(&mut app, &dir);
    edit(&mut app);
    assert!(app.run_held_work(0));
    app.after_discard(AfterDiscard::New);
    let _ = app.send(AppMessage::Tick);
    assert!(!app.checks.open_waits(), "another question took its place");
    answer(&mut app, Answer::Cancel);

    open(&mut app, &dir);
    edit(&mut app);
    while app.run_held_work(0) {}
    assert!(is_asked_last(&app));
    app.checks.drop_open(None);
    let _ = app.send(AppMessage::Tick);
    assert!(app.overlays.question.is_none());
    drop(held);
}

/// The name of an item is cut in a message, however long it is.
#[test]
fn a_long_name_of_an_item_is_cut() {
    let dir = library("whole-long-name");
    let long = "x".repeat(200_000);
    let text = SAMPLER.replace("\"Sampler\"", &format!("{long:?}"));
    std::fs::write(dir.join("Long.ron"), text).unwrap();
    let mut app = empty_app(&dir);
    let item = browser::LibraryItem {
        path: dir.join("Long.ron"),
        library: "Long.ron".to_string(),
        name: long,
        roles: Vec::new(),
        group: false,
    };
    app.insert_library_item(&item, false, BrowserPlacement::Pointer(Point::new(0.0, 0.0)));
    let status = app.alerts.status();
    assert!(
        status.starts_with("Inserted xxx"),
        "{}",
        &status[..80.min(status.len())]
    );
    assert!(status.chars().count() < 200, "{}", status.chars().count());
}

mod adding;
mod asked_last;
mod escape;
mod looking;
mod refusing;

/// One folder is one folder, whether the path to it is written from the root or from where
/// the app runs.
#[test]
fn a_folder_is_the_same_however_it_is_written() {
    let request = |path: &Path| Request::Open(Opens::File(path.to_path_buf()));
    let relative = Path::new("songs/Song.ron");
    let absolute = std::path::absolute(relative).unwrap();
    assert_eq!(request(relative).folder(), request(&absolute).folder());
    assert_eq!(
        request(Path::new("Song.ron")).folder(),
        std::env::current_dir().unwrap()
    );
}
