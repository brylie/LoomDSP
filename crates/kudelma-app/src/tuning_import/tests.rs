use super::*;
use crate::files::fake;
use crate::tests::app_args;
use crate::ui_test::Ui;
use crate::{FileAction, Message as AppMessage};
use kudelma_core::scale::Tuning;
use kudelma_core::{data_index, input, output, param, param_index};
use kudelma_modules::{math, pitch};
use kudelma_test::TempDir;
use kudelma_ui_core::UiId;

/// The 19 pitches of 19 equal divisions, as a Scala file writes them.
fn nineteen_text() -> String {
    let pitches: String = (1..=19)
        .map(|k| format!("{:.6}\n", 1200.0 * f64::from(k) / 19.0))
        .collect();
    format!("! 19.scl\n!\n19 equal\n 19\n!\n{pitches}")
}

/// A Scala file named `file` in `dir` holding `text`.
fn scala(dir: &TempDir, file: &str, text: &str) -> PathBuf {
    let path = dir.0.join(file);
    std::fs::write(&path, text).unwrap();
    path
}

/// The app with one Scale and Tuning module, saved in memory: nothing to
/// undo.
fn app_with_scale() -> (App, ModuleId) {
    let mut app = App::new(app_args());
    let module = app.session.controller.add_module(&pitch::SCALE).unwrap();
    app.commit();
    app.session.edits.history.clear();
    app.session.edits.history.mark_saved();
    let patch = app.current_patch();
    app.session.document.mark_loaded(patch);
    (app, module)
}

/// The `tuning` slot's index.
fn slot() -> usize {
    data_index!(pitch::SCALE, "tuning")
}

/// The `tuning` parameter's index.
fn choice() -> usize {
    param_index!(pitch::SCALE, "tuning")
}

/// The tuning the patch plays now: the tables the controller builds for the
/// engine from the Scale and Tuning module's parameters and data.
fn played(app: &App, module: ModuleId) -> Tuning {
    let node = app.session.controller.graph().node(module).unwrap();
    let (_, build) = node.descriptor.role.scale().unwrap();
    let data: Vec<SlotData> = (0..node.descriptor.data.len())
        .map(|index| node.data(index).cloned().unwrap_or_default())
        .collect();
    build(&node.params, &data).tuning
}

/// A quantiser holding 70 cents, with a meter on its output: what the
/// engine plays, not what the graph says. Gives the probe.
fn quantiser_heard(app: &mut App) -> kudelma_core::ProbeId {
    let c = &mut app.session.controller;
    let constant = c.add_module(&math::CONSTANT).unwrap();
    c.set(constant, param!(math::CONSTANT, "value"), (70.0 / 12_000.0) as f32)
        .unwrap();
    let quantiser = c.add_module(&pitch::QUANTISE).unwrap();
    c.connect_ports(
        constant,
        output!(math::CONSTANT, "out"),
        quantiser,
        input!(pitch::QUANTISE, "in"),
    )
    .unwrap();
    let out = c.output(quantiser, output!(pitch::QUANTISE, "out")).unwrap();
    let probe = c.add_probe(out, kudelma_core::ProbeKind::Meter).unwrap();
    app.commit();
    probe
}

/// Runs the engine through `App::process` and gives the last sample `probe`
/// read.
fn heard(app: &mut App, probe: kudelma_core::ProbeId) -> f32 {
    let _ = app.session.engine.monitor.take_telemetry();
    app.process(4_800);
    let (meters, _) = app.session.engine.monitor.take_telemetry();
    meters
        .iter()
        .rev()
        .find(|reading| reading.probe == probe)
        .expect("a reading")
        .last
}

/// Presses **Import Scala file** and picks `path`.
fn import(app: &mut App, module: ModuleId, path: &Path) {
    fake::answer_open(Some(path.to_path_buf()));
    let _ = app.send(AppMessage::Tuning(Message::Import {
        module: module.0,
        index: slot(),
    }));
}

/// The Scale and Tuning module's `tuning` choice now.
fn chosen(app: &App, module: ModuleId) -> f32 {
    app.session.controller.graph().node(module).unwrap().params[choice()]
}

/// An import puts the tuning in the slot and picks Imported in one undo
/// step: the patch then plays it, and one Undo brings back 12 equal and the
/// choice before. The status line says what was imported.
#[test]
fn an_import_is_one_undo_step() {
    let dir = TempDir::new("tuning-import");
    let (mut app, module) = app_with_scale();
    assert_eq!(played(&app, module), Tuning::EQUAL_12);
    import(&mut app, module, &scala(&dir, "19.scl", &nineteen_text()));
    assert_eq!(fake::asked().len(), 1, "one dialog");
    let imported = app.module_tuning(module).expect("imported").clone();
    assert_eq!(imported.name(), "19 equal");
    assert_eq!(chosen(&app, module), pitch::IMPORTED as f32);
    assert_eq!(played(&app, module), imported.tuning());
    assert_eq!(played(&app, module).count(), 19);
    assert_eq!(app.alerts.status(), "Imported \"19 equal\": 19 notes.");

    let _ = app.send(AppMessage::Undo);
    assert!(app.module_tuning(module).is_none());
    assert_eq!(chosen(&app, module), 2.0);
    assert_eq!(played(&app, module), Tuning::EQUAL_12);
    assert!(!app.unsaved(), "one step undoes both");

    let _ = app.send(AppMessage::Redo);
    assert_eq!(played(&app, module), imported.tuning());
}

/// A file with an empty description takes its file's name, without `.scl`.
#[test]
fn an_empty_description_takes_the_file_name() {
    let dir = TempDir::new("tuning-name");
    let (mut app, module) = app_with_scale();
    import(
        &mut app,
        module,
        &scala(&dir, "bohlen-pierce.scl", "!\n\n2\n9/7\n3/1\n"),
    );
    assert_eq!(app.module_tuning(module).unwrap().name(), "bohlen-pierce");
    assert_eq!(app.alerts.status(), "Imported \"bohlen-pierce\": 2 notes.");
}

/// A saved tuning reopens with the `.scl` file deleted, and plays the same.
#[test]
fn a_saved_tuning_reopens_without_its_file() {
    let dir = TempDir::new("tuning-save");
    let (mut app, module) = app_with_scale();
    let file = scala(&dir, "19.scl", &nineteen_text());
    import(&mut app, module, &file);
    let before = played(&app, module);
    let patch = dir.0.join("tuned.ron");
    fake::answer_save(Some(patch.clone()));
    let _ = app.send(AppMessage::File(FileAction::SaveAs));
    assert!(!app.unsaved(), "{}", app.alerts.status());
    std::fs::remove_file(&file).unwrap();

    let (mut other, _) = app_with_scale();
    fake::answer_open(Some(patch));
    let _ = other.send(AppMessage::File(FileAction::Open));
    let graph = other.session.controller.graph();
    let (reopened, _) = graph
        .nodes()
        .find(|(_, node)| node.descriptor.id == kudelma_core::SCALE_MODULE)
        .expect("the module");
    assert_eq!(played(&other, reopened), before);
    assert_eq!(other.module_tuning(reopened).unwrap().name(), "19 equal");
}

/// A broken file changes nothing, and the status line says the line and why.
#[test]
fn a_broken_file_changes_nothing() {
    let dir = TempDir::new("tuning-broken");
    let (mut app, module) = app_with_scale();
    import(&mut app, module, &scala(&dir, "my.scl", "Mine\n2\nabc\n2/1\n"));
    assert!(app.module_tuning(module).is_none());
    assert_eq!(chosen(&app, module), 2.0);
    assert!(!app.unsaved());
    assert_eq!(
        app.alerts.status(),
        "Could not import \"my.scl\". Line 3: \"abc\" is not a pitch. Write cents with a point (701.955) or a ratio (3/2). The tuning is unchanged."
    );
    // Not rising, as the format's text gives no order.
    import(&mut app, module, &scala(&dir, "order.scl", "x\n3\n5/4\n9/8\n2/1\n"));
    assert_eq!(
        app.alerts.status(),
        "Could not import \"order.scl\". Line 4: this pitch is not above the one before. Kudelma needs pitches in rising order. The tuning is unchanged."
    );
    import(&mut app, module, &scala(&dir, "low.scl", "x\n2\n-5.0\n2/1\n"));
    assert_eq!(
        app.alerts.status(),
        "Could not import \"low.scl\". Line 3: this pitch is not above 1/1. Kudelma needs pitches in rising order, above 1/1. The tuning is unchanged."
    );
    import(&mut app, module, &scala(&dir, "tiny.scl", "x\n1\n0.5\n"));
    assert_eq!(
        app.alerts.status(),
        "Could not import \"tiny.scl\". Line 3: the period is under 1 cent. Kudelma needs a period of at least 1 cent. The tuning is unchanged."
    );
    assert!(app.module_tuning(module).is_none());
}

/// A file larger than 64 KiB, and one with a NUL, are not Scala files.
#[test]
fn a_file_that_is_not_text_is_refused_with_no_line() {
    let dir = TempDir::new("tuning-not-text");
    let (mut app, module) = app_with_scale();
    let wav = dir.0.join("x.wav");
    std::fs::write(&wav, b"RIFF\0\0\0\0WAVE").unwrap();
    import(&mut app, module, &wav);
    let words = "\"x.wav\" does not look like a Scala file. Pick a .scl file. The tuning is unchanged.";
    assert_eq!(app.alerts.status(), words);
    let large = scala(&dir, "large.scl", &"!".repeat(64 * 1024 + 1));
    import(&mut app, module, &large);
    assert!(
        app.alerts
            .status()
            .starts_with("\"large.scl\" does not look like a Scala file.")
    );
    assert!(app.module_tuning(module).is_none());
}

/// Clear empties the slot in one undo step and leaves the choice, so
/// Imported then plays 12 equal. A quantiser in the engine hears each step:
/// 70 cents is class 1 of 19 equal, then class 1 of 12 equal, then 19 equal
/// again after Undo.
#[test]
fn clear_is_one_undo_step() {
    let dir = TempDir::new("tuning-clear");
    let (mut app, module) = app_with_scale();
    let probe = quantiser_heard(&mut app);
    let twelve = Tuning::EQUAL_12.pitch_of(1, 0);
    assert_eq!(heard(&mut app, probe), twelve);
    import(&mut app, module, &scala(&dir, "19.scl", &nineteen_text()));
    let nineteen = app.module_tuning(module).unwrap().tuning().pitch_of(1, 0);
    assert_eq!(heard(&mut app, probe), nineteen);
    let _ = app.send(AppMessage::Tuning(Message::Clear {
        module: module.0,
        index: slot(),
    }));
    assert!(app.module_tuning(module).is_none());
    assert_eq!(chosen(&app, module), pitch::IMPORTED as f32);
    assert_eq!(played(&app, module), Tuning::EQUAL_12);
    assert_eq!(app.alerts.status(), "Cleared \"19 equal\". Imported plays 12 equal.");
    assert_eq!(heard(&mut app, probe), twelve);
    let _ = app.send(AppMessage::Undo);
    assert_eq!(played(&app, module).count(), 19);
    assert_eq!(heard(&mut app, probe), nineteen);
}

/// A cancelled dialog changes nothing: no undo step, the same status line,
/// and the same choice.
#[test]
fn a_cancel_changes_nothing() {
    let (mut app, module) = app_with_scale();
    let status = app.alerts.status().to_string();
    fake::answer_open(None);
    let _ = app.send(AppMessage::Tuning(Message::Import {
        module: module.0,
        index: slot(),
    }));
    assert_eq!(fake::asked().len(), 1, "the dialog was asked");
    assert!(app.module_tuning(module).is_none());
    assert_eq!(chosen(&app, module), 2.0);
    assert!(!app.unsaved(), "no undo step");
    assert!(app.session.edits.history.undo_step().is_none());
    assert_eq!(app.alerts.status(), status);
}

/// Picking Imported with nothing imported says what plays.
#[test]
fn imported_with_none_says_what_plays() {
    let (mut app, module) = app_with_scale();
    app.set_param(module.0, choice(), pitch::IMPORTED as f32);
    assert_eq!(app.alerts.status(), NONE_YET);
    assert_eq!(played(&app, module), Tuning::EQUAL_12);
    assert_eq!(
        app.imported_words(module, choice()).as_deref(),
        Some("Imported, none yet")
    );
    app.set_param(module.0, choice(), 4.0);
    assert_eq!(app.imported_words(module, choice()), None);
}

/// A script cannot answer the file dialog, so it is told so.
#[test]
fn a_script_cannot_import() {
    let (mut app, module) = app_with_scale();
    app.control = vec![crate::control::Listener::Script("script.jsonl".into())];
    let _ = app.send(AppMessage::Tuning(Message::Import {
        module: module.0,
        index: slot(),
    }));
    assert_eq!(fake::asked(), []);
    assert_eq!(
        app.alerts.status(),
        "Import Scala file opens a file dialog, which a script cannot answer."
    );
}

/// What a screen reader hears after the value of the tile's Tuning select.
fn select_words(ui: &mut Ui, module: ModuleId) -> Option<String> {
    let tree = ui.a11y_tree();
    let tile = crate::a11y::tree::tile_id(module.0);
    let select = tree
        .parts_under(&tile)
        .into_iter()
        .find(|id| {
            let node = tree.node_by_id(id);
            node.role() == accesskit::Role::ComboBox && node.name() == Some("Tuning")
        })
        .expect("the Tuning select");
    tree.node_by_id(&select).description().map(str::to_string)
}

/// What a screen reader hears of the tuning row.
fn row_words(ui: &mut Ui, panel: &UiId) -> String {
    let row = panel.clone().with("data").with("tuning").with("holds");
    ui.a11y_tree().node_by_id(&row).value().unwrap().to_string()
}

/// The inspector's row says what the slot holds, with the period when it is
/// not an octave; a screen reader meets Import and Clear by their names; a
/// refusal puts the focus back on Import; and the tile's Tuning select says
/// which tuning Imported plays.
#[test]
fn the_row_and_its_buttons_reach_a_screen_reader() {
    let dir = TempDir::new("tuning-row");
    let (app, module) = app_with_scale();
    let mut ui = Ui::with_app(app);
    ui.app_mut().session.selection = [module.0].into();
    ui.redraw();
    let panel = crate::inspector::ids::panel(module.0);
    assert_eq!(row_words(&mut ui, &panel), "Tuning file: None");
    let import_id = crate::inspector::ids::import_tuning(&panel, "tuning");
    let clear_id = crate::inspector::ids::clear_tuning(&panel, "tuning");
    let tree = ui.a11y_tree();
    assert_eq!(
        tree.node_by_id(&import_id).name(),
        Some("Import Scala file into Tuning file")
    );
    assert!(
        !tree.parts_under(&panel).contains(&clear_id),
        "no Clear with nothing to clear"
    );

    assert_eq!(select_words(&mut ui, module), None, "12 equal says nothing more");
    ui.app_mut().set_param(module.0, choice(), pitch::IMPORTED as f32);
    ui.redraw();
    assert_eq!(select_words(&mut ui, module).as_deref(), Some("Imported, none yet"));

    fake::answer_open(Some(scala(&dir, "bp.scl", "Bohlen-Pierce\n2\n9/7\n3/1\n")));
    ui.a11y_action(&import_id, accesskit::Action::Click);
    assert_eq!(
        select_words(&mut ui, module).as_deref(),
        Some("Imported: Bohlen-Pierce")
    );
    assert_eq!(
        row_words(&mut ui, &panel),
        "Tuning file: Bohlen-Pierce, 2 notes, period 3/1"
    );
    assert_eq!(
        ui.a11y_tree().node_by_id(&clear_id).name(),
        Some("Clear the imported tuning")
    );

    fake::answer_open(Some(scala(&dir, "bad.scl", "Bad\n0\n")));
    ui.a11y_action(&import_id, accesskit::Action::Click);
    assert!(ui.a11y_tree().node_by_id(&import_id).is_focused());
    assert_eq!(
        row_words(&mut ui, &panel),
        "Tuning file: Bohlen-Pierce, 2 notes, period 3/1"
    );

    ui.a11y_action(&clear_id, accesskit::Action::Click);
    assert_eq!(row_words(&mut ui, &panel), "Tuning file: None");
    assert!(ui.a11y_tree().node_by_id(&import_id).is_focused());

    // A period in cents says its unit.
    fake::answer_open(Some(scala(&dir, "bpc.scl", "BP cents\n2\n435.084\n1901.955\n")));
    ui.a11y_action(&import_id, accesskit::Action::Click);
    assert_eq!(
        row_words(&mut ui, &panel),
        "Tuning file: BP cents, 2 notes, period 1901.955 cents"
    );
}

/// Importing a tuning, clearing it, and undoing an import lay out an open
/// keys grid again, on the tile and in its larger view, though no parameter
/// moves. The keys on a note the new tuning does not have go to the last one
/// it has.
#[test]
fn a_keys_grid_follows_the_imported_tuning() {
    use kudelma_canvas::{GridLayout, WidgetViewKind};
    use kudelma_ui_core::Key;
    let dir = TempDir::new("tuning-keys");
    let pitches: String = (1..=53)
        .map(|k| format!("{:.6}\n", 1200.0 * f64::from(k) / 53.0))
        .collect();
    let file = scala(&dir, "53.scl", &format!("53 equal\n53\n{pitches}"));
    let (mut app, module) = app_with_scale();
    let keys = app
        .session
        .controller
        .add_module(&kudelma_modules::test_modules::KEYS)
        .unwrap()
        .0;
    app.commit();
    app.set_param(module.0, choice(), pitch::IMPORTED as f32);
    let mut ui = Ui::with_app(app);
    ui.centre_on(keys);
    let _ = ui.redraw();
    // The layout, its notes, and the notes the data holds, on the tile and
    // in the larger view while it is open.
    let shown = |ui: &Ui| {
        let session = &ui.app().session;
        let of = |scene: &kudelma_canvas::Scene, view| {
            let tile = scene.module(keys)?;
            let WidgetViewKind::Grid(grid) = &tile.panel.widgets[0].kind else {
                panic!("the keys");
            };
            let data = session.data_widgets.views_in(view).grid(keys, 0).expect("cells");
            assert_eq!(data.notes.as_ref().map(|notes| notes.names.len()), Some(data.drawn(0)));
            Some((grid.layout, grid.steps, data.drawn(0)))
        };
        let tile = of(&session.scene, crate::canvas::View::Canvas);
        (tile, of(&session.larger.scene, crate::canvas::View::Larger))
    };
    let twelve = Some((GridLayout::Keys, 12, 12));
    let fifty_three = Some((GridLayout::NoteRow, 53, 53));
    assert_eq!(shown(&ui), (twelve, None));
    import(ui.app_mut(), module, &file);
    let _ = ui.redraw();
    assert_eq!(shown(&ui), (fifty_three, None));

    // The keys go to the last note, which the clear takes away.
    let grid = crate::a11y::tree::tile_id(keys).with("grid").with("scale");
    let cell = |grid: &UiId, note: u64| grid.clone().with("lane").with(0_u64).with(note);
    ui.a11y_action(&cell(&grid, 0), accesskit::Action::Focus);
    let _ = ui.redraw();
    let _ = ui.key_down(Key::End, false);
    let _ = ui.redraw();
    assert_eq!(ui.app().session.data_widgets.views().first(keys, 0), 46);
    let _ = ui.app_mut().send(AppMessage::Tuning(Message::Clear {
        module: module.0,
        index: slot(),
    }));
    let _ = ui.redraw();
    let _ = ui.redraw();
    assert_eq!(shown(&ui), (twelve, None));
    assert_eq!(ui.app().session.data_widgets.views().first(keys, 0), 0);

    // The same in an open larger view, whose dialog covers Clear: an undo
    // takes the tuning away.
    import(ui.app_mut(), module, &file);
    let _ = ui.redraw();
    ui.a11y_action(&grid.clone().with("expand"), accesskit::Action::Click);
    let _ = ui.redraw();
    let _ = ui.redraw();
    assert_eq!(shown(&ui), (fifty_three, Some((GridLayout::Rows, 53, 53))));
    let _ = ui.key_down(Key::End, false);
    let _ = ui.redraw();
    let _ = ui.app_mut().send(AppMessage::Undo);
    let _ = ui.redraw();
    let _ = ui.redraw();
    assert_eq!(shown(&ui), (twelve, twelve));
    let inside = crate::larger::body_id()
        .with(u64::from(keys))
        .with("grid")
        .with("scale");
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&cell(&inside, 11)));
}

/// Clearing a tuning counts the scale again for what else is on screen: the
/// Root list of a Chord offers a scale step for each note the patch plays
/// now, with no step of the tuning that is gone.
#[test]
fn a_clear_counts_a_chord_s_scale_again() {
    let dir = TempDir::new("tuning-chord");
    let pitches: String = (1..=5).map(|k| format!("{:.1}\n", 240.0 * f64::from(k))).collect();
    let file = scala(&dir, "5.scl", &format!("5 equal\n5\n{pitches}"));
    let (mut app, module) = app_with_scale();
    let chord = app
        .session
        .controller
        .add_module(&kudelma_modules::note::CHORD_SEQUENCER)
        .unwrap();
    app.commit();
    // The Chord's own scale, which has every note in.
    app.set_param(
        chord.0,
        param_index!(kudelma_modules::note::CHORD_SEQUENCER, "scale"),
        1.0,
    );
    let root = (kudelma_modules::note::CHORD_SEQUENCER.panel.widgets.iter())
        .position(|w| matches!(w.picks_chord(), Some((_, kudelma_core::ChordField::Root))))
        .expect("a Root list");
    let offered = |app: &App| {
        let list = app.session.scene.module(chord.0).expect("the tile");
        let kudelma_canvas::WidgetViewKind::Select { options, .. } = &list.panel.widgets[root].kind else {
            panic!("a list");
        };
        let steps = options.iter().filter(|choice| choice.starts_with("Scale step"));
        steps.count()
    };
    import(&mut app, module, &file);
    assert_eq!(offered(&app), 5);
    let _ = app.send(AppMessage::Tuning(Message::Clear {
        module: module.0,
        index: slot(),
    }));
    let twelve = 12.min(usize::from(kudelma_core::ChordRoot::MAX_DEGREE));
    assert_eq!(offered(&app), twelve);
}
