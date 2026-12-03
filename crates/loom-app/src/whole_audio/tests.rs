use super::*;
use crate::Message as AppMessage;
use crate::audio_data::tests::{
    SAMPLER, app_with_library, buffer, kick, load, sampler, sampler_host, spoken, write_wav,
};
use crate::dialogs::fake::hold_work;
use crate::files::fake;
use crate::question::{Answer, Message as QuestionMessage};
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
    app.after_discard(AfterDiscard::OpenPath(dir.join("Linked.ron")));
    let _ = app.send(AppMessage::Tick);
}

/// Whether `Linked.ron` is the open patch.
fn is_open(app: &App, dir: &TempDir) -> bool {
    app.session.document.file() == Some(&*dir.join("Linked.ron"))
}

/// Adds a module, as one undo step.
fn edit(app: &mut App) {
    let svf = loom_modules::registry().resolve("loom.filter.svf").unwrap();
    app.add_module(svf, Point::new(300.0, 300.0));
}

/// Answers the open question.
fn answer(app: &mut App, answer: Answer) {
    assert!(app.overlays.question.is_some());
    let _ = app.send(AppMessage::Question(QuestionMessage::Answer(answer)));
}

/// The item `Outer`, as the browser lists it.
fn outer(dir: &TempDir) -> browser::LibraryItem {
    browser::LibraryItem {
        path: dir.join("Outer.ron"),
        library: "Outer.ron".to_string(),
        name: "Outer".to_string(),
        roles: Vec::new(),
    }
}

/// Inserts `Outer` at the middle.
fn insert(app: &mut App, dir: &TempDir) {
    app.insert_library_item(&outer(dir), false, BrowserPlacement::Pointer(Point::new(0.0, 0.0)));
    let _ = app.send(AppMessage::Tick);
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
    assert_eq!(app.alerts.status(), "Checking Linked.ron");
    assert!(!is_open(&app, &dir));
    assert_eq!(held.len(), 1);
    assert!(app.run_held_work(0));
    assert!(is_open(&app, &dir), "{}", app.alerts.status());
    while app.run_held_work(0) {}
    drop(held);
    assert_eq!(buffer(&app, sampler(&app), 0).unwrap().frames(), FRAMES);
    assert_eq!(app.session.hierarchy.library_of(ModuleId(2)), Some("Sampler.ron"));
}

/// A patch given at the start waits too: the app starts with an empty one.
#[test]
fn a_patch_at_the_start_waits_for_the_check() {
    let dir = library("whole-start");
    let preferences = dir.join("preferences.ron");
    let mut app = empty_app(&dir);
    let mut saved = app.rig.store.saved().clone();
    saved.library = Some(dir.0.clone());
    app.rig.store = crate::preferences::Store::at(Some(preferences.clone()));
    app.rig.store.save(saved).unwrap();
    let mut args = crate::tests::app_args();
    args.test_modules = true;
    args.patch = Some(dir.join("Linked.ron"));
    args.devices.preferences = Some(preferences);
    let held = hold_work();
    let mut app = App::new(args);
    assert!(!is_open(&app, &dir));
    let _ = app.send(AppMessage::Tick);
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

/// An edit during the check asks about unsaved changes again, and the answer needs
/// no second check. Cancel leaves the patch, and a later open checks again.
#[test]
fn an_edit_during_the_check_asks_again() {
    for choice in [Answer::DontSave, Answer::Cancel] {
        let dir = library("whole-edit");
        let mut app = empty_app(&dir);
        edit(&mut app);
        let held = hold_work();
        open(&mut app, &dir);
        answer(&mut app, Answer::DontSave);
        assert_eq!(held.len(), 1);
        edit(&mut app);
        assert!(app.run_held_work(0));
        assert!(!is_open(&app, &dir));
        answer(&mut app, choice);
        assert_eq!(is_open(&app, &dir), choice == Answer::DontSave);
        if choice == Answer::Cancel {
            assert_eq!(held.len(), 0);
            open(&mut app, &dir);
            answer(&mut app, Answer::DontSave);
            assert_eq!(held.len(), 1, "checked again");
        }
    }
}

/// With no edit meanwhile, nothing is asked again.
#[test]
fn no_edit_during_the_check_asks_nothing() {
    let dir = library("whole-no-edit");
    let mut app = empty_app(&dir);
    edit(&mut app);
    let held = hold_work();
    open(&mut app, &dir);
    answer(&mut app, Answer::DontSave);
    assert!(app.run_held_work(0));
    assert!(is_open(&app, &dir));
    drop(held);
}

/// A save during the check, after Don't Save, means that the patch is read again:
/// the same file, and an item that was saved to the library.
#[test]
fn a_save_during_the_check_reads_again() {
    let dir = library("whole-save");
    let mut app = empty_app(&dir);
    open(&mut app, &dir);
    let _ = app.send(AppMessage::Tick);
    edit(&mut app);
    let held = hold_work();
    open(&mut app, &dir);
    answer(&mut app, Answer::DontSave);
    assert!(app.save(), "{}", app.alerts.status());
    let _ = app.send(AppMessage::Tick);
    assert!(app.run_held_work(1), "the save");
    assert!(app.run_held_work(0));
    assert_eq!(app.alerts.status(), "Checking Linked.ron");
    assert_eq!(held.len(), 1);
    assert!(app.run_held_work(0));
    assert!(is_open(&app, &dir));
    while app.run_held_work(0) {}
    drop(held);
    let kinds = app.current_patch().modules;
    assert!(kinds.iter().any(|module| module.kind.starts_with("loom.filter.svf")));

    // The item, with other audio, while the patch is opened again.
    let other = dir.join("other.wav");
    write_wav(&other, 1, 48_000, 480, 0.5);
    let module = sampler(&app);
    load(&mut app, module, 0, &other);
    edit(&mut app);
    let before = app.session.id;
    let held = hold_work();
    open(&mut app, &dir);
    answer(&mut app, Answer::DontSave);
    assert_eq!(held.len(), 1);
    fake::answer_save(Some(dir.join("Sampler.ron")));
    let _ = app.send(AppMessage::SaveToLibrary(2));
    if app.overlays.question.is_some() {
        answer(&mut app, Answer::Replace);
    }
    assert!(app.run_held_work(1), "the save");
    assert!(app.run_held_work(0));
    assert_eq!(held.len(), 1, "checked again");
    assert!(app.run_held_work(0));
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
    let stop = Arc::clone(&app.checks.waiting.as_ref().unwrap().stop);
    app.after_discard(AfterDiscard::OpenPath(dir.join("Outer.ron")));
    let _ = app.send(AppMessage::Tick);
    assert!(stop.load(Ordering::Relaxed));
    assert_eq!(held.len(), 2);
    assert!(app.run_held_work(0));
    assert!(app.checks.is_waiting(), "the first answer is for nothing now");
    assert!(app.run_held_work(0));
    assert_eq!(app.session.document.file(), Some(&*dir.join("Outer.ron")));

    for next in [AfterDiscard::New, AfterDiscard::Close] {
        let mut app = empty_app(&dir);
        open(&mut app, &dir);
        let stop = Arc::clone(&app.checks.waiting.as_ref().unwrap().stop);
        app.after_discard(next);
        let _ = app.send(AppMessage::Tick);
        assert!(stop.load(Ordering::Relaxed));
        assert!(!app.checks.is_waiting());
    }
}

/// While a question is open, an open that is ready waits for its answer.
#[test]
fn an_open_waits_for_a_question() {
    let dir = library("whole-question");
    let mut app = empty_app(&dir);
    edit(&mut app);
    let held = hold_work();
    open(&mut app, &dir);
    answer(&mut app, Answer::DontSave);
    app.after_discard(AfterDiscard::New);
    assert!(app.run_held_work(0));
    assert!(!is_open(&app, &dir));
    answer(&mut app, Answer::Cancel);
    assert!(is_open(&app, &dir));
    drop(held);
}

/// Opens, adds, and swaps that wait for a check that does not end go on after 30
/// seconds. What was not read keeps the stored copy, with its message.
#[test]
fn a_check_that_does_not_end_is_not_waited_for() {
    let dir = library("whole-limit");
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    ui.app_mut()
        .after_discard(AfterDiscard::OpenPath(dir.join("Linked.ron")));
    ui.deliver(AppMessage::Tick);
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
    assert_eq!(tiles(ui.app(), &ModulePath::root()), 0);
    ui.wake_after(Duration::from_millis(30_100));
    assert_eq!(tiles(ui.app(), &ModulePath::root()), 1);
    drop(held);
}

/// An added item waits for the check, then for a drag to end.
#[test]
fn an_added_item_waits_for_the_check_and_a_drag() {
    let dir = library("whole-insert");
    let mut app = empty_app(&dir);
    let held = hold_work();
    insert(&mut app, &dir);
    assert_eq!(app.alerts.status(), "Checking Outer");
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
            assert_eq!(app.alerts.status(), "Outer was not added: the place for it is gone");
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
        let _ = app.send(AppMessage::SwapSlot {
            slot: 9,
            to: SwapTarget::Library("Part.ron".to_string()),
        });
        assert_eq!(app.alerts.status(), "Checking Part");
        assert_eq!(held.len(), 1);
        if gone {
            app.dissolve_slot(9);
        } else {
            let _ = app.send(AppMessage::Canvas(CanvasEvent::GestureStart));
        }
        assert!(app.run_held_work(0));
        if gone {
            assert_eq!(app.alerts.status(), "Part was not put in: its slot is gone");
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
    assert!(app.checks.is_waiting());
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
        item.modules.push(loom_patch::PatchModule::new(3, "loom.filter.svf@1"));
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
    ui.app_mut().after_discard(AfterDiscard::OpenPath(path));
    ui.deliver(AppMessage::Tick);
    let checking = "Checking Linked.ron";
    assert_eq!(ui.app().alerts.status(), checking);
    assert_eq!(spoken(&mut ui).unwrap().0, checking);
    let texts = ui.shown_texts(loom_ui::Layer::Panels);
    assert!(texts.iter().any(|(text, _)| text == checking), "{texts:?}");
    let reply = serde_json::to_string(&ui.app().ui_snapshot()).unwrap();
    assert!(reply.contains(checking));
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
    assert_eq!(ui.app().alerts.status(), "Checking Outer");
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
    let preferences = dir.join("preferences.ron");
    let mut app = empty_app(&dir);
    let mut saved = app.rig.store.saved().clone();
    saved.library = Some(dir.0.clone());
    app.rig.store = crate::preferences::Store::at(Some(preferences.clone()));
    app.rig.store.save(saved).unwrap();
    let mut args = crate::tests::app_args();
    args.test_modules = true;
    args.patch = Some(dir.join("Linked.ron"));
    args.devices.preferences = Some(preferences);
    args.control.control_script = Some(dir.join("none.jsonl"));
    let held = hold_work();
    let app = App::new(args);
    assert!(is_open(&app, &dir));
    let notes = app.session.document.load_notes();
    assert!(
        notes
            .iter()
            .any(|note| note.to_string() == "Updated from the library: Sampler."),
        "{notes:?}"
    );
    drop(held);
}
