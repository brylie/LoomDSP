//! Copy and paste leave audio out, and say so (clipboard.md, Audio).

use super::*;
use loom_ui::{ClipboardText, ClipboardWritten};
use loom_ui_core::Point;

/// Copies with `copy`, says the clipboard took it, and gives back its text.
fn taken(app: &mut App, copy: impl FnOnce(&mut App) -> Option<String>) -> String {
    let text = copy(app).unwrap();
    let request = app.latest_write();
    let _ = app.send(AppMessage::ClipboardWritten {
        request,
        written: ClipboardWritten::Accepted,
    });
    text
}

/// Pastes `text`, and gives back the new module.
fn paste(app: &mut App, text: &str) -> ModuleId {
    app.paste(Point::new(0.0, 0.0), ClipboardText::Text(text.to_string()));
    ModuleId(*app.session.selection.first().unwrap())
}

/// A copy, a cut, a paste, and a duplicate give a module with no audio, and
/// each says so. The one copied keeps its own.
#[test]
fn a_copy_has_no_audio_and_says_so() {
    let dir = TempDir::new("audio-copy");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    app.session.selection = [module.0].into();
    app.duplicate();
    assert_eq!(app.alerts.status(), "Duplicated Test Data without its audio");
    let copy = ModuleId(*app.session.selection.first().unwrap());
    assert_eq!(buffer(&app, copy, 0), None);
    assert!(buffer(&app, module, 0).is_some());

    app.session.selection = [module.0].into();
    let text = taken(&mut app, App::copy);
    assert_eq!(app.alerts.status(), "Copied Test Data without its audio");
    let pasted = paste(&mut app, &text);
    assert_eq!(app.alerts.status(), "Pasted Test Data without its audio");
    assert_eq!(buffer(&app, pasted, 0), None);

    // The copy has none, so a copy of it loses none.
    let again = taken(&mut app, App::copy);
    assert_eq!(app.alerts.status(), "Copied Test Data");
    paste(&mut app, &again);
    assert_eq!(app.alerts.status(), "Pasted Test Data");

    app.session.selection = [module.0, copy.0].into();
    let text = taken(&mut app, App::cut);
    assert_eq!(app.alerts.status(), "Cut 2 modules without their audio");
    paste(&mut app, &text);
    assert_eq!(app.alerts.status(), "Pasted 2 modules without their audio");
    app.undo();
    app.undo();
    assert!(buffer(&app, module, 0).is_some(), "undo of the cut brings it back");
}

/// Text that names audio files, such as a patch file's, loses the names: they
/// are of files next to another patch. So does data of a later version that
/// names one, and other data is kept.
#[test]
fn a_paste_names_no_file_of_another_patch() {
    let (mut app, _) = app_with_module();
    let text = r#"Patch(version: 1, modules: [(id: 1, kind: "test.data@1", data: {"audio": Buffer(file: "Song.audio/a.wav"), "later": Buffer(gain: 2, file: "Song.audio/b.wav"), "curve": Curve(points: [1])})])"#;
    let pasted = paste(&mut app, text);
    assert_eq!(app.alerts.status(), "Pasted Test Data without its audio");
    let node = app.session.controller.graph().node(pasted).unwrap();
    assert!(node.data(0).unwrap().is_empty());
    assert_eq!(node.raw_data.keys().collect::<Vec<_>>(), ["curve"]);
}

/// A sub-patch's audio is left out of its copy too.
#[test]
fn a_sub_patch_is_copied_without_its_audio() {
    let dir = TempDir::new("audio-copy-sub");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    app.session.selection = [module.0].into();
    let _ = app.send(AppMessage::MakeSubPatch(module.0));
    app.duplicate();
    let status = app.alerts.status().to_string();
    assert!(
        status.starts_with("Duplicated ") && status.ends_with(" without its audio"),
        "{status}"
    );
    let graph = app.session.controller.graph();
    let held = graph.nodes().filter(|(_, node)| {
        let first = node.data(0);
        first.is_some_and(|data| !data.is_empty())
    });
    assert_eq!(held.count(), 1);
}

/// A paste, a duplicate, and a library item that would give the patch more
/// unknown data than it can open again are refused, with the limit in the
/// message. The patch and the undo history stay, and a save still works.
#[test]
fn data_past_the_limit_is_refused() {
    let dir = TempDir::new("data-limit");
    let long = format!("Later(\"{}\")", "x".repeat(loom_patch::MAX_RAW_DATA - 16));
    let count = loom_patch::MAX_ALL_RAW_DATA / long.len() / 2 + 1;
    let entries: Vec<String> = (0..count).map(|i| format!("\"d{i}\": {long}")).collect();
    let text = format!(
        "Patch(version: 1, metadata: Metadata(name: \"Item\"), modules: [PatchModule(id: 6, kind: \"test.data@1\", data: {{{}}})])",
        entries.join(", ")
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
