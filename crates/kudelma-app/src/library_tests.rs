//! The library and linked sub-patches, as the app meets them
//! (`docs/design/sub-patches.md`, Library, Linked library items, Copies
//! and editing; acceptance criteria under Copies, library, and linking).
//! Every test works in a temporary library folder of its own, on any
//! machine.

use crate::files::fake::{self, Asked};
use crate::ui_test::Ui;
use crate::{App, Loaded, Message, Source, browser};
use kudelma_core::{EngineConfig, ModuleId, ModuleNames, param};
use kudelma_modules::{filter, level, osc, phase, transport};
use kudelma_patch::{ModulePath, Patch};
use kudelma_test::TempDir;
use kudelma_ui_core::{Modifiers, Point};
use std::path::{Path, PathBuf};

/// A library item: a pitch port into a sine through an Amplifier whose gain
/// is exposed, out through a port.
const VOICE_FILE: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Voice", authors: ["Ada"]),
    modules: [
        PatchModule(id: 1, kind: "core.struct.input@1", label: Some("pitch"), position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.phase.generator@1", position: Some((200.0, 0.0))),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", position: Some((400.0, 0.0))),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.5}, position: Some((600.0, 0.0))),
        PatchModule(id: 5, kind: "core.struct.output@1", label: Some("out"), position: Some((800.0, 0.0))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "pitch")),
        PatchCable(from: (2, "phase"), to: (3, "phase")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
    exposed: [Exposed(name: "gain", module: 4, param: "gain")],
)"#;

/// [`VOICE_FILE`] with a Transport driving the sine and a Scale and Tuning
/// module feeding the phase generator, as a file saved from a top-level
/// patch would have them.
const ARP_FILE: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Arp"),
    modules: [
        PatchModule(id: 1, kind: "core.struct.input@1", label: Some("pitch"), position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.phase.generator@1", position: Some((200.0, 0.0))),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", position: Some((400.0, 0.0))),
        PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out"), position: Some((600.0, 0.0))),
        PatchModule(id: 5, kind: "core.clock.transport@1", position: Some((0.0, 200.0))),
        PatchModule(id: 6, kind: "core.pitch.scale@1", position: Some((0.0, 300.0))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "pitch")),
        PatchCable(from: (5, "beat_phase"), to: (3, "phase")),
        PatchCable(from: (6, "pitch"), to: (2, "reset")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)"#;

/// A flat host patch: a note, the audio output, and the Transport.
pub(crate) const HOST: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Host"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1", position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.io.audio-out@1", position: Some((600.0, 0.0))),
        PatchModule(id: 3, kind: "core.clock.transport@1", position: Some((0.0, 300.0))),
    ],
)"#;

/// The app with `text` open and no audio, reading linked sub-patches from
/// `library`.
pub(crate) fn app_with(text: &str, library: &Path) -> App {
    let patch = Patch::from_ron(text).unwrap();
    let loaded = Loaded::read(
        EngineConfig::default(),
        false,
        Source::Recovered(Box::new(patch)),
        &crate::patch_file::FolderLibrary {
            root: library.to_path_buf(),
        },
    )
    .unwrap();
    let mut app = App::assemble(
        Err("test".to_string()),
        48_000.0,
        loaded,
        1,
        &crate::tests::app_args(),
        crate::settings::Rig::empty(),
        false,
    );
    use_library(&mut app, library);
    app
}

/// Points the app's library preference at `dir`.
fn use_library(app: &mut App, dir: &Path) {
    let mut preferences = app.rig.store.saved().clone();
    preferences.library = Some(dir.to_path_buf());
    // With no preferences file the save fails, but the value is kept for
    // the run.
    let _ = app.rig.store.save(preferences);
    app.refresh_library_items();
}

/// Writes `text` at `relative` under `dir`, making the folders.
fn write(dir: &Path, relative: &str, text: &str) -> PathBuf {
    let path = dir.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    path
}

/// A temporary library folder with `Voices/Voice.ron` in it.
pub(crate) fn library() -> TempDir {
    let dir = TempDir::new("library");
    write(&dir.0, "Voices/Voice.ron", VOICE_FILE);
    dir
}

/// A library voice whose exposed gain sweeps a smaller range than its Multiply.
fn library_with_midi_range() -> TempDir {
    let dir = TempDir::new("library-midi-range");
    let mut voice = Patch::from_ron(VOICE_FILE).unwrap();
    voice.exposed[0].range = Some((0.25, 0.75));
    write(&dir.0, "Voices/Voice.ron", &voice.to_ron().unwrap());
    dir
}

/// Reads the engine's MIDI limit on the flattened parameter of this instance.
fn midi_gain_range(app: &App, instance: u32) -> Option<(f32, f32)> {
    let inside = app.session.hierarchy.path_of(ModuleId(instance));
    let amp = app.session.hierarchy.id_at(&inside, 4).expect("the Amplifier");
    let node = app.session.controller.graph().node(amp).unwrap();
    let index = param!(level::AMP, "gain").index();
    node.limit(index).map(|limit| (limit.min, limit.max))
}

/// Insert from the library applies the exposed range to the live MIDI target.
#[test]
fn inserting_a_sub_patch_sets_its_midi_range() {
    let dir = library_with_midi_range();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", false);
    assert_eq!(midi_gain_range(ui.app(), voice), Some((0.25, 0.75)));
}

/// Paste applies the exposed range to the new instance's own MIDI target.
#[test]
fn pasting_a_sub_patch_sets_its_midi_range() {
    let dir = library_with_midi_range();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let original = insert(&mut ui, "Voice", false);
    let app = ui.app_mut();
    let text = app.copy().expect("the inserted tile is selected");
    app.paste(
        kudelma_ui_core::Point::new(300.0, 300.0),
        kudelma_ui::ClipboardText::Text(text),
    );
    let mut selected = app.session.selection.iter().copied();
    let (Some(pasted), None) = (selected.next(), selected.next()) else {
        panic!("the pasted tile is selected");
    };
    assert_ne!(pasted, original);
    assert_eq!(midi_gain_range(app, pasted), Some((0.25, 0.75)));
}

/// Opens the module browser, which reads the library folder.
fn open_browser(ui: &mut Ui) {
    ui.send(Message::OpenBrowser);
    ui.redraw();
    assert!(ui.app().overlays.browser().is_some(), "the browser is open");
}

/// Inserts the library item called `name` from the browser, as a copy or
/// linked, and returns the new tile's id.
pub(crate) fn insert(ui: &mut Ui, name: &str, linked: bool) -> u32 {
    open_browser(ui);
    let row = ui
        .app()
        .overlays
        .browser()
        .unwrap()
        .library_rows()
        .into_iter()
        .find(|(_, item)| item.name == name)
        .map(|(row, _)| row)
        .unwrap_or_else(|| panic!("{name} is in the library list"));
    if linked {
        ui.send(Message::Browser(browser::Message::Menu { row, by_key: false }));
        ui.send(Message::Browser(browser::Message::InsertLinked(row)));
    } else {
        ui.send(Message::Browser(browser::Message::Pick(row)));
    }
    ui.redraw();
    assert!(ui.app().overlays.browser().is_none(), "the browser closed");
    let mut selected = ui.app().session.selection.iter();
    let (Some(&id), None) = (selected.next(), selected.next()) else {
        panic!("the new tile is selected: {}", ui.app().ui_snapshot().status);
    };
    id
}

/// The live gain of the Amplifier inside the sub-patch tile `instance`.
fn inner_gain(app: &App, instance: u32) -> f32 {
    let inside = app.session.hierarchy.path_of(ModuleId(instance));
    let amp = app.session.hierarchy.id_at(&inside, 4).expect("the Amplifier");
    let node = app.session.controller.graph().node(amp).unwrap();
    let gain = param!(level::AMP, "gain").index();
    node.descriptor.saved_values(&node.params)[gain]
}

/// The live tune of the phase generator inside the sub-patch tile
/// `instance`: a parameter the surface does not expose.
fn inner_tune(app: &App, instance: u32) -> f32 {
    let inside = app.session.hierarchy.path_of(ModuleId(instance));
    let generator = app.session.hierarchy.id_at(&inside, 2).expect("the phase generator");
    let node = app.session.controller.graph().node(generator).unwrap();
    let tune = param!(phase::PHASE, "tune").index();
    node.descriptor.saved_values(&node.params)[tune]
}

/// Sets the tune of the phase generator inside `instance` from inside, as
/// an edit: an edit inside the sub-patch, since the tune is not exposed.
fn set_inner_tune(app: &mut App, instance: u32, value: f32) {
    let inside = app.session.hierarchy.path_of(ModuleId(instance));
    let generator = app.session.hierarchy.id_at(&inside, 2).expect("the phase generator");
    let tune = param!(phase::PHASE, "tune").index();
    app.show_level(&inside);
    app.edit(|app| {
        app.set_param(generator.0, tune, value);
        app.commit();
    });
}

/// The module browser lists the library folder's patch files next to the
/// modules, marked as sub-patches; a right-click on one offers Insert
/// linked (sub-patches.md, Library).
#[test]
fn the_browser_lists_library_items_marked_as_sub_patches() {
    let dir = library();
    write(&dir.0, "Arp.ron", ARP_FILE);
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    open_browser(&mut ui);
    let rows: Vec<(usize, String)> = ui
        .app()
        .overlays
        .browser()
        .unwrap()
        .library_rows()
        .into_iter()
        .map(|(row, item)| (row, item.library.clone()))
        .collect();
    let browser = ui.app().overlays.browser().unwrap();
    let before = crate::builtin::ALL.len() + browser.results().len() + browser.slot_rows().len();
    assert_eq!(
        rows,
        [
            (before, "Arp.ron".to_string()),
            (before + 1, "Voices/Voice.ron".to_string())
        ],
        "after the built-ins, the modules, and the slot rows, by path"
    );
    // A search finds a sub-patch by its path, and the mark names what it
    // is. The folder separator distinguishes a path from module descriptions.
    ui.send(Message::Browser(browser::Message::Query("voices/".into())));
    ui.redraw();
    let browser = ui.app().overlays.browser().unwrap();
    assert_eq!(browser.library_rows().len(), 1);
    assert!(ui.text("Voice").is_some(), "the item's name");
    assert!(ui.text(browser::LIBRARY_MARK).is_some(), "marked as a sub-patch");
    assert!(ui.text("Voices/Voice.ron").is_some(), "the highlighted item's path");
    // The item's menu holds Insert linked.
    let row = ui.app().overlays.browser().unwrap().library_rows()[0].0;
    assert!(ui.text(browser::INSERT_LINKED).is_none());
    ui.send(Message::Browser(browser::Message::Menu { row, by_key: false }));
    ui.redraw();
    assert!(ui.text(browser::INSERT_LINKED).is_some(), "the menu opened");
}

/// Adding a library item inserts it as a copy: a tile with the file's
/// ports and surface, its inside placed as the file had it, no link, and
/// the patch plays through it. Undo takes it away whole.
#[test]
fn a_library_item_is_inserted_as_a_copy() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", false);
    let app = ui.app();
    assert_eq!(app.ui_snapshot().status, "Inserted Voice");
    assert_eq!(app.ui_snapshot().undo.as_deref(), Some("insert Voice"));
    assert_eq!(
        app.session.hierarchy.tile_name(ModuleId(voice)).as_deref(),
        Some("Voice")
    );
    assert_eq!(app.session.hierarchy.library_of(ModuleId(voice)), None);
    let tile = app
        .ui_snapshot()
        .tiles
        .into_iter()
        .find(|t| t.id == voice)
        .expect("the tile is on the canvas");
    assert_eq!(
        tile.inputs.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(),
        ["Pitch"]
    );
    assert_eq!(
        tile.outputs.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(),
        ["Out"]
    );
    assert_eq!(tile.widgets.len(), 1, "the exposed gain on the surface");
    assert_eq!(app.session.controller.graph().nodes().count(), 6);
    let inside = app.session.hierarchy.path_of(ModuleId(voice));
    let amp = app.session.hierarchy.id_at(&inside, 4).unwrap();
    assert_eq!(
        app.session.positions.get(&amp.0),
        Some(&(600.0, 0.0)),
        "placed as the file"
    );
    assert_eq!(inner_gain(app, voice), 0.5);
    let saved = app.current_patch();
    assert_eq!(saved.subpatches.len(), 1);
    assert_eq!(saved.subpatches["voice"].metadata.authors, ["Ada"], "credit travels");
    assert_eq!(saved.subpatches["voice"].library, None);

    ui.app_mut().undo();
    assert!(ui.app().session.hierarchy.is_flat());
    assert_eq!(ui.app().session.controller.graph().nodes().count(), 3);
}

/// Inserting a file that has a Transport and a Scale and Tuning module
/// drops both, turns their cables into ports on the tile, and says so in
/// the status bar; the patch still has its one Transport and no Scale and
/// Tuning module (sub-patches.md, Library; rule 8).
#[test]
fn inserting_a_file_with_patch_wide_modules_leaves_them_out_with_a_note() {
    let dir = library();
    write(&dir.0, "Arp.ron", ARP_FILE);
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let arp = insert(&mut ui, "Arp", false);
    let app = ui.app();
    assert_eq!(
        app.ui_snapshot().status,
        "Inserted Arp. Arp: its Transport was left out; connect its clock ports.; Arp: its Scale and Tuning was left out; connect its pitch ports."
    );
    let tile = app.ui_snapshot().tiles.into_iter().find(|t| t.id == arp).unwrap();
    assert_eq!(
        tile.inputs.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(),
        ["Pitch", "Phase", "Reset"],
        "the file's port, then one per dropped cable"
    );
    let graph = app.session.controller.graph();
    assert_eq!(
        graph.nodes().filter(|(_, n)| n.descriptor.role.is_transport()).count(),
        1
    );
    assert!(
        graph.nodes().all(|(_, n)| n.unknown.is_none()),
        "no placeholder for the scale module inside"
    );
    assert_eq!(
        graph.nodes().filter(|(_, n)| n.descriptor.role.is_scale()).count(),
        0,
        "the file's Scale and Tuning module stays out, at any level"
    );
    assert!(app.current_patch().subpatches["arp"].library.is_none());
}

/// Two linked instances of one library file have separate definitions in
/// the saved patch, each following the file (sub-patches.md, Copies and
/// editing).
#[test]
fn two_linked_instances_have_separate_definitions() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let first = insert(&mut ui, "Voice", true);
    let second = insert(&mut ui, "Voice", true);
    assert_ne!(first, second);
    let app = ui.app();
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(first)),
        Some("Voices/Voice.ron")
    );
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(second)),
        Some("Voices/Voice.ron")
    );
    let saved = app.current_patch();
    assert_eq!(saved.subpatches.len(), 2);
    assert!(
        saved
            .subpatches
            .values()
            .all(|d| d.library.as_deref() == Some("Voices/Voice.ron"))
    );
    let keys: Vec<Option<&str>> = saved
        .modules
        .iter()
        .filter(|m| m.is_instance())
        .map(|m| m.subpatch.as_deref())
        .collect();
    assert_eq!(keys, [Some("voice"), Some("voice 2")]);
    // The tile menu offers Unlink on a linked tile.
    let labels: Vec<String> = app.tile_menu_items(first).into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, ["Open", "Dissolve sub-patch", "Save to library", "Unlink"]);
}

/// Editing inside one linked instance unlinks it, as part of the edit's
/// step, and leaves the other unchanged and linked; changing an exposed
/// value keeps the link; Unlink on the tile menu is a step of its own
/// (sub-patches.md, Copies and editing).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads the parameter the sub-patch file exposes (ADR-0080)"
)]
fn editing_inside_a_linked_instance_unlinks_it_and_leaves_the_other() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let first = insert(&mut ui, "Voice", true);
    let second = insert(&mut ui, "Voice", true);
    let app = ui.app_mut();
    // An exposed value is the instance's: still linked.
    let target = app
        .session
        .hierarchy
        .exposed_target(ModuleId(first), kudelma_patch::ItemIndex(0))
        .unwrap();
    let gain = app
        .session
        .controller
        .graph()
        .node(target.module)
        .unwrap()
        .parameter_index(&target.param)
        .unwrap();
    app.edit(|app| {
        app.set_param(target.module.0, gain, 0.25);
        app.commit();
    });
    assert_eq!(inner_gain(app, first), 0.25);
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(first)),
        Some("Voices/Voice.ron"),
        "an exposed value is not an edit inside"
    );
    // A value that is not exposed is an edit inside.
    let inside = app.session.hierarchy.path_of(ModuleId(first));
    let generator = app.session.hierarchy.id_at(&inside, 2).unwrap();
    app.show_level(&inside);
    app.edit(|app| {
        app.set_param(generator.0, 0, 0.1);
        app.commit();
    });
    assert_eq!(
        app.ui_snapshot().status,
        "Voice is now a copy. It no longer follows the library."
    );
    assert!(app.session.hierarchy.surfaces_are_read(), "kept through the unlink");
    assert_eq!(app.session.hierarchy.library_of(ModuleId(first)), None);
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(second)),
        Some("Voices/Voice.ron"),
        "the other tile is untouched"
    );
    assert_eq!(inner_gain(app, second), 0.5);
    // One undo step brings the value and the link back.
    app.undo();
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(first)),
        Some("Voices/Voice.ron")
    );
    app.redo();
    assert_eq!(app.session.hierarchy.library_of(ModuleId(first)), None);

    // Unlink, from the tile menu, on the one still linked.
    app.show_level(&ModulePath::root());
    let _ = app.send(Message::Unlink(second));
    assert_eq!(
        app.ui_snapshot().status,
        "Voice is now a copy. It no longer follows the library."
    );
    assert_eq!(app.ui_snapshot().undo.as_deref(), Some("unlink Voice"));
    assert!(app.session.hierarchy.surfaces_are_read(), "kept through the unlink");
    assert_eq!(app.session.hierarchy.library_of(ModuleId(second)), None);
    app.undo();
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(second)),
        Some("Voices/Voice.ron")
    );
    let saved = app.current_patch();
    assert_eq!(saved.subpatches["voice"].library, None);
    assert_eq!(saved.subpatches["voice 2"].library.as_deref(), Some("Voices/Voice.ron"));
}

/// Save to library from one instance writes the file and changes no other
/// tile in the open patch; reloading the patch updates the linked one,
/// keeps its exposed value by name, and the status bar names it
/// (sub-patches.md, Linked library items).
#[test]
fn save_to_library_leaves_the_other_instance_until_the_patch_reloads() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let first = insert(&mut ui, "Voice", true);
    let second = insert(&mut ui, "Voice", true);
    let app = ui.app_mut();
    set_inner_tune(app, first, 0.1);
    assert_eq!(app.session.hierarchy.library_of(ModuleId(first)), None);
    // The second keeps an exposed value of its own.
    let target = app
        .session
        .hierarchy
        .exposed_target(ModuleId(second), kudelma_patch::ItemIndex(0))
        .unwrap();
    app.edit(|app| {
        app.set_param(target.module.0, 0, 0.25);
        app.commit();
    });
    let _ = fake::asked();
    // The copy asks where; the dialog starts in the library folder under
    // the sub-patch's name. Saving over the linked file is the point here.
    let voice_file = dir.0.join("Voices").join("Voice.ron");
    fake::answer_save(Some(voice_file.clone()));
    app.show_level(&ModulePath::root());
    let step = app.ui_snapshot().undo;
    let _ = app.send(Message::SaveToLibrary(first));
    assert_eq!(
        fake::asked(),
        [Asked::Save(Some(dir.0.join("Voice.ron")))],
        "a free name in the library folder"
    );
    assert_eq!(
        app.ui_snapshot().status,
        format!("saved Voice to {}", voice_file.display())
    );
    assert_eq!(app.ui_snapshot().undo, step, "writing a library file is not an edit");
    let written = Patch::from_ron(&std::fs::read_to_string(&voice_file).unwrap()).unwrap();
    assert_eq!(written.metadata.name, "Voice");
    assert_eq!(
        written.modules.iter().find(|m| m.id == 2).unwrap().params["tune"],
        kudelma_core::SavedValue::Number(0.1)
    );
    assert_eq!(written.exposed.len(), 1);
    assert_eq!(inner_gain(app, second), 0.25, "the other tile did not change");
    assert_ne!(inner_tune(app, second), 0.1);
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(second)),
        Some("Voices/Voice.ron")
    );

    // Saved and opened again, the linked tile takes the new file.
    let patch_file = dir.0.join("set.ron");
    crate::patch_file::save(&app.current_patch(), &patch_file).unwrap();
    assert!(app.open_for_command(&patch_file));
    assert_eq!(
        app.ui_snapshot().status,
        format!("opened {}: Updated from the library: Voice.", patch_file.display())
    );
    let reloaded = app.current_patch();
    let second_key = reloaded
        .modules
        .iter()
        .find(|m| m.id == second)
        .and_then(|m| m.subpatch.clone())
        .unwrap();
    assert_eq!(
        reloaded.subpatches[&second_key]
            .modules
            .iter()
            .find(|m| m.id == 2)
            .unwrap()
            .params["tune"],
        kudelma_core::SavedValue::Number(0.1),
        "the stored copy is the file's now"
    );
    assert_eq!(inner_tune(app, second), 0.1, "the linked tile plays the new file");
    assert_eq!(inner_gain(app, second), 0.25, "the exposed value is kept by name");
    assert_eq!(inner_tune(app, first), 0.1, "the unlinked copy keeps its own");
}

/// A missing library file loads the stored copy, with a status message
/// (sub-patches.md, rule 5); the linked instance still plays.
#[test]
fn a_missing_library_file_loads_the_stored_copy_with_a_status() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", true);
    let app = ui.app_mut();
    let patch_file = dir.0.join("set.ron");
    crate::patch_file::save(&app.current_patch(), &patch_file).unwrap();
    std::fs::remove_file(dir.0.join("Voices").join("Voice.ron")).unwrap();
    assert!(app.open_for_command(&patch_file));
    assert_eq!(
        app.ui_snapshot().status,
        format!(
            "opened {}: Voice: the library file \"Voices/Voice.ron\" is missing, so its stored copy is used.",
            patch_file.display()
        )
    );
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(voice)),
        Some("Voices/Voice.ron"),
        "still linked, for when the file comes back"
    );
    assert_eq!(inner_gain(app, voice), 0.5);
    assert_eq!(app.session.controller.graph().nodes().count(), 6);
}

/// A linked sub-patch whose file has become a saved group keeps its stored
/// copy and its ports when the patch opens, with a note (sub-patches.md,
/// Saved groups).
#[test]
fn a_linked_file_that_became_a_group_keeps_the_stored_copy() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", true);
    let app = ui.app_mut();
    let patch_file = dir.0.join("set.ron");
    crate::patch_file::save(&app.current_patch(), &patch_file).unwrap();
    let group = VOICE_FILE.replacen("Patch(", "Patch(group: true, ", 1);
    write(&dir.0, "Voices/Voice.ron", &group);
    assert!(app.open_for_command(&patch_file));
    assert_eq!(
        app.ui_snapshot().status,
        format!(
            "opened {}: Voice: the library file \"Voices/Voice.ron\" does not load (it is a saved group, not a sub-patch), so its stored copy is used.",
            patch_file.display()
        )
    );
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(voice)),
        Some("Voices/Voice.ron")
    );
    assert_eq!(inner_gain(app, voice), 0.5);
    assert_eq!(app.session.controller.graph().nodes().count(), 6);
}

/// Save selection never replaces a library file that is not a group: not
/// through the dialog, and not through the control channel's
/// `save_selection` (sub-patches.md, Saved groups).
#[test]
fn save_selection_never_replaces_a_sub_patch_file() {
    let dir = library();
    let target = dir.0.join("Voices").join("Voice.ron");
    let refused = "Voice.ron is a sub-patch in your library. Choose another name.";
    let mut app = app_with(HOST, &dir.0);
    app.session.selection = [1, 2].into();
    fake::answer_save(Some(target.clone()));
    let _ = app.send(Message::SaveSelectionToLibrary(1));
    assert_eq!(app.alerts.status(), refused);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), VOICE_FILE);

    let line = serde_json::json!({ "cmd": "save_selection", "path": target }).to_string();
    let answer = crate::control::tests::start(&mut app, &line);
    crate::control::tests::show_frames(&mut app);
    assert_eq!(answer.try_recv().unwrap().unwrap_err(), refused);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), VOICE_FILE);
}

/// A chain of library links that comes back on itself leaves the stored
/// copy when the patch loads, with a note naming the loop, and a link that
/// would make a file contain itself is refused when inserted
/// (sub-patches.md, Patch file; rule 5).
#[test]
fn a_link_loop_keeps_the_stored_copy_and_a_self_link_is_refused_on_insert() {
    let dir = library();
    // A links to B, and B links to A.
    let mut a = Patch::from_ron(VOICE_FILE).unwrap();
    a.metadata.name = "A".to_string();
    let mut b = Patch::new("B");
    let mut a_in_b = kudelma_patch::SubPatch::new("A");
    a_in_b.library = Some("A.ron".to_string());
    b.subpatches.insert("a".to_string(), a_in_b);
    b.modules.push(instance(1, "a"));
    let mut b_in_a = kudelma_patch::SubPatch::new("B");
    b_in_a.library = Some("B.ron".to_string());
    a.subpatches.insert("b".to_string(), b_in_a);
    a.modules.push(instance(9, "b"));
    write(&dir.0, "A.ron", &a.to_ron().unwrap());
    write(&dir.0, "B.ron", &b.to_ron().unwrap());
    let mut host = Patch::from_ron(HOST).unwrap();
    let mut linked = kudelma_patch::SubPatch::new("A");
    linked.library = Some("A.ron".to_string());
    host.subpatches.insert("a".to_string(), linked);
    host.modules.push(instance(4, "a"));
    let patch_file = write(&dir.0, "set.ron", &host.to_ron().unwrap());

    let mut app = app_with(HOST, &dir.0);
    assert!(app.open_path(&patch_file), "a patch always opens");
    assert!(
        app.ui_snapshot()
            .status
            .contains("A: the library links loop (A › B › A), so its stored copy is used."),
        "{}",
        app.ui_snapshot().status
    );
    assert!(!app.session.hierarchy.is_flat());

    // Inserting a file linked inside a sub-patch that follows that file.
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", true);
    let inside = ui.app().session.hierarchy.path_of(ModuleId(voice));
    ui.app_mut().show_level(&inside);
    ui.redraw();
    open_browser(&mut ui);
    let row = ui
        .app()
        .overlays
        .browser()
        .unwrap()
        .library_rows()
        .into_iter()
        .find(|(_, item)| item.name == "Voice")
        .unwrap()
        .0;
    ui.send(Message::Browser(browser::Message::InsertLinked(row)));
    assert_eq!(
        ui.app().ui_snapshot().status,
        "Cannot insert Voice: sub-patch Voice › Voice contains itself"
    );
    assert_eq!(
        ui.app().session.controller.graph().nodes().count(),
        6,
        "nothing was added"
    );
}

/// An instance module of `key` with id `id`, for a hand-made patch.
fn instance(id: u32, key: &str) -> kudelma_patch::PatchModule {
    kudelma_patch::PatchModule {
        id,
        kind: kudelma_patch::SUBPATCH_KIND.to_string(),
        subpatch: Some(key.to_string()),
        slot: None,
        label: None,
        params: Default::default(),
        position: None,
        size: None,
        ranges: Default::default(),
        data: Default::default(),
    }
}

/// Inside a sub-patch, the toolbar offers Save to library for it; the
/// dialog starts in the library folder under the sub-patch's name, and
/// the file written opens on its own as a patch, with its ports as modules
/// and its surface kept (sub-patches.md, Library).
#[test]
fn save_to_library_inside_a_sub_patch_writes_a_file_that_opens_on_its_own() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", false);
    let offered = |ui: &Ui| {
        ui.app()
            .toolbar_model()
            .buttons
            .iter()
            .any(|button| button.name == "save_to_library")
    };
    assert!(!offered(&ui), "not at the top level");
    let inside = ui.app().session.hierarchy.path_of(ModuleId(voice));
    ui.app_mut().show_level(&inside);
    ui.redraw();
    let _ = fake::asked();
    let target = dir.0.join("Mine").join("Lead.ron");
    fake::answer_save(Some(target.clone()));
    assert!(offered(&ui), "inside the sub-patch");
    ui.choose(crate::toolbar::BarMenu::File, "save_to_library");
    assert_eq!(
        fake::asked(),
        [Asked::Save(Some(dir.0.join("Voice.ron")))],
        "the library folder, under the sub-patch's name"
    );
    assert!(target.is_file());
    // Opened on its own, it is a flat patch with its ports as modules.
    assert!(ui.app_mut().open_for_command(&target));
    let app = ui.app();
    assert!(app.session.hierarchy.is_flat());
    assert_eq!(app.patch_name(), "Lead.ron");
    assert_eq!(app.session.document.info().name, "Voice");
    let mut titles: Vec<String> = app.ui_snapshot().tiles.iter().map(|t| t.title.clone()).collect();
    titles.sort();
    assert!(titles.iter().any(|t| t == "Sub-patch Input"), "{titles:?}");
    assert!(titles.iter().any(|t| t == "Sub-patch Output"), "{titles:?}");
    assert_eq!(
        app.current_patch().exposed.len(),
        1,
        "the surface is kept for the next insert"
    );
    assert_eq!(app.current_patch().metadata.authors, ["Ada"]);
}

/// Save to library at the top level, or by a script, is refused with a
/// reason.
#[test]
fn save_to_library_needs_a_sub_patch_and_a_player() {
    let dir = library();
    let mut app = app_with(HOST, &dir.0);
    let _ = app.send(Message::File(crate::FileAction::SaveToLibrary));
    assert_eq!(app.ui_snapshot().status, crate::file_commands::SAVE_TO_LIBRARY_INSIDE);
    let _ = app.send(Message::SaveToLibrary(1));
    assert_eq!(app.ui_snapshot().status, crate::file_commands::SAVE_TO_LIBRARY_INSIDE);
}

/// Copy and paste of a sub-patch tile make an independent copy with its
/// own definition: editing inside the copy does not change the original,
/// and a copy of a linked tile is linked to the same file (sub-patches.md,
/// Copies and editing).
#[test]
fn pasting_a_sub_patch_tile_and_editing_inside_the_copy_leaves_the_original() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", true);
    let app = ui.app_mut();
    app.session.selection = [voice].into_iter().collect();
    let text = app.copy().expect("a sub-patch tile copies");
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    assert_eq!(app.ui_snapshot().status, "Copied Voice");
    let copied = Patch::from_ron(&text).unwrap();
    assert_eq!(copied.subpatches.len(), 1, "the definition travels with the tile");
    assert!(copied.modules.iter().any(|m| m.is_instance()));
    app.paste(
        kudelma_ui_core::Point::new(300.0, 300.0),
        kudelma_ui::ClipboardText::Text(text.clone()),
    );
    assert_eq!(app.ui_snapshot().status, "Pasted Voice");
    assert_eq!(app.ui_snapshot().undo.as_deref(), Some("paste Voice"));
    let copy = *app.session.selection.iter().next().unwrap();
    assert_ne!(copy, voice);
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(copy)),
        Some("Voices/Voice.ron"),
        "a copy of a linked tile is linked to the same file"
    );
    assert_eq!(app.current_patch().subpatches.len(), 2, "its own definition");

    set_inner_tune(app, copy, 0.1);
    assert_eq!(inner_tune(app, copy), 0.1);
    assert_ne!(inner_tune(app, voice), 0.1, "the original is unchanged");
    assert_eq!(inner_gain(app, voice), 0.5);
    assert_eq!(app.session.hierarchy.library_of(ModuleId(copy)), None);
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(voice)),
        Some("Voices/Voice.ron")
    );
    // Undo takes the whole paste away; redo brings it back.
    app.undo();
    app.undo();
    assert_eq!(app.current_patch().subpatches.len(), 1);
    app.redo();
    assert_eq!(app.current_patch().subpatches.len(), 2);
}

/// Duplicate of a sub-patch tile keeps the cables that came into it, and
/// cut takes it out whole; a text with a Transport pastes without it,
/// with a note (sub-patches.md, rule 8).
#[test]
fn duplicate_and_cut_carry_a_sub_patch_tile_and_paste_leaves_the_transport_out() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", false);
    let app = ui.app_mut();
    // Cable the note into the tile and the tile into the output.
    let lid = app.session.hierarchy.path_of(ModuleId(voice)).last();
    let root = ModulePath::root();
    assert!(app.change_hierarchy("connect", |h, _| {
        h.connect(&root, (1, "pitch".to_string()), (lid, "pitch".to_string()));
        h.connect(&root, (lid, "out".to_string()), (2, "in".to_string()));
        Ok(())
    }));
    app.commit();
    app.session.selection = [voice].into_iter().collect();
    app.duplicate();
    assert_eq!(app.ui_snapshot().status, "Duplicated Voice");
    let copy = *app.session.selection.iter().next().unwrap();
    assert_ne!(copy, voice);
    let saved = app.current_patch();
    let copy_lid = app.session.hierarchy.path_of(ModuleId(copy)).last();
    assert!(
        saved
            .cables
            .iter()
            .any(|c| c.from == (1, "pitch".to_string()) && c.to == (copy_lid, "pitch".to_string())),
        "the copy is fed by the same note"
    );
    assert!(
        !saved.cables.iter().any(|c| c.from.0 == copy_lid),
        "the outgoing cable is not copied"
    );
    assert_eq!(saved.subpatches.len(), 2);

    // Cut takes the copy out, inside and all, as one step.
    let before = app.session.controller.graph().nodes().count();
    app.session.selection = [copy].into_iter().collect();
    let text = app.cut().expect("the copy cuts");
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    assert_eq!(app.session.controller.graph().nodes().count(), before - 3);
    assert_eq!(app.ui_snapshot().undo.as_deref(), Some("cut Voice"));
    assert_eq!(app.current_patch().subpatches.len(), 1);
    app.undo();
    assert_eq!(app.current_patch().subpatches.len(), 2);

    // Pasted text that holds a Transport leaves it out, and says so.
    let mut with_transport = Patch::from_ron(&text).unwrap();
    with_transport.modules.push(kudelma_patch::PatchModule {
        id: 99,
        kind: transport::TRANSPORT.kind(),
        subpatch: None,
        slot: None,
        label: None,
        params: Default::default(),
        position: None,
        size: None,
        ranges: Default::default(),
        data: Default::default(),
    });
    let inside = app.session.hierarchy.path_of(ModuleId(voice));
    app.show_level(&inside);
    app.paste(
        kudelma_ui_core::Point::ORIGIN,
        kudelma_ui::ClipboardText::Text(with_transport.to_ron().unwrap()),
    );
    assert_eq!(
        app.ui_snapshot().status,
        "Pasted Voice. The Transport was left out: a patch has one, at the top level."
    );
    assert_eq!(
        app.session
            .controller
            .graph()
            .nodes()
            .filter(|(_, n)| n.descriptor.role.is_transport())
            .count(),
        1
    );
    assert_eq!(
        app.current_patch().subpatches.len(),
        3,
        "a sub-patch inside a sub-patch"
    );
}

/// The Scale and Tuning module is patch-wide too: copy leaves it out,
/// duplicate makes no second one, and cut leaves it where it is, since the
/// clipboard did not take it (sub-patches.md, rule 8; clipboard.md, rule 6).
#[test]
fn a_scale_module_stays_out_of_copies_and_stays_put_on_cut() {
    let dir = library();
    let text = r#"Patch(
        version: 1,
        metadata: Metadata(name: "Host"),
        modules: [
            PatchModule(id: 1, kind: "core.osc.oscillator@1", position: Some((0.0, 0.0))),
            PatchModule(id: 2, kind: "core.pitch.scale@1", position: Some((200.0, 0.0))),
            PatchModule(id: 3, kind: "core.clock.transport@1", position: Some((0.0, 300.0))),
        ],
    )"#;
    let mut app = app_with(text, &dir.0);
    assert!(
        app.session
            .controller
            .graph()
            .node(ModuleId(2))
            .unwrap()
            .unknown
            .is_none(),
        "the scale module loads as itself"
    );
    app.session.selection = [1, 2, 3].into_iter().collect();
    let text = app.copy().expect("the sine copies");
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    assert_eq!(app.ui_snapshot().status, "Copied Oscillator");
    let copied = Patch::from_ron(&text).unwrap();
    assert_eq!(copied.modules.len(), 1);
    assert_eq!(copied.modules[0].kind, osc::OSCILLATOR.kind());
    app.duplicate();
    assert_eq!(app.ui_snapshot().status, "Duplicated Oscillator");
    assert_eq!(
        app.session.controller.graph().nodes().count(),
        4,
        "one sine more, nothing else"
    );
    app.session.selection = [1, 2, 3].into_iter().collect();
    app.cut();
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    assert_eq!(app.ui_snapshot().status, "Cut Oscillator");
    assert!(app.session.controller.graph().node(ModuleId(1)).is_none());
    assert!(
        app.session.controller.graph().node(ModuleId(2)).is_some(),
        "the scale module stays"
    );
    assert!(
        app.session.controller.graph().node(ModuleId(3)).is_some(),
        "the Transport stays"
    );
}

/// Recovery installs the saved voice and its wiring even if the linked
/// file lost its audio output after the recovery copy was written.
#[test]
fn a_recovery_copy_keeps_its_linked_sound_and_connections() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", true);
    let app = ui.app_mut();
    let lid = app.session.hierarchy.path_of(ModuleId(voice)).last();
    let root = ModulePath::root();
    assert!(app.change_hierarchy("connect", |hierarchy, _| {
        hierarchy.connect(&root, (lid, "out".to_string()), (2, "in".to_string()));
        Ok(())
    }));
    app.commit();
    let saved = app.current_patch();
    write(
        &dir.0,
        "Voices/Voice.ron",
        &VOICE_FILE.replace("Some(\"out\")", "Some(\"other\")"),
    );
    assert!(app.replace(Source::Recovered(Box::new(saved.clone()))));
    assert_eq!(app.current_patch(), saved);
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(voice)),
        Some("Voices/Voice.ron")
    );
    assert!(app.session.document.load_notes().is_empty());
}

/// A library file that renamed a port still lets the patch open: the
/// cable out of the old port goes, the status bar says what went, and the
/// tile plays from the new file. A file whose fresh copy cannot play at
/// all leaves the stored copy, with a note (sub-patches.md, rule 5).
#[test]
fn a_changed_library_file_never_stops_the_patch_from_opening() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", true);
    let app = ui.app_mut();
    let lid = app.session.hierarchy.path_of(ModuleId(voice)).last();
    let root = ModulePath::root();
    assert!(app.change_hierarchy("connect", |h, _| {
        h.connect(&root, (1, "pitch".to_string()), (lid, "pitch".to_string()));
        h.connect(&root, (lid, "out".to_string()), (2, "in".to_string()));
        Ok(())
    }));
    app.commit();
    let patch_file = dir.0.join("set.ron");
    crate::patch_file::save(&app.current_patch(), &patch_file).unwrap();

    // The file renames its output port.
    write(
        &dir.0,
        "Voices/Voice.ron",
        &VOICE_FILE.replace("label: Some(\"out\")", "label: Some(\"audio\")"),
    );
    assert!(app.open_for_command(&patch_file));
    assert_eq!(
        app.ui_snapshot().status,
        format!(
            "opened {}: Voice: the library file no longer has \"out\"; its cable was removed.; Updated from the library: Voice.",
            patch_file.display()
        )
    );
    let tile = app.ui_snapshot().tiles.into_iter().find(|t| t.id == voice).unwrap();
    assert_eq!(tile.outputs[0].label, "Audio");
    assert_eq!(app.current_patch().cables.len(), 1, "the note into the tile stays");

    // The file's fresh copy cannot play: it exposes a module it does not
    // have. The stored copy plays instead.
    write(
        &dir.0,
        "Voices/Voice.ron",
        &VOICE_FILE.replace("module: 4, param: \"gain\"", "module: 99, param: \"gain\""),
    );
    assert!(app.open_path(&patch_file));
    let status = app.ui_snapshot().status;
    assert!(status.contains("The library's changes could not be used ("), "{status}");
    assert!(
        !status.contains("Updated from the library") && !status.contains("was removed"),
        "no refresh is claimed: {status}"
    );
    assert_eq!(inner_gain(app, voice), 0.5, "the stored copy plays");
    assert_eq!(
        app.session.controller.graph().cables().count(),
        4,
        "the note in, the two inside, and the stored copy's out to the output"
    );
}

/// A library file opened on its own cannot take a link to itself, or to a
/// file whose links reach it: the file would contain itself
/// (sub-patches.md, Patch file). A copy of itself is fine.
#[test]
fn inserting_the_open_library_file_into_itself_is_refused() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    assert!(ui.app_mut().open_path(&dir.0.join("Voices").join("Voice.ron")));
    ui.redraw();
    open_browser(&mut ui);
    let row = ui
        .app()
        .overlays
        .browser()
        .unwrap()
        .library_rows()
        .into_iter()
        .find(|(_, item)| item.name == "Voice")
        .unwrap()
        .0;
    ui.send(Message::Browser(browser::Message::InsertLinked(row)));
    assert_eq!(
        ui.app().ui_snapshot().status,
        "Cannot insert Voice: sub-patch Voice › Voice contains itself"
    );
    assert!(ui.app().session.hierarchy.is_flat(), "nothing was added");
    let copy = insert(&mut ui, "Voice", false);
    assert_eq!(ui.app().session.hierarchy.library_of(ModuleId(copy)), None);
}

/// Save to library with a name typed without its extension, when a file
/// of that name exists, asks before replacing it, as Save As does.
#[test]
fn save_to_library_asks_before_replacing_a_file_named_without_its_extension() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", false);
    let app = ui.app_mut();
    let _ = fake::asked();
    let target = dir.0.join("Voices").join("Voice.ron");
    let before = std::fs::read_to_string(&target).unwrap();
    // A fresh name the dialog did not check, with Voice.ron already there.
    fake::answer_save(Some(dir.0.join("Voices").join("Voice")));
    let _ = app.send(Message::SaveToLibrary(voice));
    let question = app.ui_snapshot().question.expect("the replace question");
    assert_eq!(question.title, "Replace \"Voice.ron\"?");
    assert_eq!(question.primary, "cancel");
    assert!(app.question_message(crate::question::Message::Answer(crate::question::Answer::Replace)));
    assert_eq!(app.ui_snapshot().status, format!("saved Voice to {}", target.display()));
    assert_ne!(std::fs::read_to_string(&target).unwrap(), before, "positions differ");
    assert!(app.ui_snapshot().question.is_none());
}

/// A MIDI control that moves a value inside a linked tile which is not
/// exposed changes the stored copy, so it unlinks the tile as an edit
/// would; one on an exposed value keeps the link (Notes from building).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads the parameter the sub-patch file exposes (ADR-0080)"
)]
fn a_midi_control_moving_an_unexposed_inner_value_unlinks_the_tile() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let first = insert(&mut ui, "Voice", true);
    let second = insert(&mut ui, "Voice", true);
    let app = ui.app_mut();
    let inside = app.session.hierarchy.path_of(ModuleId(first));
    let generator = app.session.hierarchy.id_at(&inside, 2).unwrap();
    let exposed = app
        .session
        .hierarchy
        .exposed_target(ModuleId(second), kudelma_patch::ItemIndex(0))
        .unwrap();
    let gain = app
        .session
        .controller
        .graph()
        .node(exposed.module)
        .unwrap()
        .parameter_index(&exposed.param)
        .unwrap();
    // Mapped straight on the controller, so the mapping itself is not an
    // edit here: controller 7 moves the first tile's tune, controller 8
    // the second tile's exposed gain.
    let cc = |controller: u8| kudelma_core::MidiControl { channel: 0, controller };
    app.session.controller.map_midi(cc(7), generator, 0).unwrap();
    app.session.controller.map_midi(cc(8), exposed.module, gain).unwrap();
    app.commit();
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(first)),
        Some("Voices/Voice.ron")
    );
    // The check that costs an unflatten runs only while a mapping can
    // change a stored copy: not for the exposed gain alone.
    assert!(app.midi_may_edit_a_linked_tile());
    app.session.controller.unmap_midi(generator, 0).unwrap();
    assert!(!app.midi_may_edit_a_linked_tile(), "an exposed value is the instance's");
    app.session.controller.map_midi(cc(7), generator, 0).unwrap();
    app.commit();
    let midi = app.rig.midi.input.clone().expect("the idle engine's MIDI input");
    assert!(kudelma_host_desktop::send_midi(
        &midi,
        kudelma_core::MidiEvent::from_bytes(0, &[0xB0, 8, 100])
    ));
    app.process(128);
    let _ = app.send(Message::Midi);
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(second)),
        Some("Voices/Voice.ron"),
        "an exposed value moved by MIDI keeps the link"
    );
    assert!(kudelma_host_desktop::send_midi(
        &midi,
        kudelma_core::MidiEvent::from_bytes(0, &[0xB0, 7, 100])
    ));
    app.process(128);
    let _ = app.send(Message::Midi);
    assert_eq!(
        app.ui_snapshot().status,
        "Voice is now a copy. It no longer follows the library."
    );
    assert!(app.session.hierarchy.surfaces_are_read(), "kept through the unlink");
    assert_eq!(app.session.hierarchy.library_of(ModuleId(first)), None);
    assert_eq!(
        app.session.hierarchy.library_of(ModuleId(second)),
        Some("Voices/Voice.ron")
    );
}

/// A library file that declares the Filter role: a one-pole behind `in`
/// and `out` ports, with its cutoff exposed under the role's name.
const COMB_FILE: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Comb"),
    modules: [
        PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in")),
        PatchModule(id: 2, kind: "core.filter.gentle@1", params: {"cutoff": 500.0}),
        PatchModule(id: 3, kind: "core.struct.output@1", label: Some("out")),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "low_pass"), to: (3, "in")),
    ],
    exposed: [Exposed(name: "cutoff", module: 2, param: "cutoff")],
    roles: ["core.role.filter@1"],
)"#;

/// Noise into a top-level Filter slot holding a Multimode Filter.
const SLOT_HOST: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Host"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1", position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 300.0}, position: Some((200.0, 0.0))),
        PatchModule(id: 3, kind: "core.io.audio-out@1", position: Some((600.0, 0.0))),
        PatchModule(id: 4, kind: "core.clock.transport@1", position: Some((0.0, 300.0))),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2))), position: Some((200.0, 0.0))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (9, "in")),
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
)"#;

/// A library item whose file declares the slot's role is offered in the
/// slot's Swap list, and swapping to it inserts it as a copy with the
/// cutoff carried across (sub-patches.md, Slots: Swap).
#[test]
fn a_library_item_that_declares_the_role_can_fill_a_slot() {
    let dir = library();
    write(&dir.0, "Filters/Comb.ron", COMB_FILE);
    let mut app = app_with(SLOT_HOST, &dir.0);
    let labels: Vec<String> = app.tile_menu_items(9).into_iter().map(|(l, _)| l).collect();
    assert!(labels.contains(&"Swap to Comb".to_string()), "{labels:?}");
    assert!(!labels.contains(&"Swap to Voice".to_string()), "Voice declares no role");
    let _ = app.send(Message::SwapSlot {
        slot: 9,
        to: crate::slots::SwapTarget::Library("Filters/Comb.ron".to_string()),
    });
    assert_eq!(app.alerts.status(), "Swapped Filter to Comb.");
    let part = app.session.hierarchy.part_of_slot(ModuleId(9)).expect("a part");
    assert_eq!(app.session.hierarchy.tile_name(part).as_deref(), Some("Comb"));
    assert_eq!(app.session.hierarchy.library_of(part), None, "inserted as a copy");
    let target = app
        .session
        .hierarchy
        .exposed_target(part, kudelma_patch::ItemIndex(0))
        .expect("the comb's cutoff");
    let node = app.session.controller.graph().node(target.module).unwrap();
    let index = param!(filter::ONEPOLE, "cutoff").index();
    assert_eq!(node.params[index], 300.0, "the Multimode Filter's cutoff came across");
    let saved = app.current_patch();
    assert_eq!(saved.subpatches.len(), 1);
    assert_eq!(saved.subpatches.values().next().unwrap().roles, ["core.role.filter@1"]);
}

/// A library file whose panel needs repair is inserted with the panel put
/// right, and the note names the sub-patch.
#[test]
fn inserting_a_file_with_a_bad_panel_says_what_was_put_right() {
    let dir = TempDir::new("library-panel");
    let mut voice = Patch::from_ron(VOICE_FILE).unwrap();
    voice.panel = Some(kudelma_patch::DesignedPanel {
        size: (300, 4),
        ..kudelma_patch::DesignedPanel::default()
    });
    write(&dir.0, "Voices/Voice.ron", &voice.to_ron().unwrap());
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let tile = insert(&mut ui, "Voice", false);
    let status = ui.app().alerts.status().to_string();
    assert!(
        status
            .contains("Voice: its panel was put right: \"gain\" was added; its size changed from 300 by 4 to 64 by 4."),
        "{status}"
    );
    let path = ui.app().session.hierarchy.path_of(ModuleId(tile));
    let panel = ui.app().session.hierarchy.panel_at(&path).expect("a designed panel");
    assert_eq!(panel.widgets[0].bind, "gain");
}

/// A part from the library is settled whole when a slot takes it, a nested
/// part held for later included, and the status names each panel. What is
/// then saved needs no repair when it is opened.
#[test]
fn swapping_to_a_part_with_a_bad_panel_says_what_was_put_right() {
    let mut comb = Patch::from_ron(COMB_FILE).unwrap();
    let panel = kudelma_patch::DesignedPanel {
        size: (300, 4),
        ..kudelma_patch::DesignedPanel::default()
    };
    comb.panel = Some(panel.clone());
    let mut held = Patch::from_ron(COMB_FILE).unwrap();
    held.metadata.name = "Held".to_string();
    let mut nested = kudelma_patch::SubPatch::from_patch(&held, &kudelma_modules::registry(), None).0;
    nested.panel = Some(panel);
    comb.subpatches.insert("held".to_string(), nested);
    comb.modules.push(
        ron::from_str(
            r#"PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(
                role: "core.role.filter@1",
                held: {SubPatch("held"): Held(params: {"cutoff": 800.0})},
            )))"#,
        )
        .unwrap(),
    );
    let dir = library();
    write(&dir.0, "Filters/Comb.ron", &comb.to_ron().unwrap());
    let mut app = app_with(SLOT_HOST, &dir.0);
    let _ = app.send(Message::SwapSlot {
        slot: 9,
        to: crate::slots::SwapTarget::Library("Filters/Comb.ron".to_string()),
    });
    let put_right = "its panel was put right: \"cutoff\" was added; its size changed from 300 by 4 to 64 by 4.";
    let status = app.alerts.status();
    assert!(status.starts_with("Swapped Filter to Comb. "), "{status}");
    assert!(status.contains(&format!("Comb: {put_right}")), "{status}");
    assert!(status.contains(&format!("Held: {put_right}")), "{status}");
    let mut saved = app.current_patch();
    assert!(saved.subpatches.values().any(|d| d.metadata.name == "Held"));
    assert_eq!(saved.settle_panels(app.session.controller.registry()), []);
}

/// Pasted text is settled as a file is, and a copy of a tile in the patch,
/// which needs nothing, says nothing.
#[test]
fn pasting_a_bad_panel_says_what_was_put_right() {
    let dir = library();
    let mut app = app_with(HOST, &dir.0);
    let text = r#"Patch(
        version: 1,
        subpatches: {"amp": SubPatch(
            metadata: Metadata(name: "Amp"),
            modules: [PatchModule(id: 1, kind: "core.level.amplifier@1")],
            exposed: [Exposed(name: "gain", module: 1, param: "gain")],
            panel: Some(Panel(size: (300, 4))),
        )},
        modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("amp"))],
    )"#;
    app.paste(
        kudelma_ui_core::Point::ORIGIN,
        kudelma_ui::ClipboardText::Text(text.to_string()),
    );
    let status = app.alerts.status();
    assert_eq!(
        status,
        "Pasted Amp. Amp: its panel was put right: \"gain\" was added; its size changed from 300 by 4 to 64 by 4."
    );
    app.duplicate();
    assert_eq!(app.alerts.status(), "Duplicated Amp");
}

/// An edit that unlinks a sub-patch and outgrows its panel says both.
#[test]
fn an_edit_that_unlinks_and_outgrows_a_panel_says_both() {
    let dir = TempDir::new("library-panel-unlinked");
    let mut voice = Patch::from_ron(VOICE_FILE).unwrap();
    voice.modules.push(
        ron::from_str(r#"PatchModule(id: 9, kind: "core.display.scope@1", position: Some((0.0, 300.0)))"#).unwrap(),
    );
    voice.exposed = vec![kudelma_patch::Exposed::new(
        "Scope",
        9,
        kudelma_patch::ItemRef::output("out"),
    )];
    voice.panel = Some(
        ron::from_str(r#"Panel(size: (64, 64), widgets: [Widget(kind: Scope, bind: "Scope", size: Some((64, 64)))])"#)
            .unwrap(),
    );
    write(&dir.0, "Voices/Voice.ron", &voice.to_ron().unwrap());
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let tile = insert(&mut ui, "Voice", true);
    ui.app_mut().set_mode(tile, kudelma_patch::Mode::Select);
    assert_eq!(
        ui.app().alerts.status(),
        "Voice is now a copy. It no longer follows the library. The Voice panel is now taller than 64 rows."
    );
}

/// Arranging the panel of a linked tile unlinks it in the same step, and says
/// so. A drag that Escape ends leaves it linked, and so do a selection and the
/// focus.
#[test]
fn arranging_a_linked_tiles_panel_unlinks_it() {
    use kudelma_ui_core::{Key, Modifiers, Point};
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    ui.resize(1800.0, 900.0);
    let tile = insert(&mut ui, "Voice", true);
    let level = ui.app().session.hierarchy.path_of(ModuleId(tile));
    ui.send(Message::TogglePane);
    ui.send(Message::OpenLevel(level));
    ui.send(Message::PanelEdit(crate::pane::edit::Message::Toggle));
    ui.redraw();
    let linked = |ui: &Ui| {
        let app = ui.app();
        app.session.hierarchy.library_of(ModuleId(tile)).is_some()
    };
    let steps = |ui: &Ui| ui.app().session.edits.history.len();
    let before = steps(&ui);
    let from = ui.pane_control("gain");
    ui.move_to(from);
    ui.press();
    ui.release();
    assert!(linked(&ui), "selected");
    ui.wait(std::time::Duration::from_secs(1));
    ui.press();
    ui.move_to(Point::new(from.x + 80.0, from.y));
    ui.tap(Key::Escape, Modifiers::NONE);
    ui.release();
    ui.redraw();
    assert!(linked(&ui), "Escape gives the drag back");
    assert_eq!(steps(&ui), before);
    ui.tap(Key::Right, Modifiers::NONE);
    ui.redraw();
    assert!(!linked(&ui), "as the key comes up");
    let said = ui.app().ui_snapshot().status;
    for words in [
        "gain, column 2, row 1, 1 of 1",
        "Panel is now arranged by hand.",
        "Voice is now a copy. It no longer follows the library.",
    ] {
        assert!(said.contains(words), "{said}");
    }
    ui.send(Message::Undo);
    assert_eq!(steps(&ui), before + 1);
    assert!(linked(&ui), "in one step");
}

/// A widget's caption, its range, and its name each unlink a linked tile, in
/// the same step. A refused one does not.
#[test]
fn a_row_of_a_widget_unlinks_the_tile() {
    use crate::pane::edit::inspect::{Field, Row};
    for (row, typed, refused) in [
        (Row::Caption, "Bright", None),
        (Row::High, "0.5", Some("abc")),
        (Row::Name, "Tone", Some(" ")),
        (Row::ShowAs, "", None),
    ] {
        let dir = library();
        let mut ui = Ui::with_app(app_with(HOST, &dir.0));
        ui.resize(1800.0, 900.0);
        let tile = insert(&mut ui, "Voice", true);
        let level = ui.app().session.hierarchy.path_of(ModuleId(tile));
        ui.send(Message::TogglePane);
        ui.send(Message::OpenLevel(level));
        ui.send(Message::PanelEdit(crate::pane::edit::Message::Toggle));
        ui.redraw();
        let at = ui.pane_control("gain");
        ui.move_to(at);
        ui.press();
        ui.release();
        let linked = |ui: &Ui| ui.app().session.hierarchy.library_of(ModuleId(tile)).is_some();
        let before = ui.app().session.edits.history.len();
        let set = |ui: &mut Ui, text: &str| {
            ui.send(Message::PanelEdit(match row {
                Row::ShowAs => crate::pane::edit::Message::Chose(row, 1),
                _ => crate::pane::edit::Message::Field(
                    row,
                    Field::Set {
                        part: gain(),
                        text: text.into(),
                    },
                ),
            }));
        };
        if let Some(refused) = refused {
            set(&mut ui, refused);
            assert!(linked(&ui), "{row:?}");
        }
        set(&mut ui, typed);
        assert!(!linked(&ui), "{row:?}");
        assert_eq!(ui.app().session.edits.history.len(), before + 1, "{row:?}");
        let said = ui.app().ui_snapshot().status;
        assert!(
            said.ends_with("Voice is now a copy. It no longer follows the library."),
            "{said}"
        );
        ui.send(Message::Undo);
        assert!(linked(&ui), "{row:?}: in one step");
    }
}

/// A range that unlinks a linked tile moves the value too, and all of it is
/// one step: Undo brings back the link, the range, and the value.
#[test]
fn a_range_that_unlinks_the_tile_moves_the_value() {
    use crate::pane::edit::inspect::{Field, Row};
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    ui.resize(1800.0, 900.0);
    let tile = insert(&mut ui, "Voice", true);
    let level = ui.app().session.hierarchy.path_of(ModuleId(tile));
    ui.send(Message::TogglePane);
    ui.send(Message::OpenLevel(level.clone()));
    ui.send(Message::PanelEdit(crate::pane::edit::Message::Toggle));
    ui.redraw();
    let at = ui.pane_control("gain");
    ui.move_to(at);
    ui.press();
    ui.release();
    let now = |ui: &Ui| {
        let session = &ui.app().session;
        let graph = session.controller.graph();
        let item = session.hierarchy.item_range(graph, &level, "gain").expect("its range");
        let value = graph.node(item.module).expect("its module").params[item.index];
        let linked = session.hierarchy.library_of(ModuleId(tile)).is_some();
        (linked, item.range, value)
    };
    let before = now(&ui);
    assert!(before.0 && before.2 > 0.25, "{before:?}");
    // The Amplifier's gain reads in decibels: -12 dB is about 0.25.
    let high = Field::Set {
        part: gain(),
        text: "-12".into(),
    };
    ui.send(Message::PanelEdit(crate::pane::edit::Message::Field(Row::High, high)));
    let (linked, range, value) = now(&ui);
    assert!(!linked);
    assert_eq!(range.expect("a range").1, value, "the value moved to the new end");
    assert!((value - 0.251).abs() < 1e-3, "{value}");
    ui.send(Message::Undo);
    assert_eq!(now(&ui), before);
    ui.send(Message::Redo);
    assert_eq!(now(&ui), (linked, range, value));
}

/// A knob dragged with the shortcut key onto the pane of a linked tile is
/// exposed there, and the tile becomes a copy, in one step: one Undo
/// brings back the link and takes the knob off the surface.
#[test]
fn an_expose_drag_in_a_linked_tile_unlinks_it_in_one_step() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    ui.resize(1800.0, 900.0);
    let tile = insert(&mut ui, "Voice", true);
    let level = ui.app().session.hierarchy.path_of(ModuleId(tile));
    ui.send(Message::TogglePane);
    ui.send(Message::OpenLevel(level.clone()));
    ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    let (label, bounds) = (snapshot.tiles.iter())
        .flat_map(|tile| &tile.widgets)
        .find_map(|widget| {
            let free = widget.kind == "knob" && !widget.exposed;
            free.then(|| (widget.label.clone(), widget.bounds))
                .and_then(|(label, at)| Some((label, at?)))
        })
        .expect("a knob that is not exposed");
    let canvas = ui.canvas();
    let at = canvas.camera.to_screen(Point::new(
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    ));
    let from = Point::new(canvas.bounds.x + at.x, canvas.bounds.y + at.y);
    let pane = ui.pane().expect("the pane is open");
    let to = Point::new(
        pane.bounds.x + pane.bounds.width / 2.0,
        pane.bounds.y + pane.bounds.height / 2.0,
    );
    let linked = |ui: &Ui| ui.app().session.hierarchy.library_of(ModuleId(tile)).is_some();
    let exposed = |ui: &Ui| {
        let items = ui.app().session.hierarchy.surface_items(&level);
        items.iter().any(|item| item.name == label)
    };
    assert!(linked(&ui) && !exposed(&ui));
    let before = ui.app().session.edits.history.len();
    let _ = ui.hold(Modifiers::platform_shortcut());
    let _ = ui.drag(from, to, 8);
    let _ = ui.hold(Modifiers::NONE);
    ui.redraw();
    assert!(exposed(&ui), "{}", ui.app().ui_snapshot().status);
    assert!(!linked(&ui), "the tile is a copy now");
    assert_eq!(ui.app().session.edits.history.len(), before + 1, "in one step");
    ui.send(Message::Undo);
    assert!(linked(&ui) && !exposed(&ui), "one Undo takes both back");
}

/// An arrow that was refused leaves the tile linked, and the press that joins
/// its step and moves the item unlinks it in that one step.
#[test]
fn an_arrow_after_a_refused_one_unlinks_the_tile() {
    use kudelma_ui_core::{Key, Modifiers};
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    ui.resize(1800.0, 900.0);
    let tile = insert(&mut ui, "Voice", true);
    let level = ui.app().session.hierarchy.path_of(ModuleId(tile));
    ui.send(Message::TogglePane);
    ui.send(Message::OpenLevel(level));
    ui.send(Message::PanelEdit(crate::pane::edit::Message::Toggle));
    ui.redraw();
    let linked = |ui: &Ui| ui.app().session.hierarchy.library_of(ModuleId(tile)).is_some();
    let before = ui.app().session.edits.history.len();
    let from = ui.pane_control("gain");
    ui.move_to(from);
    ui.press();
    ui.release();
    ui.tap(Key::Left, Modifiers::NONE);
    assert_eq!(ui.app().alerts.status(), "No room to the left");
    assert!(linked(&ui), "refused");
    ui.tap(Key::Right, Modifiers::NONE);
    let _ = ui.wake_after(std::time::Duration::from_millis(510));
    ui.redraw();
    assert!(!linked(&ui));
    let said = ui.app().ui_snapshot().status;
    assert!(
        said.contains("Voice is now a copy. It no longer follows the library."),
        "{said}"
    );
    assert_eq!(ui.app().session.edits.history.len(), before + 1);
    ui.send(Message::Undo);
    assert!(linked(&ui), "in one step");
}

/// A library part with more unknown data than the patch has room for is not
/// swapped in (module-data.md, In the patch file).
#[test]
fn a_library_part_past_the_data_limit_is_refused() {
    let dir = library();
    let data = crate::tests::unknown_data();
    let comb = COMB_FILE.replace("@1\", params: {\"cutoff\": 500.0}", &format!("@1\", {data}"));
    write(&dir.0, "Filters/Comb.ron", &comb);
    let host = SLOT_HOST.replace(
        "@2\", params: {\"resonance\": 0.0479128, \"cutoff\": 300.0}",
        &format!("@2\", {data}"),
    );
    let mut app = app_with(&host, &dir.0);
    let before = app.current_patch();
    let _ = app.send(Message::SwapSlot {
        slot: 9,
        to: crate::slots::SwapTarget::Library("Filters/Comb.ron".to_string()),
    });
    let why = "the patch would hold more than 4 MB of data that this version does not know";
    assert_eq!(app.alerts.status(), format!("Cannot swap Filter: {why}"));
    assert_eq!(app.current_patch(), before);
    assert_eq!(app.ui_snapshot().undo, None);
}

/// A library file that is read while a drag arranges the panel ends the drag
/// first, as its own step (panels.md, Moving and resizing). Here Insert reads
/// it. A linked tile's own file is read anew only as a patch opens, which is
/// another session.
#[test]
fn reading_a_library_file_ends_a_drag_first() {
    use kudelma_ui_core::Point;
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    ui.resize(1800.0, 900.0);
    let tempo = ui.app().session.controller.graph().node(ModuleId(3)).map(|node| {
        let found = node.descriptor.params.iter().position(|param| param.name == "tempo");
        found.expect("the tempo")
    });
    ui.app_mut().expose(3, tempo.expect("the transport"));
    ui.send(Message::TogglePane);
    ui.send(Message::PanelEdit(crate::pane::edit::Message::Toggle));
    ui.redraw();
    let steps = |ui: &Ui| ui.app().session.edits.history.len();
    let before = steps(&ui);
    let from = ui.pane_control("Tempo");
    ui.move_to(from);
    ui.press();
    ui.move_to(Point::new(from.x, from.y + 90.0));
    ui.redraw();
    let place = |ui: &Ui| {
        let panel = ui.app().session.hierarchy.panel_at(&ModulePath::default());
        panel.map(|panel| panel.widgets[0].at)
    };
    let dragged = place(&ui);
    assert!(dragged.is_some_and(|(_, row)| row > 0), "{dragged:?}");
    let _ = insert(&mut ui, "Voice", true);
    assert_eq!(steps(&ui), before + 2, "the drag, and the insert");
    ui.move_to(Point::new(from.x, from.y + 180.0));
    ui.release();
    ui.redraw();
    assert_eq!(place(&ui), dragged, "the drag has ended");
}

/// A held arrow in the panel of a linked sub-patch that moves an item and
/// then meets the edge says, on release, where the item is and that the
/// tile is now a copy (sub-patches.md, Copies and editing). The refusal was
/// said as the item met the edge.
#[test]
fn a_held_arrow_refused_in_a_linked_panel_says_it_is_a_copy() {
    use crate::pane::edit::Message as Edit;
    use crate::pane::edit::keys::Pressed;
    use kudelma_patch::arrange::{PanelPart, Way};
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let voice = insert(&mut ui, "Voice", true);
    let inside = ui.app().session.hierarchy.path_of(ModuleId(voice));
    ui.app_mut().show_level(&inside);
    let _ = ui.redraw();
    crate::pane::tests::toggle(&mut ui);
    ui.send(Message::PanelEdit(Edit::Toggle));
    ui.send(Message::PanelEdit(Edit::Select(PanelPart::Widget("gain".to_string()))));
    for _ in 0..20 {
        ui.send(Message::PanelEdit(Edit::Key(Pressed::Arrow {
            way: Way::Right,
            far: true,
        })));
    }
    ui.send(Message::PanelEdit(Edit::ArrowUp(Way::Right)));
    let status = ui.app().ui_snapshot().status;
    assert!(status.starts_with("gain, column"), "{status}");
    assert!(status.ends_with(&crate::levels::now_a_copy("Voice")), "{status}");
    assert_eq!(ui.app().session.hierarchy.library_of(ModuleId(voice)), None);
}

/// The panel widget of the Voice's gain, which a screen reader's text names.
fn gain() -> kudelma_patch::arrange::PanelPart {
    kudelma_patch::arrange::PanelPart::Widget("gain".into())
}

/// A control dropped in Edit on the surface of a linked sub-patch says
/// what was exposed, then that the tile is now a copy, and ends with the
/// new widget's place (panels.md, Expose by drag, What is said).
#[test]
fn an_expose_drop_in_a_linked_panel_ends_with_the_place() {
    use crate::pane::edit::Message as Edit;
    use kudelma_canvas::CanvasEvent;
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    ui.resize(1800.0, 900.0);
    let voice = insert(&mut ui, "Voice", true);
    let inside = ui.app().session.hierarchy.path_of(ModuleId(voice));
    ui.app_mut().show_level(&inside);
    let _ = ui.redraw();
    crate::pane::tests::toggle(&mut ui);
    ui.send(Message::PanelEdit(Edit::Toggle));
    // A knob inside that is not exposed yet.
    let snapshot = ui.app().ui_snapshot();
    let (module, widget) = (snapshot.tiles.iter())
        .find_map(|tile| {
            let found = tile.widgets.iter().position(|w| w.kind == "knob" && !w.exposed);
            found.map(|widget| (tile.id, widget))
        })
        .expect("a knob that is not exposed");
    let at = ui.pane().expect("the pane is open").bounds.center();
    let widgets = vec![widget];
    let drag = CanvasEvent::ExposeDrag {
        module,
        widgets: widgets.clone(),
        at: Some(at),
    };
    ui.send(Message::Canvas(drag));
    ui.send(Message::Canvas(CanvasEvent::ExposeDrop {
        module,
        widgets,
        at: Some(at),
    }));
    let status = ui.app().ui_snapshot().status;
    let copy = crate::levels::now_a_copy("Voice");
    let (said, place) = status.split_once(&copy).unwrap_or_else(|| panic!("{status}"));
    assert!(said.contains("is exposed on Voice"), "{status}");
    assert!(place.contains("column") && place.contains("row"), "{status}");
    assert_eq!(ui.app().session.hierarchy.library_of(ModuleId(voice)), None);
}

/// Expose from the inspector inside a linked sub-patch says what it exposed
/// and that the tile is now a copy, as one spoken message (panels.md,
/// Expose by drag, What is said; sub-patches.md, Copies and editing).
#[test]
fn exposing_inside_a_linked_tile_says_both() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let tile = insert(&mut ui, "Voice", true);
    let inside = ui.app().session.hierarchy.path_of(ModuleId(tile));
    let sine = ui.app().session.hierarchy.id_at(&inside, 3).expect("the sine");
    ui.app_mut().show_level(&inside);
    let _ = ui.redraw();
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    let label = ui.app().exposure_target(sine.0, 0).expect("the sine's first value").3;
    ui.send(Message::Inspector(crate::inspector::Message::Expose {
        module: sine.0,
        index: 0,
    }));
    let said = format!("{label} is exposed on Voice. Voice is now a copy. It no longer follows the library.");
    assert_eq!(ui.app().alerts.status(), said);
    assert_eq!(listener.hears(&mut ui), [said]);
}

/// Unexpose on a linked tile says what went and that the tile is now a
/// copy, as one spoken message.
#[test]
fn unexposing_on_a_linked_tile_says_both() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let tile = insert(&mut ui, "Voice", true);
    let _ = ui.redraw();
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    ui.send(Message::Inspector(crate::inspector::Message::Unexpose {
        module: tile,
        index: 0,
    }));
    let said = "gain is no longer exposed on Voice. Voice is now a copy. It no longer follows the library.";
    assert_eq!(ui.app().alerts.status(), said);
    assert_eq!(listener.hears(&mut ui), [said]);
}

/// A control dragged with the key held from inside a linked sub-patch to
/// the pane, with the expose hint on the line when the press came, says
/// both what was exposed and that the tile is now a copy: the hint, which
/// goes while the drag runs, hides neither (panels.md, Expose by drag, What
/// is said).
#[test]
fn an_expose_drag_from_under_the_hint_says_both() {
    use kudelma_ui_core::{Modifiers, Point};
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    ui.resize(1800.0, 900.0);
    let voice = insert(&mut ui, "Voice", true);
    let inside = ui.app().session.hierarchy.path_of(ModuleId(voice));
    ui.app_mut().show_level(&inside);
    let _ = ui.redraw();
    crate::pane::tests::toggle(&mut ui);
    let _ = ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    let (label, bounds) = (snapshot.tiles.iter())
        .find_map(|tile| {
            let found = tile
                .widgets
                .iter()
                .find(|w| w.kind == "knob" && !w.exposed && w.bounds.is_some());
            found.map(|w| (w.label.clone(), w.bounds.expect("its bounds")))
        })
        .expect("a knob that is not exposed");
    let view = ui.canvas();
    let at = view.camera.to_screen(Point::new(
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    ));
    let knob = Point::new(view.bounds.x + at.x, view.bounds.y + at.y);
    let _ = ui.move_to(knob);
    let _ = ui.hold(Modifiers::platform_shortcut());
    let _ = ui.wake_after(kudelma_canvas::HINT_DELAY);
    assert_eq!(ui.app().alerts.status(), format!("Drag to the panel to expose {label}"));
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    // Dropped on the pane with the key still held.
    let pane = ui.pane().expect("the pane is open").bounds.center();
    let _ = ui.drag(knob, pane, 8);
    let _ = ui.redraw();
    let status = ui.app().alerts.status().to_string();
    let copy = crate::levels::now_a_copy("Voice");
    assert!(status.contains(&format!("{label} is exposed on Voice")), "{status}");
    assert!(status.contains(&copy), "{status}");
    assert_eq!(listener.hears(&mut ui), [status]);
}

/// An edit inside a linked instance that a message which keeps the patch
/// finishes, such as an audio reconnect's `finish_edits`, still tells
/// autosave: the unlink it makes changes the patch (#1097).
#[test]
fn an_unlink_at_the_end_of_an_edit_wakes_autosave() {
    let dir = library();
    let mut ui = Ui::with_app(app_with(HOST, &dir.0));
    let first = insert(&mut ui, "Voice", true);
    let app = ui.app_mut();
    let inside = app.session.hierarchy.path_of(ModuleId(first));
    let generator = app.session.hierarchy.id_at(&inside, 2).unwrap();
    app.show_level(&inside);
    app.start_slider_edit();
    app.set_param(generator.0, 0, 0.1);
    app.session.document.settle();
    app.finish_edits();
    assert_eq!(app.session.hierarchy.library_of(ModuleId(first)), None, "unlinked");
    assert!(!app.session.document.is_settled(), "autosave looks again");
}
