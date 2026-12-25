//! Audio in the undo history (undo.md, Memory).

use super::clipboard::{paste, taken};
use super::*;
use crate::ui_test::Ui;
use kudelma_core::{data_index, param};
use kudelma_modules::{filter, osc, test_modules};

/// The bytes of [`kick`]'s audio.
const KICK: usize = 57_600 * 2 * 4;

/// Applies a limit of `limit` bytes to the undo history's audio.
fn limit(app: &mut App, limit: usize) {
    app.session.audio.limited = None;
    app.limit_undo_audio(limit);
}

/// Deletes a module, as a step.
fn delete(app: &mut App, module: ModuleId) {
    delete_all(app, &[module]);
}

/// Deletes modules, as one step.
fn delete_all(app: &mut App, modules: &[ModuleId]) {
    let ids: Vec<u32> = modules.iter().map(|module| module.0).collect();
    app.edit(|app| {
        app.delete_modules(&ids);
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
    let size = super::encoded::size(&app, module);
    limit(&mut app, 2 * size);
    assert!(!app.alerts.status().contains("Undo memory"), "{}", app.alerts.status());
    limit(&mut app, 2 * size - 1);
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

/// The app keeps the history within 256 MB by itself, after each message. With
/// a smaller limit, the load that passes it says what Undo lost.
#[test]
fn the_app_applies_the_limit() {
    let dir = TempDir::new("undo-limit");
    let (mut app, module) = app_with_module();
    assert_eq!(app.session.audio.undo_limit, 256_000_000);
    app.session.audio.undo_limit = 2 * KICK - 1;
    for _ in 0..2 {
        load(&mut app, module, 0, &kick(&dir));
        assert!(!app.alerts.status().contains("Undo memory"), "{}", app.alerts.status());
    }
    load(&mut app, module, 0, &kick(&dir));
    let sentence = "Undo memory is full: \"load audio file into Test Data\" can no longer be undone";
    assert_eq!(
        app.alerts.status(),
        format!("Loaded \"kick.wav\" into \"Test Data\": 1.20 s, stereo, kept as 24 bits. {sentence}")
    );
    app.undo();
    let second = buffer(&app, module, 0).unwrap();
    app.undo();
    assert!(
        Arc::ptr_eq(&buffer(&app, module, 0).unwrap(), &second),
        "the first is gone"
    );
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
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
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
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    for _ in 0..2 {
        load(&mut app, other, 0, &kick(&dir));
    }
    limit(&mut app, KICK);
    assert!(!app.alerts.status().contains("Undo memory"), "{}", app.alerts.status());
    assert!(app.save_now());
    let file = dir.join("Song.audio/a-6-audio.1.flac");
    assert!(file.is_file(), "Undo still needs it");
    for _ in 0..3 {
        app.undo();
    }
    assert!(app.save_now(), "before the audio is back");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("Song.audio/a-6-audio.1.flac"), "{text}");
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
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    for _ in 0..2 {
        load(&mut app, other, 0, &kick(&dir));
    }
    limit(&mut app, KICK);
    std::fs::remove_file(dir.join("Song.audio/a-6-audio.1.flac")).unwrap();
    for _ in 0..3 {
        app.undo();
    }
    let _ = app.send(AppMessage::Tick);
    assert_eq!(rows(&mut app, ModuleId(6))[0].0, "Missing: a-6-audio.1.flac");
    assert!(app.save_now());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("Song.audio/a-6-audio.1.flac"), "{text}");
}

/// Audio that a step reads from its file again is not loaded when another file is there
/// by then. The message does not speak of opening the patch.
#[test]
fn a_dropped_step_whose_file_changed_says_so() {
    let dir = TempDir::new("undo-changed");
    let path = saved_song(&dir, "Song.ron");
    let mut app = app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    delete(&mut app, ModuleId(6));
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    for _ in 0..2 {
        load(&mut app, other, 0, &kick(&dir));
    }
    limit(&mut app, KICK);
    let file = dir.join("Song.audio/a-6-audio.1.flac");
    let longer = [std::fs::read(&file).unwrap(), vec![0]].concat();
    std::fs::write(&file, longer).unwrap();
    for _ in 0..3 {
        app.undo();
    }
    let _ = app.send(AppMessage::Tick);
    let said = app.alerts.status().to_string();
    let text = "\"a-6-audio.1.flac\" changed on the disk, so its audio was not loaded";
    assert!(said.contains(text), "{said}");
    assert_eq!(buffer(&app, ModuleId(6), 0), None);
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
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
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

/// Undo in a stack also needs room for the copies. With too little it changes
/// nothing in any copy, and the history stays.
#[test]
fn undo_in_a_stack_needs_room_for_the_copies() {
    let dir = TempDir::new("undo-queue-stack");
    let mut app = app_with_library(&sampler_host(false, 4), &dir.0);
    let module = sampler(&app);
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    let name = undo_name(&app);
    app.process(64);
    while app.session.controller.free_commands() > 1 {
        app.session.controller.set_running(false).unwrap();
    }
    app.undo();
    let busy = "the audio engine is still busy with earlier edits. Try again";
    assert!(app.alerts.status().ends_with(busy), "{}", app.alerts.status());
    assert_eq!(undo_name(&app), name);
    let copies = app.session.hierarchy.copies_of(module).to_vec();
    for id in copies.iter().map(|(id, _)| *id).chain([module]) {
        assert!(Arc::ptr_eq(&buffer(&app, id, 0).unwrap(), &audio));
    }
    app.process(64);
    app.undo();
    assert_eq!(buffer(&app, module, 0), None);
}

/// A value in a stack counts once for each copy.
#[test]
fn undo_of_a_value_in_a_stack_needs_room_for_the_copies() {
    let dir = TempDir::new("undo-queue-value");
    let output = "PatchModule(id: 2, kind: \"core.struct.output@1\"";
    let filter = format!("PatchModule(id: 3, kind: \"core.filter.multimode@2\", position: Some((0.0, 9.0))), {output}");
    let host = sampler_host(false, 4).replacen(output, &filter, 1);
    let mut app = app_with_library(&host, &dir.0);
    let inside = app.session.hierarchy.path_of(ModuleId(2));
    let module = app.session.hierarchy.id_at(&inside, 3).unwrap();
    assert_eq!(app.session.hierarchy.copies_of(module).len(), 3);
    let index = param!(filter::SVF, "cutoff").index();
    let cutoff = |app: &App| app.session.controller.graph().node(module).unwrap().params[index];
    let before = cutoff(&app);
    app.edit(|app| {
        app.session.controller.set_param(module, index, 300.0).unwrap();
        app.commit();
    });
    let name = undo_name(&app);
    for (free, undone) in [(3, false), (4, true)] {
        app.process(64);
        while app.session.controller.free_commands() > free {
            app.session.controller.set_running(false).unwrap();
        }
        app.undo();
        assert_eq!(cutoff(&app) == before, undone, "{}", app.alerts.status());
        assert_eq!(undo_name(&app) != name, undone);
    }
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
        role: "core.role.source".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(module).unwrap();
    let swap = |app: &mut App, kind: &str| {
        let _ = app.send(AppMessage::SwapSlot {
            slot: slot.0,
            to: crate::slots::SwapTarget::Module(kind.to_string()),
        });
        app.finish_all_fades();
    };
    swap(&mut app, &osc::OSCILLATOR.kind());
    limit(&mut app, 0);
    assert!(!app.alerts.status().contains("Undo memory"), "the patch holds it");
    delete(&mut app, slot);
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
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
    swap(&mut app, &test_modules::DATA.kind());
    let part = app.session.hierarchy.part_of_slot(slot).unwrap();
    assert_eq!(buffer(&app, part, 0), None);
}

/// A redo that would leave more audio than a patch may hold does everything
/// else, and says what is missing. This happens when the step before could not
/// take audio away. The step keeps the audio, for when there is room.
#[test]
fn a_step_never_fills_the_patch_past_its_limit() {
    let dir = TempDir::new("undo-full");
    let (mut app, module) = app_with_module();
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    load(&mut app, module, 0, &kick(&dir));
    app.session.edits.history.clear();
    let short = dir.join("short.wav");
    write_wav(&short, 2, 48_000, 9_600, 0.25);
    load(&mut app, module, 0, &short);
    load(&mut app, other, 0, &kick(&dir));
    app.undo();
    app.undo();
    // The short file is in no file of the patch, so it is gone.
    limit(&mut app, 0);
    app.redo();
    assert!(
        app.alerts.status().contains("can no longer be redone"),
        "{}",
        app.alerts.status()
    );
    let held = buffer(&app, module, 0).unwrap();
    assert_eq!(held.frames(), 57_600, "it keeps the long one");

    let step = "load audio file into Test Data 3";
    for bytes in [stereo_seconds(2.0), 2 * KICK as u64 - 1] {
        hold_at_most(&mut app, bytes);
        app.redo();
        let full = format!("Redo: {step}, without its audio ({})", Limit::Memory);
        assert_eq!(app.alerts.status(), full);
        assert_eq!(buffer(&app, other, 0), None);
        assert!(app.session.edits.history.redo_step().is_none(), "the step was taken");
        app.undo();
        assert_eq!(app.alerts.status(), format!("Undo: {step}"));
    }
    // With room all of it comes back, and a step back needs none.
    hold_at_most(&mut app, 2 * KICK as u64);
    app.redo();
    assert!(Arc::ptr_eq(buffer(&app, module, 0).as_ref().unwrap(), &held));
    assert_eq!(buffer(&app, other, 0).unwrap().frames(), 57_600);
    hold_at_most(&mut app, 1);
    app.undo();
    assert_eq!(buffer(&app, other, 0), None);
}

/// Audio that came in after a delete may take the room the deleted module had, with
/// no step of its own. Undo brings the module back without its audio, also when a
/// file holds it: a file that a patch names counts as audio. The step keeps it.
#[test]
fn undo_brings_a_module_back_when_a_file_took_the_room() {
    let dir = TempDir::new("undo-room-taken");
    let path = saved_song(&dir, "Song.ron");
    let mut app = app();
    app.replace(Source::File(&path));
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    let _ = app.send(AppMessage::Tick);
    app.session.edits.history.clear();
    let held = buffer(&app, ModuleId(6), 0).unwrap();
    delete(&mut app, ModuleId(6));
    hold_at_most(&mut app, stereo_seconds(2.0));
    // As a named file arrives: no edit.
    app.session
        .controller
        .set_data(other, 0, SlotData::Buffer(Arc::clone(&held)))
        .unwrap();
    app.undo();
    let status = format!("Undo: delete Test Data, without its audio ({})", Limit::Memory);
    assert_eq!(app.alerts.status(), status);
    let _ = app.send(AppMessage::Tick);
    assert_eq!(buffer(&app, ModuleId(6), 0), None);
    assert_eq!(app.audio_count().amounts.places, 1);
    assert_eq!(buffer(&app, other, 0), Some(Arc::clone(&held)));
    app.redo();
    hold_at_most(&mut app, stereo_seconds(10.0));
    app.undo();
    let back = buffer(&app, ModuleId(6), 0).expect("it comes back when there is room");
    assert!(back.same_source(&held));
}

/// A song with audio in module 6, and the same audio in a second module, as a named file
/// arrives. Module 6 is deleted, as a step.
fn deleted_beside_another(path: &Path) -> (App, ModuleId) {
    let mut app = app();
    app.replace(Source::File(path));
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    let _ = app.send(AppMessage::Tick);
    app.session.edits.history.clear();
    let held = buffer(&app, ModuleId(6), 0).unwrap();
    delete(&mut app, ModuleId(6));
    let held = SlotData::Buffer(held);
    app.session.controller.set_data(other, 0, held).unwrap();
    (app, other)
}

/// After an undo that left audio out for each hard limit, the patch saves, and what was
/// saved opens. With room again, redo and undo bring the audio back.
#[test]
fn a_patch_without_the_audio_of_an_undo_opens() {
    for case in 0..3 {
        let dir = TempDir::new("undo-left-out-opens");
        let song = saved_song(&dir, "Song.ron");
        let (mut app, other) = deleted_beside_another(&song);
        let now = app.audio_count().amounts;
        let room = app.session.audio.store.limits;
        let (why, limits) = [
            (
                Limit::Files,
                Limits {
                    files: now.files,
                    ..room
                },
            ),
            (
                Limit::Memory,
                Limits {
                    originals: now.originals,
                    ..room
                },
            ),
            (
                Limit::Places,
                Limits {
                    places: now.places,
                    ..room
                },
            ),
        ][case];
        app.session.audio.store.limits = limits;
        app.undo();
        let said = format!("Undo: delete Test Data, without its audio ({why})");
        assert_eq!(app.alerts.status(), said);
        let copy = dir.join("Copy.ron");
        assert!(app.write_to(copy.clone()), "{}", app.alerts.status());

        let mut opened = super::app();
        opened.session.audio.store.limits = limits;
        opened.open_path(&copy);
        let _ = opened.send(AppMessage::Tick);
        assert_eq!(opened.session.document.file(), Some(&*copy), "{why}");
        assert_eq!(buffer(&opened, ModuleId(6), 0), None);
        assert_eq!(buffer(&opened, other, 0).unwrap().frames(), 57_600);

        app.session.audio.store.limits = room;
        app.redo();
        app.undo();
        assert_eq!(buffer(&app, ModuleId(6), 0).unwrap().frames(), 57_600, "{why}");
    }
}

/// The file of audio that an undo left out stays while a step or the last copy holds the
/// audio. The next save after that deletes it.
#[test]
fn the_file_of_audio_that_undo_left_out_stays() {
    let dir = TempDir::new("undo-left-out-file");
    let song = saved_song(&dir, "Song.ron");
    let (mut app, _) = deleted_beside_another(&song);
    hold_at_most(&mut app, stereo_seconds(2.0));
    app.undo();
    assert_eq!(buffer(&app, ModuleId(6), 0), None);
    let file = song.with_file_name("Song.audio").join("a-6-audio.1.flac");
    let mut other = None;
    for _ in 0..2 {
        assert!(app.write_to(song.clone()), "{}", app.alerts.status());
        assert!(file.is_file(), "a step holds its audio");
        other = Some(listing(&dir.join("Song.audio")));
    }
    assert_eq!(other.unwrap().len(), 2, "and the other module has its own");
    // Memory drops the audio from the step, which then names the file.
    limit(&mut app, 0);
    assert!(app.write_to(song.clone()), "{}", app.alerts.status());
    assert!(file.is_file(), "a step names it");
    app.session.edits.history.clear();
    assert!(app.write_to(song.clone()), "{}", app.alerts.status());
    assert!(!file.exists());
}

/// The file of audio that an undo left out stays when the patch is opened again: a save
/// deletes only what the open patch used, or wrote.
#[test]
fn a_file_that_nothing_names_stays_after_an_open() {
    let dir = TempDir::new("undo-left-out-again");
    let song = saved_song(&dir, "Song.ron");
    let (mut app, _) = deleted_beside_another(&song);
    hold_at_most(&mut app, stereo_seconds(2.0));
    app.undo();
    assert!(app.write_to(song.clone()), "{}", app.alerts.status());
    let file = song.with_file_name("Song.audio").join("a-6-audio.1.flac");
    let mut again = super::app();
    for app in [&mut app, &mut again] {
        assert!(app.replace(Source::Empty), "{}", app.alerts.status());
        assert!(app.replace(Source::File(&song)), "{}", app.alerts.status());
        assert!(app.write_to(song.clone()), "{}", app.alerts.status());
        assert!(file.is_file());
    }
}

/// Of several sounds in one step, the first that fit come back, also after one
/// that does not. The step keeps the others, and brings them back when it is
/// gone over again with room.
#[test]
fn a_step_brings_back_the_audio_that_fits() {
    let dir = TempDir::new("undo-some");
    let (mut app, first) = app_with_module();
    let others = [0; 2].map(|_| app.session.controller.add_module(&test_modules::DATA).unwrap());
    app.commit();
    let short = dir.join("short.wav");
    write_wav(&short, 2, 48_000, 9_600, 0.25);
    let modules = [first, others[0], others[1]];
    for (module, path) in modules.into_iter().zip([kick(&dir), kick(&dir), short]) {
        load(&mut app, module, 0, &path);
    }
    app.session.edits.history.clear();
    let held = modules.map(|module| buffer(&app, module, 0).unwrap());
    app.session.edits.history.mark_saved();
    delete_all(&mut app, &modules);
    // Room for one kick and the short file.
    hold_at_most(&mut app, stereo_seconds(1.5));
    app.undo();
    let status = app.alerts.status().to_string();
    let why = format!("without some of its audio ({})", Limit::Memory);
    assert!(status.starts_with("Undo: delete") && status.ends_with(&why), "{status}");
    let now = modules.map(|module| buffer(&app, module, 0));
    assert_eq!(now, [Some(Arc::clone(&held[0])), None, Some(Arc::clone(&held[2]))]);
    assert!(app.unsaved(), "it is not the patch that was saved");
    app.redo();
    assert!(
        modules
            .iter()
            .all(|&id| app.session.controller.graph().node(id).is_none())
    );
    hold_at_most(&mut app, stereo_seconds(10.0));
    app.undo();
    assert_eq!(modules.map(|module| buffer(&app, module, 0)), held.map(Some));
}

/// A place in the history may stand for a patch with the audio and for one
/// without it. Once a step was applied short, coming back to the place of the
/// last save does not make the patch a saved one.
#[test]
fn a_patch_saved_without_its_audio_is_not_saved_with_it() {
    let dir = TempDir::new("undo-short-saved");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    app.session.edits.history.clear();
    delete(&mut app, module);
    hold_at_most(&mut app, stereo_seconds(1.0));
    app.undo();
    assert_eq!(buffer(&app, module, 0), None);
    let song = dir.join("Song.ron");
    assert!(app.write_to(song), "{}", app.alerts.status());
    assert!(!app.unsaved(), "the file is the patch as it is");
    app.redo();
    hold_at_most(&mut app, stereo_seconds(10.0));
    app.undo();
    assert!(buffer(&app, module, 0).is_some());
    assert!(app.unsaved(), "the file has no audio");
}

/// Two slots that hold one load, cut in two ways, each come back with their own
/// slice points: from a step that did not fit, and from one that memory dropped.
#[test]
fn each_slot_keeps_its_own_slice_points() {
    let dir = TempDir::new("undo-slices");
    let path = saved_song(&dir, "Song.ron");
    for dropped in [false, true] {
        let mut app = app();
        app.replace(Source::File(&path));
        let _ = app.send(AppMessage::Tick);
        let first = ModuleId(6);
        let [second, third] = [0; 2].map(|_| app.session.controller.add_module(&test_modules::DATA).unwrap());
        app.commit();
        let held = buffer(&app, first, 0).unwrap();
        let cuts = [(first, vec![10, 20]), (second, vec![]), (third, vec![30])];
        for (module, slices) in &cuts {
            let cut = Arc::new(held.with_slices(slices.clone()));
            app.session
                .controller
                .set_data(*module, 0, SlotData::Buffer(cut))
                .unwrap();
        }
        drop(held);
        app.session.edits.history.clear();
        delete_all(&mut app, &cuts.each_ref().map(|(module, _)| *module));
        if dropped {
            // A newer step with audio, so memory drops the older.
            let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
            app.commit();
            load(&mut app, other, 0, &kick(&dir));
            delete(&mut app, other);
            limit(&mut app, KICK);
            app.undo();
            app.undo();
        } else {
            hold_at_most(&mut app, stereo_seconds(1.0));
        }
        app.undo();
        if dropped {
            assert_eq!(app.alerts.status(), "Undo: delete 3 modules");
            for (module, slices) in &cuts {
                let graph = app.session.controller.graph();
                let file = graph.node(*module).and_then(|node| node.data(0)?.file().cloned());
                assert_eq!(&file.expect("its file's name").slices, slices);
            }
        } else {
            let status = app.alerts.status();
            assert!(status.contains(", without its audio ("), "{status}");
            app.redo();
            hold_at_most(&mut app, stereo_seconds(10.0));
            app.undo();
        }
        for _ in 0..4 {
            let _ = app.send(AppMessage::Tick);
        }
        for (module, slices) in &cuts {
            let back = buffer(&app, *module, 0).expect("it loads when there is room");
            assert_eq!(back.source_slices(), &slices[..]);
        }
    }
}

/// Audio that is left out of a part that comes back stays in a part that has
/// it now.
#[test]
fn a_held_part_keeps_the_audio_that_another_goes_without() {
    let dir = TempDir::new("undo-held-shared");
    let (mut app, module) = app_with_module();
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    load(&mut app, module, 0, &kick(&dir));
    load(&mut app, other, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    let file = buffer(&app, other, 0).unwrap();
    app.session.controller.set_data(other, 0, SlotData::Empty).unwrap();
    let _ = app.send(AppMessage::MakeSlot {
        module: module.0,
        role: "core.role.source".to_string(),
    });
    let first = app.session.hierarchy.slot_of_part(module).unwrap();
    let swap = |app: &mut App, slot: ModuleId, kind: &str| {
        let _ = app.send(AppMessage::SwapSlot {
            slot: slot.0,
            to: crate::slots::SwapTarget::Module(kind.to_string()),
        });
        app.finish_all_fades();
    };
    swap(&mut app, first, &osc::OSCILLATOR.kind());
    app.session.selection = [first.0].into();
    let text = taken(&mut app, App::copy);
    let second = paste(&mut app, &text);
    assert_ne!(second, first);
    assert_eq!(places_of(&app, &audio), 2, "both hold it");
    delete(&mut app, second);
    hold_at_most(&mut app, stereo_seconds(3.0));
    // As a named file arrives: no edit.
    app.session
        .controller
        .set_data(other, 0, SlotData::Buffer(Arc::clone(&file)))
        .unwrap();
    app.undo();
    let status = app.alerts.status().to_string();
    let why = format!(", without its audio ({})", Limit::Memory);
    assert!(status.ends_with(&why), "{status}");
    assert_eq!(places_of(&app, &audio), 1);
    assert!(app.unsaved());
    // The step back and forth again finds room, and gives it to both.
    app.redo();
    assert_eq!(places_of(&app, &audio), 1, "the first still has it");
    hold_at_most(&mut app, stereo_seconds(10.0));
    app.undo();
    assert_eq!(places_of(&app, &audio), 2);
    app.redo();
    hold_at_most(&mut app, stereo_seconds(3.0));
    app.undo();
    hold_at_most(&mut app, stereo_seconds(10.0));
    for (slot, has) in [(first, true), (second, false)] {
        swap(&mut app, slot, &test_modules::DATA.kind());
        let part = app.session.hierarchy.part_of_slot(slot).unwrap();
        assert_eq!(buffer(&app, part, 0).is_some(), has, "slot {}", slot.0);
    }
}

/// Audio that several modules share comes back to all of them or to none.
#[test]
fn shared_audio_comes_back_whole_or_not_at_all() {
    let dir = TempDir::new("undo-shared");
    let (mut app, first) = app_with_module();
    let second = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    load(&mut app, first, 0, &kick(&dir));
    let audio = buffer(&app, first, 0).unwrap();
    app.session
        .controller
        .set_data(second, 0, SlotData::Buffer(Arc::clone(&audio)))
        .unwrap();
    app.session.edits.history.clear();
    let modules = [first, second];
    delete_all(&mut app, &modules);
    // Room for one place.
    hold_at_most(&mut app, stereo_seconds(2.0));
    app.undo();
    assert_eq!(modules.map(|module| buffer(&app, module, 0)), [None, None]);
    app.redo();
    hold_at_most(&mut app, stereo_seconds(2.4));
    app.undo();
    let both = [Some(Arc::clone(&audio)), Some(audio)];
    assert_eq!(modules.map(|module| buffer(&app, module, 0)), both);
}

/// The message names the limit that the audio did not fit, also when all of
/// the step together is past another one.
#[test]
fn the_limit_that_is_named_is_the_one_in_the_way() {
    let dir = TempDir::new("undo-why");
    let (mut app, first) = app_with_module();
    let second = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    // Longer, but of less memory, as it is mono.
    let long = dir.join("long.wav");
    write_wav(&long, 1, 48_000, 96_000, 0.25);
    load(&mut app, first, 0, &kick(&dir));
    load(&mut app, second, 0, &long);
    let held = buffer(&app, second, 0).unwrap();
    assert!(held.bytes() < KICK);
    app.session.edits.history.clear();
    delete_all(&mut app, &[first, second]);
    hold_at_most(&mut app, KICK as u64 - 1);
    app.undo();
    let status = app.alerts.status().to_string();
    let why = format!("without some of its audio ({})", Limit::Memory);
    assert!(status.ends_with(&why), "{status}");
    assert_eq!(buffer(&app, first, 0), None);
    assert_eq!(buffer(&app, second, 0), Some(held));
}

/// What a step leaves out is said also when the step waits for room in the
/// command queue.
#[test]
fn a_step_that_waits_says_what_it_leaves_out() {
    let dir = TempDir::new("undo-short-queue");
    let (mut app, module, tape) = stepped_app(4);
    load(&mut app, module, 0, &kick(&dir));
    tape.step(64);
    delete(&mut app, module);
    tape.step(64);
    tape.step(64);
    hold_at_most(&mut app, stereo_seconds(1.0));
    while app.session.controller.set_running(false).is_ok() {}
    app.undo();
    assert!(app.session.retry_commit.is_some(), "it waits");
    assert_eq!(
        app.alerts.status(),
        format!("Undo: delete Test Data, without its audio ({})", Limit::Memory)
    );
    let waits = app
        .alerts
        .kept()
        .iter()
        .any(|kept| kept.text == crate::grid_edits::ENGINE_BUSY);
    assert!(waits, "the wait stays on screen");
}

/// Makes a slot that holds a part with `module`'s audio and plays another.
fn hold_in_slot(app: &mut App, module: ModuleId) -> ModuleId {
    let _ = app.send(AppMessage::MakeSlot {
        module: module.0,
        role: "core.role.source".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(module).unwrap();
    let _ = app.send(AppMessage::SwapSlot {
        slot: slot.0,
        to: crate::slots::SwapTarget::Module(osc::OSCILLATOR.kind()),
    });
    app.finish_all_fades();
    slot
}

/// A slot keeps what it has when the audio it had before is left out. What it
/// keeps counts, so audio that fits only without it is left out too.
#[test]
fn a_slot_that_keeps_its_audio_counts() {
    let dir = TempDir::new("undo-keeps");
    let (mut app, first) = app_with_module();
    let others = [0; 2].map(|_| app.session.controller.add_module(&test_modules::DATA).unwrap());
    app.commit();
    let long = dir.join("long.wav");
    write_wav(&long, 2, 48_000, 240_000, 0.25);
    load(&mut app, others[0], 0, &kick(&dir));
    load(&mut app, first, 0, &long);
    let audio = buffer(&app, others[0], 0).unwrap();
    let put = |app: &mut App, module: ModuleId| {
        app.session
            .controller
            .set_data(module, 0, SlotData::Buffer(Arc::clone(&audio)))
            .unwrap();
    };
    put(&mut app, others[1]);
    app.session.edits.history.clear();
    app.edit(|app| {
        put(app, first);
        app.delete_modules(&others.map(|module| module.0));
    });
    // Room for one place of the short sound, and not for the long one.
    hold_at_most(&mut app, stereo_seconds(1.9));
    app.undo();
    let status = app.alerts.status().to_string();
    let why = format!(", without its audio ({})", Limit::Memory);
    assert!(status.starts_with("Undo: ") && status.ends_with(&why), "{status}");
    assert_eq!(places_of(&app, &audio), 1);
    assert!(
        Arc::ptr_eq(&buffer(&app, first, 0).unwrap(), &audio),
        "the slot keeps it"
    );
    assert!(others.iter().all(|&other| buffer(&app, other, 0).is_none()));
}

/// A step that only names the files of its audio is refused when the patch would go
/// past its limit: what it names could not be left out and brought back.
#[test]
fn a_step_that_names_too_much_audio_is_refused() {
    let dir = TempDir::new("undo-named-room");
    let path = saved_song(&dir, "Song.ron");
    let mut app = app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    load(&mut app, other, 0, &kick(&dir));
    app.session.edits.history.clear();
    delete(&mut app, ModuleId(6));
    delete(&mut app, other);
    limit(&mut app, KICK);
    app.undo();
    app.redo();
    app.undo();
    assert!(
        !app.session.edits.history.undo_step().unwrap().holds_audio(),
        "memory dropped it"
    );
    hold_at_most(&mut app, stereo_seconds(2.0));
    app.undo();
    let status = format!("Cannot undo delete Test Data: {}", Limit::Memory);
    assert_eq!(app.alerts.status(), status);
    assert!(app.session.controller.graph().node(ModuleId(6)).is_none());
    hold_at_most(&mut app, stereo_seconds(10.0));
    app.undo();
    let _ = app.send(AppMessage::Tick);
    assert!(buffer(&app, ModuleId(6), 0).is_some());
}

/// The audio a step leaves is known before it runs, also when it goes without
/// some: here one sound comes back, one is left out of a module, and one is
/// left out of a part while another part keeps it.
#[test]
fn what_a_short_step_leaves_is_known_before() {
    let dir = TempDir::new("undo-short-said");
    let (mut app, module) = app_with_module();
    let others = [0; 2].map(|_| app.session.controller.add_module(&test_modules::DATA).unwrap());
    app.commit();
    let short = dir.join("short.wav");
    write_wav(&short, 2, 48_000, 9_600, 0.25);
    load(&mut app, module, 0, &kick(&dir));
    load(&mut app, others[0], 0, &kick(&dir));
    load(&mut app, others[1], 0, &short);
    let first = hold_in_slot(&mut app, module);
    app.session.selection = [first.0].into();
    let text = taken(&mut app, App::copy);
    let second = paste(&mut app, &text);
    delete_all(&mut app, &[second, others[0], others[1]]);
    hold_at_most(&mut app, stereo_seconds(1.5));
    let mut step = app.session.edits.history.undo_step().unwrap().clone();
    let left_out = app.leave_out_audio(&mut step, false).unwrap().unwrap();
    assert!(left_out.some);
    let said = in_order(app.places_after(&step, false, &mut |_| ()));
    app.undo();
    app.finish_all_fades();
    assert_eq!(said, places_now(&app));
    assert_eq!(said.len(), 2, "the part's sound and the short one");
    assert_eq!(app.audio_count().amounts.originals, stereo_seconds(1.4));
}

/// An undo may fill the patch while a file loads. The file is then refused
/// when it arrives.
#[test]
fn a_file_is_refused_when_an_undo_took_its_room() {
    let dir = TempDir::new("undo-while-loading");
    let (mut app, module) = app_with_module();
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    load(&mut app, module, 0, &kick(&dir));
    delete(&mut app, module);
    hold_at_most(&mut app, stereo_seconds(2.0));
    let jobs = start_load(&mut app, other, 0, &kick(&dir));
    app.undo();
    run(&mut app, jobs);
    assert_eq!(
        app.alerts.status(),
        format!("Could not load \"kick.wav\": {}", Limit::Memory)
    );
    assert_eq!(buffer(&app, other, 0), None);
    assert!(buffer(&app, module, 0).is_some());
}

/// Undoes (`forward` false) or redoes a step, and checks that the audio it
/// leaves is what [`undo::Step::each_entry_after`] said before.
fn step_as_said(app: &mut App, forward: bool) {
    app.finish_all_fades();
    let history = &app.session.edits.history;
    let step = if forward {
        history.redo_step()
    } else {
        history.undo_step()
    };
    let step = step.unwrap().clone();
    let said = in_order(app.places_after(&step, forward, &mut |_| ()));
    if forward {
        app.redo();
    } else {
        app.undo();
    }
    app.finish_all_fades();
    assert_eq!(said, places_now(app), "{} {forward}", step.name());
}

/// Undoes and redoes all the steps, twice, with what each leaves known before.
fn all_as_said(app: &mut App) {
    for _ in 0..2 {
        while app.session.edits.history.undo_step().is_some() {
            step_as_said(app, false);
        }
        while app.session.edits.history.redo_step().is_some() {
            step_as_said(app, true);
        }
    }
}

/// The audio a step leaves is known before it runs: for loads, deleted
/// modules, held parts, and slots swapped and deleted, with and without audio
/// that was dropped for memory.
#[test]
fn what_a_step_leaves_is_known_before() {
    let dir = TempDir::new("undo-said");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let _ = app.send(AppMessage::MakeSlot {
        module: module.0,
        role: "core.role.source".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(module).unwrap();
    for kind in [
        &osc::OSCILLATOR.kind(),
        &test_modules::DATA.kind(),
        &osc::OSCILLATOR.kind(),
    ] {
        let _ = app.send(AppMessage::SwapSlot {
            slot: slot.0,
            to: crate::slots::SwapTarget::Module(kind.to_string()),
        });
        app.finish_all_fades();
    }
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    for index in [0, 1, 0] {
        load(&mut app, other, index, &kick(&dir));
    }
    delete(&mut app, slot);
    delete(&mut app, other);
    all_as_said(&mut app);
    limit(&mut app, KICK);
    all_as_said(&mut app);
}

/// The same for a stack, whose copies are one place, and whose delete takes a
/// whole sub-patch.
#[test]
fn what_a_step_leaves_of_a_stack_is_known_before() {
    let dir = TempDir::new("undo-said-stack");
    let mut app = app_with_library(&sampler_host(false, 4), &dir.0);
    let module = sampler(&app);
    load(&mut app, module, 0, &kick(&dir));
    load(&mut app, module, 0, &kick(&dir));
    assert_eq!(app.audio_count().amounts.places, 1);
    delete(&mut app, ModuleId(2));
    all_as_said(&mut app);
}

/// A step that leaves audio out brings a front panel back whole.
#[test]
fn a_step_without_its_audio_brings_the_front_panel_back() {
    let dir = TempDir::new("undo-front-panel");
    let path = saved_song(&dir, "Song.ron");
    with_front_panel(
        &path,
        r#"[(name: "Cutoff", module: 2, param: "cutoff")]"#,
        r#"Panel(size: (12, 8), widgets: [Widget(kind: Knob, at: (6, 2), bind: "Cutoff")])"#,
    );
    let mut app = app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    load(&mut app, ModuleId(6), 0, &kick(&dir));
    let before = app.current_patch();
    app.edit(|app| {
        app.delete_modules(&[2, 6]);
    });
    assert!(app.current_patch().exposed.is_empty());
    hold_at_most(&mut app, stereo_seconds(0.5));
    app.undo();
    let status = app.alerts.status();
    assert!(status.contains(", without its audio ("), "{status}");
    let after = app.current_patch();
    assert_eq!((after.panel, after.exposed), (before.panel, before.exposed));
    assert_eq!(buffer(&app, ModuleId(6), 0), None);
}

/// A wavetable that memory drops from a step comes back from its file with
/// its own frame length, not the slot's (wavetables.md, Frame length).
#[test]
fn a_dropped_wavetable_keeps_its_frame_length() {
    let dir = TempDir::new("undo-frame-length");
    let path = saved_song(&dir, "Song.ron");
    let mut app = app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    let table = app.session.controller.add_module(&test_modules::WAVETABLE).unwrap();
    app.commit();
    let slot = data_index!(test_modules::WAVETABLE, "wavetable");
    let audio = Buffer::new(vec![vec![0.5; 4_096]], 48_000.0).with_frame_length(Some(1_024));
    app.session
        .controller
        .set_data(table, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    assert!(app.save_now());
    delete(&mut app, table);
    // A newer step with audio, so memory drops the older.
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    load(&mut app, other, 0, &kick(&dir));
    delete(&mut app, other);
    limit(&mut app, KICK);
    for _ in 0..3 {
        app.undo();
    }
    let graph = app.session.controller.graph();
    let file = graph.node(table).and_then(|node| node.data(slot)?.file().cloned());
    assert_eq!(file.expect("its file's name").frame_length, Some(1_024));
}
