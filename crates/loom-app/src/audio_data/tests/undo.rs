//! Audio in the undo history (undo.md, Memory).

use super::*;
use crate::ui_test::Ui;

/// The bytes of [`kick`]'s audio.
const KICK: usize = 57_600 * 2 * 4;

/// Applies a limit of `limit` bytes to the undo history's audio.
fn limit(app: &mut App, limit: usize) {
    app.session.audio.limited = None;
    app.limit_undo_audio(limit);
}

/// Deletes a module, as a step.
fn delete(app: &mut App, module: ModuleId) {
    app.edit(|app| {
        app.delete_modules(&[module.0]);
    });
}

/// Only what the history alone holds counts, so audio that still plays is
/// free. The audio last needed longest ago goes first, and Undo says what it
/// cannot bring back and undoes the rest.
#[test]
fn the_oldest_audio_goes_first() {
    let dir = TempDir::new("undo-oldest");
    let (mut app, module) = app_with_module();
    let mut loads = Vec::new();
    for _ in 0..3 {
        load(&mut app, module, 0, &kick(&dir));
        loads.push(buffer(&app, module, 0).unwrap());
    }
    // The history alone holds two of the three.
    limit(&mut app, 2 * KICK);
    assert!(!app.alerts.status().contains("Undo memory"), "{}", app.alerts.status());
    limit(&mut app, 2 * KICK - 1);
    let sentence = "Undo memory is full: \"load audio file into Test Data\" can no longer be undone";
    assert!(app.alerts.status().ends_with(sentence), "{}", app.alerts.status());
    // The newest step needs the second load, which is there.
    assert_eq!(
        app.undo_hint().unwrap(),
        "Undo: load audio file into Test Data",
        "this one can be undone"
    );
    app.undo();
    assert!(Arc::ptr_eq(&buffer(&app, module, 0).unwrap(), &loads[1]));
    // The step before needs the first, which is gone: the audio stays.
    assert_eq!(
        app.undo_hint().unwrap(),
        format!("Undo: load audio file into Test Data. {sentence}")
    );
    app.undo();
    assert_eq!(app.alerts.status(), sentence);
    assert!(Arc::ptr_eq(&buffer(&app, module, 0).unwrap(), &loads[1]));
    // The first step takes it back to no audio, as it was.
    app.undo();
    assert_eq!(buffer(&app, module, 0), None);
    assert!(app.unsaved(), "a lost step was crossed");
    // Redo brings back what is still there.
    app.redo();
    assert_eq!(buffer(&app, module, 0), None, "the first load is gone");
    app.redo();
    assert!(Arc::ptr_eq(&buffer(&app, module, 0).unwrap(), &loads[1]));
    app.redo();
    assert!(Arc::ptr_eq(&buffer(&app, module, 0).unwrap(), &loads[2]));
}

/// The newest step with audio keeps it, whatever its size.
#[test]
fn the_newest_audio_stays() {
    let dir = TempDir::new("undo-newest");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    delete(&mut app, module);
    limit(&mut app, 0);
    app.undo();
    assert!(Arc::ptr_eq(&buffer(&app, module, 0).unwrap(), &audio));
}

/// A deleted module comes back without audio that was dropped and is in no
/// file, and Undo says so.
#[test]
fn a_deleted_module_comes_back_silent() {
    let dir = TempDir::new("undo-silent");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    delete(&mut app, module);
    let other = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    for _ in 0..2 {
        load(&mut app, other, 0, &kick(&dir));
    }
    limit(&mut app, KICK);
    let sentence = "Undo memory is full: undoing \"delete Test Data\" will not bring back its audio";
    assert!(app.alerts.status().ends_with(sentence), "{}", app.alerts.status());
    app.undo();
    app.undo();
    app.undo();
    assert_eq!(app.alerts.status(), sentence);
    assert!(app.session.controller.graph().node(module).is_some());
    assert_eq!(rows(&mut app, module)[0].0, "No audio");
}

/// Dropped audio that a file holds is loaded from it again: the step keeps
/// the name, a save in between leaves the file, and the name survives a save
/// before the audio is back.
#[test]
fn dropped_audio_comes_back_from_its_file() {
    let dir = TempDir::new("undo-file");
    let path = saved_song(&dir, "Song.ron");
    let mut app = app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    delete(&mut app, ModuleId(6));
    let other = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    for _ in 0..2 {
        load(&mut app, other, 0, &kick(&dir));
    }
    limit(&mut app, KICK);
    assert!(!app.alerts.status().contains("Undo memory"), "{}", app.alerts.status());
    assert!(app.save());
    let file = dir.join("Song.audio/a-6-audio.1.wav");
    assert!(file.is_file(), "Undo still needs it");
    for _ in 0..3 {
        app.undo();
    }
    assert!(app.save(), "before the audio is back");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("Song.audio/a-6-audio.1.wav"), "{text}");
    let _ = app.send(AppMessage::Tick);
    assert_eq!(buffer(&app, ModuleId(6), 0).unwrap().frames(), 57_600);
}

/// A file that went meanwhile: the module comes back with the name it had.
#[test]
fn a_dropped_step_whose_file_is_gone_keeps_the_name() {
    let dir = TempDir::new("undo-gone");
    let path = saved_song(&dir, "Song.ron");
    let mut app = app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    delete(&mut app, ModuleId(6));
    let other = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    for _ in 0..2 {
        load(&mut app, other, 0, &kick(&dir));
    }
    limit(&mut app, KICK);
    std::fs::remove_file(dir.join("Song.audio/a-6-audio.1.wav")).unwrap();
    for _ in 0..3 {
        app.undo();
    }
    let _ = app.send(AppMessage::Tick);
    assert_eq!(rows(&mut app, ModuleId(6))[0].0, "No audio");
    assert!(app.save());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("Song.audio/a-6-audio.1.wav"), "{text}");
}

/// The same audio in 30 steps counts once, and is dropped at once from all of
/// them. Only the step that needs it says so.
#[test]
fn thirty_steps_count_shared_audio_once() {
    let dir = TempDir::new("undo-shared");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    for index in 0..30 {
        app.edit(|app| {
            let _ = app.session.controller.set_label(module, Some(format!("take {index}")));
            app.commit();
        });
    }
    limit(&mut app, 0);
    assert!(!app.alerts.status().contains("Undo memory"), "it still plays");
    delete(&mut app, module);
    limit(&mut app, KICK);
    assert!(!app.alerts.status().contains("Undo memory"), "{}", app.alerts.status());
    let other = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    for _ in 0..2 {
        load(&mut app, other, 0, &kick(&dir));
    }
    limit(&mut app, KICK);
    let lost = app.alerts.status().matches("Undo memory").count();
    assert_eq!(lost, 1, "{}", app.alerts.status());
    let audio = app.session.edits.history.holds_audio();
    assert!(audio, "the newest stays");
}

/// Undo of a load needs room for a command. With none it changes nothing,
/// keeps the step, and does not run by itself later.
#[test]
fn undo_waits_for_room_in_the_command_queue() {
    let dir = TempDir::new("undo-queue");
    let (mut app, module, tape) = stepped_app(4);
    load(&mut app, module, 0, &kick(&dir));
    tape.step(64);
    let audio = buffer(&app, module, 0).unwrap();
    while app.session.controller.set_running(false).is_ok() {}
    let name = undo_name(&app);
    app.undo();
    assert_eq!(
        app.alerts.status(),
        "Cannot undo load audio file into Test Data: the audio engine is still busy with earlier edits. Try again"
    );
    assert_eq!(undo_name(&app), name);
    assert!(Arc::ptr_eq(&buffer(&app, module, 0).unwrap(), &audio));
    tape.step(64);
    let _ = app.send(AppMessage::Tick);
    assert!(Arc::ptr_eq(&buffer(&app, module, 0).unwrap(), &audio), "no retry");
    app.undo();
    assert_eq!(buffer(&app, module, 0), None);
}

/// The toolbar's hover text says what Undo will not bring back.
#[test]
fn the_toolbar_names_a_lost_step() {
    let dir = TempDir::new("undo-toolbar");
    let (mut app, module) = app_with_module();
    for _ in 0..3 {
        load(&mut app, module, 0, &kick(&dir));
    }
    limit(&mut app, KICK);
    app.undo();
    let mut ui = Ui::with_app(app);
    ui.redraw();
    let hint = ui.app().undo_hint().unwrap();
    assert!(hint.contains("can no longer be undone"), "{hint}");
}

/// A part that a slot holds and does not play keeps its audio with the patch.
/// Once the slot is deleted it counts for the history like the rest, and Undo
/// says when the part comes back without it.
#[test]
fn a_held_part_counts_once_its_slot_is_gone() {
    let dir = TempDir::new("undo-held");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let _ = app.send(AppMessage::MakeSlot {
        module: module.0,
        role: "loom.role.source".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(module).unwrap();
    let swap = |app: &mut App, kind: &str| {
        let _ = app.send(AppMessage::SwapSlot {
            slot: slot.0,
            to: crate::slots::SwapTarget::Module(kind.to_string()),
        });
        app.finish_all_fades();
    };
    swap(&mut app, "loom.osc.sine@1");
    limit(&mut app, 0);
    assert!(!app.alerts.status().contains("Undo memory"), "the patch holds it");
    delete(&mut app, slot);
    let other = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    for _ in 0..2 {
        load(&mut app, other, 0, &kick(&dir));
    }
    limit(&mut app, KICK);
    for _ in 0..3 {
        app.undo();
    }
    let said = app.alerts.status();
    assert!(said.contains("will not bring back its audio"), "{said}");
    swap(&mut app, "test.data@1");
    let part = app.session.hierarchy.part_of_slot(slot).unwrap();
    assert_eq!(buffer(&app, part, 0), None);
}
