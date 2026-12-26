//! Saved groups as the app meets them (`docs/design/sub-patches.md`, Saved
//! groups): Save selection to library writes what Copy writes, and the
//! browser pastes it back loose. Every test works in a library folder of
//! its own, on any machine.

use super::SAVE_SELECTION;
use crate::files::fake::{self, Asked};
use crate::library_tests::app_with;
use crate::ui_test::Ui;
use crate::{App, Message, browser};
use kudelma_canvas::BrowserPlacement;
use kudelma_core::ModuleId;
use kudelma_patch::Patch;
use kudelma_test::TempDir;
use kudelma_ui_core::{Key, Modifiers, Point, Rect, Size};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A voice with an assignment between two of its modules, a MIDI mapping,
/// and the Transport: cables cross the edge of [`VOICE`] both ways.
const HOST: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Host"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1", position: Some((0.0, 0.0))),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", params: {"shape": "Saw"}, position: Some((240.0, 0.0))),
        PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 300.0}, position: Some((870.0, 0.0))),
        PatchModule(id: 5, kind: "core.mod.envelope@1", params: {"decay": 0.4}, position: Some((240.0, 180.0))),
        PatchModule(id: 6, kind: "core.level.depth-offset@1", params: {"depth": 0.3}, position: Some((645.0, 180.0))),
        PatchModule(id: 7, kind: "core.mod.envelope@1", position: Some((240.0, 435.0))),
        PatchModule(id: 8, kind: "core.level.amplifier@1", params: {"gain": 0.3}, position: Some((1095.0, 405.0))),
        PatchModule(id: 9, kind: "core.io.audio-out@1", position: Some((1320.0, 405.0))),
        PatchModule(id: 10, kind: "core.clock.transport@1", position: Some((0.0, 285.0))),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (3, "pitch")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (1, "gate"), to: (5, "gate")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (6, "out"), to: (4, "cutoff")),
        PatchCable(from: (1, "gate"), to: (7, "gate")),
        PatchCable(from: (4, "low_pass"), to: (8, "in")),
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
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    app.paste(AT, kudelma_ui::ClipboardText::Text(text));
}

/// Two apps with [`HOST`] open, each after `setup`, which gives the tiles
/// to save and copy. One saves them as a group of `tiles` tiles and inserts
/// the group, the other copies and pastes them: both patches are then the
/// same, and so are their selections (#1094, Done when).
fn same_as_copy_and_paste(tiles: usize, setup: impl Fn(&mut App) -> Vec<u32>) {
    let dir = TempDir::new("group-same");
    let path = dir.0.join("Bass voice.ron");
    let mut saved = app_with(HOST, &dir.0);
    let ids = setup(&mut saved);
    save_selection(&mut saved, &ids, &path);
    let status = saved.alerts.status();
    assert!(
        status.starts_with(&format!("saved Bass voice ({tiles} modules) to ")),
        "{status}"
    );
    let file = Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(file.group, "the file is marked as a group");
    assert_eq!(file.metadata.name, "Bass voice", "named by the file");
    assert!(file.midi.is_empty(), "MIDI mappings stay, as on Copy");
    let modules = saved.session.controller.graph().nodes().count();
    insert(&mut saved, &path, BrowserPlacement::Pointer(AT));
    assert!(
        saved.session.controller.graph().nodes().count() > modules,
        "{}",
        saved.alerts.status()
    );
    assert!(
        saved.session.selection.iter().all(|id| !ids.contains(id)),
        "the inserted tiles are selected"
    );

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
    same_as_copy_and_paste(6, |_| VOICE.to_vec());
}

/// Inside a sub-patch, the group goes to the level the canvas shows.
#[test]
fn a_group_saved_and_inserted_inside_a_sub_patch() {
    same_as_copy_and_paste(4, |app| {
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
    same_as_copy_and_paste(5, |app| {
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

/// Only the Transport selected: the menu does not offer the item, and the
/// message, sent anyway, saves nothing, opens no dialog, and says why.
#[test]
fn a_selection_of_only_the_transport_saves_nothing() {
    let dir = TempDir::new("group-transport");
    let mut app = app_with(HOST, &dir.0);
    let _ = fake::asked();
    app.session.selection = [10].into_iter().collect();
    let offered = app
        .tile_menu_items(10)
        .into_iter()
        .any(|(label, _)| label == SAVE_SELECTION);
    assert!(!offered, "the Transport alone has nothing to save");
    let _ = app.send(Message::SaveSelectionToLibrary(10));
    assert_eq!(fake::asked(), []);
    assert_eq!(app.alerts.status(), crate::library_group::NOTHING_TO_SAVE);
}

/// The dialog starts in the library folder, under the tile's name for one
/// tile ("Multimode Filter") and "Group" for several.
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
            Asked::Save(Some(dir.0.join("Multimode Filter.ron"))),
            Asked::Save(Some(dir.0.join("Group.ron")))
        ]
    );
}

/// The status line says what was saved and what was inserted, and a screen
/// reader hears each, politely, the save without its path. The group row is
/// an option with its words and no "Sub-patch". After the pick the canvas
/// holds the focus, with the new tiles selected, and one step undoes it.
#[test]
fn the_status_line_says_the_save_and_the_insert() {
    let dir = TempDir::new("group-status");
    let path = dir.0.join("Bass voice.ron");
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let _ = ui.redraw();
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    ui.app_mut().session.selection = VOICE.into_iter().collect();
    fake::answer_save(Some(path.clone()));
    ui.send(Message::SaveSelectionToLibrary(VOICE[0]));
    let status = ui.app().alerts.status().to_string();
    assert_eq!(status, format!("saved Bass voice (6 modules) to {}", path.display()));
    assert_eq!(
        listener.hears(&mut ui),
        ["Saved \"Bass voice\": 6 modules"],
        "the result first, no path"
    );

    let before = ui.app().current_patch().modules.len();
    let item = ui.app().library.iter().find(|item| item.path == path).cloned().unwrap();
    ui.send(Message::Browser(browser::Message::Library(vec![item])));
    ui.send(Message::OpenBrowser);
    ui.redraw();
    let tree = ui.a11y_tree();
    let option = tree.node("Bass voice, Group");
    assert_eq!(option.role(), accesskit::Role::ListBoxOption);
    assert_eq!(option.description(), Some("Modules to add, from Bass voice.ron"));
    assert!(
        !tree
            .names()
            .iter()
            .any(|name| name.starts_with("Bass voice") && name.contains("Sub-patch"))
    );
    let _ = listener.hears(&mut ui);
    let row = ui.app().overlays.browser().unwrap().library_rows()[0].0;
    ui.send(Message::Browser(browser::Message::Pick(row)));
    let status = ui.app().alerts.status().to_string();
    assert_eq!(status, "Inserted \"Bass voice\": 6 modules");
    assert_eq!(listener.hears(&mut ui), [status]);
    let selected = ui.app().session.selection.clone();
    assert_eq!(selected.len(), 6);
    assert!(
        selected.iter().all(|id| !VOICE.contains(id)),
        "the new tiles are selected"
    );
    let _ = ui.redraw();
    assert_eq!(
        ui.runtime().focused(),
        Some(&crate::canvas::canvas_id()),
        "the canvas holds the focus"
    );
    ui.app_mut().undo();
    assert_eq!(
        ui.app().current_patch().modules.len(),
        before,
        "one step undoes the insert"
    );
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
    assert_eq!(row.description, "Modules to add, from Bass voice.ron");
    assert_eq!(browser::access::label(&row), "Bass voice, Group");
    let items = ui.app().library.clone();
    assert_eq!(browser::search_library(&items, "group").len(), 1);
    assert!(browser::search_library(&items, "sub-patch").is_empty());

    // No menu opens on it: not from a screen reader, and not from the menu key.
    let row = browser
        .model()
        .rows
        .iter()
        .position(|row| row.name == "Bass voice")
        .unwrap();
    ui.send(Message::Browser(browser::Message::Menu { row, by_key: true }));
    assert_eq!(ui.app().overlays.browser().unwrap().model().menu, None);
    ui.send(Message::Browser(browser::Message::Key(browser::Nav::Menu)));
    ui.redraw();
    assert_eq!(ui.app().overlays.browser().unwrap().model().menu, None);
    assert!(ui.text(browser::INSERT_LINKED).is_none());
    ui.app_mut().overlays.close_browser();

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

/// A group whose file names a role that only library items fill adds no
/// slot row for that role: a group is never a part.
#[test]
fn a_group_adds_no_slot_row_for_its_roles() {
    let dir = TempDir::new("group-roles");
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let path = dir.0.join("Bass voice.ron");
    save_selection(ui.app_mut(), &VOICE, &path);
    let mut file = Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
    file.roles = vec!["core.role.voice@1".to_string()];
    std::fs::write(&path, file.to_ron().unwrap()).unwrap();
    let voice_row = |ui: &mut Ui| {
        ui.app_mut().refresh_library_items();
        ui.send(Message::OpenBrowser);
        ui.redraw();
        let browser = ui.app().overlays.browser().expect("the browser is open");
        let found = browser.model().rows.iter().any(|row| row.name == "Voice slot");
        ui.app_mut().overlays.close_browser();
        found
    };
    assert!(!voice_row(&mut ui), "no Voice slot row for a group");
    file.group = false;
    std::fs::write(&path, file.to_ron().unwrap()).unwrap();
    assert!(voice_row(&mut ui), "the same file as a sub-patch fills Voice");
}

/// A swap to a library file that has become a saved group since the slot's
/// list was made is refused, and nothing changes: the list is kept, but the
/// file is read again for the swap.
#[test]
fn a_swap_to_a_file_that_became_a_group_is_refused() {
    let dir = TempDir::new("group-swap");
    let mut app = app_with(HOST, &dir.0);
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
    let path = dir.0.join("Bass voice.ron");
    save_selection(&mut app, &[3, 8], &path);
    let mut file = Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
    file.roles = vec![format!("{role}@1")];
    std::fs::write(&path, file.to_ron().unwrap()).unwrap();
    let before = (app.current_patch().to_ron().unwrap(), app.session.edits.history.len());
    let held = crate::dialogs::fake::hold_work();
    let _ = app.send(Message::SwapSlot {
        slot,
        to: crate::slots::SwapTarget::Library("Bass voice.ron".to_string()),
    });
    let _ = app.send(Message::Tick);
    for _ in 0..8 {
        if crate::dialogs::fake::held_work() == 0 {
            break;
        }
        assert!(app.run_held_work(0));
    }
    drop(held);
    assert_eq!(
        app.alerts.status(),
        "Cannot swap Filter: \"Bass voice.ron\" is a saved group, not a sub-patch"
    );
    assert_eq!(
        (app.current_patch().to_ron().unwrap(), app.session.edits.history.len()),
        before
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
    let ron = |app: &App| app.current_patch().to_ron().unwrap();
    let before = ron(ui.app());
    let steps = ui.app().session.edits.history.len();
    insert(ui.app_mut(), &path, BrowserPlacement::Toolbar(view));
    // The move to a free place is part of the one step: undo and redo give
    // back the patch exactly, positions included.
    let app = ui.app_mut();
    assert_eq!(app.session.edits.history.len(), steps + 1);
    let inserted = ron(app);
    let new: BTreeSet<u32> = app.session.selection.clone();
    app.undo();
    assert_eq!(ron(app), before);
    app.redo();
    assert_eq!(ron(app), inserted);
    app.session.selection = new;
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
    assert_eq!(
        app.session.selection,
        [7].into_iter().collect(),
        "the selection stays, as on Copy"
    );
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

/// Where a sub-patch tile's menu has both saves, each says what it saves,
/// since their labels differ by one word.
#[test]
fn both_saves_say_what_they_save() {
    let dir = TempDir::new("group-describe");
    let mut app = app_with(HOST, &dir.0);
    app.session.selection = [5, 6].into_iter().collect();
    app.make_subpatch();
    let instance = *app.session.selection.iter().next().unwrap();
    let described = |app: &mut App, selection: &[u32]| {
        app.session.selection = selection.iter().copied().collect();
        let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::TileMenu {
            widget: None,
            module: instance,
            at: Point::new(100.0, 100.0),
            area: Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            cell: None,
            point: None,
            by_key: false,
        }));
        let menu = app.menu_model().expect("the tile menu is open");
        app.overlays.close_tile_menu();
        menu.items
            .iter()
            .filter_map(|item| Some((item.label.clone(), item.description.clone()?)))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        described(&mut app, &[instance, 4]),
        [
            (
                "Save to library".to_string(),
                "Saves this tile as a sub-patch".to_string()
            ),
            (
                SAVE_SELECTION.to_string(),
                "Saves all selected tiles as a group".to_string()
            ),
        ]
    );
    assert_eq!(described(&mut app, &[instance]), [], "one save needs no words");
}

/// A tile the player renamed starts the dialog under its own name.
#[test]
fn a_renamed_tile_starts_the_dialog_under_its_name() {
    let dir = TempDir::new("group-label");
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}, label: Some("Bass filter"), position: Some((0.0, 0.0))),
    ])"#;
    let mut app = app_with(text, &dir.0);
    let _ = fake::asked();
    fake::answer_save(None);
    app.session.selection = [4].into_iter().collect();
    let _ = app.send(Message::SaveSelectionToLibrary(4));
    assert_eq!(fake::asked(), [Asked::Save(Some(dir.0.join("Bass filter.ron")))]);

    // A renamed sub-patch tile too, when a script or the keys ask for it alone.
    let mut app = app_with(
        &LAYERED.replace(
            "subpatch: Some(\"voice\"),",
            "subpatch: Some(\"voice\"), label: Some(\"Bass\"),",
        ),
        &dir.0,
    );
    fake::answer_save(None);
    app.session.selection = [2].into_iter().collect();
    let _ = app.send(Message::SaveSelectionToLibrary(2));
    assert_eq!(fake::asked(), [Asked::Save(Some(dir.0.join("Bass.ron")))]);
}

/// A plain Save to library started from the dialog is heard too, as
/// `Saved "Voice"`, so both library saves say they worked.
#[test]
fn save_to_library_from_the_dialog_is_heard() {
    let dir = crate::library_tests::library();
    let mut ui = Ui::with_app(app_with(crate::library_tests::HOST, &dir.0));
    let voice = crate::library_tests::insert(&mut ui, "Voice", false);
    let _ = ui.redraw();
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    fake::answer_save(Some(dir.0.join("Voice copy.ron")));
    ui.send(Message::SaveToLibrary(voice));
    assert_eq!(
        listener.hears(&mut ui),
        ["Saved \"Voice\""],
        "{}",
        ui.app().alerts.status()
    );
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
        .send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![4])));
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

/// Inserts the library item at `path` into `app` and runs the background
/// check of its audio's looks, which an insert with audio waits for.
fn insert_and_look(app: &mut App, path: &Path) {
    let held = crate::dialogs::fake::hold_work();
    insert(app, path, BrowserPlacement::Pointer(AT));
    let _ = app.send(Message::Tick);
    for _ in 0..8 {
        if crate::dialogs::fake::held_work() == 0 {
            break;
        }
        assert!(app.run_held_work(0));
    }
    drop(held);
}

/// How many modules play audio as long as `frames`.
fn playing(app: &App, frames: usize) -> usize {
    let graph = app.session.controller.graph();
    graph
        .nodes()
        .filter(|(id, _)| crate::audio_data::tests::buffer(app, *id, 0).is_some_and(|audio| audio.frames() == frames))
        .count()
}

/// Three modules with audio: one loose, one in a sub-patch, one the part
/// of a slot.
const THREE: &str = "Patch(version: 1, modules: [\
    PatchModule(id: 1, kind: \"test.data@1\", position: Some((0.0, 0.0))), \
    PatchModule(id: 2, kind: \"test.data@1\", position: Some((0.0, 300.0))), \
    PatchModule(id: 3, kind: \"test.data@1\", position: Some((0.0, 600.0)))])";

/// A patch whose three modules play audio, saved as the group `Drum.ron`:
/// one loose, one inside a sub-patch, one as a slot's part.
fn saved_with_audio(dir: &TempDir) -> (App, PathBuf, usize) {
    use crate::audio_data::tests::{app_with_library, buffer, kick, load};
    let mut app = app_with_library(THREE, &dir.0);
    for id in 1..=3 {
        load(&mut app, ModuleId(id), 0, &kick(&dir.0));
    }
    let frames = buffer(&app, ModuleId(1), 0).unwrap().frames();
    app.session.selection = [2].into_iter().collect();
    app.make_subpatch();
    let instance = *app.session.selection.iter().next().unwrap();
    let _ = app.send(Message::MakeSlot {
        module: 3,
        role: "core.role.source".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(ModuleId(3)).unwrap().0;
    assert_eq!(playing(&app, frames), 3);
    let path = dir.0.join("Drum.ron");
    save_selection(&mut app, &[1, instance, slot], &path);
    assert!(dir.0.join("Drum.audio").is_dir(), "{}", app.alerts.status());
    (app, path, frames)
}

/// Audio in module data is saved beside a group and comes back when the
/// group is inserted into another patch: of a loose module, of one inside a
/// sub-patch, and of a slot's part.
#[test]
fn a_group_saved_with_audio_brings_its_audio_back() {
    let dir = TempDir::new("group-audio");
    let (_app, path, frames) = saved_with_audio(&dir);
    let mut other = crate::audio_data::tests::app_with_library("Patch(version: 1, modules: [])", &dir.0);
    insert_and_look(&mut other, &path);
    assert_eq!(other.session.selection.len(), 3, "{}", other.alerts.status());
    assert_eq!(playing(&other, frames), 3, "each module's audio came back");
}

/// A group insert that is refused changes nothing: past the memory for
/// audio, and past the limit of data this version does not know. The
/// status line says why.
#[test]
fn a_refused_group_insert_changes_nothing() {
    let dir = TempDir::new("group-refused");
    let (_app, path, _) = saved_with_audio(&dir);
    let mut other = crate::audio_data::tests::app_with_library("Patch(version: 1, modules: [])", &dir.0);
    let before = unchanged(&other);
    crate::audio_data::tests::hold_at_most(&mut other, 1);
    insert_and_look(&mut other, &path);
    let status = other.alerts.status();
    assert!(status.starts_with("Cannot insert Drum: "), "{status}");
    assert_eq!(unchanged(&other), before);

    let text = format!(
        "Patch(version: 1, group: true, metadata: Metadata(name: \"Item\"), modules: [PatchModule(id: 6, kind: \"test.data@1\", {})])",
        crate::tests::unknown_data()
    );
    let item = dir.0.join("Item.ron");
    std::fs::write(&item, &text).unwrap();
    other.refresh_library_items();
    other.paste(AT, kudelma_ui::ClipboardText::Text(text));
    let before = unchanged(&other);
    insert(&mut other, &item, BrowserPlacement::Pointer(AT));
    let why = "the patch would hold more than 4 MB of data that this version does not know";
    assert_eq!(other.alerts.status(), format!("Cannot insert Item: {why}"));
    assert_eq!(unchanged(&other), before);
}

/// A linked library tile inside a group keeps its link when the group is
/// inserted, as a copy of that tile does (sub-patches.md, Saved groups).
#[test]
fn a_linked_tile_in_a_group_keeps_its_link() {
    let dir = crate::library_tests::library();
    let mut ui = Ui::with_app(app_with(crate::library_tests::HOST, &dir.0));
    let voice = crate::library_tests::insert(&mut ui, "Voice", true);
    let path = dir.0.join("Pair.ron");
    save_selection(ui.app_mut(), &[voice, 1], &path);
    let app = ui.app_mut();
    insert(app, &path, BrowserPlacement::Pointer(AT));
    let linked: Vec<u32> = app
        .session
        .selection
        .iter()
        .copied()
        .filter(|&id| app.session.hierarchy.library_of(ModuleId(id)) == Some("Voices/Voice.ron"))
        .collect();
    assert_eq!(linked.len(), 1, "{}", app.alerts.status());
    assert_ne!(linked[0], voice);
}

/// A note, and a Voice sub-patch tile that the test turns into a layer.
const LAYERED: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Layered"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.osc.oscillator@1", position: Some((0.0, 0.0))),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1", position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((200.0, 0.0))),
    ],
)"#;

/// The open patch, its history, and the selection: what a refused insert
/// leaves as it was.
fn unchanged(app: &App) -> (String, usize, BTreeSet<u32>) {
    (
        app.current_patch().to_ron().unwrap(),
        app.session.edits.history.len(),
        app.session.selection.clone(),
    )
}

/// A group insert while the canvas shows a layer or a select level is
/// refused with the level's words, as a paste there is, and nothing
/// changes (sub-patches.md, Saved groups).
#[test]
fn a_group_insert_at_a_layer_or_select_level_is_refused() {
    for mode in [kudelma_patch::Mode::Layer, kudelma_patch::Mode::Select] {
        let dir = TempDir::new("group-layer");
        let path = dir.0.join("Note.ron");
        let mut app = app_with(LAYERED, &dir.0);
        save_selection(&mut app, &[1], &path);
        let _ = app.send(Message::Mode(crate::modes::Message::SetMode { tile: 2, mode }));
        let _ = app.send(Message::Mode(crate::modes::Message::AddMember(2)));
        app.show_level(&kudelma_patch::ModulePath::top(2));
        let before = unchanged(&app);
        insert(&mut app, &path, BrowserPlacement::Pointer(AT));
        assert_eq!(app.alerts.status(), kudelma_patch::modes::only_members(mode));
        assert_eq!(unchanged(&app), before, "{mode:?}");
    }
}

/// A group that holds a linked Voice tile, inserted while the open patch is
/// Voice's own library file, is refused as a loop, and nothing changes
/// (sub-patches.md, Patch file).
#[test]
fn a_group_holding_a_link_to_the_open_file_is_refused() {
    let dir = crate::library_tests::library();
    let mut ui = Ui::with_app(app_with(crate::library_tests::HOST, &dir.0));
    let voice = crate::library_tests::insert(&mut ui, "Voice", true);
    let path = dir.0.join("Pair.ron");
    save_selection(ui.app_mut(), &[voice, 1], &path);
    let app = ui.app_mut();
    let file = dir.0.join("Voices/Voice.ron");
    assert!(
        app.open_for_command(&file),
        "the library file opens: {}",
        app.alerts.status()
    );
    app.refresh_library_items();
    let before = unchanged(app);
    insert(app, &path, BrowserPlacement::Pointer(AT));
    assert_eq!(
        app.alerts.status(),
        "Cannot insert Pair: sub-patch Voice › Pair contains itself"
    );
    assert_eq!(unchanged(app), before);
}

/// A group whose module's saved range does not hold its value loads with
/// the range widened, and the insert says so, as a library sub-patch's
/// insert does (sub-patches.md, Saved groups; control-ranges.md).
#[test]
fn a_group_insert_says_a_range_that_was_not_kept() {
    let dir = TempDir::new("group-range");
    let module = r#"PatchModule(id: 1, kind: "core.level.depth-offset@1", params: {"depth": 5.0}, ranges: {"depth": (-0.1, 0.1)})"#;
    let path = dir.0.join("Wide.ron");
    std::fs::write(
        &path,
        format!("Patch(version: 1, group: true, metadata: Metadata(name: \"Wide\"), modules: [{module}])"),
    )
    .unwrap();
    let sub = dir.0.join("Sub.ron");
    std::fs::write(
        &sub,
        format!("Patch(version: 1, metadata: Metadata(name: \"Sub\"), modules: [{module}])"),
    )
    .unwrap();
    let mut app = app_with("Patch(version: 1, modules: [])", &dir.0);
    insert(&mut app, &sub, BrowserPlacement::Pointer(AT));
    let sub_status = app.alerts.status().to_string();
    assert!(
        sub_status.contains("-0.1 to 0.1"),
        "a sub-patch's insert says it: {sub_status}"
    );
    insert(&mut app, &path, BrowserPlacement::Pointer(AT));
    let status = app.alerts.status();
    assert!(status.starts_with("Inserted \"Wide\": 1 module"), "{status}");
    assert!(status.contains("-0.1 to 0.1"), "{status}");
}

/// Audio that is not in memory, such as that of a missing file, cannot go
/// in a saved group. The save says so as a warning, as Copy does: it names
/// the one module that lost its audio, or counts only those that did, never
/// the group's size (sub-patches.md, Saved groups; clipboard.md, Audio).
#[test]
fn a_group_saved_without_its_audio_says_so() {
    let dir = TempDir::new("group-no-audio");
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 1, kind: "test.data@1", data: {"audio": Buffer(file: "Song.audio/gone.flac")}, position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", params: {"shape": "Saw"}, position: Some((240.0, 0.0))),
        PatchModule(id: 3, kind: "test.data@1", data: {"audio": Buffer(file: "Song.audio/also-gone.flac")}, position: Some((480.0, 0.0))),
    ])"#;
    let mut ui = Ui::with_app(app_with(text, &dir.0));
    let app = ui.app_mut();
    let path = dir.0.join("Drum.ron");
    save_selection(app, &[1, 2], &path);
    assert!(path.exists(), "the group is written: {}", app.alerts.status());
    let said = "Saved \"Drum\": Test Data without its audio";
    assert!(app.alerts.status().starts_with(said), "{}", app.alerts.status());
    let (heard, _) = crate::audio_data::tests::spoken(&mut ui).expect("a screen reader hears it");
    assert!(heard.starts_with(&format!("Warning: {said}")), "{heard}");
    let app = ui.app_mut();
    save_selection(app, &[1, 2, 3], &dir.0.join("Pair.ron"));
    let said = "Saved \"Pair\": 2 modules without their audio";
    assert!(app.alerts.status().starts_with(said), "{}", app.alerts.status());

    // Saved again over Drum.ron, named without its extension, so the app asks
    // to replace it: the answer's save says it too.
    app.session.selection = [1, 2].into();
    fake::answer_save(Some(dir.0.join("Drum")));
    let _ = app.send(Message::SaveSelectionToLibrary(1));
    assert!(app.ui_snapshot().question.is_some(), "the replace question");
    assert!(app.question_message(crate::question::Message::Answer(crate::question::Answer::Replace)));
    let said = "Saved \"Drum\": Test Data without its audio";
    assert!(app.alerts.status().starts_with(said), "{}", app.alerts.status());

    // The control channel's save_selection says it too.
    app.session.selection = [3].into();
    let _ = app.save_selection_to(dir.0.join("Script.ron"));
    let said = "Saved \"Script\": Test Data without its audio";
    assert!(app.alerts.status().starts_with(said), "{}", app.alerts.status());
}
