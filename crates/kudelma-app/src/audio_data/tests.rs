mod amount;
mod builds;
mod clipboard;
mod drawn;
mod encoded;
mod lfo;
mod messages;
mod one_count;
mod rate;
mod table;
mod undo;

use super::*;
use crate::alerts::Severity;
use crate::files::fake;
use crate::tests::app_args;
use crate::ui_test::Ui;
use crate::{Message as AppMessage, Source};
use kudelma_core::{data_index, param};
use kudelma_host_desktop::audio_file::{Limit, Limits};
use kudelma_modules::{filter, test_modules};
use kudelma_test::TempDir;
use kudelma_ui::Effect;
use kudelma_ui_core::Key;
use std::time::Instant;

/// Writes a WAV file with one value in every sample.
pub(crate) fn write_wav(path: &Path, channels: u16, rate: u32, frames: usize, value: f32) {
    let audio = kudelma_analysis::Audio {
        sample_rate: rate,
        channels: vec![vec![value; frames]; usize::from(channels)],
    };
    kudelma_analysis::write_wav(path, &audio).unwrap();
}

/// A stereo file of 1.2 s at the engine's rate.
pub(crate) fn kick(dir: &Path) -> PathBuf {
    let path = dir.join("kick.wav");
    write_wav(&path, 2, 48_000, 57_600, 0.25);
    path
}

/// The app with the test modules.
fn app() -> App {
    let mut args = app_args();
    args.test_modules = true;
    App::new(args)
}

/// The app with one `test.data`, saved in memory: nothing to undo.
pub(crate) fn app_with_module() -> (App, ModuleId) {
    let mut app = app();
    let module = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    app.session.edits.history.clear();
    app.session.edits.history.mark_saved();
    let patch = app.current_patch();
    app.session.document.mark_loaded(patch);
    (app, module)
}

/// Presses **Load audio file**, and picks `path`.
pub(crate) fn load(app: &mut App, module: ModuleId, index: usize, path: &Path) {
    fake::answer_open(Some(path.to_path_buf()));
    let module = module.0;
    let _ = app.send(AppMessage::AudioData(Message::Choose { module, index }));
}

/// Applies `message`, and gives back the work it started without running it.
fn held_work(app: &mut App, message: AppMessage) -> Vec<kudelma_ui::effect::Job<AppMessage>> {
    app.apply_at(message, Instant::now());
    let effects = std::mem::take(&mut app.effects);
    effects
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Work(job) => Some(job),
            _ => None,
        })
        .collect()
}

/// Runs `jobs`, and applies what they send.
fn run(app: &mut App, jobs: Vec<kudelma_ui::effect::Job<AppMessage>>) {
    let (sender, queue) = std::sync::mpsc::channel();
    let waker = kudelma_ui::Waker::new(sender, Arc::new(|| {}));
    for job in jobs {
        job.run(&waker);
    }
    for message in queue.try_iter() {
        let _ = app.send(message);
    }
}

/// Starts a load of `path` whose work is not done yet.
fn start_load(app: &mut App, module: ModuleId, index: usize, path: &Path) -> Vec<kudelma_ui::effect::Job<AppMessage>> {
    app.audio_chosen(module, index, path.to_path_buf());
    held_work(app, AppMessage::Tick)
}

/// The audio in a slot.
pub(crate) fn buffer(app: &App, module: ModuleId, index: usize) -> Option<Arc<Buffer>> {
    let node = app.session.controller.graph().node(module)?;
    node.data(index)?.buffer().cloned()
}

/// The name of the step Undo would take.
fn undo_name(app: &App) -> Option<String> {
    Some(app.session.edits.history.undo_step()?.name().to_string())
}

/// Sets how much memory the patch may take for its audio as it was loaded.
pub(crate) fn hold_at_most(app: &mut App, bytes: u64) {
    app.session.audio.store.limits.originals = bytes;
}

/// Bytes of memory that `seconds` of stereo audio at 48 kHz take, as the kick does.
pub(crate) fn stereo_seconds(seconds: f64) -> u64 {
    (seconds * 48_000.0) as u64 * 2 * 4
}

/// How many places of the patch hold `audio`.
fn places_of(app: &App, audio: &Buffer) -> usize {
    let places = places_now(app);
    let held = places
        .iter()
        .filter(|place| place.sound == Sound::Memory(audio.source_id()));
    held.count()
}

/// The places of the patch with audio, in their order.
fn places_now(app: &App) -> Vec<Place> {
    let controller = &app.session.controller;
    let rate = controller.config().sample_rate;
    let store = &app.session.audio.store;
    in_order(store.places(app.current_patch(), controller.registry(), rate))
}

/// These places, in the order of the patch.
fn in_order(mut places: Vec<Place>) -> Vec<Place> {
    places.sort_by(|one, other| one.place.cmp(&other.place));
    places
}

/// The inspector's rows for a module's audio.
fn rows(app: &mut App, module: ModuleId) -> Vec<(String, bool)> {
    let node = app.session.controller.graph().node(module).unwrap();
    let slots = node.descriptor.data.iter().enumerate();
    slots
        .filter(|(_, spec)| spec.saved)
        .map(|(index, spec)| {
            let limits = spec.buffer().unwrap();
            let rate = app.session.controller.config().sample_rate;
            app.session
                .audio
                .row(module, index, node.data(index).unwrap(), limits, rate)
        })
        .collect()
}

/// Loading is an edit: one step, named for the module, that Undo and Redo
/// take back and bring again.
#[test]
fn a_load_is_one_step() {
    let dir = TempDir::new("audio-step");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    assert_eq!(
        app.alerts.status(),
        "Loaded \"kick.wav\" into \"Test Data\": 1.20 s, stereo, kept as 24 bits"
    );
    assert_eq!(undo_name(&app).unwrap(), "load audio file into Test Data");
    assert!(app.unsaved());
    let audio = buffer(&app, module, 0).unwrap();
    assert_eq!((audio.channels(), audio.frames()), (2, 57_600));
    app.undo();
    assert_eq!(buffer(&app, module, 0), None);
    assert!(!app.unsaved());
    app.redo();
    assert!(Arc::ptr_eq(&buffer(&app, module, 0).unwrap(), &audio));
}

/// A wavetable's row counts frames of its own length, not the slot's.
#[test]
fn a_wavetable_row_counts_its_own_frames() {
    let (mut app, _) = app_with_module();
    let module = app.session.controller.add_module(&test_modules::WAVETABLE).unwrap();
    app.commit();
    let slot = data_index!(test_modules::WAVETABLE, "wavetable");
    let audio = Buffer::new(vec![vec![0.5; 4_096]], 48_000.0).with_frame_length(Some(1_024));
    app.session
        .controller
        .set_data(module, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    let rows = rows(&mut app, module);
    assert!(rows.contains(&("4 frames, mono".to_string(), false)), "{rows:?}");
}

/// A table put in a wavetable slot has its levels built off the UI thread,
/// and then plays them; a slot at its default plays Basic, which the app built
/// for it (`docs/design/wavetables.md`, rules 13, 14, and 22).
#[test]
fn a_new_table_has_its_levels_built() {
    let (mut app, _) = app_with_module();
    let module = app.session.controller.add_module(&test_modules::WAVETABLE).unwrap();
    app.commit();
    let _ = app.send(AppMessage::Tick);
    assert!(app.session.controller.levels_to_build().is_empty(), "Basic plays");
    let slot = data_index!(test_modules::WAVETABLE, "wavetable");
    let audio = Buffer::new(vec![vec![0.5; 4_096]], 48_000.0).with_frame_length(Some(2_048));
    app.session
        .controller
        .set_data(module, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    assert_eq!(app.session.controller.levels_to_build().len(), 1);
    let _ = app.send(AppMessage::Tick);
    assert!(app.session.controller.levels_to_build().is_empty(), "the table plays");
    assert!(
        app.session.audio.job.is_none() && app.session.audio.unbuilt.is_empty() && app.session.audio.builds.is_empty()
    );
}

/// What was changed on the way in is said: a cut, a mix to mono, and samples
/// that are not safe to play.
#[test]
fn the_status_line_says_what_was_changed() {
    let dir = TempDir::new("audio-words");
    let (mut app, module) = app_with_module();
    let long = dir.join("long.wav");
    write_wav(&long, 2, 48_000, 3 * 48_000, 0.1);
    load(&mut app, module, 0, &long);
    assert_eq!(
        app.alerts.status(),
        "Loaded \"long.wav\" into \"Test Data\": kept the first 2.0 s of 3.0 s, kept as 24 bits"
    );
    let bad = dir.join("bad.wav");
    write_wav(&bad, 2, 48_000, 3, f32::NAN);
    load(&mut app, module, 0, &bad);
    assert_eq!(
        app.alerts.status(),
        "Loaded \"bad.wav\" into \"Test Data\": 0.00 s, stereo, 6 bad samples were silenced, kept as 24 bits"
    );
    let table = dir.join("table.wav");
    write_wav(&table, 2, 44_100, 40, 0.5);
    load(&mut app, module, 1, &table);
    assert_eq!(
        app.alerts.status(),
        "Loaded \"table.wav\" into \"Test Data\": 10 frames, mono, mixed to mono, kept as 24 bits"
    );
    assert_eq!(rows(&mut app, module)[1], ("10 frames, mono".to_string(), false));
}

/// A file with more than 24 bits says that it is kept as 24, and one with fewer
/// does not. Neither is a warning.
#[test]
fn only_a_file_with_more_bits_is_kept_as_24() {
    let dir = TempDir::new("audio-bits");
    let path = saved_song(&dir, "Song.ron");
    let (mut app, module) = app_with_module();
    let flac = path.with_extension("audio").join("a-6-audio.1.flac");
    load(&mut app, module, 0, &flac);
    let said = "Loaded \"a-6-audio.1.flac\" into \"Test Data\": 1.20 s, stereo";
    assert_eq!(app.alerts.status(), said);
    load(&mut app, module, 0, &kick(&dir));
    assert!(app.alerts.status().ends_with(", kept as 24 bits"));
    assert_eq!(app.alerts.severity(), Severity::Normal);
}

/// Audio that is louder than full scale comes back as it was: from the file, and
/// through undo after the history let its audio go.
#[test]
fn loud_audio_keeps_its_scale() {
    let dir = TempDir::new("audio-scale");
    let loud = dir.join("loud.wav");
    write_wav(&loud, 2, 48_000, 57_600, 3.3);
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &loud);
    let first = buffer(&app, module, 0).unwrap();
    let scale = kudelma_core::Scale::from_value(4.0).unwrap();
    assert_eq!(first.source().scale(), scale);
    let path = dir.join("Song.ron");
    assert!(app.write_to(path.clone()), "{}", app.alerts.status());
    let was = first.channel(0).to_vec();
    drop(first);
    app.edit(|app| {
        app.delete_modules(&[module.0]);
    });
    app.session.audio.limited = None;
    app.limit_undo_audio(0);
    app.undo();
    let _ = app.send(AppMessage::Tick);
    let again = buffer(&app, module, 0).unwrap();
    assert_eq!((again.source().scale(), again.channel(0)), (scale, &was[..]));

    let mut app = self::app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    let opened = buffer(&app, module, 0).unwrap();
    assert_eq!((opened.source().scale(), opened.channel(0)), (scale, &was[..]));
    assert!(!app.unsaved());
}

/// A file that cannot be loaded says why, and changes nothing: no step and no
/// unsaved mark.
#[test]
fn a_load_that_fails_changes_nothing() {
    let dir = TempDir::new("audio-fails");
    let (mut app, module) = app_with_module();
    let text = dir.join("notes.wav");
    std::fs::write(&text, "not audio").unwrap();
    load(&mut app, module, 0, &text);
    assert_eq!(
        app.alerts.status(),
        "Could not load \"notes.wav\": it is not an audio file Kudelma can read; use FLAC, or WAV with 8 to 32 bits or 32-bit float"
    );
    let short = dir.join("short.wav");
    write_wav(&short, 1, 48_000, 3, 0.5);
    load(&mut app, module, 1, &short);
    assert_eq!(
        app.alerts.status(),
        "Could not load \"short.wav\": it is shorter than one frame of 4 samples"
    );
    // A name cannot hide what the line says.
    load(&mut app, module, 0, &dir.join("a\u{202e}b.wav"));
    assert_eq!(app.alerts.status(), "Could not load \"ab.wav\": the file is missing");
    assert_eq!(undo_name(&app), None);
    assert!(!app.unsaved());
    assert!(app.session.audio.is_idle());
}

/// While a slot loads, its row says what, its button does nothing, and edits
/// go on. The step is made when the audio arrives.
#[test]
fn edits_go_on_while_a_file_loads() {
    let dir = TempDir::new("audio-busy");
    let (mut app, module) = app_with_module();
    let jobs = start_load(&mut app, module, 0, &kick(&dir));
    assert_eq!(app.alerts.status(), "Loading \"kick.wav\"");
    assert_eq!(rows(&mut app, module)[0], ("Loading kick.wav".to_string(), true));
    fake::asked();
    load(&mut app, module, 0, &kick(&dir));
    assert_eq!(fake::asked(), [], "one load per slot at a time");
    app.edit(|app| {
        app.session.controller.add_module(&test_modules::DATA).unwrap();
        app.commit();
    });
    assert_eq!(undo_name(&app).unwrap(), "add Test Data");
    run(&mut app, jobs);
    assert_eq!(undo_name(&app).unwrap(), "load audio file into Test Data 2");
    assert!(buffer(&app, module, 0).is_some());
    app.undo();
    assert_eq!(undo_name(&app).unwrap(), "add Test Data");
}

/// Audio that arrives during a drag waits for its end, so the drag stays one
/// step of its own.
#[test]
fn audio_waits_for_a_gesture_to_end() {
    let dir = TempDir::new("audio-gesture");
    let (mut app, module) = app_with_module();
    let jobs = start_load(&mut app, module, 0, &kick(&dir));
    app.session.edits.start_gesture();
    app.begin_edit();
    run(&mut app, jobs);
    assert_eq!(buffer(&app, module, 0), None);
    assert!(rows(&mut app, module)[0].1, "still busy");
    app.end_gesture();
    let _ = app.send(AppMessage::Tick);
    assert!(buffer(&app, module, 0).is_some());
    assert_eq!(undo_name(&app).unwrap(), "load audio file into Test Data");
}

/// A module that is gone by the time its audio arrives changes nothing.
#[test]
fn audio_for_a_deleted_module_is_dropped() {
    let dir = TempDir::new("audio-deleted");
    let (mut app, module) = app_with_module();
    let jobs = start_load(&mut app, module, 0, &kick(&dir));
    app.edit(|app| {
        app.session.controller.remove_module(module).unwrap();
        app.commit();
    });
    run(&mut app, jobs);
    assert_eq!(
        app.alerts.status(),
        "\"kick.wav\" was not loaded: its module was deleted"
    );
    assert_eq!(undo_name(&app).unwrap(), "delete Test Data");
}

/// New, Open, and Quit drop what was loading, which gives up at its next block.
#[test]
fn a_new_patch_drops_a_load() {
    let dir = TempDir::new("audio-new");
    let plain = dir.join("Plain.ron");
    std::fs::write(&plain, "Patch(version: 1)").unwrap();
    for way in ["new", "open", "quit"] {
        let (mut app, module) = app_with_module();
        app.session.edits.history.mark_saved();
        let jobs = start_load(&mut app, module, 0, &kick(&dir));
        let stop = Arc::clone(&app.session.audio.stop);
        match way {
            "new" => assert!(app.replace_with_empty_patch()),
            "open" => assert!(app.open_path(&plain)),
            _ => {
                let _ = app.send(AppMessage::File(crate::FileAction::Close));
                assert!(app.quit);
                // The window lets it go then.
                drop(app);
                assert!(stop.load(Ordering::Relaxed), "{way}");
                continue;
            }
        }
        assert!(stop.load(Ordering::Relaxed), "{way}");
        run(&mut app, jobs);
        assert!(app.session.audio.is_idle(), "{way}");
        assert_eq!(undo_name(&app), None, "{way}");
    }
}

/// A script cannot answer a dialog, so none is shown.
#[test]
fn a_script_gets_no_dialog() {
    let (mut app, module) = app_with_module();
    app.control = vec![crate::control::Listener::Script("script.jsonl".into())];
    fake::asked();
    load(&mut app, module, 0, Path::new("kick.wav"));
    assert_eq!(fake::asked(), []);
    assert_eq!(
        app.alerts.status(),
        "Load audio file opens a file dialog, which a script cannot answer."
    );
}

/// The second dialog of a run starts where the last audio file was.
#[test]
fn the_dialog_starts_in_the_last_audio_folder() {
    let dir = TempDir::new("audio-folder");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    fake::asked();
    load(&mut app, module, 0, &kick(&dir));
    assert_eq!(fake::asked(), [fake::Asked::Open(Some(dir.to_path_buf()))]);
}

/// The status a screen reader hears now, with what keys its node: a new key is
/// spoken even when the words are the same.
pub(crate) fn spoken(ui: &mut Ui) -> Option<(String, u64)> {
    ui.redraw();
    let number = ui.app().alerts.spoken();
    let id = crate::stats_bar::status_node(number);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    (node.role() == accesskit::Role::Status).then(|| (node.name().unwrap().to_string(), number.unwrap_or_default()))
}

/// What a screen reader hears of the slot `slot`'s row.
fn held_words(ui: &mut Ui, panel: &kudelma_ui_core::UiId, slot: &'static str) -> String {
    let row = panel.clone().with("data").with(slot).with("holds");
    let tree = ui.a11y_tree();
    tree.node_by_id(&row).value().unwrap().to_string()
}

/// The inspector has a row for each slot that is saved, with a button that a
/// screen reader can press. While audio loads the button stays a stop, and
/// its description says what loads.
#[test]
fn the_inspector_row_loads_audio() {
    let dir = TempDir::new("audio-row");
    let (app, module) = app_with_module();
    let mut ui = Ui::with_app(app);
    ui.app_mut().session.selection = [module.0].into();
    ui.redraw();
    let panel = crate::inspector::ids::panel(module.0);
    for (slot, words) in [("audio", "audio: No audio"), ("table", "table: No audio")] {
        assert_eq!(held_words(&mut ui, &panel, slot), words);
    }
    let names = ui.a11y_tree().names();
    assert!(!names.iter().any(|n| n.contains("scratch")), "{names:?}");
    fake::answer_open(Some(kick(&dir)));
    let button = crate::inspector::ids::load_audio(&panel, "audio");
    assert_eq!(
        ui.a11y_tree().node_by_id(&button).name(),
        Some("Load audio file into audio")
    );
    ui.a11y_action(&button, accesskit::Action::Focus);
    ui.tap(Key::Enter, kudelma_ui_core::Modifiers::default());
    assert_eq!(held_words(&mut ui, &panel, "audio"), "audio: 1.20 s, stereo");
    let tree = ui.a11y_tree();
    assert!(tree.node_by_id(&button).is_focused());

    // Busy: the button keeps the focus, is not turned off, and says why.
    ui.app_mut().session.audio.chosen.push(Chosen {
        path: dir.join("snare.wav"),
        module,
        index: 0,
        descriptor: &test_modules::DATA,
    });
    ui.app_mut().session.edits.start_gesture();
    ui.app_mut().session.audio.arrived = Some(Box::new(Arrived {
        session: 0,
        job: Job::Named {
            file: Arc::new(AudioFile {
                file: String::new(),
                frame_length: None,
                slices: Vec::new(),
                scale: kudelma_core::Scale::ONE,
                base: None,
            }),
            limits: BufferSpec {
                channels: 1,
                max_seconds: 1.0,
                frame_length: None,
                wavetable: false,
                files: true,
            },
            memory: 0,
        },
        result: Err(LoadError::Stopped),
    }));
    ui.deliver(AppMessage::Tick);
    ui.redraw();
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&button);
    assert_eq!(node.description(), Some("Loading snare.wav"));
    assert!(node.is_focused() && !node.is_disabled());
    fake::asked();
    ui.a11y_action(&button, accesskit::Action::Click);
    assert_eq!(fake::asked(), []);
    ui.redraw();
    let first = spoken(&mut ui).expect("a press says what loads");
    assert_eq!(first.0, "Loading \"snare.wav\"");
    ui.a11y_action(&button, accesskit::Action::Click);
    ui.redraw();
    let second = spoken(&mut ui).unwrap();
    assert_eq!(second.0, "Loading \"snare.wav\"");
    assert_ne!(first.1, second.1, "a second press is spoken too");
}

/// Opening a patch loads its audio off the UI thread. That is no edit: the
/// patch is not unsaved, there is no step, and autosave sees no change.
#[test]
fn opening_a_patch_loads_its_audio() {
    let dir = TempDir::new("audio-open");
    let path = saved_song(&dir, "Song.ron");
    let mut app = app();
    app.replace(Source::File(&path));
    assert_eq!(rows(&mut app, ModuleId(6))[0], ("Loading".to_string(), false));
    let _ = app.send(AppMessage::Tick);
    assert_eq!(rows(&mut app, ModuleId(6))[0], ("1.20 s, stereo".to_string(), false));
    assert!(!app.unsaved());
    assert_eq!(undo_name(&app), None);
    assert!(app.session.audio.is_idle());
    // Saving again writes no audio.
    let before = listing(&dir.join("Song.audio"));
    assert!(app.save_now());
    assert_eq!(listing(&dir.join("Song.audio")), before);
    assert_eq!(app.alerts.status(), format!("saved {}", path.display()));
}

/// Autosave has nothing to write for a patch whose audio has just loaded, and
/// still has for one the player changed meanwhile.
#[test]
fn audio_that_loads_is_no_change_to_autosave() {
    let dir = TempDir::new("audio-autosave");
    let path = saved_song(&dir, "Song.ron");
    for edited in [false, true] {
        let mut app = app();
        app.replace(Source::File(&path));
        if edited {
            app.edit(|app| {
                app.session.controller.add_module(&test_modules::DATA).unwrap();
                app.commit();
            });
        }
        let _ = app.send(AppMessage::Tick);
        assert!(buffer(&app, ModuleId(6), 0).is_some());
        let current = app.current_patch();
        assert_eq!(app.session.document.holds(&current), !edited);
    }
}

/// Puts a filter in the patch at `path`, with `exposed` and `panel` as the
/// file writes them.
fn with_front_panel(path: &Path, exposed: &str, panel: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    let mut patch = kudelma_patch::Patch::from_ron(&text).unwrap();
    patch
        .modules
        .push(kudelma_patch::PatchModule::new(2, filter::SVF.kind()));
    patch.exposed = ron::from_str(exposed).unwrap();
    patch.panel = Some(ron::from_str(panel).unwrap());
    std::fs::write(path, patch.to_ron().unwrap()).unwrap();
}

/// What is on the front panel: each widget's item and place.
fn front_panel(app: &App) -> Vec<(String, (i64, i64))> {
    let panel = app.current_patch().panel.unwrap_or_default();
    panel.widgets.into_iter().map(|w| (w.bind, w.at)).collect()
}

/// A front panel and audio live beside each other: both open and are saved,
/// audio that loads is no change to the panel, Undo takes back one without
/// the other, and New has neither.
#[test]
fn a_front_panel_and_audio_do_not_touch_each_other() {
    let dir = TempDir::new("audio-panel");
    let path = saved_song(&dir, "Song.ron");
    with_front_panel(
        &path,
        r#"[(name: "Cutoff", module: 2, param: "cutoff")]"#,
        r#"Panel(size: (12, 8), widgets: [Widget(kind: Knob, at: (6, 2), bind: "Cutoff")])"#,
    );
    let placed = vec![("Cutoff".to_string(), (6, 2))];
    let mut app = app();
    app.replace(Source::File(&path));
    assert_eq!(front_panel(&app), placed);
    let _ = app.send(AppMessage::Tick);
    let audio = buffer(&app, ModuleId(6), 0).expect("the audio loaded");
    assert_eq!(front_panel(&app), placed);
    assert!(!app.unsaved());

    // One more item on the panel, then other audio: two steps.
    let resonance = param!(filter::SVF, "resonance").index();
    app.expose(2, resonance);
    assert_eq!(front_panel(&app).len(), 2, "{}", app.alerts.status());
    load(&mut app, ModuleId(6), 0, &kick(&dir));
    let newer = buffer(&app, ModuleId(6), 0).unwrap();
    app.undo();
    assert!(Arc::ptr_eq(&buffer(&app, ModuleId(6), 0).unwrap(), &audio));
    assert_eq!(front_panel(&app).len(), 2, "the panel is as it was");
    app.undo();
    assert_eq!(front_panel(&app), placed);
    assert!(Arc::ptr_eq(&buffer(&app, ModuleId(6), 0).unwrap(), &audio));
    app.redo();
    app.redo();
    assert_eq!(front_panel(&app).len(), 2);
    assert!(Arc::ptr_eq(&buffer(&app, ModuleId(6), 0).unwrap(), &newer));

    // A save keeps both, in a new folder too, and New has neither.
    let panel = front_panel(&app);
    let other = dir.join("Other.ron");
    assert!(app.write_to(other.clone()), "{}", app.alerts.status());
    app.replace(Source::Empty);
    assert_eq!((front_panel(&app), app.session.audio.is_idle()), (Vec::new(), true));
    assert!(buffer(&app, ModuleId(6), 0).is_none());
    app.replace(Source::File(&other));
    let _ = app.send(AppMessage::Tick);
    assert_eq!(front_panel(&app), panel);
    assert_eq!(buffer(&app, ModuleId(6), 0).unwrap().frames(), newer.frames());
    assert!(!app.unsaved());
}

/// A panel put right as its patch opened is still a change to save when the
/// patch's audio has loaded.
#[test]
fn audio_that_loads_leaves_a_panel_repair_to_save() {
    let dir = TempDir::new("audio-repair");
    let path = saved_song(&dir, "Song.ron");
    with_front_panel(
        &path,
        r#"[(name: "Cutoff", module: 2, param: "cutoff")]"#,
        r#"Panel(size: (12, 8), widgets: [Widget(kind: Knob, at: (6, 2), bind: "Gone")])"#,
    );
    let mut app = app();
    app.replace(Source::File(&path));
    assert!(app.unsaved(), "the repair is a change");
    let _ = app.send(AppMessage::Tick);
    assert!(buffer(&app, ModuleId(6), 0).is_some());
    assert!(app.unsaved());
    assert_eq!(front_panel(&app).len(), 1);
}

/// Save As puts the audio in the new patch's own folder, and the old patch
/// keeps its own. A patch renamed by hand still finds its audio.
#[test]
fn save_as_takes_the_audio_along() {
    let dir = TempDir::new("audio-save-as");
    let path = saved_song(&dir, "Song.ron");
    let mut app = app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    let other = dir.join("Äänitys 2 (live).ron");
    assert!(app.write_to(other.clone()));
    assert_eq!(listing(&dir.join("Äänitys 2 (live).audio")), ["a-6-audio.1.flac"]);
    assert_eq!(listing(&dir.join("Song.audio")), ["a-6-audio.1.flac"]);
    let renamed = dir.join("Renamed.ron");
    std::fs::rename(&other, &renamed).unwrap();
    app.replace(Source::File(&renamed));
    let _ = app.send(AppMessage::Tick);
    assert_eq!(buffer(&app, ModuleId(6), 0).unwrap().frames(), 57_600);
}

/// A missing file is said once, the module is silent, and saving keeps the
/// name, so the audio is found again when the file comes back.
#[test]
fn a_missing_file_is_said_and_its_name_is_kept() {
    let dir = TempDir::new("audio-missing");
    let path = saved_song(&dir, "Song.ron");
    let file = dir.join("Song.audio/a-6-audio.1.flac");
    let aside = dir.join("aside.wav");
    std::fs::rename(&file, &aside).unwrap();
    let mut app = app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    let missing = "Missing audio for \"Test Data\": \"Song.audio/a-6-audio.1.flac\"";
    assert!(app.alerts.status().ends_with(missing), "{}", app.alerts.status());
    let row = ("Missing: a-6-audio.1.flac".to_string(), false);
    assert_eq!(rows(&mut app, ModuleId(6))[0], row);
    assert!(app.save_now());
    assert_eq!(app.alerts.status(), format!("saved {}", path.display()));
    std::fs::rename(&aside, &file).unwrap();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    assert!(buffer(&app, ModuleId(6), 0).is_some());
}

/// Audio that its slot refuses is missing, and is not read again after every
/// message. Other files of the patch still load.
#[test]
fn a_refused_file_is_tried_once() {
    let dir = TempDir::new("audio-refused");
    let song = saved_song(&dir, "Song.ron");
    let mut app = app();
    app.replace(Source::File(&song));
    let jobs = held_work(&mut app, AppMessage::Tick);
    drop(jobs);
    let Some(job) = app.session.audio.job.clone() else {
        panic!("nothing loads");
    };
    let empty = Loaded {
        buffer: Arc::new(Buffer::new(vec![Vec::new()], 48_000.0)),
        path: PathBuf::new(),
        stamp: None,
        changes: audio_file::Changes::default(),
        encoded: None,
        digest: None,
    };
    let arrived = Arrived {
        session: app.session.id,
        job,
        result: Ok(Done::loaded(empty)),
    };
    let next = held_work(&mut app, AppMessage::AudioData(Message::Arrived(Box::new(arrived))));
    assert!(next.is_empty(), "it is not tried again");
    assert!(held_work(&mut app, AppMessage::Tick).is_empty());
    assert!(
        app.alerts.status().ends_with("(the audio is empty)"),
        "{}",
        app.alerts.status()
    );
}

/// A bug that stops a job is a failed load, and the next load still runs.
#[test]
fn a_job_that_panics_does_not_stop_later_ones() {
    let dir = TempDir::new("audio-panic");
    let (mut app, module) = app_with_module();
    let chosen = Chosen {
        path: dir.join("kick.wav"),
        module,
        index: 0,
        descriptor: app.session.controller.graph().node(module).unwrap().descriptor,
    };
    app.start_job(Job::Chosen(chosen), |_| panic!("a bug"));
    let effects = std::mem::take(&mut app.effects);
    let jobs = effects.into_iter().filter_map(|effect| match effect {
        Effect::Work(job) => Some(job),
        _ => None,
    });
    let jobs = jobs.collect();
    run(&mut app, jobs);
    assert_eq!(app.alerts.status(), "Could not load \"kick.wav\": it could not be read");
    load(&mut app, module, 0, &kick(&dir));
    assert!(buffer(&app, module, 0).is_some());
}

/// A file that is there and cannot be read is copied as it is by Save As, and
/// its row says that it could not be read.
#[test]
fn a_file_that_cannot_be_read_goes_along_as_it_is() {
    let dir = TempDir::new("audio-unreadable");
    let path = saved_song(&dir, "Song.ron");
    std::fs::write(dir.join("Song.audio/a-6-audio.1.flac"), "from a later version").unwrap();
    let mut app = app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    assert!(app.write_to(dir.join("Other.ron")));
    let copy = std::fs::read_to_string(dir.join("Other.audio/a-6-audio.1.flac")).unwrap();
    assert_eq!(copy, "from a later version");
    // The file is there, so the row does not call it missing.
    let row = ("Could not read: a-6-audio.1.flac".to_string(), false);
    assert_eq!(rows(&mut app, ModuleId(6))[0], row);
}

/// A deleted module's audio stays in the folder while undo can bring it back,
/// and goes at the next save after that.
#[test]
fn a_save_cleans_up_and_undo_brings_audio_back() {
    let dir = TempDir::new("audio-clean");
    let path = saved_song(&dir, "Song.ron");
    let mut app = app();
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    app.edit(|app| {
        app.session.controller.remove_module(ModuleId(6)).unwrap();
        app.commit();
    });
    assert!(app.save_now());
    assert_eq!(listing(&dir.join("Song.audio")), ["a-6-audio.1.flac"]);
    app.undo();
    assert!(buffer(&app, ModuleId(6), 0).is_some());
    assert!(app.save_now());
    assert_eq!(listing(&dir.join("Song.audio")), ["a-6-audio.1.flac"]);
    app.redo();
    app.session.edits.history.clear();
    assert!(app.save_now());
    assert!(!dir.join("Song.audio").exists());
}

/// A save that cannot write the audio says so and leaves the patch as it was.
#[test]
fn a_save_that_cannot_write_audio_keeps_the_old_patch() {
    let dir = TempDir::new("audio-blocked");
    let (mut app, module) = app_with_module();
    let path = dir.join("Song.ron");
    assert!(app.write_to(path.clone()));
    let before = std::fs::read(&path).unwrap();
    load(&mut app, module, 0, &kick(&dir));
    std::fs::write(dir.join("Song.audio"), "in the way").unwrap();
    assert!(!app.save_now());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert!(app.unsaved());
    let said = app.alerts.top_kept().unwrap().text.clone();
    assert!(said.contains("could not save audio to Song.audio"), "{said}");
}

/// The app with one `test.data` in an engine that plays only when the tape
/// steps, with room for `capacity` commands.
fn stepped_app(capacity: usize) -> (App, ModuleId, kudelma_host_desktop::Tape) {
    use kudelma_core::{EngineConfig, create_engine};
    let config = EngineConfig {
        command_capacity: capacity,
        ..EngineConfig::default()
    };
    let mut app = crate::tests::app_with_engine(config);
    let mut parts = create_engine(crate::registry(true), config);
    let module = parts.controller.add_module(&test_modules::DATA).unwrap();
    parts.controller.commit().unwrap();
    parts.engine.process(&mut [0.0; 64], &mut [0.0; 64]);
    let tape = crate::tests::start_stepped_engine(&mut app, parts);
    (app, module, tape)
}

/// Audio that arrives while the command queue is full is kept, and goes in
/// once the engine made room.
#[test]
fn audio_waits_for_room_in_the_command_queue() {
    let dir = TempDir::new("audio-queue");
    let (mut app, module, tape) = stepped_app(4);
    while app.session.controller.set_running(false).is_ok() {}
    let jobs = start_load(&mut app, module, 0, &kick(&dir));
    run(&mut app, jobs);
    assert_eq!(buffer(&app, module, 0), None);
    assert_eq!(undo_name(&app), None);
    assert!(app.session.audio.queue_full_at.is_some());
    assert!(!app.audio_can_retry());
    tape.step(64);
    assert!(app.audio_can_retry());
    let _ = app.send(AppMessage::RetryCommit(app.generation));
    assert!(buffer(&app, module, 0).is_some());
    assert_eq!(undo_name(&app).unwrap(), "load audio file into Test Data");
    assert!(app.session.audio.is_idle());
}

/// Audio counts for each place that holds it: its memory and its file.
#[test]
fn a_patch_s_audio_is_counted_by_place() {
    let dir = TempDir::new("audio-usage");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    let one = app.audio_count().amounts;
    assert_eq!((one.originals, one.places), (460_800, 1));
    assert!(one.files > 0 && one.converted == 0);
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    let held = SlotData::Buffer(Arc::clone(&audio));
    app.session.controller.set_data(other, 0, held).unwrap();
    assert_eq!(app.audio_count().amounts, one.plus(one));
}

/// A patch with no room left refuses a file, and one in a full slot's place
/// still fits.
#[test]
fn a_full_patch_refuses_more_audio() {
    let dir = TempDir::new("audio-full");
    let (mut app, module) = app_with_module();
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    load(&mut app, module, 0, &kick(&dir));
    let bytes = app.audio_count().amounts.files;
    let before = app.session.audio.store.limits;
    // The patch has no room left for a second kick, so its encoding stops at once.
    let too_large = kudelma_host_desktop::audio_file::file_too_large(None, 0);
    let small = [
        (
            Limit::Memory.to_string(),
            Limits {
                originals: 460_800,
                ..before
            },
        ),
        (too_large, Limits { files: bytes, ..before }),
        (Limit::Places.to_string(), Limits { places: 1, ..before }),
    ];
    for (why, limits) in small {
        app.session.audio.store.limits = limits;
        load(&mut app, other, 0, &kick(&dir));
        assert_eq!(app.alerts.status(), format!("Could not load \"kick.wav\": {why}"));
        assert_eq!(buffer(&app, other, 0), None);
        load(&mut app, module, 0, &kick(&dir));
        assert!(app.alerts.status().starts_with("Loaded"), "{}", app.alerts.status());
    }
}

/// A file that is larger on disk than the limit of files still loads. It counts as the
/// FLAC file that a save writes for it, so its size on disk never refuses it.
#[test]
fn a_file_larger_on_disk_than_the_limit_counts_as_its_flac() {
    use kudelma_host_desktop::audio_file::FILES;
    let dir = TempDir::new("audio-large-wav");
    let (mut app, module) = app_with_module();
    let wav = dir.join("long.wav");
    // Stereo samples of 32 bits at 48 kHz take 384,000 bytes a second.
    let seconds = FILES / 384_000 + 1;
    write_wav(&wav, 2, 48_000, (seconds * 48_000) as usize, 0.25);
    assert!(std::fs::metadata(&wav).unwrap().len() > FILES);
    load(&mut app, module, 0, &wav);
    assert!(app.alerts.status().starts_with("Loaded"), "{}", app.alerts.status());
    let held = buffer(&app, module, 0).unwrap();
    let flac = app.session.audio.store.encoded().size_of(&held) as u64;
    assert!(flac > 0 && flac < FILES / 100, "{flac} bytes");
    assert_eq!(app.audio_count().amounts.files, flac);
}

/// A patch filled up to its limit saves and opens whole, and takes no more. With less
/// room it does not open, and the open patch stays.
#[test]
fn a_patch_saved_at_its_limit_opens_whole() {
    let dir = TempDir::new("audio-at-limit");
    let path = dir.join("Full.ron");
    let mut app = app();
    hold_at_most(&mut app, 2 * 460_800);
    let modules: Vec<ModuleId> = (0..3)
        .map(|_| app.session.controller.add_module(&test_modules::DATA).unwrap())
        .collect();
    app.commit();
    for &module in &modules {
        load(&mut app, module, 0, &kick(&dir));
    }
    assert_eq!(
        app.alerts.status(),
        format!("Could not load \"kick.wav\": {}", Limit::Memory)
    );
    assert!(app.write_to(path.clone()), "{}", app.alerts.status());
    let files = app.audio_count().amounts.files;
    app.session.audio.store.limits.files = files;
    let frames = |app: &App| -> Vec<Option<usize>> {
        let frames = |&module: &ModuleId| Some(buffer(app, module, 0)?.frames());
        modules.iter().map(frames).collect()
    };
    let limits = app.session.audio.store.limits;
    let mut opened = self::app();
    opened.session.audio.store.limits = limits;
    opened.open_path(&path);
    let _ = opened.send(AppMessage::Tick);
    assert_eq!(frames(&opened), [Some(57_600), Some(57_600), None]);
    let warned = opened.alerts.severity() == crate::alerts::Severity::Warning;
    assert!(!warned, "{}", opened.alerts.status());
    assert_eq!(opened.audio_count(), app.audio_count());
    let small = [
        (
            Limit::Memory,
            Limits {
                originals: limits.originals - 1,
                ..limits
            },
        ),
        (
            Limit::Files,
            Limits {
                files: files - 1,
                ..limits
            },
        ),
        (Limit::Places, Limits { places: 1, ..limits }),
    ];
    for (limit, limits) in small {
        let why = limit.of_opened();
        let mut refused = self::app();
        refused.session.audio.store.limits = limits;
        refused.open_path(&path);
        let _ = refused.send(AppMessage::Tick);
        assert_eq!(refused.session.document.file(), None);
        let said = refused.alerts.status();
        assert_eq!(
            said,
            format!("Could not open \"Full.ron\": {why}. The current patch is unchanged.")
        );
    }
}

/// A patch at `name` in `dir`, whose module 6 has 1.2 s of audio.
pub(crate) fn saved_song(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    let mut app = app();
    app.session
        .controller
        .add_module_with_id(ModuleId(6), &test_modules::DATA)
        .unwrap();
    app.commit();
    load(&mut app, ModuleId(6), 0, &kick(dir));
    assert!(app.write_to(path.clone()), "{}", app.alerts.status());
    path
}

/// The names in a folder.
fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A library item with one `test.data` inside.
pub(crate) const SAMPLER: &str = r#"Patch(version: 1, metadata: Metadata(name: "Sampler"), modules: [
    PatchModule(id: 1, kind: "test.data@1", position: Some((0.0, 0.0))),
    PatchModule(id: 2, kind: "core.struct.output@1", label: Some("out"), position: Some((200.0, 0.0))),
], cables: [PatchCable(from: (1, "out"), to: (2, "in"))])"#;

/// The app with a file of `patch` open, reading library items from `library`.
pub(crate) fn app_with_library(patch: &str, library: &Path) -> App {
    let file = library.join("Host.ron");
    std::fs::write(&file, patch).unwrap();
    let loaded = crate::Loaded::read(
        kudelma_core::EngineConfig::default(),
        true,
        Source::File(&file),
        &crate::patch_file::FolderLibrary {
            root: library.to_path_buf(),
        },
    )
    .unwrap();
    let mut args = app_args();
    args.test_modules = true;
    let mut app = App::assemble(
        Err("test".to_string()),
        48_000.0,
        loaded,
        1,
        &args,
        crate::settings::Rig::empty(),
        false,
    );
    let mut preferences = app.rig.store.saved().clone();
    preferences.library = Some(library.to_path_buf());
    let _ = app.rig.store.save(preferences);
    app.refresh_library_items();
    app
}

/// A patch that has [`SAMPLER`] as a sub-patch: linked, or a copy, and as many
/// copies in a stack as `copies`.
pub(crate) fn sampler_host(linked: bool, copies: u32) -> String {
    let link = if linked { "library: Some(\"Sampler.ron\"), " } else { "" };
    let mode = if copies > 1 {
        format!("mode: Stack, copies: {copies}, ")
    } else {
        String::new()
    };
    let inside = SAMPLER.trim_start_matches("Patch(version: 1, ");
    format!(
        "Patch(version: 1, subpatches: {{\"sampler\": SubPatch({link}{mode}{inside}}}, modules: [PatchModule(id: 2, kind: \"core.struct.subpatch@1\", subpatch: Some(\"sampler\"), position: Some((0.0, 0.0)))])"
    )
}

/// The `test.data` inside the sub-patch.
pub(crate) fn sampler(app: &App) -> ModuleId {
    let inside = app.session.hierarchy.path_of(ModuleId(2));
    app.session.hierarchy.id_at(&inside, 1).unwrap()
}

/// Every copy in a stack gets the audio, as one step, and they share it: a
/// stack of 4 uses the memory of one.
#[test]
fn every_copy_in_a_stack_shares_the_audio() {
    let dir = TempDir::new("audio-stack");
    let mut app = app_with_library(&sampler_host(false, 4), &dir.0);
    let module = sampler(&app);
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    let copies = app.session.hierarchy.copies_of(module).to_vec();
    assert_eq!(copies.len(), 3);
    for (copy, _) in &copies {
        assert!(Arc::ptr_eq(&buffer(&app, *copy, 0).unwrap(), &audio));
    }
    app.undo();
    for id in copies.iter().map(|(id, _)| *id).chain([module]) {
        assert_eq!(buffer(&app, id, 0), None);
    }
}

/// **Add member** copies the audio of the last member, so it is refused past each hard
/// limit, and past the room for converted audio. Then nothing changes, and the patch
/// saves and opens.
#[test]
fn a_member_that_does_not_fit_is_not_added() {
    for case in 0..4 {
        let dir = TempDir::new("audio-member");
        let mut app = app_with_library(&sampler_host(false, 1), &dir.0);
        let module = sampler(&app);
        let _ = app.send(AppMessage::Mode(crate::modes::Message::SetMode {
            tile: 2,
            mode: kudelma_patch::Mode::Layer,
        }));
        let slow = dir.join("slow.wav");
        write_wav(&slow, 2, 24_000, 24_000, 0.25);
        load(&mut app, module, 0, &slow);
        let add = |app: &mut App| app.send(AppMessage::Mode(crate::modes::Message::AddMember(2)));
        let members = |app: &App| app.session.hierarchy.members_of(ModuleId(2)).len();
        let _ = add(&mut app);
        assert_eq!(members(&app), 2, "{}", app.alerts.status());

        let now = app.audio_count().amounts;
        assert_eq!(now.places, 2);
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
            (
                Limit::Rate(48_000),
                Limits {
                    converted: now.converted,
                    ..room
                },
            ),
        ][case];
        app.session.audio.store.limits = limits;
        let before = app.current_patch();
        let steps = app.session.edits.history.len();
        let _ = add(&mut app);
        assert_eq!(app.alerts.status(), format!("Cannot add member: {why}"));
        assert!(app.current_patch() == before);
        assert_eq!(app.session.edits.history.len(), steps);

        let song = dir.join("Song.ron");
        assert!(app.write_to(song.clone()), "{}", app.alerts.status());
        let mut opened = self::app();
        opened.session.audio.store.limits = limits;
        opened.open_path(&song);
        let _ = opened.send(AppMessage::Tick);
        assert_eq!(
            opened.session.document.file(),
            Some(&*song),
            "{}",
            opened.alerts.status()
        );
        assert_eq!(opened.audio_count().amounts, now);
    }
}

/// Stack copies made after a load share its audio too, and Undo and Redo of
/// that change keep it.
#[test]
fn copies_made_after_a_load_share_the_audio() {
    let dir = TempDir::new("audio-more-copies");
    let mut app = app_with_library(&sampler_host(false, 2), &dir.0);
    let module = sampler(&app);
    load(&mut app, module, 0, &kick(&dir));
    let audio = buffer(&app, module, 0).unwrap();
    let check = |app: &App, count: usize| {
        let copies = app.session.hierarchy.copies_of(module);
        assert_eq!(copies.len(), count);
        for id in copies.iter().map(|(id, _)| *id).chain([module]) {
            assert!(Arc::ptr_eq(&buffer(app, id, 0).unwrap(), &audio));
        }
    };
    check(&app, 1);
    let _ = app.send(AppMessage::Mode(crate::modes::Message::SetCopies {
        tile: 2,
        copies: 4,
    }));
    check(&app, 3);
    app.undo();
    check(&app, 1);
    app.redo();
    check(&app, 3);
    let _ = app.send(AppMessage::Mode(crate::modes::Message::SetMode {
        tile: 2,
        mode: kudelma_patch::Mode::Single,
    }));
    check(&app, 0);
    app.undo();
    check(&app, 3);
}

/// Audio loaded inside a linked library item makes it a copy, as any edit
/// inside does, and Undo links it again.
#[test]
fn loading_inside_a_library_item_unlinks_it() {
    let dir = TempDir::new("audio-unlink");
    std::fs::write(dir.join("Sampler.ron"), SAMPLER).unwrap();
    let mut app = app_with_library(&sampler_host(true, 1), &dir.0);
    let tile = ModuleId(2);
    assert_eq!(app.session.hierarchy.library_of(tile), Some("Sampler.ron"));
    let module = sampler(&app);
    load(&mut app, module, 0, &kick(&dir));
    assert_eq!(app.session.hierarchy.library_of(tile), None);
    app.undo();
    assert_eq!(app.session.hierarchy.library_of(tile), Some("Sampler.ron"));
}

/// Save to library writes the audio next to the library file, and a patch
/// that uses the item plays it.
#[test]
fn a_library_item_takes_its_audio_along() {
    let dir = TempDir::new("audio-library");
    std::fs::write(dir.join("Sampler.ron"), SAMPLER).unwrap();
    let mut app = app_with_library(&sampler_host(false, 1), &dir.0);
    let module = sampler(&app);
    load(&mut app, module, 0, &kick(&dir));
    fake::answer_save(Some(dir.join("Sampler.ron")));
    let _ = app.send(AppMessage::SaveToLibrary(2));
    let file = dir.join("Sampler.audio").join("a-1-audio.1.flac");
    assert!(file.is_file(), "{}", app.alerts.status());

    let mut other = app_with_library(&sampler_host(true, 1), &dir.0);
    let _ = other.send(AppMessage::Tick);
    let module = sampler(&other);
    assert_eq!(buffer(&other, module, 0).unwrap().frames(), 57_600);
    assert_eq!(other.session.hierarchy.library_of(ModuleId(2)), Some("Sampler.ron"));
}

/// A damaged audio file of a linked item does not replace the audio the patch
/// has: one that was cut short, which still has a good header, or no audio at all.
#[test]
fn a_damaged_library_item_changes_nothing() {
    let dir = TempDir::new("audio-library-damaged");
    std::fs::write(dir.join("Sampler.ron"), SAMPLER).unwrap();
    let mut app = app_with_library(&sampler_host(false, 1), &dir.0);
    let module = sampler(&app);
    load(&mut app, module, 0, &kick(&dir));
    fake::answer_save(Some(dir.join("Sampler.ron")));
    let _ = app.send(AppMessage::SaveToLibrary(2));
    let mut app = app_with_library(&sampler_host(true, 1), &dir.0);
    let _ = app.send(AppMessage::Tick);
    let path = dir.join("Host.ron");
    assert!(app.write_to(path.clone()));
    let text = std::fs::read_to_string(&path).unwrap();
    let stored = dir.join("Host.audio/a-sampler.1-audio.1.flac");
    let good = std::fs::read(&stored).unwrap();

    let item = dir.join("Sampler.audio/a-1-audio.1.flac");
    let whole = std::fs::read(&item).unwrap();
    for damaged in [&whole[..whole.len() - 1], b"not audio"] {
        std::fs::write(&item, damaged).unwrap();
        let mut app = app_with_library(&text, &dir.0);
        let _ = app.send(AppMessage::Tick);
        let notes: Vec<String> = app
            .session
            .document
            .load_notes()
            .iter()
            .map(|n| n.to_string())
            .collect();
        let reason =
            "its audio Sampler.audio/a-1-audio.1.flac is missing or damaged, or there is too much audio to check";
        assert!(notes.iter().any(|note| note.contains(reason)), "{notes:?}");
        assert_eq!(buffer(&app, sampler(&app), 0).unwrap().frames(), 57_600);
        assert!(app.write_to(path.clone()));
        assert_eq!(std::fs::read(&stored).unwrap(), good);
    }
}

/// When the patch itself cannot be written, the new audio goes again and the
/// saved patch still has its own. The next save that works writes both.
#[test]
fn a_patch_that_cannot_be_written_keeps_its_audio() {
    let dir = TempDir::new("audio-read-only");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let path = dir.join("Song.ron");
    assert!(app.write_to(path.clone()));
    let first = std::fs::read_to_string(&path).unwrap();
    let file = dir.join(format!("Song.audio/a-{}-audio.1.flac", module.0));
    let samples = std::fs::read(&file).unwrap();

    let other = dir.join("other.wav");
    write_wav(&other, 1, 48_000, 480, 0.5);
    load(&mut app, module, 0, &other);
    let writable = std::fs::metadata(&path).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&path, read_only).unwrap();
    assert!(!app.write_to(path.clone()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
    let names = |folder: &str| {
        let entries = std::fs::read_dir(dir.join(folder)).unwrap();
        let mut names: Vec<_> = entries.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    };
    assert_eq!(names("Song.audio"), [format!("a-{}-audio.1.flac", module.0)]);
    assert_eq!(std::fs::read(&file).unwrap(), samples);

    std::fs::set_permissions(&path, writable).unwrap();
    // Undo may bring back the first one.
    assert!(app.write_to(path.clone()));
    let numbered = |number: u32| format!("a-{}-audio.{number}.flac", module.0);
    assert_eq!(names("Song.audio"), [numbered(1), numbered(2)]);
    app.session.edits.history.clear();
    assert!(app.write_to(path));
    assert_eq!(names("Song.audio"), [numbered(2)]);
}
