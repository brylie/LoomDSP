//! A wavetable slot in the inspector: its words, the Table list, and the
//! Frame length list (`docs/design/wavetables.md`, In the inspector, Frame
//! length, and the Patch file and inspector criteria).

use super::*;
use kudelma_core::{BufferSpec, Builtin, DataKind, DataSlotSpec, ModuleDescriptor, data_index};
use kudelma_modules::osc::WAVETABLE;

/// An app with one `test.wavetable`, its levels built, and no history.
pub(super) fn app_with_table() -> (App, ModuleId, usize) {
    let (mut app, _) = app_with_module();
    let module = app.session.controller.add_module(&test_modules::WAVETABLE).unwrap();
    app.commit();
    let _ = app.send(AppMessage::Tick);
    app.session.edits.history.clear();
    (app, module, data_index!(test_modules::WAVETABLE, "wavetable"))
}

/// What slot `index` of `module` holds.
pub(super) fn held(app: &App, module: ModuleId, index: usize) -> SlotData {
    let graph = app.session.controller.graph();
    graph.node(module).and_then(|node| node.data(index)).cloned().unwrap()
}

/// The words and the lists of the slot.
pub(super) fn row(app: &App, module: ModuleId, index: usize) -> (String, crate::audio_data::TableRow) {
    let data = held(app, module, index);
    let words = app.table_words(module, index, &data).unwrap();
    (words, app.table_row(module, index, &data).unwrap())
}

/// Sends a choice in the Table list.
pub(super) fn choose_table(app: &mut App, module: ModuleId, index: usize, choice: usize) {
    let module = module.0;
    let _ = app.send(AppMessage::AudioData(Message::Table { module, index, choice }));
}

/// Sends a choice in the Frame length list.
pub(super) fn choose_length(app: &mut App, module: ModuleId, index: usize, length: u32) {
    let module = module.0;
    let _ = app.send(AppMessage::AudioData(Message::FrameLength { module, index, length }));
}

/// An empty slot says Basic, and its Table list has the three built-in
/// tables, Basic chosen, with no From file and no Frame length list.
#[test]
fn an_empty_slot_reads_basic() {
    let (app, module, slot) = app_with_table();
    let (words, table) = row(&app, module, slot);
    assert_eq!(words, "Basic, 4 frames");
    assert_eq!(table.choices, ["Basic", "Harmonics", "Pulse width"]);
    assert_eq!(table.selected, 0);
    assert!(table.lengths.is_none());
}

/// Choosing Harmonics over a file is one step, **change table of ...**, and
/// undo brings the file back (`docs/design/wavetables.md`, The Table list).
#[test]
fn a_table_choice_replaces_a_file_and_undo_brings_it_back() {
    let (mut app, module, slot) = app_with_table();
    let audio = Buffer::new(vec![vec![0.5; 4_096]], 48_000.0).with_frame_length(Some(2_048));
    app.set_module_data(module, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    let _ = app.send(AppMessage::Tick);
    let (words, table) = row(&app, module, slot);
    assert_eq!(words, "2 frames of 2,048, mono");
    assert_eq!(table.choices, ["Basic", "Harmonics", "Pulse width", "From file"]);
    assert_eq!(table.selected, 3);
    choose_table(&mut app, module, slot, 1);
    assert!(matches!(
        held(&app, module, slot),
        SlotData::Builtin(Builtin::Harmonics)
    ));
    assert_eq!(undo_name(&app).as_deref(), Some("change table of Test Wavetable"));
    assert_eq!(row(&app, module, slot).0, "Harmonics, 64 frames");
    assert_eq!(
        row(&app, module, slot).1.choices.len(),
        3,
        "From file goes with the file"
    );
    app.undo();
    assert!(
        matches!(held(&app, module, slot), SlotData::Buffer(_)),
        "the file is back"
    );
    // Choosing the table the slot holds changes nothing.
    choose_table(&mut app, module, slot, 3);
    assert!(matches!(held(&app, module, slot), SlotData::Buffer(_)));
}

/// A file of 64 × 1,024 samples loads as 32 frames of 2,048. Choosing 1,024
/// gives 64 frames as one undo step, with the length on the audio, which the
/// patch writes (`docs/design/wavetables.md`, The defaults and the list).
#[test]
fn a_frame_length_choice_is_one_step() {
    let (mut app, module, slot) = app_with_table();
    let audio = Buffer::new(vec![vec![0.25; 64 * 1_024]], 48_000.0).with_frame_length(Some(2_048));
    app.set_module_data(module, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    assert_eq!(row(&app, module, slot).0, "Building 32 frames", "its levels wait");
    let _ = app.send(AppMessage::Tick);
    let (words, table) = row(&app, module, slot);
    assert_eq!(words, "32 frames of 2,048, mono");
    let lengths = table.lengths.unwrap();
    assert_eq!(
        lengths.choices,
        [
            "One cycle",
            "256 samples",
            "512 samples",
            "1,024 samples",
            "2,048 samples",
            "4,096 samples"
        ]
    );
    assert_eq!(lengths.choices[lengths.selected], "2,048 samples");
    choose_length(&mut app, module, slot, 1_024);
    assert_eq!(
        undo_name(&app).as_deref(),
        Some("change frame length of Test Wavetable")
    );
    let _ = app.send(AppMessage::Tick);
    assert_eq!(row(&app, module, slot).0, "64 frames of 1,024, mono");
    let SlotData::Buffer(buffer) = held(&app, module, slot) else {
        panic!("a file");
    };
    assert_eq!(buffer.frame_length(), Some(1_024));
    app.undo();
    let _ = app.send(AppMessage::Tick);
    assert_eq!(row(&app, module, slot).0, "32 frames of 2,048, mono");
    // A length the list does not offer changes nothing.
    choose_length(&mut app, module, slot, 300);
    assert_eq!(row(&app, module, slot).0, "32 frames of 2,048, mono");
}

/// A file whose frame is its whole length reads One cycle in the list, and
/// its words name the frame's length.
#[test]
fn one_cycle_is_the_whole_file() {
    let (mut app, module, slot) = app_with_table();
    let audio = Buffer::new(vec![vec![0.25; 600]], 48_000.0).with_frame_length(Some(600));
    app.set_module_data(module, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    let _ = app.send(AppMessage::Tick);
    let (words, table) = row(&app, module, slot);
    assert_eq!(words, "1 frame of 600, mono");
    let lengths = table.lengths.unwrap();
    assert_eq!(lengths.choices, ["One cycle", "256 samples", "512 samples"]);
    assert_eq!(lengths.selected, 0);
}

/// The Table list and the Frame length list are combo boxes named `Table`
/// and `Frame length`, whose values read as their choices, and a step by a
/// screen reader moves each (`docs/design/wavetables.md`, Accessibility).
#[test]
fn the_lists_reach_a_screen_reader() {
    use accesskit::{Action, Role};
    let (app, module, slot) = app_with_table();
    let mut ui = Ui::with_app(app);
    ui.app_mut().session.selection = [module.0].into();
    ui.redraw();
    let panel = crate::inspector::ids::panel(module.0);
    let table_id = crate::inspector::ids::table_list(&panel, "wavetable");
    let length_id = crate::inspector::ids::frame_length_list(&panel, "wavetable");
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&table_id);
    assert_eq!(
        (node.role(), node.name(), node.value()),
        (Role::ComboBox, Some("Table"), Some("Basic"))
    );
    assert!(
        !tree.parts_under(&panel).contains(&length_id),
        "no Frame length list for a built-in table"
    );

    ui.a11y_action(&table_id, Action::Increment);
    assert!(matches!(
        held(ui.app(), module, slot),
        SlotData::Builtin(Builtin::Harmonics)
    ));
    assert_eq!(ui.a11y_tree().node_by_id(&table_id).value(), Some("Harmonics"));

    let audio = Buffer::new(vec![vec![0.25; 64 * 1_024]], 48_000.0).with_frame_length(Some(2_048));
    ui.app_mut()
        .set_module_data(module, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    let _ = ui.app_mut().send(AppMessage::Tick);
    ui.redraw();
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&table_id).value(), Some("From file"));
    let node = tree.node_by_id(&length_id);
    assert_eq!(
        (node.role(), node.name(), node.value()),
        (Role::ComboBox, Some("Frame length"), Some("2,048 samples"))
    );
    ui.a11y_action(&length_id, Action::Increment);
    assert_eq!(ui.a11y_tree().node_by_id(&length_id).value(), Some("4,096 samples"));
    // A step never lands on From file: the table it holds is a file already.
    ui.a11y_action(&table_id, Action::Increment);
    assert!(matches!(held(ui.app(), module, slot), SlotData::Buffer(_)));
}

/// After a Table choice the focus is on the Table list, and after an undo
/// that takes the focused Frame length list away, too
/// (`docs/design/wavetables.md`, Accessibility).
#[test]
fn the_focus_stays_on_the_table_list() {
    use accesskit::Action;
    let (app, module, slot) = app_with_table();
    let mut ui = Ui::with_app(app);
    let audio = Buffer::new(vec![vec![0.25; 64 * 1_024]], 48_000.0).with_frame_length(Some(2_048));
    ui.app_mut()
        .set_module_data(module, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    let _ = ui.app_mut().send(AppMessage::Tick);
    ui.app_mut().session.edits.history.clear();
    ui.app_mut().session.selection = [module.0].into();
    ui.redraw();
    let panel = crate::inspector::ids::panel(module.0);
    let table_id = crate::inspector::ids::table_list(&panel, "wavetable");
    let length_id = crate::inspector::ids::frame_length_list(&panel, "wavetable");
    let focused = |ui: &mut Ui| ui.a11y_tree().focused().ui_id().cloned();

    // A Table choice from the list itself keeps the focus there.
    ui.a11y_action(&table_id, Action::Focus);
    ui.a11y_action(&table_id, Action::Decrement);
    assert!(matches!(
        held(ui.app(), module, slot),
        SlotData::Builtin(Builtin::PulseWidth)
    ));
    assert_eq!(focused(&mut ui), Some(table_id.clone()));

    // Undo brings the file and its Frame length list back; a redo with the
    // focus on that list takes it away, and the focus moves to the Table list.
    ui.send(crate::Message::Undo);
    ui.redraw();
    ui.a11y_action(&length_id, Action::Focus);
    assert_eq!(focused(&mut ui), Some(length_id.clone()));
    ui.send(crate::Message::Redo);
    ui.redraw();
    assert_eq!(focused(&mut ui), Some(table_id));
}

/// A change to a wavetable slot that names no step itself, as a paste does,
/// is still named for what it did: a built-in table, or the same audio in
/// new frames, is no file loaded.
#[test]
fn undo_names_a_table_change_for_what_it_did() {
    let (mut app, module, slot) = app_with_table();
    let audio = Arc::new(Buffer::new(vec![vec![0.25; 4_096]], 48_000.0).with_frame_length(Some(2_048)));
    app.set_module_data(module, slot, SlotData::Buffer(Arc::clone(&audio)))
        .unwrap();
    assert_eq!(undo_name(&app).as_deref(), Some("load audio file into Test Wavetable"));
    let frames = audio.with_frame_length(Some(1_024));
    app.set_module_data(module, slot, SlotData::Buffer(Arc::new(frames)))
        .unwrap();
    assert_eq!(
        undo_name(&app).as_deref(),
        Some("change frame length of Test Wavetable")
    );
    app.set_module_data(module, slot, SlotData::Builtin(Builtin::PulseWidth))
        .unwrap();
    assert_eq!(undo_name(&app).as_deref(), Some("change table of Test Wavetable"));
}

/// A load into a wavetable slot names the slot by its label, its frames and
/// their length, then the hint, and the samples that are not a whole frame
/// (`docs/design/wavetables.md`, Words).
#[test]
fn a_load_says_its_frames() {
    let dir = TempDir::new("table-words");
    let (mut app, module, slot) = app_with_table();
    let cases = [
        (
            "cycle.wav",
            600,
            "Loaded \"cycle.wav\" into \"wavetable\": One cycle: 1 frame of 600, kept as 24 bits. Change Frame length if it sounds wrong.",
        ),
        (
            "pad.wav",
            32 * 2_048,
            "Loaded \"pad.wav\" into \"wavetable\": 32 frames of 2,048, kept as 24 bits. Change Frame length if it sounds wrong.",
        ),
        (
            "long.wav",
            70_000,
            "Loaded \"long.wav\" into \"wavetable\": 34 frames of 2,048, kept as 24 bits. Change Frame length if it sounds wrong. The last 368 samples are not played.",
        ),
    ];
    for (file, samples, said) in cases {
        let path = dir.join(file);
        write_wav(&path, 1, 48_000, samples, 0.25);
        load(&mut app, module, slot, &path);
        assert_eq!(app.alerts.status(), said);
    }
}

/// A file the patch names that is not in memory keeps the words of any audio
/// slot, such as `Missing: a-6-table.1.flac`, and the Table list reads From
/// file, with no Frame length list (`docs/design/wavetables.md`, Words).
#[test]
fn a_file_not_in_memory_keeps_its_words() {
    let (mut app, module, slot) = app_with_table();
    let file = SlotData::File(Arc::new(kudelma_core::AudioFile {
        file: "Song.audio/a-6-table.1.flac".to_string(),
        frame_length: None,
        slices: Vec::new(),
        scale: kudelma_core::Scale::ONE,
        base: None,
    }));
    app.session.controller.set_data(module, slot, file.clone()).unwrap();
    assert_eq!(
        app.table_words(module, slot, &file),
        None,
        "the row says what any audio slot says"
    );
    let table = app.table_row(module, slot, &file).unwrap();
    assert_eq!(table.choices[table.selected], "From file");
    assert!(table.lengths.is_none());
}

/// Past the memory limit a change of frame length and a Table choice are
/// refused with words that name the levels, and change nothing
/// (`docs/design/wavetables.md`, rule 28).
#[test]
fn edits_that_grow_the_levels_are_refused_past_the_limit() {
    let (mut app, module, slot) = app_with_table();
    // 64 × 1,024 samples: 32 frames of 2,048 take about 2.9 MB of levels,
    // and 64 frames of 1,024 about 6.3 MB.
    let audio = Buffer::new(vec![vec![0.25; 64 * 1_024]], 48_000.0).with_frame_length(Some(2_048));
    app.set_module_data(module, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    let _ = app.send(AppMessage::Tick);
    hold_at_most(&mut app, 5 << 20);
    let before = undo_name(&app);
    choose_length(&mut app, module, slot, 1_024);
    assert_eq!(
        app.alerts.status(),
        "Cannot change frame length: its levels need about 10 MB, and the patch's audio would need more than 1 GB of memory"
    );
    assert_eq!(app.alerts.severity(), Severity::Warning);
    assert_eq!(row(&app, module, slot).0, "32 frames of 2,048, mono");
    assert_eq!(undo_name(&app), before, "no step");
    // A shorter frame length that takes less still goes in.
    choose_length(&mut app, module, slot, 4_096);
    assert_eq!(row(&app, module, slot).0, "16 frames of 4,096, mono");

    // Harmonics takes 6.3 MB that no place plays yet; Basic plays already.
    choose_table(&mut app, module, slot, 1);
    assert_eq!(
        app.alerts.status(),
        "Cannot change table: its built-in wavetable needs about 10 MB, and the patch's audio would need more than 1 GB of memory"
    );
    assert!(matches!(held(&app, module, slot), SlotData::Buffer(_)));
    choose_table(&mut app, module, slot, 0);
    assert_eq!(
        row(&app, module, slot).0,
        "Basic, 4 frames",
        "a table that takes less goes in"
    );
}

/// Past the memory limit, the first wavetable slot of a patch is refused
/// for Basic's levels, and a paste of a module that plays Harmonics, which no
/// place plays, for Harmonics. A paste of one that plays Basic, which plays
/// already, adds nothing (`docs/design/wavetables.md`, rules 27 and 28).
#[test]
fn a_module_that_adds_a_built_in_table_is_refused_past_the_limit() {
    let (mut app, _) = app_with_module();
    let modules = app.session.controller.graph().nodes().count();
    hold_at_most(&mut app, 100 << 10);
    app.add_module(&test_modules::WAVETABLE, kudelma_ui_core::Point::new(0.0, 0.0));
    assert_eq!(
        app.alerts.status(),
        "Cannot add Test Wavetable: its built-in wavetable needs about 10 MB, and the patch's audio would need more than 1 GB of memory"
    );
    assert_eq!(app.session.controller.graph().nodes().count(), modules, "nothing added");

    let (mut app, module, slot) = app_with_table();
    app.set_module_data(module, slot, SlotData::Builtin(Builtin::Harmonics))
        .unwrap();
    app.session.selection = [module.0].into();
    let harmonics = super::clipboard::taken(&mut app, App::copy);
    choose_table(&mut app, module, slot, 0);
    let basic = super::clipboard::taken(&mut app, App::copy);
    hold_at_most(&mut app, 1 << 20);
    let modules = app.session.controller.graph().nodes().count();
    app.paste(
        kudelma_ui_core::Point::new(0.0, 0.0),
        kudelma_ui::ClipboardText::Text(harmonics),
    );
    assert_eq!(
        app.alerts.status(),
        "Cannot paste: its built-in wavetable needs about 10 MB, and the patch's audio would need more than 1 GB of memory"
    );
    assert_eq!(app.session.controller.graph().nodes().count(), modules);
    super::clipboard::paste(&mut app, &basic);
    assert_eq!(
        app.session.controller.graph().nodes().count(),
        modules + 1,
        "Basic plays already"
    );
}

/// A load whose levels would pass the memory limit is refused with words
/// that name them (`docs/design/wavetables.md`, Words).
#[test]
fn a_load_past_the_limit_names_its_levels() {
    let dir = TempDir::new("table-refused");
    let (mut app, module, slot) = app_with_table();
    hold_at_most(&mut app, 1 << 20);
    let path = dir.join("pad.wav");
    write_wav(&path, 1, 48_000, 32 * 2_048, 0.25);
    load(&mut app, module, slot, &path);
    assert_eq!(
        app.alerts.status(),
        "Could not load \"pad.wav\": its levels need about 10 MB, and the patch's audio would need more than 1 GB of memory"
    );
    assert_eq!(row(&app, module, slot).0, "Basic, 4 frames");
}

/// A patch that names a table this version does not know plays Basic, says
/// so as it opens and on the row, and saving keeps the name. Choosing Basic
/// replaces the name, as one undo step, and undo brings it back
/// (`docs/design/wavetables.md`, The patch file).
#[test]
fn an_unknown_table_plays_basic_and_keeps_its_name() {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.wavetable@1", data: {"wavetable": Buffer(builtin: "wobble")})])"#;
    let mut app = crate::tests::app_with_text(text);
    let _ = app.send(AppMessage::Tick);
    let (module, slot) = (ModuleId(1), data_index!(test_modules::WAVETABLE, "wavetable"));
    assert!(
        app.alerts.status().ends_with(
            "Test Wavetable \"wavetable\": this version does not know the table \"wobble\". It plays Basic, and saving keeps the name."
        ),
        "{}",
        app.alerts.status()
    );
    assert_eq!(app.alerts.severity(), Severity::Warning);
    assert_eq!(row(&app, module, slot).0, "Unknown table \"wobble\": plays Basic");
    assert!(app.current_patch().to_ron().unwrap().contains(r#"builtin: "wobble""#));

    choose_table(&mut app, module, slot, 0);
    assert_eq!(row(&app, module, slot).0, "Basic, 4 frames");
    assert_eq!(undo_name(&app).as_deref(), Some("change table of Test Wavetable"));
    assert!(!app.current_patch().to_ron().unwrap().contains("wobble"));
    app.undo();
    assert_eq!(row(&app, module, slot).0, "Unknown table \"wobble\": plays Basic");
}

/// The amount line counts the patch's audio files, so a built-in table adds
/// nothing to it (`docs/design/wavetables.md`, In the inspector).
#[test]
fn a_built_in_table_adds_nothing_to_the_amount_line() {
    let (mut app, module, slot) = app_with_table();
    let basic = app.audio_amount();
    choose_table(&mut app, module, slot, 1);
    let _ = app.send(AppMessage::Tick);
    assert_eq!(app.audio_amount(), basic);
    assert!(basic.1.starts_with("0 MB of "), "{}", basic.1);
}

/// The warning names the slot by its label, not its ID: on the Wavetable
/// oscillator, whose slot `table` reads `Table`.
#[test]
fn the_unknown_table_warning_names_the_slot_by_its_label() {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.osc.wavetable@1", data: {"table": Buffer(builtin: "wobble")})])"#;
    let mut app = crate::tests::app_with_text(text);
    let _ = app.send(AppMessage::Tick);
    assert!(
        app.alerts.status().ends_with(
            "Wavetable \"Table\": this version does not know the table \"wobble\". It plays Basic, and saving keeps the name."
        ),
        "{}",
        app.alerts.status()
    );
}

/// The Wavetable, with a slot that takes files too. The built-in tables are
/// built once for the process, so any test can have built one already, and
/// only audio is sure to wait for its levels.
static FILE_WAVETABLE: ModuleDescriptor = ModuleDescriptor {
    id: "test.file-wavetable",
    data: &[DataSlotSpec {
        kind: DataKind::Buffer(BufferSpec {
            channels: 1,
            max_seconds: 1.0,
            frame_length: Some(2_048),
            wavetable: true,
            files: true,
        }),
        ..WAVETABLE.data[0]
    }],
    ..WAVETABLE
};

/// The Wavetable's face draws the table that plays: the old one while a
/// new table's levels are built, and the new one as soon as they arrive
/// (`docs/design/module-faces.md`, A table's waves).
#[test]
fn the_face_changes_when_the_new_table_plays() {
    let mut registry = kudelma_core::Registry::new();
    registry.register(&FILE_WAVETABLE).unwrap();
    let mut parts = kudelma_core::create_engine(Arc::new(registry), kudelma_core::EngineConfig::default());
    let module = parts.controller.add_module(&FILE_WAVETABLE).unwrap();
    let mut app = crate::tests::app_with_text("Patch(version: 1, modules: [])");
    app.session.controller = parts.controller;
    app.commit();
    let _ = app.send(AppMessage::Tick);
    app.refresh_values();
    let (index, _) = FILE_WAVETABLE.face().unwrap();
    let line = |app: &App| {
        let value = app.session.values.get(module.0, index).and_then(|v| v.face.as_ref());
        value.expect("a face").line.clone()
    };
    assert!(line(&app).ends_with("Basic, wave 1 of 4."), "{}", line(&app));
    let held = crate::dialogs::fake::hold_work();
    let audio = Buffer::new(vec![vec![0.5; 4_096]], 48_000.0).with_frame_length(Some(2_048));
    let slot = data_index!(FILE_WAVETABLE, "table");
    app.set_module_data(module, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    let _ = app.send(AppMessage::Tick);
    app.refresh_values();
    assert!(line(&app).ends_with("Basic, wave 1 of 4."), "{}", line(&app));
    assert!(app.run_held_work(0), "its levels are built");
    assert!(line(&app).ends_with("From file, wave 1 of 2."), "{}", line(&app));
    drop(held);
}
