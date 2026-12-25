//! Copy and paste of module data: audio goes along in the app's memory, and what
//! does not is said (clipboard.md, Audio).

use super::drawn::{app_with_sequence, chord, clip, level, value};
use super::*;
use kudelma_core::{data, data_index};
use kudelma_modules::{osc, test_modules};
use kudelma_ui::{ClipboardText, ClipboardWritten};
use kudelma_ui_core::Point;

/// Copies with `copy`, says the clipboard took it, and gives back its text.
pub(super) fn taken(app: &mut App, copy: impl FnOnce(&mut App) -> Option<String>) -> String {
    let text = copy(app).unwrap();
    let request = app.latest_write();
    let _ = app.send(AppMessage::ClipboardWritten {
        request,
        written: ClipboardWritten::Accepted,
    });
    text
}

/// Pastes `text`, and gives back the new module.
pub(super) fn paste(app: &mut App, text: &str) -> ModuleId {
    app.paste(Point::new(0.0, 0.0), ClipboardText::Text(text.to_string()));
    ModuleId(*app.session.selection.first().unwrap())
}

/// True when a slot plays `audio` itself, not a copy of it.
fn plays(app: &App, module: ModuleId, audio: &Arc<Buffer>) -> bool {
    buffer(app, module, 0).is_some_and(|held| Arc::ptr_eq(&held, audio))
}

/// A copy, a cut, a paste, and a duplicate give a module that shares the audio
/// of the first, as one step.
#[test]
fn a_copy_shares_the_audio() {
    let dir = TempDir::new("audio-copy");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    app.session.selection = [module.0].into();
    app.duplicate();
    assert_eq!(app.alerts.status(), "Duplicated Test Data");
    let copy = ModuleId(*app.session.selection.first().unwrap());
    assert!(plays(&app, copy, &audio));

    let text = taken(&mut app, App::copy);
    assert_eq!(app.alerts.status(), "Copied Test Data");
    assert!(!text.contains(".flac"), "{text}");
    let pasted = paste(&mut app, &text);
    assert_eq!(app.alerts.status(), "Pasted Test Data");
    assert!(plays(&app, pasted, &audio));
    app.undo();
    assert!(app.session.controller.graph().node(pasted).is_none());

    app.session.selection = [module.0, copy.0].into();
    let text = taken(&mut app, App::cut);
    assert_eq!(app.alerts.status(), "Cut 2 modules");
    paste(&mut app, &text);
    assert_eq!(app.alerts.status(), "Pasted 2 modules");
    for &id in &app.session.selection {
        assert!(plays(&app, ModuleId(id), &audio));
    }
}

/// The audio pastes into another patch of the same app, and is in the file of
/// that patch.
#[test]
fn a_copy_pastes_into_another_patch_with_its_audio() {
    let dir = TempDir::new("audio-copy-new");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    app.session.selection = [module.0].into();
    let text = taken(&mut app, App::copy);
    assert!(app.replace(Source::Empty));
    let pasted = paste(&mut app, &text);
    assert_eq!(app.alerts.status(), "Pasted Test Data");
    assert!(plays(&app, pasted, &audio));
    let song = dir.join("Song.ron");
    assert!(app.write_to(song.clone()), "{}", app.alerts.status());
    let mut opened = self::app();
    opened.replace(Source::File(&song));
    let _ = opened.send(AppMessage::Tick);
    let graph = opened.session.controller.graph();
    let held = graph.nodes().filter_map(|(_, node)| node.data(0)?.buffer().cloned());
    assert_eq!(held.map(|audio| audio.frames()).collect::<Vec<_>>(), [57_600]);
}

/// Another app, and this one after a later copy, get a module with no audio, and
/// say so. Text with the token of a copy and a module the copy did not have says
/// so too.
#[test]
fn a_paste_of_another_copy_has_no_audio_and_says_so() {
    let dir = TempDir::new("audio-copy-other");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    app.session.selection = [module.0].into();
    let first = taken(&mut app, App::copy);
    let (mut other, _) = app_with_module();
    let pasted = paste(&mut other, &first);
    assert_eq!(other.alerts.status(), "Pasted Test Data: the copy left some audio out");
    assert_eq!(buffer(&other, pasted, 0), None);

    // A copy with the same audio has another token.
    let second = taken(&mut app, App::copy);
    assert_ne!(first, second);
    let pasted = paste(&mut app, &first);
    assert_eq!(app.alerts.status(), "Pasted Test Data: the copy left some audio out");
    assert_eq!(buffer(&app, pasted, 0), None);
    let edited = second.replace(&test_modules::DATA.kind(), &osc::OSCILLATOR.kind());
    assert_ne!(edited, second);
    paste(&mut app, &edited);
    assert_eq!(app.alerts.status(), "Pasted Oscillator: the copy left some audio out");

    // A copy of a module with no audio keeps none in memory.
    app.session.selection = [pasted.0].into();
    taken(&mut app, App::copy);
    assert_eq!(app.alerts.status(), "Copied Test Data");
    assert_eq!(app.copied.audio, None);
}

/// A write that the clipboard refused leaves the copy before it: its text is
/// still there, and so is its audio.
#[test]
fn a_refused_write_keeps_the_audio_of_the_copy_before() {
    let dir = TempDir::new("audio-copy-refused");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    app.session.selection = [module.0].into();
    let text = taken(&mut app, App::copy);
    app.copy().unwrap();
    let request = app.latest_write();
    let _ = app.send(AppMessage::ClipboardWritten {
        request,
        written: ClipboardWritten::Refused,
    });
    let pasted = paste(&mut app, &text);
    assert!(plays(&app, pasted, &audio));
}

/// Audio that is too large to keep in memory is left out of a copy, which says
/// so, and a duplicate still has it.
#[test]
fn a_copy_of_too_much_audio_leaves_it_out() {
    let dir = TempDir::new("audio-copy-large");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let size = super::encoded::size(&app, module);
    app.copied.most = size;
    app.session.selection = [module.0].into();
    app.duplicate();
    // Two places with the same audio take its memory once.
    let copy = *app.session.selection.first().unwrap();
    app.session.selection = [module.0, copy].into();
    taken(&mut app, App::copy);
    assert_eq!(app.alerts.status(), "Copied 2 modules");
    assert_eq!(crate::clipboard::Copied::default().most, 256_000_000);
    app.copied.most = size - 1;
    let text = taken(&mut app, App::copy);
    assert_eq!(
        app.alerts.status(),
        "Copied 2 modules without their audio: it is more than 0 MB"
    );
    assert_eq!(app.copied.audio, None);
    paste(&mut app, &text);
    assert_eq!(app.alerts.status(), "Pasted 2 modules: the copy left some audio out");
    app.session.selection = [module.0].into();
    app.duplicate();
    assert_eq!(app.alerts.status(), "Duplicated Test Data");
}

/// A paste or a duplicate that would give the patch more audio than it may hold
/// is refused whole, with the words a load has.
#[test]
fn a_copy_past_the_limits_is_refused() {
    let dir = TempDir::new("audio-copy-full");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let bytes = buffer(&app, module, 0).unwrap().bytes() as u64;
    app.session.selection = [module.0].into();
    let text = taken(&mut app, App::copy);
    let before = app.current_patch();
    let step = undo_name(&app);
    hold_at_most(&mut app, stereo_seconds(2.0));
    let full = Limit::Memory;
    app.paste(Point::new(0.0, 0.0), ClipboardText::Text(text.clone()));
    assert_eq!(app.alerts.status(), format!("Cannot paste: {full}"));
    app.duplicate();
    assert_eq!(app.alerts.status(), format!("Cannot duplicate: {full}"));
    assert_eq!(app.current_patch(), before);
    assert_eq!(undo_name(&app), step);

    // No more files fit. A copy is written as a file of its own.
    hold_at_most(&mut app, stereo_seconds(60.0));
    let usual = app.session.audio.store.limits.files;
    app.session.audio.store.limits.files = app.audio_count().amounts.files;
    let full = Limit::Files;
    app.paste(Point::new(0.0, 0.0), ClipboardText::Text(text.clone()));
    assert_eq!(app.alerts.status(), format!("Cannot paste: {full}"));
    app.duplicate();
    assert_eq!(app.alerts.status(), format!("Cannot duplicate: {full}"));
    assert_eq!(app.current_patch(), before);
    assert_eq!(undo_name(&app), step);
    app.session.audio.store.limits.files = usual;

    // Each place takes its memory, also one that shares audio.
    hold_at_most(&mut app, 2 * bytes - 1);
    app.paste(Point::new(0.0, 0.0), ClipboardText::Text(text.clone()));
    assert_eq!(app.alerts.status(), format!("Cannot paste: {}", Limit::Memory));
    hold_at_most(&mut app, 2 * bytes);
    paste(&mut app, &text);
    assert_eq!(app.alerts.status(), "Pasted Test Data");
    assert!(app.replace(Source::Empty));
    app.session.audio.store.limits.places = 0;
    app.paste(Point::new(0.0, 0.0), ClipboardText::Text(text));
    assert_eq!(app.alerts.status(), format!("Cannot paste: {}", Limit::Places));
}

/// Text larger than any patch file is refused before it is parsed, and the patch is
/// unchanged.
#[test]
fn a_paste_of_too_much_text_is_refused() {
    let (mut app, _) = app_with_module();
    let before = app.current_patch();
    let most = kudelma_host_desktop::patch_file::MAX_PATCH_BYTES as usize;
    let text = " ".repeat(most + 1);
    app.paste(Point::new(0.0, 0.0), ClipboardText::Text(text));
    let said = format!("Cannot paste: the text is larger than {} MB.", most >> 20);
    assert_eq!(app.alerts.status(), said);
    assert_eq!(app.current_patch(), before);
}

/// Audio that is not in memory, such as a file that did not load, has no place
/// in a copy, which says so.
#[test]
fn a_copy_leaves_out_audio_that_is_not_loaded() {
    let (mut app, module) = app_with_module();
    let file = SlotData::File(Arc::new(kudelma_core::AudioFile {
        file: "Song.audio/gone.flac".to_string(),
        frame_length: None,
        slices: Vec::new(),
        scale: kudelma_core::Scale::ONE,
        base: None,
    }));
    app.session.controller.set_data(module, 0, file).unwrap();
    app.session.selection = [module.0].into();
    let text = taken(&mut app, App::copy);
    // That the file is missing is said after it.
    let said = |app: &App, words: &str| {
        let status = app.alerts.status();
        assert!(status.starts_with(words), "{status}");
    };
    said(&app, "Copied Test Data without its audio");
    assert!(!text.contains("gone.flac"));
    app.duplicate();
    said(&app, "Duplicated Test Data without its audio");
}

/// A module that is deleted from the text takes its audio with it, and the rest
/// is pasted whole.
#[test]
fn a_module_deleted_from_the_text_is_not_missed() {
    const AUDIO: &str = "// Kudelma audio: ";
    let dir = TempDir::new("audio-copy-edited");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    app.session.selection = [module.0].into();
    app.duplicate();
    let copy = *app.session.selection.first().unwrap();
    app.session.selection = [module.0, copy].into();
    let text = taken(&mut app, App::copy);
    let (code, token) = text.split_once(AUDIO).unwrap();
    let mut edited = kudelma_patch::Patch::from_ron(code).unwrap();
    edited.modules.retain(|module| module.id != copy);
    let edited = format!("{}\n{}{token}", edited.to_ron().unwrap(), AUDIO);
    let pasted = paste(&mut app, &edited);
    assert_eq!(app.alerts.status(), "Pasted Test Data");
    assert!(plays(&app, pasted, &audio));
}

/// Undo of a cut brings the audio back, also when a later step holds audio and
/// Undo has room for no more: what the copy holds too costs nothing.
#[test]
fn a_cut_keeps_its_audio_for_undo() {
    let dir = TempDir::new("audio-cut-undo");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    app.session.selection = [module.0].into();
    app.duplicate();
    let copy = ModuleId(*app.session.selection.first().unwrap());
    let other = dir.join("other.wav");
    write_wav(&other, 1, 48_000, 64, 0.5);
    load(&mut app, copy, 0, &other);
    app.session.selection = [module.0].into();
    taken(&mut app, App::cut);
    assert!(app.session.controller.graph().node(module).is_none());
    app.edit(|app| {
        app.delete_modules(&[copy.0]);
    });
    app.session.audio.limited = None;
    app.limit_undo_audio(0);
    app.undo();
    app.undo();
    assert!(plays(&app, module, &audio));
}

/// A copy whose clipboard answer comes after New has no audio to paste, and the
/// paste says so.
#[test]
fn a_copy_answered_after_new_has_no_audio() {
    let dir = TempDir::new("audio-copy-new");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    app.session.selection = [module.0].into();
    let text = app.copy().unwrap();
    let request = app.latest_write();
    assert!(app.replace(Source::Empty));
    let _ = app.send(AppMessage::ClipboardWritten {
        request,
        written: ClipboardWritten::Accepted,
    });
    let pasted = paste(&mut app, &text);
    assert_eq!(app.alerts.status(), "Pasted Test Data: the copy left some audio out");
    assert_eq!(buffer(&app, pasted, 0), None);
}

/// Text that names audio files, such as a patch file's, loses the names: they
/// are of files next to another patch. So does data of a later version that
/// names one, and other data is kept.
#[test]
fn a_paste_names_no_file_of_another_patch() {
    let (mut app, _) = app_with_module();
    let text = r#"Patch(version: 1, modules: [(id: 1, kind: "test.data@1", data: {"audio": Buffer(file: "Song.audio/a.flac"), "later": Buffer(gain: 2, file: "Song.audio/b.flac"), "curve": Curve(points: [1])})])"#;
    let pasted = paste(&mut app, text);
    assert_eq!(app.alerts.status(), "Pasted Test Data without its audio");
    let node = app.session.controller.graph().node(pasted).unwrap();
    assert!(node.data(0).unwrap().is_empty());
    assert_eq!(node.raw_data.keys().collect::<Vec<_>>(), ["curve"]);
}

/// The modules that hold audio.
fn with_audio(app: &App) -> usize {
    let graph = app.session.controller.graph();
    let held = graph.nodes().filter(|(_, node)| {
        let first = node.data(0);
        first.is_some_and(|data| data.buffer().is_some())
    });
    held.count()
}

/// The audio inside a sub-patch goes with its copy, once for each tile.
#[test]
fn a_sub_patch_is_copied_with_its_audio() {
    let dir = TempDir::new("audio-copy-sub");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    app.session.selection = [module.0].into();
    let _ = app.send(AppMessage::MakeSubPatch(module.0));
    app.duplicate();
    let status = app.alerts.status().to_string();
    assert!(
        status.starts_with("Duplicated ") && !status.contains("audio"),
        "{status}"
    );
    assert_eq!(with_audio(&app), 2);
    let text = taken(&mut app, App::copy);
    paste(&mut app, &text);
    assert_eq!(with_audio(&app), 3);
    hold_at_most(&mut app, stereo_seconds(4.0));
    app.paste(Point::new(0.0, 0.0), ClipboardText::Text(text));
    assert!(
        app.alerts.status().starts_with("Cannot paste: "),
        "{}",
        app.alerts.status()
    );
}

/// A part that a slot plays, and one that it holds, are copied with their audio.
#[test]
fn the_parts_of_a_slot_are_copied_with_their_audio() {
    let dir = TempDir::new("audio-copy-held");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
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
    let paste_slot = |app: &mut App| {
        app.session.selection = [first.0].into();
        let text = taken(app, App::copy);
        paste(app, &text)
    };
    let slot = paste_slot(&mut app);
    let part = app.session.hierarchy.part_of_slot(slot).unwrap();
    assert!(plays(&app, part, &audio));

    swap(&mut app, first, &osc::OSCILLATOR.kind());
    let slot = paste_slot(&mut app);
    swap(&mut app, slot, &test_modules::DATA.kind());
    let part = app.session.hierarchy.part_of_slot(slot).unwrap();
    assert!(plays(&app, part, &audio));
}

/// Audio that came from a file of the patch is copied as any other, and nothing
/// is said to be missing: of a module, and of a part that a slot holds.
#[test]
fn audio_from_a_file_is_copied_without_a_warning() {
    let dir = TempDir::new("audio-copy-saved");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    load(&mut app, other, 0, &kick(&dir));
    let _ = app.send(AppMessage::MakeSlot {
        module: module.0,
        role: "core.role.source".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(module).unwrap();
    let swap = |app: &mut App, slot: ModuleId, kind: &str| {
        let _ = app.send(AppMessage::SwapSlot {
            slot: slot.0,
            to: crate::slots::SwapTarget::Module(kind.to_string()),
        });
        app.finish_all_fades();
    };
    let song = dir.join("Song.ron");
    assert!(app.write_to(song.clone()), "{}", app.alerts.status());
    app.replace(Source::File(&song));
    for _ in 0..3 {
        let _ = app.send(AppMessage::Tick);
    }
    app.session.selection = [other.0].into();
    let text = taken(&mut app, App::copy);
    paste(&mut app, &text);
    assert_eq!(app.alerts.status(), "Pasted Test Data");
    let part = app.session.hierarchy.part_of_slot(slot).unwrap();
    let audio = buffer(&app, part, 0).unwrap();
    swap(&mut app, slot, &osc::OSCILLATOR.kind());
    assert!(app.save_now(), "{}", app.alerts.status());
    app.session.selection = [slot.0].into();
    let text = taken(&mut app, App::copy);
    assert!(!text.contains(".audio/"), "the text names no file: {text}");
    let pasted = paste(&mut app, &text);
    let status = app.alerts.status();
    assert!(status.starts_with("Pasted") && !status.contains("without"), "{status}");
    swap(&mut app, pasted, &test_modules::DATA.kind());
    let part = app.session.hierarchy.part_of_slot(pasted).unwrap();
    assert!(plays(&app, part, &audio));
}

/// Audio that is never saved, in a part that a slot holds, is not saved after a
/// paste either.
#[test]
fn scratch_audio_of_a_held_part_stays_unsaved() {
    let dir = TempDir::new("audio-copy-scratch");
    let (mut app, module) = app_with_module();
    let scratch = data_index!(test_modules::DATA, "scratch");
    load(&mut app, module, scratch, &kick(&dir));
    let audio = buffer(&app, module, scratch).unwrap();
    let _ = app.send(AppMessage::MakeSlot {
        module: module.0,
        role: "core.role.source".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(module).unwrap();
    let swap = |app: &mut App, slot: ModuleId, kind: &str| {
        let _ = app.send(AppMessage::SwapSlot {
            slot: slot.0,
            to: crate::slots::SwapTarget::Module(kind.to_string()),
        });
        app.finish_all_fades();
    };
    swap(&mut app, slot, &osc::OSCILLATOR.kind());
    app.session.selection = [slot.0].into();
    let text = taken(&mut app, App::copy);
    let pasted = paste(&mut app, &text);
    let song = dir.join("Song.ron");
    assert!(app.write_to(song.clone()), "{}", app.alerts.status());
    assert!(!std::fs::read_to_string(&song).unwrap().contains("scratch"));
    assert!(!dir.join("Song.audio").exists());
    swap(&mut app, pasted, &test_modules::DATA.kind());
    let part = app.session.hierarchy.part_of_slot(pasted).unwrap();
    let played = buffer(&app, part, scratch).unwrap();
    assert!(Arc::ptr_eq(played.source(), audio.source()));
}

/// Curves, patterns with chords, and notes are in the text, so any app can paste
/// them, and a duplicate shares them. What does not fit is cut, and the paste says so.
#[test]
fn drawn_data_is_copied() {
    let (mut app, module) = app_with_sequence();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "curve").index(), level(0.5))
        .unwrap();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "pattern").index(), chord(3))
        .unwrap();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "clip").index(), clip(1.5))
        .unwrap();
    app.session.selection = [module.0].into();
    app.duplicate();
    let copy = ModuleId(*app.session.selection.first().unwrap());
    for name in [
        data!(test_modules::SEQUENCE, "curve"),
        data!(test_modules::SEQUENCE, "pattern"),
        data!(test_modules::SEQUENCE, "clip"),
    ] {
        let (first, second) = (value(&app, module, name), value(&app, copy, name));
        assert_eq!(first, second, "{name}");
        let shared = match (&first, &second) {
            (SlotData::Curve(a), SlotData::Curve(b)) => Arc::ptr_eq(a, b),
            (SlotData::Pattern(a), SlotData::Pattern(b)) => Arc::ptr_eq(a, b),
            (SlotData::Notes(a), SlotData::Notes(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        assert!(shared, "{name}");
    }
    let text = taken(&mut app, App::copy);
    let (mut other, _) = app_with_sequence();
    let pasted = paste(&mut other, &text);
    assert_eq!(other.alerts.status(), "Pasted Test Sequence");
    for name in [
        data!(test_modules::SEQUENCE, "curve"),
        data!(test_modules::SEQUENCE, "pattern"),
        data!(test_modules::SEQUENCE, "clip"),
    ] {
        assert_eq!(value(&other, pasted, name), value(&app, module, name), "{name}");
    }

    let long = r#"Patch(version: 1, modules: [(id: 1, kind: "test.sequence@1", data: {"pattern": Pattern(lanes: [Steps(on: [0, 17])])})])"#;
    paste(&mut other, long);
    assert_eq!(
        other.alerts.status(),
        "Pasted Test Sequence. Test Sequence \"Steps\": 1 step was left out"
    );
}

/// A paste of many modules says which ones were cut, and a library item says what
/// was cut when it is inserted and when it fills a slot.
#[test]
fn every_cut_is_said() {
    let long = "data: {\"pattern\": Pattern(lanes: [Steps(on: [0, 17])])}";
    let module = |id: u32| format!("(id: {id}, label: Some(\"Bass {id}\"), kind: \"test.sequence@1\", {long})");
    let modules: Vec<String> = (1..=5).map(module).collect();
    let (mut app, _) = app_with_sequence();
    app.paste(
        Point::new(0.0, 0.0),
        ClipboardText::Text(format!("Patch(version: 1, modules: [{}])", modules.join(", "))),
    );
    assert_eq!(
        app.alerts.status(),
        "Pasted 5 modules. Bass 1 \"Steps\": 1 step was left out; Bass 2 \"Steps\": 1 step was left out; \
         Bass 3 \"Steps\": 1 step was left out; and 2 more"
    );

    let dir = TempDir::new("every-cut");
    let item = format!(
        "Patch(version: 1, roles: [\"core.role.source@1\"], metadata: Metadata(name: \"Item\"), modules: [\
         (id: 1, kind: \"test.sequence@1\", {long}), (id: 2, kind: \"core.struct.output@1\", label: Some(\"out\"))], \
         cables: [(from: (1, \"out\"), to: (2, \"in\"))])"
    );
    std::fs::write(dir.join("Item.ron"), &item).unwrap();
    let host = "Patch(version: 1, modules: [(id: 2, kind: \"core.osc.oscillator@1\"), \
                (id: 9, kind: \"core.struct.slot@1\", slot: Some(Slot(role: \"core.role.source@1\", part: Some(2))))])";
    let mut app = app_with_library(host, &dir);
    let library = crate::browser::library_items(&dir);
    let item = library.iter().find(|item| item.name == "Item").unwrap();
    let cut = "Test Sequence \"Steps\": 1 step was left out";
    app.insert_library_item(item, false, Point::new(0.0, 0.0).into());
    assert_eq!(app.alerts.status(), format!("Inserted Item. {cut}"));
    app.swap_slot(9, crate::slots::SwapTarget::Library("Item.ron".to_string()));
    assert_eq!(app.alerts.status(), format!("Swapped Sound source to Item. {cut}"));
    assert_eq!(app.current_patch().fit_data(app.session.controller.registry()), []);
}

/// A paste, a duplicate, and a library item that would give the patch more
/// unknown data than it can open again are refused, with the limit in the
/// message. The patch and the undo history stay, and a save still works.
#[test]
fn data_past_the_limit_is_refused() {
    let dir = TempDir::new("data-limit");
    let text = format!(
        "Patch(version: 1, metadata: Metadata(name: \"Item\"), modules: [PatchModule(id: 6, kind: \"test.data@1\", {})])",
        crate::tests::unknown_data()
    );
    let item = dir.join("Item.ron");
    std::fs::write(&item, &text).unwrap();
    let mut app = app_with_library("Patch(version: 1, modules: [])", &dir);
    paste(&mut app, &text);
    assert_eq!(app.alerts.status(), "Pasted Test Data");
    let before = app.current_patch();
    let undo = undo_name(&app);
    let why = "the patch would hold more than 4 MB of data that this version does not know";
    let refused = |app: &mut App, verb: &str| {
        assert_eq!(app.alerts.status(), format!("Cannot {verb}: {why}"));
        assert_eq!(app.current_patch(), before, "{verb}");
        assert_eq!(undo_name(app), undo, "{verb}");
    };
    app.paste(Point::new(0.0, 0.0), ClipboardText::Text(text.clone()));
    refused(&mut app, "paste");
    app.duplicate();
    refused(&mut app, "duplicate");
    let library = crate::browser::library_items(&dir);
    let library = library.iter().find(|item| item.name == "Item").unwrap();
    app.insert_library_item(library, false, Point::new(0.0, 0.0).into());
    refused(&mut app, "insert Item");
    // A saved patch opens whole.
    let song = dir.join("Song.ron");
    assert!(app.write_to(song.clone()), "{}", app.alerts.status());
    let opened = crate::patch_file::load(&song).unwrap();
    assert_eq!(opened.data_len(), before.data_len());
}

/// A module that lost audio twice, a missing file and then audio in memory
/// past the copy's limit, is said once, by its label (clipboard.md, Audio).
#[test]
fn a_module_that_lost_audio_twice_is_said_once() {
    let dir = TempDir::new("audio-copy-twice");
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 1, kind: "test.data@1", label: Some("Kick"), data: {"table": Buffer(file: "Song.audio/gone.flac")}),
    ])"#;
    let mut app = crate::library_tests::app_with(text, &dir.0);
    let module = ModuleId(1);
    load(&mut app, module, 0, &kick(&dir));
    app.copied.most = 0;
    app.session.selection = [module.0].into();
    taken(&mut app, App::copy);
    assert_eq!(
        app.alerts.status(),
        "Copied Kick without its audio: it is more than 0 MB"
    );
}
