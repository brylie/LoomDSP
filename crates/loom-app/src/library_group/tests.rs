//! Saved groups as the app meets them (`docs/design/sub-patches.md`, Saved
//! groups): Save selection to library writes what Copy writes, and the
//! browser pastes it back loose. Every test works in a library folder of
//! its own, on any machine.

use super::SAVE_SELECTION;
use crate::files::fake::{self, Asked};
use crate::library_tests::app_with;
use crate::ui_test::Ui;
use crate::{App, Message, browser};
use loom_canvas::BrowserPlacement;
use loom_core::ModuleId;
use loom_patch::Patch;
use loom_test::TempDir;
use loom_ui_core::{Key, Modifiers, Point, Rect, Size};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A voice with an assignment between two of its modules, a MIDI mapping,
/// and the Transport: cables cross the edge of [`VOICE`] both ways.
const HOST: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Host"),
    modules: [
        PatchModule(id: 1, kind: "loom.midi.note@1", position: Some((0.0, 0.0))),
        PatchModule(id: 3, kind: "loom.osc.saw@1", position: Some((240.0, 0.0))),
        PatchModule(id: 4, kind: "loom.filter.svf@1", params: {"cutoff": 300.0}, position: Some((870.0, 0.0))),
        PatchModule(id: 5, kind: "loom.env.envelope@1", params: {"decay": 0.4}, position: Some((240.0, 180.0))),
        PatchModule(id: 6, kind: "loom.level.scale@1", params: {"factor": 0.3}, position: Some((645.0, 180.0))),
        PatchModule(id: 7, kind: "loom.env.envelope@1", position: Some((240.0, 435.0))),
        PatchModule(id: 8, kind: "loom.level.amp@1", params: {"gain": 0.3}, position: Some((1095.0, 405.0))),
        PatchModule(id: 9, kind: "loom.io.audio-out@1", position: Some((1320.0, 405.0))),
        PatchModule(id: 10, kind: "loom.clock.transport@1", position: Some((0.0, 285.0))),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (3, "pitch")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (1, "gate"), to: (5, "gate")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (6, "out"), to: (4, "cutoff")),
        PatchCable(from: (1, "gate"), to: (7, "gate")),
        PatchCable(from: (4, "lowpass"), to: (8, "in")),
        PatchCable(from: (7, "out"), to: (8, "level")),
        PatchCable(from: (8, "out"), to: (9, "in")),
    ],
    modulation: [
        PatchModulation(source: (5, "out"), target: (8, "gain"), depth: 0.25),
    ],
    midi: [
        PatchMidiMapping(target: (4, "cutoff"), channel: 0, controller: 74),
    ],
)"#;

/// The voice's tiles, and the Transport, which a group leaves out.
const VOICE: [u32; 7] = [3, 4, 5, 6, 7, 8, 10];

/// Where the tests insert and paste.
const AT: Point = Point::new(2000.0, 1200.0);

/// Selects `ids` and saves them to `path` through the tile menu's item and
/// the file dialog.
fn save_selection(app: &mut App, ids: &[u32], path: &Path) {
    app.session.selection = ids.iter().copied().collect();
    fake::answer_save(Some(path.to_path_buf()));
    let _ = app.send(Message::SaveSelectionToLibrary(ids[0]));
}

/// Inserts the library item at `path` as the browser does, at `placement`.
fn insert(app: &mut App, path: &Path, placement: BrowserPlacement) {
    let item = app
        .library
        .iter()
        .find(|item| item.path == path)
        .cloned()
        .unwrap_or_else(|| panic!("{} is in the library: {}", path.display(), app.alerts.status()));
    app.insert_library_item(&item, false, placement);
}

/// Copies `ids` and pastes them at [`AT`], as the keys do.
fn copy_and_paste(app: &mut App, ids: &[u32]) {
    app.session.selection = ids.iter().copied().collect();
    let text = app.copy().expect("the selection copies");
    app.answer_write(loom_ui::ClipboardWritten::Accepted);
    app.paste(AT, loom_ui::ClipboardText::Text(text));
}

/// Two apps with [`HOST`] open, each after `setup`, which gives the tiles
/// to save and copy. One saves them as a group and inserts the group, the
/// other copies and pastes them: both patches are then the same, and so
/// are their selections (#1094, Done when).
fn same_as_copy_and_paste(setup: impl Fn(&mut App) -> Vec<u32>) {
    let dir = TempDir::new("group-same");
    let path = dir.0.join("Bass voice.ron");
    let mut saved = app_with(HOST, &dir.0);
    let ids = setup(&mut saved);
    save_selection(&mut saved, &ids, &path);
    let file = Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(file.group, "the file is marked as a group");
    assert_eq!(file.metadata.name, "Bass voice", "named by the file");
    assert!(file.midi.is_empty(), "MIDI mappings stay, as on Copy");
    insert(&mut saved, &path, BrowserPlacement::Pointer(AT));

    let mut pasted = app_with(HOST, &dir.0);
    let ids = setup(&mut pasted);
    copy_and_paste(&mut pasted, &ids);

    assert!(!saved.session.selection.is_empty(), "{}", saved.alerts.status());
    assert_eq!(saved.session.selection, pasted.session.selection);
    assert_eq!(
        saved.current_patch().to_ron().unwrap(),
        pasted.current_patch().to_ron().unwrap()
    );
}

/// At the top level: inside cables and the assignment come along, cables
/// across the edge, the MIDI mapping, and the Transport do not.
#[test]
fn saving_and_inserting_a_group_gives_what_copy_and_paste_give() {
    same_as_copy_and_paste(|_| VOICE.to_vec());
}

/// Inside a sub-patch, the group goes to the level the canvas shows.
#[test]
fn a_group_saved_and_inserted_inside_a_sub_patch() {
    same_as_copy_and_paste(|app| {
        app.session.selection = [3, 4, 5, 6, 7, 8].into_iter().collect();
        app.make_subpatch();
        let instance = *app.session.selection.iter().next().unwrap();
        let inside = app.session.hierarchy.path_of(ModuleId(instance));
        app.show_level(&inside);
        vec![4, 5, 6, 8]
    });
}

/// A slot goes with its part, and a sub-patch tile with its definition.
#[test]
fn a_group_with_a_slot_and_a_sub_patch_tile() {
    same_as_copy_and_paste(|app| {
        let role = app
            .make_slot_items(4)
            .into_iter()
            .find_map(|(_, message)| match message {
                Message::MakeSlot { role, .. } => Some(role),
                _ => None,
            })
            .expect("the filter fills a role");
        app.make_slot(4, &role);
        let slot = *app.session.selection.iter().next().unwrap();
        app.session.selection = [5, 6].into_iter().collect();
        app.make_subpatch();
        let instance = *app.session.selection.iter().next().unwrap();
        vec![3, slot, instance, 7, 8]
    });
}

/// Saving changes nothing in the open patch: no step to undo, the same
/// selection, level, and camera, and it is not marked as changed.
#[test]
fn saving_a_selection_leaves_the_open_patch_as_it_was() {
    let dir = TempDir::new("group-unchanged");
    let mut app = app_with(HOST, &dir.0);
    app.session.selection = VOICE.into_iter().collect();
    let before = app.current_patch().to_ron().unwrap();
    let steps = app.session.edits.history.len();
    let saved = app.session.edits.history.is_saved();
    let camera = app.session.cameras.clone();
    let path = dir.0.join("Bass voice.ron");
    save_selection(&mut app, &VOICE, &path);
    assert!(path.is_file(), "{}", app.alerts.status());
    assert_eq!(app.current_patch().to_ron().unwrap(), before);
    assert_eq!(app.session.edits.history.len(), steps);
    assert_eq!(app.session.edits.history.is_saved(), saved);
    assert_eq!(app.session.selection, VOICE.into_iter().collect::<BTreeSet<u32>>());
    assert!(app.session.level.is_root());
    assert_eq!(app.session.cameras, camera);
}

/// Only the Transport selected: nothing is saved, no dialog opens, and the
/// status line says why, as Copy's does.
#[test]
fn a_selection_of_only_the_transport_saves_nothing() {
    let dir = TempDir::new("group-transport");
    let mut app = app_with(HOST, &dir.0);
    let _ = fake::asked();
    app.session.selection = [10].into_iter().collect();
    let _ = app.send(Message::SaveSelectionToLibrary(10));
    assert_eq!(fake::asked(), []);
    assert_eq!(app.alerts.status(), "Nothing selected to save");
}

/// The dialog starts in the library folder, under the tile's name for one
/// tile ("SVF") and "Group" for several.
#[test]
fn the_dialog_starts_in_the_library_under_a_name() {
    let dir = TempDir::new("group-dialog");
    let mut app = app_with(HOST, &dir.0);
    let _ = fake::asked();
    fake::answer_save(None);
    app.session.selection = [4].into_iter().collect();
    let _ = app.send(Message::SaveSelectionToLibrary(4));
    fake::answer_save(None);
    app.session.selection = VOICE.into_iter().collect();
    let _ = app.send(Message::SaveSelectionToLibrary(4));
    assert_eq!(
        fake::asked(),
        [
            Asked::Save(Some(dir.0.join("SVF.ron"))),
            Asked::Save(Some(dir.0.join("Group.ron")))
        ]
    );
}

/// The status line says what was saved and what was inserted, and a screen
/// reader hears each.
#[test]
fn the_status_line_says_the_save_and_the_insert() {
    let dir = TempDir::new("group-status");
    let path = dir.0.join("Bass voice.ron");
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    ui.app_mut().session.selection = VOICE.into_iter().collect();
    fake::answer_save(Some(path.clone()));
    ui.send(Message::SaveSelectionToLibrary(VOICE[0]));
    let status = ui.app().alerts.status().to_string();
    assert!(status.starts_with("saved Bass voice to "), "{status}");
    assert!(status.ends_with(": 6 modules"), "{status}");
    assert_eq!(crate::audio_data::tests::spoken(&mut ui).map(|s| s.0), Some(status));

    let item = ui.app().library.iter().find(|item| item.path == path).cloned().unwrap();
    ui.send(Message::Browser(browser::Message::Library(vec![item])));
    ui.send(Message::OpenBrowser);
    ui.redraw();
    let row = ui.app().overlays.browser().unwrap().library_rows()[0].0;
    ui.send(Message::Browser(browser::Message::Pick(row)));
    let status = ui.app().alerts.status().to_string();
    assert_eq!(status, "Inserted \"Bass voice\": 6 modules");
    assert_eq!(crate::audio_data::tests::spoken(&mut ui).map(|s| s.0), Some(status));
    ui.app_mut().undo();
    assert_eq!(ui.app().current_patch().modules.len(), 9, "one step undoes the insert");
}

/// The browser shows a group as a group: its own mark, words for a screen
/// reader, no menu, and it is found by the word "group". It is never
/// offered as a part for a slot.
#[test]
fn the_browser_shows_a_group_as_a_group() {
    let dir = TempDir::new("group-row");
    let path = dir.0.join("Bass voice.ron");
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    save_selection(ui.app_mut(), &VOICE, &path);
    ui.send(Message::OpenBrowser);
    ui.redraw();
    let browser = ui.app().overlays.browser().expect("the browser is open");
    let row = browser
        .model()
        .rows
        .iter()
        .find(|row| row.name == "Bass voice")
        .expect("the group is listed")
        .clone();
    assert_eq!(row.mark, browser::GROUP_MARK);
    assert!(!row.library, "no menu: a group is always a copy");
    assert_eq!(row.icon, None);
    assert_eq!(row.description, "Modules to paste, from Bass voice.ron");
    assert_eq!(browser::access::label(&row), "Bass voice, Group");
    let items = ui.app().library.clone();
    assert_eq!(browser::search_library(&items, "group").len(), 1);
    assert!(browser::search_library(&items, "sub-patch").is_empty());

    // A group file that says it fills a role is still no part.
    let mut file = Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let role = ui
        .app()
        .make_slot_items(4)
        .into_iter()
        .find_map(|(_, message)| match message {
            Message::MakeSlot { role, .. } => Some(role),
            _ => None,
        })
        .unwrap();
    file.roles = vec![format!("{role}@1")];
    std::fs::write(&path, file.to_ron().unwrap()).unwrap();
    let app = ui.app_mut();
    app.refresh_library_items();
    app.make_slot(4, &role);
    let slot = *app.session.selection.iter().next().unwrap();
    assert!(
        app.swap_choices(slot).iter().all(|choice| choice.label != "Bass voice"),
        "a group is never a part"
    );
}

/// From the toolbar's Add, the group goes to the nearest free place in the
/// view, whole, with its tiles where they were to each other.
#[test]
fn a_group_from_the_toolbar_goes_to_a_free_place() {
    let dir = TempDir::new("group-free");
    let path = dir.0.join("Bass voice.ron");
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    save_selection(ui.app_mut(), &VOICE, &path);
    let view = Rect::new(Point::new(0.0, 0.0), Size::new(1600.0, 900.0));
    insert(ui.app_mut(), &path, BrowserPlacement::Toolbar(view));
    let app = ui.app();
    let new: BTreeSet<u32> = app.session.selection.clone();
    assert_eq!(new.len(), 6, "{}", app.alerts.status());
    let tiles = app.ui_snapshot().tiles;
    let bounds = |id: u32| tiles.iter().find(|t| t.id == id).map(|t| t.bounds).unwrap();
    for &id in &new {
        for other in tiles.iter().filter(|t| !new.contains(&t.id)) {
            let (a, b) = (bounds(id), other.bounds);
            let apart = a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;
            assert!(apart, "tile {id} lies on tile {}", other.id);
        }
    }
    // The tiles kept their places relative to each other.
    let first = |ids: &[u32]| ids.iter().map(|id| bounds(*id)).collect::<Vec<_>>();
    let placed: Vec<u32> = new.iter().copied().collect();
    let rects = first(&placed);
    let file = Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let saved: Vec<(f32, f32)> = file.modules.iter().filter_map(|m| m.position).collect();
    let dx = rects[0].x - saved[0].0;
    let dy = rects[0].y - saved[0].1;
    for (rect, at) in rects.iter().zip(&saved) {
        assert_eq!((rect.x - at.0, rect.y - at.1), (dx, dy));
    }
}

/// The tile menu offers Save selection to library for one module, one
/// slot, and several tiles, and not for one sub-patch tile, which has Save
/// to library.
#[test]
fn the_tile_menu_offers_save_selection() {
    let dir = TempDir::new("group-menu");
    let mut app = app_with(HOST, &dir.0);
    let offers = |app: &App, tile: u32| {
        app.tile_menu_items(tile).iter().any(|(label, message)| {
            label == SAVE_SELECTION && matches!(message, Message::SaveSelectionToLibrary(t) if *t == tile)
        })
    };
    app.session.selection = [4].into_iter().collect();
    assert!(offers(&app, 4), "one module");
    app.session.selection = [5, 6].into_iter().collect();
    app.make_subpatch();
    let instance = *app.session.selection.iter().next().unwrap();
    assert!(!offers(&app, instance), "one sub-patch tile has Save to library");
    app.session.selection = [instance, 4].into_iter().collect();
    assert!(offers(&app, instance), "a sub-patch tile among others");
    app.session.selection = [4, 7].into_iter().collect();
    assert!(!offers(&app, instance), "a sub-patch tile outside the selection");

    // The menu of a module outside the selection saves that module alone.
    let path = dir.0.join("Alone.ron");
    app.session.selection = [7].into_iter().collect();
    fake::answer_save(Some(path.clone()));
    let _ = app.send(Message::SaveSelectionToLibrary(4));
    let saved = Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved.modules.len(), 1, "only the tile under the menu");
    assert_eq!(app.session.selection, [4].into_iter().collect());
    let role = app
        .make_slot_items(4)
        .into_iter()
        .find_map(|(_, message)| match message {
            Message::MakeSlot { role, .. } => Some(role),
            _ => None,
        })
        .unwrap();
    app.make_slot(4, &role);
    let slot = *app.session.selection.iter().next().unwrap();
    assert!(offers(&app, slot), "one slot");
}

/// From the keys alone: Shift+F10 opens the selected tile's menu, the
/// arrows reach the item, which a screen reader names, and Enter saves.
#[test]
fn the_keys_reach_save_selection() {
    let dir = TempDir::new("group-keys");
    let path = dir.0.join("Filter.ron");
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let _ = ui
        .app_mut()
        .send(Message::Canvas(loom_canvas::CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let _ = ui.tap(Key::F10, Modifiers::SHIFT);
    assert_eq!(ui.app().overlays.tile_menu().map(|(module, _)| module), Some(4));
    let items = ui.app().tile_menu_items(4);
    let at = items
        .iter()
        .position(|(label, _)| label == SAVE_SELECTION)
        .expect("the item is on the menu");
    for _ in 0..at {
        let _ = ui.tap(Key::Down, Modifiers::NONE);
    }
    let tree = ui.a11y_tree();
    let item = tree.node(SAVE_SELECTION);
    assert_eq!(item.role(), accesskit::Role::MenuItem);
    fake::answer_save(Some(path.clone()));
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    assert!(path.is_file(), "{}", ui.app().alerts.status());
}

/// A group opened on its own is an ordinary patch, and saved, it stays a
/// group.
#[test]
fn a_group_opened_and_saved_stays_a_group() {
    let dir = TempDir::new("group-open");
    let path = dir.0.join("Bass voice.ron");
    let mut app = app_with(HOST, &dir.0);
    save_selection(&mut app, &VOICE, &path);
    assert!(app.open_for_command(&path));
    assert!(app.current_patch().group);
    let again: PathBuf = dir.0.join("Again.ron");
    assert!(app.write_to(again.clone()));
    assert!(Patch::from_ron(&std::fs::read_to_string(again).unwrap()).unwrap().group);
}

/// Audio in module data is saved beside a group and comes back when the
/// group is inserted into another patch.
#[test]
fn a_group_saved_with_audio_brings_its_audio_back() {
    use crate::audio_data::tests::{app_with_library, buffer, kick, load};
    use loom_core::ModuleId;
    const ONE: &str =
        "Patch(version: 1, modules: [PatchModule(id: 1, kind: \"test.data@1\", position: Some((0.0, 0.0)))])";
    let dir = TempDir::new("group-audio");
    let mut app = app_with_library(ONE, &dir.0);
    load(&mut app, ModuleId(1), 0, &kick(&dir.0));
    let path = dir.0.join("Drum.ron");
    save_selection(&mut app, &[1], &path);
    assert!(dir.0.join("Drum.audio").is_dir(), "{}", app.alerts.status());

    let mut other = app_with_library("Patch(version: 1, modules: [])", &dir.0);
    // The insert checks the audio's looks first, as work in the background.
    let held = crate::dialogs::fake::hold_work();
    insert(&mut other, &path, BrowserPlacement::Pointer(AT));
    let _ = other.send(Message::Tick);
    for _ in 0..8 {
        if crate::dialogs::fake::held_work() == 0 {
            break;
        }
        assert!(other.run_held_work(0));
    }
    drop(held);
    let &new = other
        .session
        .selection
        .iter()
        .next()
        .unwrap_or_else(|| panic!("{}", other.alerts.status()));
    let audio = buffer(&other, ModuleId(new), 0).expect("the audio came back");
    let first = buffer(&app, ModuleId(1), 0).unwrap();
    assert_eq!(audio.frames(), first.frames());
}
