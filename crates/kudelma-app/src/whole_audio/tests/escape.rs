//! Escape cancels what waits for a look or a check (module-data.md, Escape).

use super::looking::status;
use super::*;
use crate::FileAction;
use crate::dialogs::fake::HeldWork;
use crate::learn;
use crate::ui_test::key_pressed;
use kudelma_ui_core::{Key, Modifiers};

/// A window over a patch with one sub-patch, `Sampler`, and an open of `Linked.ron` that
/// waits for its look. Its work is held back.
fn waiting(dir: &TempDir) -> (Ui, HeldWork) {
    let mut app = app_with_library(&sampler_host(false, 1), &dir.0);
    let _ = app.send(AppMessage::Tick);
    let mut ui = Ui::with_app(app);
    let held = hold_work();
    ui.app_mut().open_path(&dir.join("Linked.ron"));
    ui.send(AppMessage::Tick);
    assert!(waits(&ui), "{}", status(&ui));
    (ui, held)
}

/// Whether an open waits.
fn waits(ui: &Ui) -> bool {
    ui.app().checks.open_waits()
}

/// Taps Escape.
fn escape(ui: &mut Ui) {
    ui.tap(Key::Escape, Modifiers::NONE);
}

/// What is said of `Linked.ron` then.
const NOT_OPENED: &str = "\"Linked.ron\" was not opened.";

/// Escape stops an open that waits for its look, and one that waits for its check. Its
/// work stops, and what that finds later is not used.
#[test]
fn escape_cancels_an_open() {
    for is_checked in [false, true] {
        let dir = library("escape-open");
        let (mut ui, held) = waiting(&dir);
        if is_checked {
            assert!(ui.run_held_work(0));
            assert_eq!(held.len(), 1, "the check");
        }
        let stop = is_checked.then(|| stop_of(ui.app().checks.open.as_ref()));
        let before = ui.app().session.id;
        escape(&mut ui);
        assert!(!waits(&ui));
        assert_eq!(status(&ui), NOT_OPENED);
        assert_eq!(spoken(&mut ui).unwrap().0, NOT_OPENED);
        assert!(stop.is_none_or(|stop| stop.load(Ordering::Relaxed)));
        while ui.run_held_work(0) {}
        assert_eq!(ui.app().session.id, before);
        assert_eq!(status(&ui), NOT_OPENED);
        drop(held);
    }
}

/// Where Escape has something else to do, the first one does that, and the open goes on.
/// The next one cancels.
#[test]
fn what_has_escape_comes_first() {
    let preferences = |ui: &mut Ui| ui.app_mut().toggle_preferences();
    let menu = |ui: &mut Ui| {
        ui.app_mut().rig.recent.remember(Path::new("Some.ron")).unwrap();
        ui.app_mut().open_recent(false);
    };
    let help = |ui: &mut Ui| {
        ui.app_mut().overlays.help = Some(crate::help::Help::shortcuts());
    };
    let field = |ui: &mut Ui| {
        let [authors, _] = crate::patch_info::text_fields();
        ui.focus(&authors);
    };
    let selection = |ui: &mut Ui| ui.app_mut().session.selection = [2].into_iter().collect();
    let learning = |ui: &mut Ui| {
        ui.send(AppMessage::Learn(learn::Message::Toggle));
    };
    let inside = |ui: &mut Ui| ui.app_mut().open_tile(2);
    type Opens<'a> = (&'a str, &'a dyn Fn(&mut Ui));
    let each: [Opens<'_>; 7] = [
        ("a panel", &preferences),
        ("a menu", &menu),
        ("help", &help),
        ("a field", &field),
        ("a selection", &selection),
        ("MIDI learn", &learning),
        ("a sub-patch", &inside),
    ];
    for (what, begin) in each {
        let dir = library("escape-first");
        let (mut ui, held) = waiting(&dir);
        begin(&mut ui);
        ui.send(AppMessage::Tick);
        escape(&mut ui);
        assert!(waits(&ui), "{what} has the first");
        let app = ui.app();
        assert!(app.no_overlay(), "{what}");
        assert!(app.session.selection.is_empty(), "{what}");
        assert!(!app.session.learn.is_on(), "{what}");
        assert!(app.session.level.is_root(), "{what}");
        assert!(!ui.text_field_focused(), "{what}");
        escape(&mut ui);
        assert!(!waits(&ui), "{what}: {}", status(&ui));
        assert_eq!(status(&ui), NOT_OPENED, "{what}");
        drop(held);
    }
}

/// The parts of the window that have the keys let them go first: each is left by the
/// first Escape, and the next one cancels.
#[test]
fn each_part_is_left_first() {
    let toolbar = |ui: &mut Ui| {
        let button = crate::toolbar::toolbar_id().with("file");
        ui.send(AppMessage::ToolbarFocus(Some(button)));
    };
    let inspector = |ui: &mut Ui| ui.focus(&crate::patch_info::tags_part());
    let outline = |ui: &mut Ui| {
        ui.tap(Key::Character('o'), Modifiers::NONE);
    };
    let pane = |ui: &mut Ui| {
        ui.send(AppMessage::TogglePane);
        let _ = ui.redraw();
        ui.send(AppMessage::EnterPane { back: false });
    };
    type Enters<'a> = (&'a str, &'a dyn Fn(&mut Ui));
    let each: [Enters<'_>; 4] = [
        ("the toolbar", &toolbar),
        ("the inspector", &inspector),
        ("the outline", &outline),
        ("the Panel pane", &pane),
    ];
    for (what, enter) in each {
        let dir = library("escape-part");
        let (mut ui, held) = waiting(&dir);
        enter(&mut ui);
        let _ = ui.redraw();
        let focused = ui.runtime().focused().cloned();
        assert!(focused.is_some(), "{what} has the keys");
        let mut taps = 0;
        while waits(&ui) && taps < 4 {
            escape(&mut ui);
            taps += 1;
            assert!(
                !waits(&ui) || ui.runtime().focused() != focused.as_ref() || taps < 2,
                "{what}"
            );
        }
        assert!(taps > 1, "{what} has the first");
        assert!(!waits(&ui), "{what}");
        assert_eq!(status(&ui), NOT_OPENED, "{what}");
        drop(held);
    }
}

/// A draft in a field goes first, also when the keys are elsewhere.
#[test]
fn a_draft_goes_first() {
    let dir = library("escape-draft");
    let (mut ui, held) = waiting(&dir);
    ui.app_mut().session.value_draft = Some(crate::controls::ValueDraft {
        of: crate::controls::Drafted::Value { module: 2, index: 0 },
        draft: kudelma_canvas::TypedDraft::new("1".to_string(), |_| Ok(())),
    });
    escape(&mut ui);
    assert!(waits(&ui));
    assert!(!ui.app().has_draft(), "it is dropped");
    escape(&mut ui);
    assert!(!waits(&ui));
    drop(held);
}

/// An Escape during a drag leaves the open alone.
#[test]
fn a_drag_goes_on() {
    let dir = library("escape-drag");
    let (mut ui, held) = waiting(&dir);
    ui.send(AppMessage::Canvas(CanvasEvent::GestureStart));
    escape(&mut ui);
    assert!(waits(&ui));
    ui.send(AppMessage::Canvas(CanvasEvent::GestureEnd));
    escape(&mut ui);
    assert!(!waits(&ui));
    drop(held);
}

/// One long press goes up one level and cancels nothing. Neither does Escape with
/// another key.
#[test]
fn a_held_escape_cancels_nothing() {
    let dir = library("escape-held");
    let (mut ui, held) = waiting(&dir);
    ui.app_mut().open_tile(2);
    ui.step(&[key_pressed(Key::Escape, false)]);
    assert!(ui.app().session.level.is_root());
    for _ in 0..3 {
        ui.step(&[key_pressed(Key::Escape, true)]);
    }
    ui.tap(Key::Escape, Modifiers::SHIFT);
    assert!(waits(&ui));
    drop(held);
}

/// With no open, Escape drops the item or part that was asked for last. The others go on.
#[test]
fn escape_drops_the_last_item_or_part() {
    let (dir, mut app) = slot_library("escape-parts");
    let held = hold_work();
    insert(&mut app, &dir);
    swap(&mut app, part("Part"));
    let mut ui = Ui::with_app(app);
    ui.app_mut().open_path(&dir.join("Linked.ron"));
    ui.send(AppMessage::Tick);
    for (said, left) in [
        (NOT_OPENED, 2),
        ("\"Part\" was not put in.", 1),
        ("\"Outer\" was not added.", 0),
    ] {
        escape(&mut ui);
        assert_eq!(status(&ui), said);
        assert_eq!(spoken(&mut ui).unwrap().0, said);
        assert_eq!(ui.app().checks.parts.len(), left);
        assert!(!waits(&ui));
    }
    let before = ui.app().current_patch();
    escape(&mut ui);
    while ui.run_held_work(0) {}
    assert_eq!(ui.app().current_patch(), before);
    drop(held);
}

/// A Quit that the open took back does not come back.
#[test]
fn a_quit_that_was_taken_back_stays_away() {
    let dir = library("escape-quit");
    let mut app = app_with_library(&sampler_host(false, 1), &dir.0);
    let module = sampler(&app);
    load(&mut app, module, 0, &kick(&dir));
    let mut ui = Ui::with_app(app);
    let held = hold_work();
    fake::answer_save(Some(dir.join("First.ron")));
    ui.send(AppMessage::SaveToLibrary(2));
    ui.send(AppMessage::File(FileAction::Close));
    if ui.app().overlays.question.is_some() {
        ui.send(AppMessage::Question(QuestionMessage::Answer(Answer::DontSave)));
    }
    assert_eq!(held.len(), 1, "it waits for the library");
    assert!(!ui.exited());
    ui.app_mut().open_path(&dir.join("Linked.ron"));
    ui.send(AppMessage::Tick);
    escape(&mut ui);
    assert!(!waits(&ui), "{}", status(&ui));
    while ui.run_held_work(0) {}
    ui.send(AppMessage::Tick);
    assert!(!ui.exited());
    assert!(!ui.app_mut().take_back_quit(), "none waits");
    drop(held);
}

/// An open that waits for the save of the other patch is not stopped: that is written.
#[test]
fn an_open_after_a_save_goes_on() {
    let dir = library("escape-save");
    let mut app = app_with_library(&sampler_host(false, 1), &dir.0);
    let module = sampler(&app);
    load(&mut app, module, 0, &kick(&dir));
    let mut ui = Ui::with_app(app);
    let held = hold_work();
    ui.app_mut().open_path(&dir.join("Linked.ron"));
    ui.send(AppMessage::Tick);
    fake::answer_save(Some(dir.join("Song.ron")));
    while ui.app().overlays.question.is_none() {
        assert!(ui.run_held_work(0));
    }
    ui.send(AppMessage::Question(QuestionMessage::Answer(Answer::Save)));
    assert!(ui.app().saves.next().is_some(), "{}", status(&ui));
    escape(&mut ui);
    assert!(waits(&ui));
    // An item that says that Escape drops it is dropped meanwhile.
    ui.app_mut()
        .insert_library_item(&outer(&dir), false, BrowserPlacement::Pointer(Point::new(0.0, 0.0)));
    ui.send(AppMessage::Tick);
    assert_eq!(status(&ui), r#"Checking "Outer". Press Escape to cancel."#);
    escape(&mut ui);
    assert_eq!(status(&ui), "\"Outer\" was not added.");
    assert!(waits(&ui));
    assert!(ui.run_held_work(0));
    while ui.run_held_work(0) {}
    assert!(is_open(ui.app(), &dir), "{}", status(&ui));
    drop(held);
}

/// The warnings of the start are said beside it when its patch is cancelled.
#[test]
fn the_warnings_of_the_start_are_said_again() {
    let dir = library("escape-start");
    let (mut ui, held) = waiting(&dir);
    ui.app_mut().start_notes = Some((dir.join("Linked.ron"), "A warning.".to_string()));
    escape(&mut ui);
    assert_eq!(status(&ui), format!("{NOT_OPENED} A warning."));
    assert!(ui.app().start_notes.is_none());
    drop(held);

    // And when it is refused.
    let (mut ui, held) = waiting(&dir);
    ui.app_mut().start_notes = Some((dir.join("Linked.ron"), "A warning.".to_string()));
    let limit = ui.app().check_deadline().expect("the 30 seconds").message;
    ui.app().clock.advance(LIMIT);
    ui.send(limit);
    let said = status(&ui);
    assert!(said.contains("took too long") && said.ends_with("A warning."), "{said}");
    assert!(ui.app().start_notes.is_none());
    drop(held);
}
