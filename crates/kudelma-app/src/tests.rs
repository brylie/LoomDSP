use super::*;
use kudelma_core::{EngineConfig, KudelmaError, create_engine, input, output, param};
use kudelma_modules::{
    display, dynamics, env, filter, io, level, lfo, logic, math, osc, phase, sample, test_modules, transport, ui,
};
use kudelma_test::TempDir;
use kudelma_ui_core::{Key, Modifiers};
use std::sync::atomic::Ordering;
use std::time::Duration;

/// A staged graph drains without Tick or another edit on an idle engine.
#[test]
fn a_full_queue_retries_staged_modules() {
    let mut app = app_with_engine(EngineConfig {
        command_capacity: 4,
        ..EngineConfig::default()
    });
    for _ in 0..9 {
        app.session.controller.add_module(&osc::SINE).unwrap();
    }
    assert!(!app.commit());
    assert!(app.session.retry_commit.is_some());
    let _ = app.send(Message::WindowRescaled);
    assert!(app.session.retry_commit.is_none());
    assert!(!app.session.controller.has_uncommitted_changes());
    assert_eq!(app.session.controller.last_report().modules, 9);
}

/// A paste that waits for the audio says which panels it put right: the paste
/// is in the patch, and the retry has nothing to say of it.
#[test]
fn a_staged_paste_says_which_panels_were_put_right() {
    let mut app = app_with_engine(EngineConfig {
        command_capacity: 4,
        ..EngineConfig::default()
    });
    let modules: Vec<String> = (1..10)
        .map(|id| format!("PatchModule(id: {id}, kind: \"core.level.amplifier@1\")"))
        .collect();
    let text = format!(
        r#"Patch(version: 1, subpatches: {{"amp": SubPatch(
            metadata: Metadata(name: "Amp"),
            modules: [{}],
            exposed: [Exposed(name: "gain", module: 1, param: "gain")],
            panel: Some(Panel()),
        )}}, modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("amp"))])"#,
        modules.join(", ")
    );
    app.paste(Point::ORIGIN, kudelma_ui::ClipboardText::Text(text));
    assert!(app.session.retry_commit.is_some(), "the paste waits");
    assert_eq!(
        app.alerts.status(),
        "Pasted Amp. Amp: its panel was put right: \"gain\" was added."
    );
    assert_eq!(app.alerts.top_kept().unwrap().cause, alerts::Cause::EngineBusy);
    let _ = app.send(Message::WindowRescaled);
    assert!(app.session.retry_commit.is_none());
}

/// A paste that waits for the audio says what it cut, and that it has no audio.
#[test]
fn a_staged_paste_says_what_was_left_out() {
    let config = EngineConfig {
        command_capacity: 4,
        ..EngineConfig::default()
    };
    let modules: Vec<String> = (2..10)
        .map(|id| format!("PatchModule(id: {id}, kind: \"core.math.multiply@1\")"))
        .collect();
    let paste = |module: &str| {
        let mut app = app_with_engine(config);
        let text = format!("Patch(version: 1, modules: [{module}, {}])", modules.join(", "));
        app.paste(Point::ORIGIN, kudelma_ui::ClipboardText::Text(text));
        assert!(app.session.retry_commit.is_some(), "the paste waits");
        assert_eq!(app.alerts.top_kept().unwrap().cause, alerts::Cause::EngineBusy);
        app.alerts.status().to_string()
    };
    assert_eq!(
        paste(
            "PatchModule(id: 1, kind: \"test.sequence@1\", \
             data: {\"pattern\": Pattern(lanes: [Steps(on: [0, 17])])})"
        ),
        "Pasted 9 modules. Test Sequence \"Steps\": 1 step was left out"
    );
    assert_eq!(
        paste("PatchModule(id: 1, kind: \"test.data@1\", data: {\"audio\": Buffer(file: \"Song.audio/a.flac\")})"),
        "Pasted 9 modules: Test Data without its audio"
    );
}

/// A permanent commit error stays until a graph reaches the engine.
#[test]
fn a_commit_that_cannot_retry_is_kept_until_the_next_commit() {
    let mut app = app();
    app.commit_failed(&KudelmaError::QueueFull, 0);
    assert!(app.session.retry_commit.is_some());
    assert_eq!(app.alerts.severity(), alerts::Severity::Warning);
    assert_eq!(app.alerts.top_kept().unwrap().cause, alerts::Cause::EngineBusy);
    app.commit_failed(&KudelmaError::TooManyModules(4), 0);
    assert!(app.session.retry_commit.is_none());
    assert_eq!(app.alerts.severity(), alerts::Severity::Alarm);
    app.alerts.say("saved");
    assert!(app.alerts.kept_field().is_some());
    assert!(app.commit());
    assert!(app.alerts.kept_field().is_none());
}

/// The callback makes room for a staged edit, the watcher retries it,
/// and the edit is undoable as a single step.
#[test]
fn the_playing_engine_wakes_a_staged_commit_and_keeps_undo() {
    let config = EngineConfig {
        command_capacity: 4,
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    };
    let mut app = app_with_engine(config);
    let tape = start_stepped_engine(&mut app, create_engine(registry(true), config));

    let mut ids = Vec::new();
    app.edit(|app| {
        let c = &mut app.session.controller;
        for _ in 0..10 {
            ids.push(c.add_module(&math::CONSTANT).unwrap());
        }
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.set(ids[0], param!(math::CONSTANT, "value"), 0.25).unwrap();
        c.connect_ports(ids[0], output!(math::CONSTANT, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        assert!(!app.commit());
    });
    assert!(app.session.retry_commit.is_some());
    let name = app.session.edits.history.undo_step().unwrap().name().to_owned();

    let (sender, messages) = std::sync::mpsc::channel();
    let waker = kudelma_ui::Waker::new(sender, std::sync::Arc::new(|| {}));
    app.watching = true;
    app.sync_watchers(&waker);
    let staged = app.session.controller.staged_modules();
    let scene = app.session.scene.generation();
    let stats = app.session.controller.stats().clone();
    let swaps = stats.schedule_swaps.load(Ordering::Relaxed);
    app.undo();
    assert_eq!(app.session.edits.history.undo_step().unwrap().name(), name);
    app.apply(Message::Tick);
    app.retry_staged_commit();
    assert_eq!(app.session.scene.generation(), scene, "a full queue did not retry");
    assert_eq!(app.session.controller.staged_modules(), staged);
    assert_eq!(app.command_drains(), 0);
    assert_eq!(stats.schedule_swaps.load(Ordering::Relaxed), swaps);
    for message in messages.try_iter() {
        assert!(!matches!(message, Message::RetryCommit(_)));
        app.watched_message_taken(&message);
    }
    let drain = |app: &mut App| {
        for _ in 0..8 {
            if app.session.retry_commit.is_none() {
                return;
            }
            tape.step(64);
            take_watcher_message(app, &messages, |message| matches!(message, Message::RetryCommit(_)));
            app.sync_watchers(&waker);
        }
        assert!(app.session.retry_commit.is_none(), "staged work drained");
    };
    drain(&mut app);
    tape.step(1024);
    assert_eq!(tape.left().last(), Some(&0.25));
    assert_eq!(app.session.edits.history.undo_step().unwrap().name(), name);
    assert!(
        app.alerts
            .kept()
            .iter()
            .all(|problem| problem.cause != alerts::Cause::EngineBusy)
    );

    app.undo();
    app.sync_watchers(&waker);
    drain(&mut app);
    tape.step(1024);
    assert_eq!(tape.left().last(), Some(&0.0));
    assert!(ids.iter().all(|id| app.session.controller.graph().node(*id).is_none()));
    assert_eq!(app.session.edits.history.redo_step().unwrap().name(), name);
}

/// A probe commit retires every removed slot even when the first swap only
/// has room to send some removals. Housekeeping keeps the undo history.
#[test]
fn a_probe_commit_retries_outstanding_removals() {
    let config = EngineConfig {
        command_capacity: 3,
        ..EngineConfig::default()
    };
    let mut app = app_with_engine(config);
    let mut parts = create_engine(registry(true), config);
    let mut ids = Vec::new();
    for _ in 0..6 {
        ids.push(parts.controller.add_module(&math::CONSTANT).unwrap());
        parts.controller.commit().unwrap();
        parts.engine.process(&mut [0.0; 64], &mut [0.0; 64]);
    }
    let tape = start_stepped_engine(&mut app, parts);
    let sine = &osc::SINE;
    app.add_module(sine, Point::ORIGIN);
    tape.step(64);
    let history = app.session.edits.history.undo_step().unwrap().name().to_owned();

    for id in &ids {
        app.session.controller.remove_module(*id).unwrap();
    }
    app.sync_probes();
    assert!(app.session.retry_commit.is_some_and(|retry| !retry.edit));
    assert!(app.session.controller.has_uncommitted_changes());
    assert_eq!(app.session.controller.free_module_slots(), config.max_modules - 5);

    let (sender, messages) = std::sync::mpsc::channel();
    let waker = kudelma_ui::Waker::new(sender, std::sync::Arc::new(|| {}));
    app.watching = true;
    for _ in 0..2 {
        app.sync_watchers(&waker);
        tape.step(64);
        take_watcher_message(&mut app, &messages, |message| {
            matches!(message, Message::RetryCommit(_))
        });
    }
    assert!(app.session.retry_commit.is_none());
    assert!(!app.session.controller.has_uncommitted_changes());
    assert_eq!(app.session.controller.free_module_slots(), config.max_modules - 1);
    assert_eq!(app.session.edits.history.undo_step().unwrap().name(), history);
}

/// A CC that lands on the next callback's grid line wakes the app again
/// when the engine publishes the parameter value, with no further MIDI.
#[test]
fn deferred_midi_feedback_wakes_the_app_when_it_plays() {
    use kudelma_core::{MidiControl, MidiEvent};
    let config = EngineConfig::default();
    let mut app = app_with_engine(config);
    let mut parts = create_engine(registry(true), config);
    let c = &mut parts.controller;
    let id = c.add_module(&math::CONSTANT).unwrap();
    let index = param!(math::CONSTANT, "value").index();
    c.map_midi(
        MidiControl {
            channel: 0,
            controller: 74,
        },
        id,
        index,
    )
    .unwrap();
    c.commit().unwrap();
    assert!(parts.midi.send(MidiEvent::control_change(40, 0, 74, 127)));
    let tape = start_stepped_engine(&mut app, parts);
    let (sender, messages) = std::sync::mpsc::channel();
    let waker = kudelma_ui::Waker::new(sender, std::sync::Arc::new(|| {}));
    app.watching = true;
    app.sync_watchers(&waker);

    let value = |app: &App| app.session.controller.graph().node(id).unwrap().params[index];
    let initial = value(&app);
    tape.step(64);
    take_watcher_message(&mut app, &messages, |message| matches!(message, Message::Midi));
    assert_eq!(value(&app), initial);

    tape.step(64);
    take_watcher_message(&mut app, &messages, |message| matches!(message, Message::Midi));
    assert_eq!(value(&app), 1.0);
}

/// Plays the given engine in 64-frame callbacks with no external device.
pub(crate) fn start_stepped_engine(app: &mut App, parts: kudelma_core::EngineParts) -> kudelma_host_desktop::Tape {
    let tape = kudelma_host_desktop::Tape::new();
    let audio = kudelma_host_desktop::AudioOutput::stepped(48_000, 64, &tape)
        .start(parts.engine)
        .unwrap();
    app.session.controller = parts.controller;
    app.session.engine.stream.prepare(48_000.0);
    app.session.engine.stream.started(audio, "Stepped".into());
    tape
}

/// Drives a watcher message through the app, releasing other watcher outlets.
pub(crate) fn take_watcher_message(
    app: &mut App,
    messages: &std::sync::mpsc::Receiver<Message>,
    want: impl Fn(&Message) -> bool,
) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        let message = messages.recv_timeout(remaining).expect("watcher message");
        if want(&message) {
            app.apply(message);
            break;
        }
        app.watched_message_taken(&message);
    }
}

pub(crate) fn app() -> App {
    App::new(app_args())
}

/// The app with the patch `text` open, no audio.
pub(crate) fn app_with_text(text: &str) -> App {
    let patch = kudelma_patch::Patch::from_ron(text).unwrap();
    let loaded = crate::Loaded::read(
        EngineConfig::default(),
        false,
        crate::Source::Recovered(Box::new(patch)),
        &kudelma_patch::NoLibrary,
    )
    .unwrap();
    App::assemble(
        Err("test".to_string()),
        48_000.0,
        loaded,
        1,
        &app_args(),
        crate::settings::Rig::empty(),
        false,
    )
}

/// A full live-value table warns on entry into overflow and after a
/// return below the limit, without repeating on unrelated compiles.
#[test]
fn live_value_overflow_warning_is_latched_per_patch() {
    let mut app = app();
    let parts = create_engine(registry(true), EngineConfig::default());
    app.session.controller = parts.controller;
    app.session.engine.stream.keep_idle(parts.engine);
    app.session.engine.stream.set_running(None);
    let source = app.session.controller.add_module(&math::CONSTANT).unwrap();
    let mut last = None;
    for _ in 0..257 {
        let target = app.session.controller.add_module(&level::SCALE).unwrap();
        let offset = param!(level::SCALE, "offset").index();
        let assignment = app
            .session
            .controller
            .add_assignment(out(source), target, offset, 0.5)
            .unwrap();
        last = Some((target, offset, assignment));
    }
    let (last_target, last_offset, last_id) = last.unwrap();
    assert!(app.commit());
    assert!(app.alerts.status().contains("table full"), "{}", app.alerts.status());
    assert!(app.commit());
    assert!(!app.alerts.status().contains("table full"), "{}", app.alerts.status());
    app.session.controller.remove_assignment(last_id).unwrap();
    assert!(app.commit());
    assert!(!app.alerts.status().contains("table full"), "{}", app.alerts.status());
    app.session
        .controller
        .add_assignment(out(source), last_target, last_offset, 0.5)
        .unwrap();
    assert!(app.commit());
    assert!(app.alerts.status().contains("table full"), "{}", app.alerts.status());
}

/// Audio watcher events update the warning peak and rolling maximum,
/// including the last callback time used to detect a stalled stream.
#[test]
fn audio_watcher_events_update_the_stats_model() {
    let mut app = app();
    let now = Instant::now();
    let _ = app.send(Message::Audio(audio_watch::Event::Stats {
        dropouts: 1,
        at: now,
        peak: 0.95,
        max: 0.95,
        silenced: false,
        clipped: false,
    }));
    assert_eq!(app.session.engine.stream.load().0, 0.95);
    assert_eq!(app.session.engine.stream.load().1, 0.95);
    assert_eq!(app.alerts.dropout_count(), 1);
    let _ = app.send(Message::Audio(audio_watch::Event::Stalled {
        callbacks: 3,
        advanced: now,
    }));
    assert_eq!(app.session.engine.stream.callbacks().0, 3);
    assert!(app.session.engine.stream.callbacks().1 >= now);
}

/// #16: the inspector help text names every canvas shortcut, the new
/// Cmd/Ctrl+0 zoom reset and the ones that were there before it.
#[test]
fn help_text_lists_every_canvas_shortcut() {
    let help = crate::help::Help::shortcuts().model.notes;
    for shortcut in [
        "A opens the module browser",
        "C opens the cable picker",
        "Cmd/Ctrl+A",
        "Delete or Backspace",
        "Tab and Shift-Tab",
        "arrow keys",
        "Space or Enter",
        "Escape clears control focus",
        "Space toggles Run",
        "Cmd+0 (Ctrl+0)",
        "Cmd+= or Cmd++",
        "Cmd+- (Ctrl+-)",
        "Home or F",
        "press Escape",
        "Cmd/Ctrl+C",
        "V pastes",
        "D duplicates",
        "Cmd/Ctrl+Z",
        "Cmd/Ctrl+Shift+Z",
    ] {
        assert!(help.contains(shortcut), "help text lacks {shortcut:?}");
    }
}

/// Text in the window chrome meets WCAG 1.4.3 (4.5:1) on the theme
/// background: the theme text colour, the quiet text, and the
/// stats bar warning colours. Issue #257.
#[test]
fn window_text_meets_wcag_minimum_contrast() {
    let pairs = [
        ("theme text on background", crate::style::TEXT),
        ("quiet text on background", crate::style::QUIET),
        ("warning and alarm text on background", crate::style::ERROR_TEXT),
    ];
    for (name, text) in pairs {
        let ratio = kudelma_style::measure::contrast_ratio(text, crate::style::PANEL_FILL);
        assert!(
            ratio >= kudelma_style::floors::TEXT_CONTRAST,
            "{name}: {ratio:.2}:1 is below {}:1",
            kudelma_style::floors::TEXT_CONTRAST
        );
    }
}

/// The test constructors never open a real MIDI port (issue 221): the
/// app built by `App::new` has no open inputs, and the host it uses
/// reports none, whatever is plugged into the machine.
#[test]
fn test_app_opens_no_midi_ports() {
    let app = app();
    assert!(app.rig.midi.ports.is_empty());
    assert!(devices::Host::midi_inputs(&devices::fake::NoMidi).unwrap().is_empty());
}

/// A `data` map in patch text with a little more than half of the unknown data
/// a patch may hold.
pub(crate) fn unknown_data() -> String {
    let long = format!("Later(\"{}\")", "x".repeat(kudelma_patch::MAX_RAW_DATA - 16));
    let count = kudelma_patch::MAX_ALL_RAW_DATA / long.len() / 2 + 1;
    let entries: Vec<String> = (0..count).map(|i| format!("\"d{i}\": {long}")).collect();
    format!("data: {{{}}}", entries.join(", "))
}

pub(crate) fn app_args() -> Args {
    Args {
        patch: None,
        generate: None,
        no_audio: true,
        fake_audio: false,
        record: None,
        bench: bench::Options::default(),
        control: control::Options::default(),
        output_safety: None,
        devices: crate::devices::Options::default(),
        view: screenshot::Options::default(),
        module_view: module_view::Options::default(),
        module_sheet: module_sheet::Options::default(),
        dump_ui: false,
        select: Vec::new(),
        sidebar: false,
        show_help: false,
        frames: None,
        hold_note: false,
        recovery_dir: None,
        no_recovery: false,
        test_modules: false,
        dev: false,
    }
}

/// `--record` saves what the engine plays. The file is complete once the
/// app is dropped.
#[test]
fn record_writes_a_wav_file() {
    let dir = TempDir::new("app-record");
    let path = dir.join("out.wav");
    let app = App::new(Args {
        fake_audio: true,
        no_audio: false,
        record: Some(path.clone()),
        ..app_args()
    });
    std::thread::sleep(Duration::from_millis(200));
    drop(app);
    let audio = kudelma_analysis::read_wav(&path).unwrap();
    assert_eq!(audio.channels.len(), 2);
    assert_eq!(audio.sample_rate, 48_000);
    assert!(audio.frames() > 0, "some audio was recorded");
}

/// With `--fake-audio`, a timer thread plays the engine and drains its
/// command queue, so edits keep working with no audio device (#220).
/// The edits come in bursts with short pauses, as fast as a person
/// could turn a knob, many times over.
#[test]
fn fake_audio_keeps_taking_edits() {
    let mut app = App::new(Args {
        fake_audio: true,
        no_audio: false,
        ..app_args()
    });
    assert!(app.session.engine.stream.is_playing(), "the clock plays the engine");
    let filter = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    for burst in 0..10 {
        for i in 0..500 {
            let _ = app.send(Message::Inspector(crate::inspector::Message::Param {
                module: filter.0,
                index: 0,
                position: ((burst * 500 + i) % 100) as f32 / 100.0,
            }));
            assert!(
                !app.alerts.status().contains("queue is full"),
                "{}",
                app.alerts.status()
            );
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Without an audio device the app keeps taking edits (#220). Each
/// update applies the idle engine's queued commands, so 5,000 knob
/// moves, far more than the queue holds, never fill it. The engine
/// renders nothing in the meantime.
#[test]
fn no_audio_keeps_taking_edits() {
    let mut app = app();
    assert!(!app.session.engine.stream.is_playing() && app.session.engine.stream.is_idle());
    let filter = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    let capacity = kudelma_core::EngineConfig::default().command_capacity;
    for i in 0..5_000 {
        let _ = app.send(Message::Inspector(crate::inspector::Message::Param {
            module: filter.0,
            index: 0,
            position: (i % 100) as f32 / 100.0,
        }));
        assert!(
            !app.alerts.status().contains("queue is full"),
            "move {i}: {}",
            app.alerts.status()
        );
    }
    assert!(5_000 > capacity);
    let stats = app.session.controller.stats();
    assert_eq!(stats.buffers.load(std::sync::atomic::Ordering::Relaxed), 0);
    assert_eq!(stats.leaked.load(std::sync::atomic::Ordering::Relaxed), 0);
}

fn open_at(app: &mut App, world: Point) {
    let _ = app.send(Message::Canvas(CanvasEvent::OpenBrowser {
        placement: world.into(),
        at: Point::ORIGIN,
        area: kudelma_ui_core::Rect::new(Point::ORIGIN, kudelma_ui_core::Size::new(1000.0, 800.0)),
    }));
}

fn type_query(app: &mut App, query: &str) {
    let _ = app.send(Message::Browser(browser::Message::Query(query.to_string())));
}

#[test]
fn adding_from_the_browser_is_one_undo_step_at_the_snapped_point() {
    let mut app = app();
    let before = app.session.controller.graph().nodes().count();
    let undo = app.session.edits.history.undo_step().map(|s| s.name().to_string());

    // Opening, typing, and closing are not edits.
    open_at(&mut app, Point::new(250.0, 130.0));
    type_query(&mut app, "svf");
    let _ = app.send(Message::Browser(browser::Message::Key(browser::Nav::Escape)));
    assert!(app.overlays.browser().is_none());
    assert_eq!(
        app.session.edits.history.undo_step().map(|s| s.name().to_string()),
        undo
    );

    open_at(&mut app, Point::new(250.0, 130.0));
    type_query(&mut app, "svf");
    let _ = app.send(Message::Browser(browser::Message::Submit));
    assert!(app.overlays.browser().is_none());
    assert_eq!(app.session.controller.graph().nodes().count(), before + 1);
    let id = *app.session.selection.iter().next().expect("the new module is selected");
    assert_eq!(app.session.selection.len(), 1);
    // The pointer, snapped to the nearest grid corner.
    assert_eq!(
        app.session.positions[&id],
        (13.0 * kudelma_canvas::GRID, 7.0 * kudelma_canvas::GRID)
    );

    app.undo();
    assert_eq!(app.session.controller.graph().nodes().count(), before);
    assert_eq!(
        app.session.edits.history.undo_step().map(|s| s.name().to_string()),
        undo
    );
}

#[test]
fn keys_go_to_the_browser_not_the_shortcuts() {
    let mut app = app();
    let before = app.session.controller.graph().nodes().count();
    open_at(&mut app, Point::ORIGIN);
    type_query(&mut app, "saw");
    let _ = app.send(Message::Browser(browser::Message::Submit));
    assert_eq!(app.session.controller.graph().nodes().count(), before + 1);

    // Cmd+Z or Ctrl+Z while the browser is open does not undo.
    open_at(&mut app, Point::ORIGIN);
    let _ = app.send(Message::Key(kudelma_ui_core::KeyEvent::Pressed {
        key: Key::Character('z'),
        code: kudelma_ui_core::Code::Other,
        modifiers: Modifiers::platform_shortcut(),
        text: None,
        repeat: false,
    }));
    assert_eq!(app.session.controller.graph().nodes().count(), before + 1);
}

/// An envelope and a filter, with the filter's cutoff knob widget.
fn env_and_filter(app: &mut App) -> (ModuleId, ModuleId, usize, usize) {
    let env = app.session.controller.add_module(&env::ENVELOPE).unwrap();
    let filter = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    let d = app.session.controller.graph().node(filter).unwrap().descriptor;
    let cutoff = param!(filter::SVF, "cutoff").index();
    let widget = d.panel.widgets.iter().position(|w| w.binds("cutoff")).unwrap();
    app.session.edits.history.clear();
    (env, filter, cutoff, widget)
}

fn drop_env(app: &mut App, env: ModuleId, filter: ModuleId, widget: usize) {
    let from = kudelma_canvas::PortRef {
        module: env.0,
        output: true,
        index: 0,
    };
    let _ = app.send(Message::Canvas(CanvasEvent::Assign {
        from,
        module: filter.0,
        widget,
        part: kudelma_canvas::ControlPart::Main,
    }));
}

fn assignments(app: &App) -> Vec<kudelma_core::Assignment> {
    app.session.controller.graph().assignments().map(|(_, a)| *a).collect()
}

/// Dropping an output on a knob assigns it with depth 0.25, following
/// the source's polarity. A second drop of the same output adds nothing
/// and says why. Undo and redo take the assignment back and forth.
#[test]
fn a_drop_assigns_once_and_is_one_undo_step() {
    let mut app = app();
    let (env, filter, cutoff, widget) = env_and_filter(&mut app);
    drop_env(&mut app, env, filter, widget);
    let made = assignments(&app);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].source, OutputRef { module: env, port: 0 });
    assert_eq!((made[0].target, made[0].param), (filter, cutoff));
    assert_eq!(made[0].depth, 0.25);
    assert_eq!(made[0].polarity, None);
    assert!(made[0].enabled);
    assert_eq!(
        app.session.edits.history.undo_step().map(undo::Step::name),
        Some("add modulation")
    );

    drop_env(&mut app, env, filter, widget);
    assert_eq!(assignments(&app).len(), 1);
    assert!(
        app.alerts.status().contains("already modulates"),
        "{}",
        app.alerts.status()
    );

    app.undo();
    assert!(assignments(&app).is_empty());
    app.redo();
    assert_eq!(assignments(&app), made);
}

/// `--test-modules` loads the `test.` modules and lists them in the
/// module browser, so the example patch for them opens. Without it the
/// browser lists only the built-ins, though tests can still add them.
#[test]
fn test_modules_are_listed_only_with_the_flag() {
    let patch = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/dev/test-widgets.ron");
    let app = App::new(Args {
        patch: Some(patch),
        test_modules: true,
        ..app_args()
    });
    // The three test modules, the patch's Transport, and the Clock whose
    // ring moves for the live-value tests.
    assert_eq!(
        app.session.controller.graph().nodes().count(),
        5,
        "{}",
        app.alerts.status()
    );
    assert_eq!(app.session.controller.graph().assignments().count(), 14);
    assert!(app.modules.iter().any(|d| d.id == test_modules::PANEL.id));

    let app = self::app();
    assert!(app.modules.iter().any(|d| d.id == osc::SINE.id));
    assert!(!app.modules.iter().any(|d| d.id.starts_with("test.")));
    // The Buffer Reader is a test module with a shipped ID (buffer-reader.md,
    // rule 18).
    assert!(!app.modules.iter().any(|d| d.id == sample::READER.id));
}

/// A drop on a toggle gives depth 1, and on a select list with three
/// options 0.5: one step of the parameter. The assignment follows the
/// source's polarity, unipolar or bipolar (spec, Making an assignment).
#[test]
fn a_drop_on_a_toggle_or_select_moves_one_step() {
    let mut app = app();
    let source = app.session.controller.add_module(&test_modules::PANEL).unwrap();
    let target = app.session.controller.add_module(&test_modules::PANEL).unwrap();
    app.commit();
    let d = app.session.controller.graph().node(target).unwrap().descriptor;
    let cases = [
        (param!(test_modules::PANEL, "on"), 1.0),
        (param!(test_modules::PANEL, "choice"), 0.5),
    ];
    let outputs = [
        (0, kudelma_core::Polarity::Unipolar),
        (1, kudelma_core::Polarity::Bipolar),
    ];
    for (port, _) in outputs {
        for (bind, _) in cases {
            let widget = d.panel.widgets.iter().position(|w| w.binds(bind.name())).unwrap();
            let _ = app.send(Message::Canvas(CanvasEvent::Assign {
                from: kudelma_canvas::PortRef {
                    module: source.0,
                    output: true,
                    index: port,
                },
                module: target.0,
                widget,
                part: kudelma_canvas::ControlPart::Main,
            }));
        }
    }

    let graph = app.session.controller.graph();
    assert_eq!(graph.assignments().count(), 4);
    for (port, polarity) in outputs {
        for (bind, depth) in cases {
            let param = bind.index();
            let made = assignments(&app)
                .into_iter()
                .find(|a| a.source == OutputRef { module: source, port } && a.param == param)
                .unwrap_or_else(|| panic!("no assignment from output {port} to {bind}"));
            assert_eq!(made.target, target);
            assert_eq!(made.depth, depth, "{bind}");
            assert_eq!(made.polarity, None, "{bind} follows the source");
            let reach = modulation::reach(graph, &made).unwrap();
            assert_eq!(reach.polarity, polarity, "{bind} from output {port}");
        }
    }
}

/// Opens the inspector's chooser of `tile` with the parameter `index` of
/// that module chosen, as the button and a click on its option do.
fn open_chooser_on(app: &mut App, tile: u32, index: usize) {
    use crate::inspector::chooser::Message as Chooser;
    let chooser = |message| Message::Modulation(crate::modulation::Message::Chooser(message));
    let _ = app.send(chooser(Chooser::Toggle { tile }));
    let param = app
        .shown_add_modulation()
        .and_then(|add| add.params.iter().position(|p| p.module == tile && p.index == index))
        .expect("the parameter takes an assignment");
    let _ = app.send(chooser(Chooser::Param { tile, param }));
}

/// **Add modulation** makes the same assignment as a drop, from a list
/// of every output in module order, where outputs that already drive
/// the parameter cannot be picked.
#[test]
fn add_modulation_matches_a_drop() {
    let mut app = app();
    let (env, filter, cutoff, widget) = env_and_filter(&mut app);
    let source = OutputRef { module: env, port: 0 };
    let graph = app.session.controller.graph();
    let sources = modulation::sources(graph);
    // The new patch's Transport comes first; the envelope is next.
    let transport = app.session.controller.transport_module();
    assert_eq!(sources.iter().find(|s| Some(s.module) != transport), Some(&source));
    let mut sorted = sources.clone();
    sorted.sort();
    assert_eq!(sources, sorted, "module order, then port order");

    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(filter.0)));
    open_chooser_on(&mut app, filter.0, cutoff);
    assert!(app.session.gestures.chooser().is_some());
    let _ = app.send(Message::Modulation(crate::modulation::Message::Assign {
        source,
        module: filter.0,
        index: cutoff,
    }));
    assert_eq!(app.session.gestures.chooser(), None);
    let picked = assignments(&app);
    assert!(modulation::exists(
        app.session.controller.graph(),
        source,
        filter,
        cutoff
    ));

    let mut dropped = self::app();
    let (env, filter, _, widget2) = env_and_filter(&mut dropped);
    assert_eq!(widget, widget2);
    drop_env(&mut dropped, env, filter, widget);
    assert_eq!(assignments(&dropped), picked);
}

/// The inspector row edits depth, polarity, and on/off, and removes. A
/// depth slider drag is one undo step. None of these but removal
/// rebuilds the scene, so the GPU keeps its tiles, ports, and cables.
#[test]
fn inspector_rows_edit_and_remove_assignments() {
    let mut app = app();
    let (env, filter, cutoff, widget) = env_and_filter(&mut app);
    drop_env(&mut app, env, filter, widget);
    let id = app.session.controller.graph().assignments().next().unwrap().0;
    let generation = app.session.scene.generation();
    let steps = app.session.edits.history.len();

    for depth in [0.3, 0.4, 0.5] {
        let _ = app.send(Message::Modulation(crate::modulation::Message::Depth { id, depth }));
    }
    let _ = app.send(Message::SliderReleased);
    assert_eq!(assignments(&app)[0].depth, 0.5);
    assert_eq!(app.session.edits.history.len(), steps + 1, "one drag, one step");

    let _ = app.send(Message::Modulation(crate::modulation::Message::Polarity {
        id,
        choice: modulation::PolarityChoice::Bipolar,
    }));
    let _ = app.send(Message::Modulation(crate::modulation::Message::Enabled {
        id,
        enabled: false,
    }));
    let a = assignments(&app)[0];
    assert_eq!(a.polarity, Some(kudelma_core::Polarity::Bipolar));
    assert!(!a.enabled);
    assert_eq!(app.session.scene.generation(), generation, "no scene rebuild for edits");

    app.undo();
    app.undo();
    app.undo();
    assert_eq!(assignments(&app)[0].depth, 0.25);

    let _ = app.send(Message::Modulation(crate::modulation::Message::Unassign(id)));
    assert!(assignments(&app).is_empty());
    assert!(modulation::on_param(app.session.controller.graph(), filter, cutoff).is_empty());
}

/// The source's output shows how many assignments it drives, counting
/// those that are off, and follows adds, removals, and deletes.
#[test]
fn badges_count_every_assignment_on_an_output() {
    let mut app = app();
    let (env, filter, _, widget) = env_and_filter(&mut app);
    let badge = |app: &App| app.session.scene.module(env.0).unwrap().outputs[0].badge;
    assert_eq!(badge(&app), 0);
    drop_env(&mut app, env, filter, widget);
    let resonance = param!(filter::SVF, "resonance").index();
    let _ = app.send(Message::Modulation(crate::modulation::Message::Assign {
        source: OutputRef { module: env, port: 0 },
        module: filter.0,
        index: resonance,
    }));
    assert_eq!(badge(&app), 2);
    let id = app.session.controller.graph().assignments().next().unwrap().0;
    let _ = app.send(Message::Modulation(crate::modulation::Message::Enabled {
        id,
        enabled: false,
    }));
    assert_eq!(badge(&app), 2, "off still counts");
    let _ = app.send(Message::Modulation(crate::modulation::Message::Unassign(id)));
    assert_eq!(badge(&app), 1);
    let _ = app.send(Message::Canvas(CanvasEvent::Delete(vec![filter.0])));
    assert_eq!(badge(&app), 0);
}

/// **Drives** lists what each output drives, in the order added, and a
/// line selects its target.
#[test]
fn drives_lists_targets_and_selects_them() {
    let mut app = app();
    let (env, filter, cutoff, widget) = env_and_filter(&mut app);
    drop_env(&mut app, env, filter, widget);
    let drives = modulation::drives(app.session.controller.graph(), env);
    let targets: Vec<_> = drives[&0].iter().map(|(_, a)| (a.target, a.param)).collect();
    assert_eq!(targets, vec![(filter, cutoff)]);
    assert!(modulation::drives(app.session.controller.graph(), filter).is_empty());
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(filter.0)));
    assert_eq!(app.session.selection, BTreeSet::from([filter.0]));
}

/// Saved and loaded, the inspector lists the same assignments in the
/// same order.
#[test]
fn assignments_keep_their_order_through_a_save() {
    let mut app = app();
    let (env, filter, cutoff, widget) = env_and_filter(&mut app);
    let other = app.session.controller.add_module(&osc::SINE).unwrap();
    app.commit();
    let _ = app.send(Message::Modulation(crate::modulation::Message::Assign {
        source: OutputRef { module: other, port: 0 },
        module: filter.0,
        index: cutoff,
    }));
    drop_env(&mut app, env, filter, widget);
    let rows = |c: &Controller| -> Vec<(OutputRef, f32)> {
        modulation::on_param(c.graph(), filter, cutoff)
            .into_iter()
            .map(|(_, a)| (a.source, a.depth))
            .collect()
    };
    let before = rows(&app.session.controller);
    assert_eq!(before[0].0.module, other, "the sine was added first");

    let text = Patch::from_graph("Order", app.session.controller.graph())
        .to_ron()
        .unwrap();
    let mut reloaded = create_engine(kudelma_modules::registry(), EngineConfig::default());
    Patch::from_ron(&text)
        .unwrap()
        .load_into(&mut reloaded.controller)
        .unwrap();
    assert_eq!(rows(&reloaded.controller), before);
}

/// An envelope and a sine both on the filter cutoff.
fn two_sources(app: &mut App) -> (ModuleId, ModuleId, ModuleId, usize, usize) {
    let (env, filter, cutoff, widget) = env_and_filter(app);
    let sine = app.session.controller.add_module(&osc::SINE).unwrap();
    app.commit();
    drop_env(app, env, filter, widget);
    let _ = app.send(Message::Modulation(crate::modulation::Message::Assign {
        source: OutputRef { module: sine, port: 0 },
        module: filter.0,
        index: cutoff,
    }));
    (env, sine, filter, cutoff, widget)
}

fn out(module: ModuleId) -> OutputRef {
    OutputRef { module, port: 0 }
}

/// The arc drag picks the pinned source, then the selected module's
/// output, then the only enabled assignment, and otherwise nothing.
#[test]
fn the_arc_drag_picks_its_assignment_in_order() {
    let mut app = app();
    let (env, sine, filter, cutoff, _) = two_sources(&mut app);
    let graph = app.session.controller.graph();
    let id_of = |source: OutputRef| {
        graph
            .assignments()
            .find(|(_, a)| a.source == source)
            .map(|(id, _)| id)
            .unwrap()
    };
    let pick = |pinned, selected| modulation::drag_target(graph, filter, cutoff, pinned, selected);
    assert_eq!(pick(Some(out(sine)), Some(env)), Ok(id_of(out(sine))));
    assert_eq!(pick(None, Some(env)), Ok(id_of(out(env))));
    // A pinned output that does not drive this knob falls through.
    assert_eq!(pick(Some(out(filter)), Some(sine)), Ok(id_of(out(sine))));
    assert!(pick(None, Some(filter)).is_err(), "two enabled: none fits");
    assert!(pick(None, None).unwrap_err().contains("pin one"));

    // With one of them off, the other is the only enabled one.
    let (sine_id, env_id) = (id_of(out(sine)), id_of(out(env)));
    app.session.controller.set_assignment_enabled(sine_id, false).unwrap();
    let graph = app.session.controller.graph();
    assert_eq!(modulation::drag_target(graph, filter, cutoff, None, None), Ok(env_id));
}

/// Two assignments from the same output (only possible in a hand-written
/// patch) make the drag change nothing, even when that output is pinned.
#[test]
fn a_duplicate_source_is_not_a_drag_target() {
    let mut app = app();
    let (env, filter, cutoff, _) = env_and_filter(&mut app);
    for depth in [0.1, 0.2] {
        app.session
            .controller
            .add_assignment(out(env), filter, cutoff, depth)
            .unwrap();
    }
    let graph = app.session.controller.graph();
    for (pinned, selected) in [(Some(out(env)), None), (None, Some(env))] {
        let why = modulation::drag_target(graph, filter, cutoff, pinned, selected).unwrap_err();
        assert!(why.contains("inspector"), "{why}");
    }
}

/// One arc drag changes one assignment's depth as one undo step. While
/// it lasts, the knob's arc shows only that assignment.
#[test]
fn an_arc_drag_is_one_step_and_shows_only_its_assignment() {
    let mut app = app();
    let (_, sine, filter, _, widget) = two_sources(&mut app);
    let steps = app.session.edits.history.len();
    let pinned = Some(kudelma_canvas::PortRef {
        module: sine.0,
        output: true,
        index: 0,
    });
    let drag = |delta| {
        Message::Canvas(CanvasEvent::DragDepth {
            module: filter.0,
            widget,
            pinned,
            delta,
            part: kudelma_canvas::ControlPart::Main,
        })
    };
    let mark = |app: &App| app.session.values.get(filter.0, widget).unwrap().modulation;
    let both = mark(&app);
    let _ = app.send(Message::Canvas(CanvasEvent::GestureStart));
    let _ = app.send(drag(0.1));
    let _ = app.send(drag(0.1));
    let during = mark(&app);
    assert_ne!(during, both, "the arc shows the dragged assignment alone");
    let _ = app.send(Message::Canvas(CanvasEvent::GestureEnd));
    assert!(!app.session.gestures.depth_dragging());
    let depth = |app: &App| {
        app.session
            .controller
            .graph()
            .assignments()
            .find(|(_, a)| a.source == out(sine))
            .unwrap()
            .1
            .depth
    };
    assert!((depth(&app) - 0.45).abs() < 1e-6, "{}", depth(&app));
    assert!(app.alerts.status().contains("+45%"), "{}", app.alerts.status());
    assert_eq!(app.session.edits.history.len(), steps + 1);
    app.undo();
    assert_eq!(depth(&app), 0.25);
}

/// A selected source picks the assignment even though the drag starts
/// on another module's knob: the press does not change the selection.
#[test]
fn a_selected_source_picks_the_arc_drag() {
    let mut app = app();
    let (env, sine, filter, _, widget) = two_sources(&mut app);
    app.session.selection = BTreeSet::from([sine.0]);
    let _ = app.send(Message::Canvas(CanvasEvent::GestureStart));
    let _ = app.send(Message::Canvas(CanvasEvent::DragDepth {
        module: filter.0,
        widget,
        pinned: None,
        delta: 0.1,
        part: kudelma_canvas::ControlPart::Main,
    }));
    let _ = app.send(Message::Canvas(CanvasEvent::GestureEnd));
    let depth = |source| {
        app.session
            .controller
            .graph()
            .assignments()
            .find(|(_, a)| a.source == out(source))
            .unwrap()
            .1
            .depth
    };
    assert!((depth(sine) - 0.35).abs() < 1e-6);
    assert_eq!(depth(env), 0.25);
}

/// With several sources and none in focus, a drag changes nothing and
/// the status bar says why.
#[test]
fn an_arc_drag_with_no_choice_changes_nothing() {
    let mut app = app();
    let (_, _, filter, _, widget) = two_sources(&mut app);
    app.session.selection.clear();
    let before = assignments(&app);
    let steps = app.session.edits.history.len();
    let _ = app.send(Message::Canvas(CanvasEvent::GestureStart));
    let _ = app.send(Message::Canvas(CanvasEvent::DragDepth {
        module: filter.0,
        widget,
        pinned: None,
        delta: 0.2,
        part: kudelma_canvas::ControlPart::Main,
    }));
    let _ = app.send(Message::Canvas(CanvasEvent::GestureEnd));
    assert_eq!(assignments(&app), before);
    assert_eq!(app.session.edits.history.len(), steps);
    assert!(
        app.alerts.status().contains("Several sources"),
        "{}",
        app.alerts.status()
    );
}

/// The scene has one line per assignment, ending on its control.
#[test]
fn the_scene_has_a_line_per_assignment() {
    let mut app = app();
    let (env, sine, filter, _, widget) = two_sources(&mut app);
    let lines: Vec<_> = app
        .session
        .scene
        .modulations()
        .iter()
        .map(|m| (m.from, m.to, m.widget))
        .collect();
    assert_eq!(
        lines,
        vec![
            ((env.0, 0), filter.0, Some(widget)),
            ((sine.0, 0), filter.0, Some(widget))
        ]
    );
}

/// Ctrl+`c` or Cmd+`c`.
pub(crate) fn command_key(c: char) -> Message {
    Message::Key(kudelma_ui_core::KeyEvent::Pressed {
        key: Key::Character(c),
        code: kudelma_ui_core::Code::Other,
        modifiers: Modifiers::platform_shortcut(),
        text: None,
        repeat: false,
    })
}

/// A sine into an Amplifier, both selected, at known places.
fn two_selected(app: &mut App) -> (ModuleId, ModuleId) {
    let sine = app.session.controller.add_module(&osc::SINE).unwrap();
    let vca = app.session.controller.add_module(&level::AMP).unwrap();
    app.session
        .controller
        .connect_ports(sine, output!(osc::SINE, "out"), vca, input!(level::AMP, "in"))
        .unwrap();
    app.session
        .controller
        .set(vca, param!(level::AMP, "gain"), 0.4)
        .unwrap();
    app.session.positions.insert(sine.0, (0.0, 0.0));
    app.session.positions.insert(vca.0, (240.0, 0.0));
    app.commit();
    app.session.edits.history.clear();
    app.session.selection = BTreeSet::from([sine.0, vca.0]);
    (sine, vca)
}

fn step_name(app: &App) -> Option<String> {
    app.session.edits.history.undo_step().map(|s| s.name().to_string())
}

/// Tile dimensions are restored by undo and redo.
#[test]
fn tile_dimensions_undo_and_redo() {
    let mut app = app();
    let id = app.session.controller.add_module(&display::SCOPE).unwrap();
    app.commit();
    app.session.edits.history.clear();
    app.edit(|app| {
        app.session.sizes.insert(id.0, (24, 16));
        app.refresh();
    });
    assert_eq!(app.session.sizes.get(&id.0), Some(&(24, 16)));
    app.undo();
    assert!(!app.session.sizes.contains_key(&id.0));
    app.redo();
    assert_eq!(app.session.sizes.get(&id.0), Some(&(24, 16)));
}

/// Resize commands respect the panel minimum, maximum, and growable widgets.
#[test]
fn resize_respects_limits_and_ignores_fixed_panels() {
    let mut app = app();
    let scope = app.session.controller.add_module(&display::SCOPE).unwrap();
    let fixed = app.session.controller.add_module(&math::CONSTANT).unwrap();
    app.commit();
    let min = app.session.scene.module(scope.0).unwrap().minimum_size();
    app.canvas_event(CanvasEvent::Resize {
        module: scope.0,
        size: (255, 255),
    });
    let tile = app.session.scene.module(scope.0).unwrap();
    assert_eq!(
        (tile.width(), tile.height()),
        (64.0 * kudelma_canvas::GRID, 64.0 * kudelma_canvas::GRID)
    );
    app.canvas_event(CanvasEvent::Resize {
        module: scope.0,
        size: (0, 0),
    });
    assert_eq!(app.session.scene.module(scope.0).unwrap().bounds().size(), min);
    let generation = app.session.scene.generation();
    app.canvas_event(CanvasEvent::Resize {
        module: fixed.0,
        size: (64, 64),
    });
    assert_eq!(app.session.scene.generation(), generation);
    assert!(!app.session.sizes.contains_key(&fixed.0));
}

/// Copy and paste carry a saved tile size to the new module ID.
#[test]
fn copy_and_paste_keep_tile_size() {
    let mut app = app();
    let id = app.session.controller.add_module(&display::SCOPE).unwrap();
    app.session.positions.insert(id.0, (0.0, 0.0));
    app.session.sizes.insert(id.0, (24, 16));
    app.session.selection = BTreeSet::from([id.0]);
    app.commit();
    let text = app.copy().unwrap();
    app.paste(Point::new(100.0, 100.0), kudelma_ui::ClipboardText::Text(text));
    let pasted = *app.session.selection.iter().next().unwrap();
    assert_ne!(pasted, id.0);
    assert_eq!(app.session.sizes.get(&pasted), Some(&(24, 16)));
}

#[test]
fn copy_with_nothing_selected_writes_nothing() {
    let mut app = app();
    app.session.selection.clear();
    assert!(app.copy().is_none());
    assert_eq!(app.alerts.status(), "Nothing selected to copy");
    assert!(app.session.edits.history.undo_step().is_none(), "copy is not an edit");
}

#[test]
fn a_paste_lands_at_the_snapped_point_is_selected_and_is_one_undo_step() {
    let mut app = app();
    let (sine, vca) = two_selected(&mut app);
    let text = app.copy().unwrap();
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    assert_eq!(app.alerts.status(), "Copied 2 modules");
    assert!(app.session.edits.history.undo_step().is_none(), "copy is not an edit");

    let before = app.session.controller.graph().nodes().count();
    app.paste(Point::new(605.0, 299.0), kudelma_ui::ClipboardText::Text(text));
    assert_eq!(app.session.controller.graph().nodes().count(), before + 2);
    assert_eq!(app.alerts.status(), "Pasted 2 modules");
    assert_eq!(step_name(&app).as_deref(), Some("paste 2 modules"));
    let new: Vec<u32> = app.session.selection.iter().copied().collect();
    assert_eq!(new.len(), 2, "only the pasted modules are selected");
    assert!(!new.contains(&sine.0) && !new.contains(&vca.0));
    assert_eq!(app.session.positions[&new[0]], (600.0, 300.0));
    assert_eq!(app.session.positions[&new[1]], (840.0, 300.0));

    app.undo();
    assert_eq!(app.session.controller.graph().nodes().count(), before);
    app.redo();
    let back: Vec<u32> = app
        .session
        .controller
        .graph()
        .nodes()
        .map(|(id, _)| id.0)
        .filter(|id| new.contains(id))
        .collect();
    assert_eq!(back, new, "redo brings the paste back with the same ids");
    assert_eq!(app.session.controller.graph().cables().count(), 2);
}

#[test]
fn duplicate_from_the_keyboard_is_one_step_offset_by_two_grid_units() {
    let mut app = app();
    let (sine, _) = two_selected(&mut app);
    let before = app.session.controller.graph().nodes().count();
    let _ = app.send(command_key('d'));
    assert_eq!(app.session.controller.graph().nodes().count(), before + 2);
    assert_eq!(step_name(&app).as_deref(), Some("duplicate 2 modules"));
    let first = *app.session.selection.iter().next().unwrap();
    assert_ne!(first, sine.0);
    assert_eq!(
        app.session.positions[&first],
        (2.0 * kudelma_canvas::GRID, 2.0 * kudelma_canvas::GRID)
    );
    app.undo();
    assert_eq!(app.session.controller.graph().nodes().count(), before);
}

#[test]
fn cut_copies_and_deletes_as_one_step() {
    let mut app = app();
    let (sine, vca) = two_selected(&mut app);
    let before = app.session.controller.graph().nodes().count();
    let text = app.cut().unwrap();
    assert!(text.contains(osc::SINE.id));
    assert_eq!(
        app.session.controller.graph().nodes().count(),
        before,
        "nothing goes before the answer"
    );
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    assert_eq!(app.session.controller.graph().nodes().count(), before - 2);
    assert_eq!(step_name(&app).as_deref(), Some("cut 2 modules"));
    assert_eq!(app.session.edits.history.len(), 1);
    app.undo();
    assert!(app.session.controller.graph().node(sine).is_some() && app.session.controller.graph().node(vca).is_some());
    assert_eq!(app.session.controller.graph().cables().count(), 1);
}

#[test]
fn an_empty_or_unusable_paste_adds_nothing_and_no_step() {
    let mut app = app();
    let before = app.session.controller.graph().nodes().count();
    app.paste(Point::ORIGIN, kudelma_ui::ClipboardText::Empty);
    assert_eq!(app.alerts.status(), clipboard::NOTHING_TO_PASTE);
    app.paste(
        Point::ORIGIN,
        kudelma_ui::ClipboardText::Text("not a patch".to_string()),
    );
    assert_eq!(app.alerts.status(), clipboard::NOTHING_TO_PASTE);
    app.paste(
        Point::ORIGIN,
        kudelma_ui::ClipboardText::Text("Patch(version: 1, modules: [(id: 1, kind: \"core.none.such\")])".to_string()),
    );
    // Kept as text (ADR-0080): a module that does not exist, on purpose.
    // ast-grep-ignore: module-id-literal
    assert!(app.alerts.status().contains("invalid") && app.alerts.status().contains("core.none.such"));
    assert_eq!(app.session.controller.graph().nodes().count(), before);
    assert!(app.session.edits.history.undo_step().is_none());
}

/// A clipboard read that could not complete says so in the status line,
/// which a screen reader announces, and is never shown as an empty
/// clipboard (ui-layer.md, section 8, rule 2). Nothing is added and no step
/// is kept.
#[test]
fn a_refused_clipboard_read_says_so() {
    let mut app = app();
    let before = app.session.controller.graph().nodes().count();
    app.paste(Point::ORIGIN, kudelma_ui::ClipboardText::Refused);
    assert_eq!(app.alerts.status(), clipboard::COULD_NOT_READ);
    assert_ne!(clipboard::COULD_NOT_READ, clipboard::NOTHING_TO_PASTE);
    assert_eq!(app.session.controller.graph().nodes().count(), before);
    assert!(app.session.edits.history.undo_step().is_none());
}

/// A refusal is said even while a drag is open, since it changes nothing,
/// and even under a question, since a read begun before the question opened
/// can end during it. A read with text still waits out both.
#[test]
fn a_refusal_is_said_during_a_drag_and_under_a_question() {
    let mut app = app();
    app.session.edits.start_gesture();
    app.paste(Point::ORIGIN, kudelma_ui::ClipboardText::Refused);
    assert_eq!(app.alerts.status(), clipboard::COULD_NOT_READ);

    let mut app = self::app();
    app.overlays.question = Some(crate::question::Question::error("Waiting".to_string()));
    let generation = app.generation;
    let refused = Message::Pasted {
        world: Point::ORIGIN,
        text: kudelma_ui::ClipboardText::Refused,
        generation,
    };
    let text = Message::Pasted {
        world: Point::ORIGIN,
        text: kudelma_ui::ClipboardText::Text("osc".into()),
        generation,
    };
    assert!(refused.allowed_during_question(), "a refusal is heard under a question");
    assert!(!text.allowed_during_question(), "text waits out the question");
    let _ = app.send(refused);
    assert_eq!(app.alerts.status(), clipboard::COULD_NOT_READ);
}

#[test]
fn clipboard_keys_go_to_the_browser_while_it_is_open() {
    let mut app = app();
    two_selected(&mut app);
    let before = app.session.controller.graph().nodes().count();
    open_at(&mut app, Point::ORIGIN);
    let _ = app.send(command_key('d'));
    let _ = app.send(command_key('x'));
    assert_eq!(app.session.controller.graph().nodes().count(), before);
}

/// A command's step name never labels a later edit, even when the
/// command made no step.
#[test]
fn a_step_name_does_not_outlive_its_edit() {
    let mut app = app();
    let (_, vca) = two_selected(&mut app);
    app.session.edits.set_history_off(true);
    app.session.step_name = Some("cut 2 modules".to_string());
    app.edit(|_| {});
    assert!(app.session.step_name.is_none());
    app.session.edits.set_history_off(false);
    app.edit(|app| {
        app.session
            .controller
            .set(vca, param!(level::AMP, "gain"), 0.9)
            .unwrap();
        app.commit();
    });
    assert_eq!(step_name(&app).as_deref(), Some("change Amplifier Gain"));
}

/// A clipboard read that finishes after another patch opened is dropped.
#[test]
fn a_paste_for_a_closed_patch_is_dropped() {
    let mut app = app();
    two_selected(&mut app);
    let text = app.copy().unwrap();
    let before = app.session.controller.graph().nodes().count();
    let _ = app.send(Message::Pasted {
        world: Point::ORIGIN,
        text: kudelma_ui::ClipboardText::Text(text.clone()),
        generation: app.generation + 1,
    });
    assert_eq!(app.session.controller.graph().nodes().count(), before);
    let _ = app.send(Message::Pasted {
        world: Point::ORIGIN,
        text: kudelma_ui::ClipboardText::Text(text),
        generation: app.generation,
    });
    assert_eq!(app.session.controller.graph().nodes().count(), before + 2);
}

/// Panic is not an edit: the value, the cables, and the unsaved mark
/// stay, and there is no new undo step (panic.md, Acceptance criteria).
#[test]
fn panic_is_not_an_edit() {
    let mut app = app();
    let (_, vca) = two_selected(&mut app);
    app.edit(|app| {
        app.session
            .controller
            .set(vca, param!(level::AMP, "gain"), 0.9)
            .unwrap();
        app.commit();
    });
    assert!(app.unsaved());
    let steps = app.session.edits.history.len();
    let cables = app.session.controller.graph().cables().count();
    app.session.engine.holding = true;
    let _ = app.send(Message::Panic);
    // The MIDI poll runs while the app has an engine, and finds nothing.
    let _ = app.send(Message::MidiPoll);
    assert!(app.alerts.status().starts_with("Panic"), "{}", app.alerts.status());
    assert!(!app.session.engine.holding, "Hold note lets go");
    let gain = param!(level::AMP, "gain").index();
    assert_eq!(app.session.controller.graph().node(vca).unwrap().params[gain], 0.9);
    assert_eq!(app.session.controller.graph().cables().count(), cables);
    assert!(app.unsaved(), "the unsaved mark stays");
    assert_eq!(app.session.edits.history.len(), steps, "no undo step");
}

/// The panic key works with a text field focused, the toolbar button
/// runs it, and so do the control channel's `panic` and `press`.
#[test]
fn the_panic_key_button_and_command_run_panic() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.app_mut().send(Message::OpenBrowser);
    ui.redraw();
    ui.typewrite("sin");
    let messages = ui.tap(Key::Character('.'), Modifiers::platform_shortcut());
    assert!(messages.iter().any(|m| matches!(m, Message::Panic)), "{messages:?}");
    assert!(
        ui.app().alerts.status().starts_with("Panic"),
        "{}",
        ui.app().alerts.status()
    );

    ui.app_mut().alerts.say(String::new());
    let _ = ui.app_mut().send(Message::Browser(browser::Message::Close));
    ui.redraw();
    let button = ui.text("Panic").expect("a Panic button on the toolbar");
    ui.move_to(button.center());
    let mut messages = ui.press();
    messages.extend(ui.release());
    assert!(messages.iter().any(|m| matches!(m, Message::Panic)), "{messages:?}");
}

/// A momentary press sets the transient hold: the tile shows it, but
/// the patch is unchanged, the saved file has no `hold`, the inspector
/// has no row for it, and a copy pastes a released button
/// (transient-params.md, Acceptance criteria).
#[test]
fn a_momentary_hold_is_not_part_of_the_patch() {
    let mut app = app();
    let id = app.session.controller.add_module(&ui::BUTTON).unwrap();
    app.session.controller.set(id, param!(ui::BUTTON, "mode"), 1.0).unwrap();
    app.session.positions.insert(id.0, (0.0, 0.0));
    app.commit();
    app.session.edits.history.clear();
    app.session.edits.history.mark_saved();
    let hold = param!(ui::BUTTON, "hold").index();
    let held = |app: &App| app.session.controller.graph().node(id).unwrap().params[hold];

    let _ = app.send(Message::Canvas(CanvasEvent::ButtonPressed {
        module: id.0,
        widget: 0,
    }));
    assert_eq!(held(&app), 1.0);
    assert_eq!(tile_widget(&app, id, 0).position, 1.0, "a held button looks held");
    assert!(!app.unsaved(), "a hold does not mark the patch changed");
    assert_eq!(app.session.edits.history.len(), 0, "a hold is no undo step");
    let text = app.current_patch().to_ron().unwrap();
    assert!(!text.contains("hold"), "{text}");
    app.arm((id.0, hold));
    assert!(
        app.session.learn.armed().is_none(),
        "a hold cannot be a MIDI learn target"
    );

    app.session.selection = BTreeSet::from([id.0]);
    let snapshot = app.ui_snapshot();
    let rows = serde_json::to_string(&snapshot.inspector).unwrap();
    assert!(!rows.contains("\"Hold\""), "{rows}");
    let copied = app.copy().unwrap();
    let before: BTreeSet<u32> = app.session.controller.graph().nodes().map(|(m, _)| m.0).collect();
    let _ = app.send(Message::Pasted {
        world: Point::new(400.0, 0.0),
        text: kudelma_ui::ClipboardText::Text(copied),
        generation: app.generation,
    });
    let (pasted, node) = app
        .session
        .controller
        .graph()
        .nodes()
        .find(|(m, _)| !before.contains(&m.0))
        .expect("a pasted button");
    assert_ne!(pasted, id);
    assert_eq!(node.params[hold], 0.0, "a pasted button is released");
    assert_eq!(held(&app), 1.0, "the original is still held");

    let _ = app.send(Message::Canvas(CanvasEvent::ButtonReleased {
        module: id.0,
        widget: 0,
    }));
    assert_eq!(held(&app), 0.0);
    assert_eq!(tile_widget(&app, id, 0).position, 0.0);
}
/// The widget on module `id`'s tile at `widget`, as the snapshot shows it.
pub(crate) fn tile_widget(app: &App, id: ModuleId, widget: usize) -> snapshot::Widget {
    let snapshot = app.ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == id.0).expect("a tile");
    tile.widgets[widget].clone()
}

/// A modulated knob shows no live value until the engine runs, then
/// follows it through the app's own `LiveFrame` path.
#[test]
fn a_running_engine_moves_the_live_dot() {
    let mut app = app();
    let source = app.session.controller.add_module(&math::CONSTANT).unwrap();
    app.session
        .controller
        .set(source, param!(math::CONSTANT, "value"), 0.5)
        .unwrap();
    let (_, filter, cutoff, widget) = env_and_filter(&mut app);
    let _ = app.send(Message::Modulation(crate::modulation::Message::Assign {
        source: out(source),
        module: filter.0,
        index: cutoff,
    }));
    let _ = app.send(Message::LiveFrame);
    assert_eq!(tile_widget(&app, filter, widget).live, None, "the engine has not run");

    app.process(64);
    let _ = app.send(Message::LiveFrame);
    let knob = tile_widget(&app, filter, widget);
    let live = knob.live.expect("a live value");
    assert!(live > knob.position, "a positive source raises the cutoff: {knob:?}");
    let snapshot::Mark::Range { low, high } = knob.modulation else {
        panic!("an arc: {knob:?}");
    };
    assert!((low..=high).contains(&live), "the dot is on the arc: {knob:?}");
}

/// A contour face on screen follows the engine through its voice values:
/// at rest it has no dot; with its gate held it has one dot from the voice
/// values, not voice 1's own read; off screen its voices are not watched
/// (module-faces.md, One voice; telemetry.md, Voice values).
#[test]
fn a_running_engine_puts_a_dot_on_the_envelope() {
    let mut app = app();
    let gate = app.session.controller.add_module(&math::CONSTANT).unwrap();
    app.session
        .controller
        .set(gate, param!(math::CONSTANT, "value"), 1.0)
        .unwrap();
    let env = app.session.controller.add_module(&env::ENVELOPE).unwrap();
    app.commit();
    let d = app.session.controller.graph().node(env).unwrap().descriptor;
    let face = d.panel.widgets.iter().position(|w| w.face_spec().is_some()).unwrap();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![env.0])));
    assert_eq!(
        app.session.controller.watched_voices().collect::<Vec<_>>(),
        vec![env],
        "the face on screen is watched"
    );
    let live = |app: &App| {
        app.session
            .values
            .contour_live(env.0, face)
            .copied()
            .unwrap_or_default()
    };

    app.process(480);
    let watch = app.watched_lights().expect("the face's reads are on screen");
    // Each voice and the count is a light of its own, compared by steps in
    // the place's range and held 250 ms under reduced motion, as a playing
    // step is: a place past 1 still moves the dot.
    let voices: Vec<_> = watch
        .lights
        .iter()
        .filter(|entry| entry.light.0 == env.0 && entry.light.1 == face)
        .collect();
    assert_eq!(
        voices.len(),
        1 + kudelma_core::MAX_VOICE_VALUES + 1,
        "the place, 16 voices, the count"
    );
    assert!(voices.iter().all(|entry| entry.playing && entry.range.is_some()));
    let _ = app.send(Message::Lights(watch.read()));
    assert!(!live(&app).any(), "no gate, no dot");

    app.session
        .controller
        .connect_ports(gate, output!(math::CONSTANT, "out"), env, input!(env::ENVELOPE, "gate"))
        .unwrap();
    app.commit();
    app.process(4_800);
    let watch = app.watched_lights().expect("the face's reads are on screen");
    let _ = app.send(Message::Lights(watch.read()));
    let shown = live(&app);
    assert!(shown.every_voice, "the dots come from the voice values");
    assert_eq!(shown.dots.iter().flatten().count(), 1, "one voice plays");
    assert_eq!(shown.more, 0);

    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(Vec::new())));
    assert_eq!(app.session.controller.watched_voices().count(), 0, "off screen");
}

/// The watcher wakes the UI when a meter on a display value moves. Dynamics
/// reads below 0 dB when it turns a signal down, so this fails if the watcher
/// compares those values as brightness (panel-widgets.md, Meter on a display
/// value).
#[test]
fn the_watcher_sends_a_moving_reduction_meter() {
    let mut app = app();
    let source = app.session.controller.add_module(&math::CONSTANT).unwrap();
    app.session
        .controller
        .set(source, param!(math::CONSTANT, "value"), 1.0)
        .unwrap();
    let dynamics = app.session.controller.add_module(&dynamics::DYNAMICS).unwrap();
    app.commit();
    let d = app.session.controller.graph().node(dynamics).unwrap().descriptor;
    let meter = d.panel.widgets.iter().position(|w| w.binds("reduction")).unwrap();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![dynamics.0])));
    let watch = app.watched_lights().expect("the meter is on screen");
    let entry = watch
        .lights
        .iter()
        .position(|entry| entry.light == (dynamics.0, meter, 0))
        .unwrap();
    let readings = |watch: &lights::OnScreen| watch.read().iter().map(|&(_, r)| r).collect::<Vec<f32>>();
    let ranges: Vec<_> = watch.lights.iter().map(|entry| entry.range).collect();
    let readouts: Vec<_> = watch.lights.iter().map(|entry| entry.readout).collect();

    app.process(480);
    let quiet = lights::changed(&vec![None; watch.lights.len()], &readings(&watch), &ranges, &readouts).unwrap();
    assert_eq!(quiet[entry], Some(255), "no signal, no reduction");

    app.session
        .controller
        .connect_ports(
            source,
            output!(math::CONSTANT, "out"),
            dynamics,
            input!(dynamics::DYNAMICS, "in"),
        )
        .unwrap();
    app.commit();
    app.process(4_800);
    let loud = lights::changed(&quiet, &readings(&watch), &ranges, &readouts).expect("the meter moved, so it is sent");
    assert!(loud[entry] < quiet[entry], "the bar moved down: {:?}", loud[entry]);
}

/// Past the end of its range, a meter's bar stops, but its text still says the
/// value: a closed Gate can fall further than the meter's range.
#[test]
fn a_meter_says_its_value_past_its_range() {
    let mut app = app();
    let dynamics = app.session.controller.add_module(&dynamics::DYNAMICS).unwrap();
    app.commit();
    let d = app.session.controller.graph().node(dynamics).unwrap().descriptor;
    let meter = d.panel.widgets.iter().position(|w| w.binds("reduction")).unwrap();
    let _ = app.send(Message::Lights(vec![((dynamics.0, meter, 0), -60.0)].into()));
    let widget = tile_widget(&app, dynamics, meter);
    assert_eq!(widget.position, 0.0);
    assert_eq!(widget.text, "Reduction: \u{2212}60.0 dB");
}

/// A patch with sub-patches opens: the engine gets the flat graph and the
/// session keeps the hierarchy, with every tile's layout by its flat id
/// (ADR-0039).
#[test]
fn a_patch_with_sub_patches_opens() {
    let text = r#"Patch(
        version: 1,
        metadata: Metadata(name: "Nested"),
        subpatches: {
            "voice": SubPatch(
                metadata: Metadata(name: "Voice"),
                modules: [
                    PatchModule(id: 1, kind: "core.struct.input@1", label: Some("pitch"), position: Some((10.0, 20.0))),
                    PatchModule(id: 2, kind: "core.osc.sine@1", position: Some((30.0, 40.0)), size: (12, 6)),
                    PatchModule(id: 3, kind: "core.struct.output@1", label: Some("out")),
                ],
                cables: [
                    PatchCable(from: (1, "out"), to: (2, "phase")),
                    PatchCable(from: (2, "out"), to: (3, "in")),
                ],
            ),
        },
        modules: [
            PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((50.0, 60.0))),
            PatchModule(id: 2, kind: "core.io.audio-out@1"),
            PatchModule(id: 3, kind: "core.clock.transport@1"),
        ],
        cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
    )"#;
    let nested = Patch::from_ron(text).unwrap();
    let loaded = Loaded::read(
        EngineConfig::default(),
        false,
        Source::Recovered(Box::new(nested)),
        &kudelma_patch::NoLibrary,
    )
    .unwrap();
    assert!(!loaded.hierarchy.is_flat());
    assert_eq!(
        loaded.controller.graph().nodes().count(),
        3,
        "the sine, the output, and the Transport"
    );
    let sine = loaded.hierarchy.id_at(&kudelma_patch::ModulePath::top(1), 2).unwrap();
    assert_eq!(loaded.positions.get(&sine.0), Some(&(30.0, 40.0)));
    assert_eq!(loaded.sizes.get(&sine.0), Some(&(12, 6)));
    assert_eq!(loaded.positions.get(&1), Some(&(50.0, 60.0)), "the instance tile");
    let port = loaded.hierarchy.id_at(&kudelma_patch::ModulePath::top(1), 1).unwrap();
    assert_eq!(loaded.positions.get(&port.0), Some(&(10.0, 20.0)), "the port tile");
    let flat = Patch::new("Flat");
    assert!(
        Loaded::read(
            EngineConfig::default(),
            false,
            Source::Recovered(Box::new(flat)),
            &kudelma_patch::NoLibrary
        )
        .is_ok()
    );
}

/// Saved tile dimensions survive session loading and patch creation.
#[test]
fn session_keeps_saved_tile_dimensions() {
    let mut patch = Patch::new("Sized");
    patch.modules.push(kudelma_patch::PatchModule {
        id: 7,
        kind: display::SCOPE.kind(),
        subpatch: None,
        slot: None,
        label: None,
        params: Default::default(),
        position: None,
        size: Some((24, 16)),
        ranges: Default::default(),
        data: Default::default(),
    });
    let loaded = Loaded::read(
        EngineConfig::default(),
        false,
        Source::Recovered(Box::new(patch)),
        &kudelma_patch::NoLibrary,
    )
    .unwrap();
    assert_eq!(loaded.sizes.get(&7), Some(&(24, 16)));
    let scene = scene::build(
        &loaded.controller,
        &loaded.hierarchy,
        &kudelma_patch::ModulePath::root(),
        &loaded.positions,
        &loaded.sizes,
    );
    let tile = scene.module(7).unwrap();
    assert_eq!(
        (tile.width(), tile.height()),
        (24.0 * kudelma_canvas::GRID, 16.0 * kudelma_canvas::GRID)
    );
    let mut app = app();
    let id = app.session.controller.add_module(&display::SCOPE).unwrap();
    app.session.sizes.insert(id.0, (24, 16));
    let saved = app.current_patch();
    assert_eq!(
        saved.modules.iter().find(|m| m.id == id.0).unwrap().size,
        Some((24, 16))
    );
}

/// Unknown tiles remain read-only and survive delete followed by undo.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: cables to a module the registry does not know (ADR-0080)"
)]
fn unknown_module_rejects_new_connections_and_undo_restores_it() {
    let mut app = app();
    let phase = app.session.controller.add_module(&phase::PHASE).unwrap();
    let missing = ModuleId(100);
    app.session
        .controller
        .add_unknown_with_id(
            missing,
            kudelma_core::UnknownModule {
                kind: "future.effect@1".into(),
                params: BTreeMap::from([("amount".into(), kudelma_core::SavedValue::Number(0.5))]),
                ranges: BTreeMap::new(),
                data: Default::default(),
                inputs: vec!["in".into()],
                outputs: vec!["out".into()],
                parameters: vec!["amount".into()],
            },
        )
        .unwrap();
    app.session.controller.set_label(missing, Some("Missing".into()));
    app.session
        .controller
        .connect_named(phase, "phase", missing, "in")
        .unwrap();
    let assignment = app
        .session
        .controller
        .add_assignment_named(phase, "phase", missing, "amount", 0.5)
        .unwrap();
    app.session
        .controller
        .map_midi_named(
            kudelma_core::MidiControl {
                channel: 0,
                controller: 74,
            },
            missing,
            "amount",
        )
        .unwrap();
    app.commit();
    app.session.edits.history.clear();
    app.session.selection = BTreeSet::from([missing.0]);
    let inspector::Inspector::Unknown(rows) = app.ui_snapshot().inspector else {
        panic!("unknown inspector");
    };
    assert_eq!(rows.params, vec![("amount".into(), "0.5".into())]);
    assert_eq!(rows.links.len(), 2);
    let cables = app.session.controller.graph().cables().count();
    app.canvas_event(CanvasEvent::Connect {
        from: kudelma_canvas::PortRef {
            module: missing.0,
            index: 0,
            output: true,
        },
        to: kudelma_canvas::PortRef {
            module: phase.0,
            index: 0,
            output: false,
        },
    });
    assert_eq!(app.alerts.status(), "Cannot connect to an unknown module");
    assert_eq!(app.session.controller.graph().cables().count(), cables);
    assert!(app.session.edits.history.undo_step().is_none());
    app.canvas_event(CanvasEvent::Delete(vec![missing.0]));
    assert!(app.session.controller.graph().node(missing).is_none());
    app.undo();
    let restored = app
        .session
        .controller
        .graph()
        .node(missing)
        .unwrap()
        .unknown
        .clone()
        .unwrap();
    assert_eq!(
        restored.params.get("amount"),
        Some(&kudelma_core::SavedValue::Number(0.5))
    );
    assert_eq!(app.session.controller.graph().cables().count(), cables);
    app.session.selection = BTreeSet::from([missing.0]);
    app.session.edits.history.clear();
    let copied = app.copy().unwrap();
    app.paste(Point::new(400.0, 200.0), kudelma_ui::ClipboardText::Text(copied));
    let pasted = ModuleId(*app.session.selection.iter().next().unwrap());
    assert_ne!(pasted, missing);
    assert_eq!(
        app.session
            .controller
            .graph()
            .node(pasted)
            .unwrap()
            .unknown
            .as_ref()
            .unwrap(),
        &restored
    );
    app.undo();
    assert!(app.session.controller.graph().node(pasted).is_none());
    app.redo();
    assert!(app.session.controller.graph().node(pasted).unwrap().unknown.is_some());
    app.session.selection = BTreeSet::from([missing.0]);
    app.duplicate();
    let duplicate = ModuleId(*app.session.selection.iter().next().unwrap());
    assert_ne!(duplicate, missing);
    assert!(
        app.session
            .controller
            .graph()
            .node(duplicate)
            .unwrap()
            .unknown
            .is_some()
    );
    app.undo();
    assert!(app.session.controller.graph().node(duplicate).is_none());
    let _ = app.send(Message::Modulation(crate::modulation::Message::Unassign(assignment)));
    let _ = app.send(Message::Learn(crate::learn::Message::Unmap {
        module: missing.0,
        index: 0,
    }));
    assert!(app.session.controller.graph().assignment(assignment).is_none());
    assert!(app.session.controller.graph().midi_mapping_of(missing, 0).is_none());
    assert_eq!(
        app.session
            .controller
            .graph()
            .node(missing)
            .unwrap()
            .unknown
            .as_ref()
            .unwrap()
            .outputs,
        ["out"]
    );
}

/// The inspector reports the nominal range alongside each port description.
#[test]
fn inspector_shows_nominal_port_ranges() {
    let mut app = app();
    let env = app.session.controller.add_module(&env::ENVELOPE).unwrap();
    app.commit();
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(env.0)));
    let inspector::Inspector::Module(rows) = app.ui_snapshot().inspector else {
        panic!("one module is selected");
    };
    assert!(
        rows.ports
            .iter()
            .any(|p| p.direction == "Output" && p.label == "Out" && p.description.contains("Usually 0 to 1."))
    );
    assert!(
        rows.ports
            .iter()
            .any(|p| p.direction == "Input" && p.label == "Gate" && p.description.contains("Usually 0 to 1."))
    );
}

/// Button's mode shows its choice names, "Toggle" and "Momentary", as a
/// list, its `on`, named Off and On, is a switch, and a parameter without
/// names, such as LFO's Rate, keeps its slider. No
/// module is special-cased: the names come from the descriptor
/// (panels.md, Choice names). A pick is one undo step.
#[test]
fn the_inspector_names_the_choices_of_a_whole_number_parameter() {
    let mut app = app();
    let button = app.session.controller.add_module(&ui::BUTTON).unwrap();
    let lfo = app.session.controller.add_module(&lfo::LFO).unwrap();
    app.commit();
    let rows = |app: &App, module: ModuleId| {
        let inspector::Inspector::Module(rows) = app.ui_snapshot().inspector else {
            panic!("one module is selected");
        };
        assert_eq!(rows.id, module.0);
        rows.params
    };
    let control = |row: &inspector::ParamRow| match &row.mode {
        inspector::ParamMode::Edit { control, .. } => control.clone(),
        _ => panic!("expected an editable parameter"),
    };
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(button.0)));
    let params = rows(&app, button);
    let mode = params.iter().find(|p| p.label == "Mode").unwrap();
    assert_eq!(
        control(mode),
        inspector::ParamControl::PickList(inspector::PickList {
            choices: vec!["Toggle", "Momentary"],
            selected: 0,
            places: vec![0, 1],
        })
    );
    assert_eq!(mode.value, "Toggle", "the value is the name, never the bare number");
    let on = params.iter().find(|p| p.label == "On").unwrap();
    assert_eq!(control(on), inspector::ParamControl::Switch { on: false });
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(lfo.0)));
    let rate = rows(&app, lfo).into_iter().find(|p| p.label == "Rate").unwrap();
    assert_eq!(control(&rate), inspector::ParamControl::Slider);
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(button.0)));

    let undo = app.session.edits.history.undo_step().map(|s| s.name().to_string());
    let _ = app.send(Message::Inspector(crate::inspector::Message::Choice {
        module: button.0,
        index: mode.index,
        choice: 1,
    }));
    assert_eq!(
        app.session.controller.graph().node(button).unwrap().params[mode.index],
        1.0
    );
    let mode = rows(&app, button).into_iter().find(|p| p.label == "Mode").unwrap();
    assert_eq!(mode.value, "Momentary");
    assert_ne!(
        app.session.edits.history.undo_step().map(|s| s.name().to_string()),
        undo,
        "one step"
    );
    let _ = app.send(Message::Undo);
    assert_eq!(
        app.session.controller.graph().node(button).unwrap().params[mode.index],
        0.0
    );

    // More than four names: a pick list.
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(lfo.0)));
    let shape = rows(&app, lfo).into_iter().find(|p| p.label == "Shape").unwrap();
    let inspector::ParamControl::PickList(list) = control(&shape) else {
        panic!("six shapes are a pick list: {shape:?}");
    };
    assert_eq!((list.choices.len(), list.selected), (6, 0));
}

/// A saved range that does not hold its value loads with the smallest
/// range that does, the value unchanged, and a note in the status bar
/// (control-ranges.md, rule 7).
#[test]
fn a_range_note_shows_in_the_status_bar() {
    let dir = TempDir::new("app-range-note");
    let path = dir.join("range.ron");
    std::fs::write(
            &path,
            r#"Patch(version: 1, modules: [(id: 1, kind: "core.level.depth-offset@1", params: {"depth": 5.0}, ranges: {"depth": (-0.1, 0.1)})])"#,
        )
        .unwrap();
    let app = App::new(Args {
        patch: Some(path),
        ..app_args()
    });
    let _ = std::fs::remove_dir_all(&dir);
    let node = app.session.controller.graph().node(ModuleId(1)).unwrap();
    assert_eq!(
        (node.params[0], node.range(0)),
        (5.0, Some(kudelma_core::ParamRange::new(-5.0, 5.0)))
    );
    assert!(app.alerts.status().contains("-0.1 to 0.1"), "{}", app.alerts.status());
}

/// Opening a patch that loads as saved says only "opened <path>". One
/// with a load note says the note after it.
#[test]
fn opening_a_patch_names_only_its_load_notes() {
    let mut app = app();
    let clean = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron");
    app.open_path(&clean);
    assert_eq!(app.alerts.status(), format!("opened {}", clean.display()));

    let dir = TempDir::new("app-open-note");
    let noted = dir.join("noted.ron");
    std::fs::write(
            &noted,
            r#"Patch(version: 1, modules: [(id: 1, kind: "core.level.depth-offset@1", params: {"depth": 5.0}, ranges: {"depth": (-0.1, 0.1)})])"#,
        )
        .unwrap();
    app.open_path(&noted);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        app.alerts
            .status()
            .starts_with(&format!("opened {}: module 1", noted.display())),
        "{}",
        app.alerts.status()
    );

    app.open_path(&clean);
    assert_eq!(
        app.alerts.status(),
        format!("opened {}", clean.display()),
        "the old note is gone"
    );
}

/// control-ranges.md: Depth and Offset's depth shows a **Range** selector. A
/// smaller range clamps the value, as one undo step, and the tile knob
/// then spans the selected range. Undo brings back range and value.
#[test]
fn the_inspector_selects_a_control_range() {
    let mut app = app();
    let scale = app.session.controller.add_module(&level::SCALE).unwrap();
    app.session.controller.set_param(scale, 0, 0.5).unwrap();
    app.commit();
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(scale.0)));
    let depth_row = |app: &App| {
        let inspector::Inspector::Module(rows) = app.ui_snapshot().inspector else {
            panic!("one module is selected");
        };
        rows.params.into_iter().find(|p| p.label == "Depth").unwrap()
    };
    let range = depth_row(&app).range.expect("a Range selector");
    assert_eq!(range.choices.len(), 8);
    assert_eq!(range.choices[1], "-0.1 to 0.1");
    assert_eq!(range.choices[range.selected.unwrap()], "-1 to 1");

    let _ = app.send(Message::Inspector(crate::inspector::Message::Range {
        module: scale.0,
        index: 0,
        range: 1,
    }));
    let row = depth_row(&app);
    assert_eq!(row.range.unwrap().selected, Some(1));
    assert_eq!(
        app.session.controller.graph().node(scale).unwrap().params[0],
        0.1,
        "clamped"
    );
    assert_eq!(
        app.session
            .edits
            .history
            .undo_step()
            .map(|s| s.name().to_string())
            .as_deref(),
        Some("change Depth and Offset Depth range")
    );
    // The tile knob and its keyboard steps span -0.1 to 0.1.
    let widget = app
        .session
        .controller
        .graph()
        .node(scale)
        .unwrap()
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("depth"))
        .unwrap();
    let spec = app
        .control_target(
            scale.0,
            crate::surface::WidgetIndex(widget),
            kudelma_canvas::ControlPart::Main,
        )
        .unwrap()
        .spec;
    assert_eq!((spec.min, spec.max), (-0.1, 0.1));
    assert!(
        (spec.denormalize(0.51) - spec.denormalize(0.5) - 0.002).abs() < 1e-6,
        "1% of the range"
    );

    let _ = app.send(Message::Undo);
    let node = app.session.controller.graph().node(scale).unwrap();
    assert_eq!(
        (node.params[0], node.range(0)),
        (0.5, Some(kudelma_core::ParamRange::new(-1.0, 1.0)))
    );
    // A parameter without ranges has no selector.
    let lfo = app.session.controller.add_module(&lfo::LFO).unwrap();
    app.commit();
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(lfo.0)));
    let inspector::Inspector::Module(rows) = app.ui_snapshot().inspector else {
        panic!("one module is selected");
    };
    assert!(rows.params.iter().all(|p| p.range.is_none()));
}

/// A one-sample trigger lights Clock Divide's trigger light, though the
/// output went low again long before the light is read. The light fades
/// out in 120 ms, and a second read without a trigger is dark
/// (panels.md, Lights for one-sample triggers).
#[test]
fn a_one_sample_trigger_lights_the_divide_light() {
    let mut app = app();
    let gate = app.session.controller.add_module(&math::CONSTANT).unwrap();
    app.session
        .controller
        .set(gate, param!(math::CONSTANT, "value"), 1.0)
        .unwrap();
    let divide = app.session.controller.add_module(&logic::DIVIDE).unwrap();
    app.session
        .controller
        .set(divide, param!(logic::DIVIDE, "division"), 1.0)
        .unwrap();
    app.session
        .controller
        .connect_ports(
            gate,
            output!(math::CONSTANT, "out"),
            divide,
            input!(logic::DIVIDE, "clock"),
        )
        .unwrap();
    app.commit();
    let d = app.session.controller.graph().node(divide).unwrap().descriptor;
    let light = d.panel.widgets.iter().position(|w| w.binds("fired")).unwrap();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![divide.0])));
    let watch = app.watched_lights().expect("the trigger light is on screen");
    let mut tracker = lights::Tracker::default();
    let shown = |tracker: &mut lights::Tracker, now| {
        let readings: Vec<f32> = watch.read().iter().map(|&(_, r)| r).collect();
        tracker
            .read(&watch.lights, &readings, now)
            .map(|change| change.snapshot)
            .unwrap_or_default()
    };
    // The light is on the list before the engine runs, as on screen.
    let start = Instant::now();
    let _ = app.send(Message::Lights(shown(&mut tracker, start)));

    // The constant's rise is one trigger in the first frame, then 4 799
    // frames of 0.
    app.process(4_800);
    let _ = app.send(Message::Lights(shown(&mut tracker, start)));
    assert_eq!(tile_widget(&app, divide, light).position, 1.0, "the trigger lit it");

    app.process(4_800);
    let later = start + lights::FADE;
    let _ = app.send(Message::Lights(shown(&mut tracker, later)));
    assert_eq!(
        tile_widget(&app, divide, light).position,
        0.0,
        "faded, and no new trigger"
    );
}

/// A meter on screen follows the engine through the app's `Meters`
/// path: empty before the engine runs, then a sine's level, with its
/// peak above the RMS level (#222).
#[test]
fn a_running_engine_fills_the_meter() {
    let mut app = app();
    let phase = app.session.controller.add_module(&phase::PHASE).unwrap();
    let sine = app.session.controller.add_module(&osc::SINE).unwrap();
    let meter = app.session.controller.add_module(&display::METER).unwrap();
    app.session
        .controller
        .connect_ports(phase, output!(phase::PHASE, "phase"), sine, input!(osc::SINE, "phase"))
        .unwrap();
    app.session
        .controller
        .connect_ports(sine, output!(osc::SINE, "out"), meter, input!(display::METER, "in"))
        .unwrap();
    app.commit();
    let d = app.session.controller.graph().node(meter).unwrap().descriptor;
    let widget = d.panel.widgets.iter().position(|w| w.binds("out")).unwrap();
    // On screen, so the meter gets a probe.
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![meter.0])));
    let _ = app.send(Message::Meters(app.session.engine.monitor.read()));
    let before = tile_widget(&app, meter, widget);
    assert_eq!((before.position, before.peak), (0.0, 0.0), "the engine has not run");

    app.process(4_800);
    let _ = app.send(Message::Meters(app.session.engine.monitor.read()));
    let shown = tile_widget(&app, meter, widget);
    assert_eq!(shown.kind, "meter");
    assert!(shown.position > 0.0, "a level: {shown:?}");
    assert!(shown.peak > shown.position, "a sine peaks above its RMS: {shown:?}");
    assert!(shown.peak > 0.99, "a full-scale sine: {shown:?}");
}

/// A MIDI mapping applied in the engine shows on the knob: a control
/// change sent through the engine's MIDI input moves the mapped cutoff
/// to the end of its range once the app reads it with `Midi` (#222).
#[test]
fn a_mapped_control_change_turns_the_knob() {
    let mut app = app();
    let (_, filter, cutoff, widget) = env_and_filter(&mut app);
    let control = kudelma_core::MidiControl {
        channel: 0,
        controller: 74,
    };
    app.session.controller.map_midi(control, filter, cutoff).unwrap();
    app.commit();
    let midi = app.rig.midi.input.clone().expect("the idle engine's MIDI input");
    let start = tile_widget(&app, filter, widget).position;
    assert!(start > 0.0 && start < 1.0, "{start}");

    for (value, position) in [(127, 1.0), (0, 0.0)] {
        let change = kudelma_core::MidiEvent::from_bytes(0, &[0xB0, 74, value]);
        assert!(kudelma_host_desktop::send_midi(&midi, change));
        app.process(128);
        let _ = app.send(Message::Midi);
        let knob = tile_widget(&app, filter, widget);
        assert_eq!(knob.position, position, "CC 74 at {value}: {knob:?}");
        let param = app.session.controller.graph().node(filter).unwrap().params[cutoff];
        let spec = &app.session.controller.graph().node(filter).unwrap().descriptor.params[cutoff];
        assert_eq!(param, if value == 0 { spec.min } else { spec.max });
    }
}

/// The transport moves only while it runs. Its position shows through a
/// clock.md, Starting and stopping: a cable on the Transport's `run`
/// input decides, and the Run toggle shows what it sets. Space changes
/// nothing then. When the cable goes, the transport stays as it was, the
/// toggle takes that state, and Space works again. A second Transport
/// cannot be added, and the one there cannot be deleted.
#[test]
fn the_run_toggle_follows_a_cable_on_run() {
    let mut app = app();
    let (transport, run) = transport_run(&app.session.controller).expect("a new patch has a Transport");
    let run_param = |app: &App| app.session.controller.graph().node(transport).unwrap().params[run];
    // A Button's gate is low until pressed: it stops the transport.
    let button = app.session.controller.add_module(&ui::BUTTON).unwrap();
    app.session
        .controller
        .connect_ports(
            button,
            output!(ui::BUTTON, "gate"),
            transport,
            input!(transport::TRANSPORT, "run"),
        )
        .unwrap();
    app.commit();
    app.process(2048);
    app.refresh_values();
    assert_eq!(transport_running(&app.session.controller), Some(false));
    assert_eq!(
        tile_widget(&app, transport, 0).position,
        0.0,
        "the toggle shows the input"
    );
    assert_eq!(run_param(&app), 1.0, "Run itself is unchanged");
    let _ = app.send(Message::Canvas(CanvasEvent::ToggleRun));
    assert_eq!(run_param(&app), 1.0, "Space leaves a driven Run alone");

    let _ = app.send(Message::Canvas(CanvasEvent::Disconnect(kudelma_canvas::PortRef {
        module: transport.0,
        output: false,
        index: 0,
    })));
    assert_eq!(run_param(&app), 0.0, "the toggle takes the state the input left");
    app.process(1024);
    assert_eq!(transport_running(&app.session.controller), Some(false), "still stopped");
    let _ = app.send(Message::Canvas(CanvasEvent::ToggleRun));
    app.process(1024);
    assert_eq!(
        transport_running(&app.session.controller),
        Some(true),
        "Space works again"
    );

    // Delete leaves the Transport, and a second one is refused.
    let _ = app.send(Message::Canvas(CanvasEvent::Delete(vec![transport.0, button.0])));
    assert_eq!(app.session.controller.transport_module(), Some(transport));
    assert!(app.session.controller.graph().node(button).is_none());
    assert!(app.session.controller.add_module(&transport::TRANSPORT).is_err());
}

/// A patch that loads with a cable on `run`: removing the cable as the
/// first edit still gives the Run toggle the state the input left
/// (#413 review).
#[test]
fn a_loaded_run_cable_hands_its_state_to_the_toggle() {
    let dir = TempDir::new("app-run-cable");
    let path = dir.join("run.ron");
    std::fs::write(
        &path,
        r#"Patch(version: 1, modules: [
                PatchModule(id: 1, kind: "core.clock.transport@1"),
                PatchModule(id: 2, kind: "core.control.button@1"),
            ], cables: [PatchCable(from: (2, "gate"), to: (1, "run"))])"#,
    )
    .unwrap();
    let mut app = App::new(Args {
        patch: Some(path),
        ..app_args()
    });
    let _ = std::fs::remove_dir_all(&dir);
    let (transport, run) = transport_run(&app.session.controller).expect("the patch has a Transport");
    app.process(2048);
    assert_eq!(transport_running(&app.session.controller), Some(false));
    let _ = app.send(Message::Canvas(CanvasEvent::Disconnect(kudelma_canvas::PortRef {
        module: transport.0,
        output: false,
        index: 0,
    })));
    let param = app.session.controller.graph().node(transport).unwrap().params[run];
    assert_eq!(param, 0.0, "the toggle takes the state the input left");
}

/// Phase Ratio that follows the bar phase and modulates a knob at depth
/// 1: the live dot sits the bar phase above the knob (#222). The
/// controller reports whether the transport runs, not its position.
#[test]
fn the_transport_position_moves_only_while_running() {
    let mut app = app();
    let scale = app.session.controller.add_module(&phase::SCALE).unwrap();
    let (_, filter, cutoff, widget) = env_and_filter(&mut app);
    app.session
        .controller
        .add_assignment(out(scale), filter, cutoff, 1.0)
        .unwrap();
    app.commit();
    let settings = app.session.controller.transport();
    let beats_per_frame = settings.tempo / 60.0 / f64::from(app.session.engine.stream.sample_rate());
    let quarters_per_bar = settings.time_signature.quarters_per_bar();
    // The bar phase the knob shows, from the live value of the last
    // frame the engine ran.
    let bar_phase = |app: &mut App, frames: usize| {
        app.process(frames);
        let _ = app.send(Message::LiveFrame);
        let knob = tile_widget(app, filter, widget);
        knob.live.expect("a live value") - knob.position
    };
    let expected = |frames: usize| ((frames - 1) as f64 * beats_per_frame / quarters_per_bar) as f32;

    // The bar phase is read as live minus knob position, which holds
    // only while the knob plus the phase stays below 1 (no clamp). The
    // test reaches a bar phase of about 0.05.
    let base = tile_widget(&app, filter, widget).position;
    assert!(base < 0.9, "the knob at {base} leaves no room above it for the phase");
    assert!(settings.running, "a new patch starts running");
    // Space flips the Transport's Run toggle.
    let run_on = |app: &App| {
        let (id, index) = transport_run(&app.session.controller).expect("a new patch has a Transport");
        app.session.controller.graph().node(id).unwrap().params[index] >= 0.5
    };
    assert!(run_on(&app));
    let _ = app.send(Message::Canvas(CanvasEvent::ToggleRun));
    assert!(!run_on(&app));
    assert!(bar_phase(&mut app, 4_800).abs() < 1e-6, "stopped at bar 1");

    let _ = app.send(Message::Canvas(CanvasEvent::ToggleRun));
    assert!(run_on(&app));
    let first = bar_phase(&mut app, 4_800);
    assert!((first - expected(4_800)).abs() < 1e-4, "{first} vs {}", expected(4_800));
    let second = bar_phase(&mut app, 4_800);
    assert!(
        (second - expected(9_600)).abs() < 1e-4,
        "{second} vs {}",
        expected(9_600)
    );

    let _ = app.send(Message::Canvas(CanvasEvent::ToggleRun));
    let held = bar_phase(&mut app, 4_800);
    assert!(
        (held - expected(9_600)).abs() < 1e-4,
        "stopping holds the position: {held}"
    );
}

/// Meter levels follow their probes: turning metering on and off many
/// times leaves at most one level per live probe, and none once the
/// cable is gone.
#[test]
fn removed_probes_lose_their_levels() {
    let mut app = app();
    let gate = app.session.controller.add_module(&math::CONSTANT).unwrap();
    let env = app.session.controller.add_module(&env::ENVELOPE).unwrap();
    app.session
        .controller
        .connect_ports(gate, output!(math::CONSTANT, "out"), env, input!(env::ENVELOPE, "gate"))
        .unwrap();
    app.commit();
    for _ in 0..20 {
        app.session.engine.live.set_activity(true);
        app.sync_probes();
        app.process(64);
        let probe = app.session.engine.live.probes().next().expect("a probe on the cable");
        let level = live::Level {
            rms: 0.5,
            peak: 0.6,
            right: None,
            last: 0.0,
        };
        let _ = app.send(Message::Meters(vec![(probe, level)]));
        assert_eq!(app.session.meter_levels.len(), 1);

        app.session.engine.live.set_activity(false);
        app.sync_probes();
        assert!(app.session.meter_levels.is_empty(), "{:?}", app.session.meter_levels);
        // A late reading for the removed probe is ignored.
        let _ = app.send(Message::Meters(vec![(probe, level)]));
        assert!(app.session.meter_levels.is_empty());
    }
}

/// The inspector lists a parameter's assignments in order, with the one
/// that is off shown off. **Add modulation** greys out the outputs that
/// already drive it, and the source's **Drives** line says "(off)".
#[test]
fn the_snapshot_shows_the_inspector_rows() {
    let mut app = app();
    let (_env, sine, filter, cutoff, _) = two_sources(&mut app);
    let off = app
        .session
        .controller
        .graph()
        .assignments()
        .find(|(_, a)| a.source == out(sine))
        .unwrap()
        .0;
    let _ = app.send(Message::Modulation(crate::modulation::Message::Enabled {
        id: off,
        enabled: false,
    }));
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(filter.0)));
    open_chooser_on(&mut app, filter.0, cutoff);

    let snapshot = app.ui_snapshot();
    assert_eq!(snapshot.undo.as_deref(), Some("change modulation"));
    let inspector::Inspector::Module(rows) = snapshot.inspector else {
        panic!("one module is selected: {:?}", snapshot.inspector);
    };
    assert_eq!(rows.name, "Multimode Filter");
    let row = &rows.params[cutoff];
    assert_eq!(row.label, "Cutoff");
    let inspector::ParamMode::Edit { assignments, .. } = &row.mode else {
        panic!("not in learn mode");
    };
    let (env_out, sine_out) = ("Envelope: Out".to_string(), "Sine: Out".to_string());
    let shown: Vec<_> = assignments
        .iter()
        .map(|a| (a.source.as_str(), a.depth_text.as_str(), a.enabled))
        .collect();
    assert_eq!(shown, vec![(&*env_out, "+25%", true), (&*sine_out, "+25%", false)]);
    let pickable: Vec<_> = rows
        .add
        .as_ref()
        .and_then(|add| add.open.as_ref())
        .expect("the chooser is open")
        .sources
        .iter()
        .map(|s| (s.name.as_str(), s.enabled))
        .collect();
    assert!(pickable.contains(&(&*env_out, false)), "{pickable:?}");
    assert!(pickable.contains(&(&*sine_out, false)), "{pickable:?}");
    assert!(pickable.iter().any(|&(_, enabled)| enabled), "{pickable:?}");
    assert!(rows.drives.is_empty(), "the filter drives nothing");

    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(sine.0)));
    let inspector::Inspector::Module(rows) = app.ui_snapshot().inspector else {
        panic!("the sine is selected");
    };
    let line = &rows.drives[0].lines[0];
    assert_eq!((line.target, line.enabled), (filter.0, false));
    assert!(line.text.ends_with("(off)"), "{}", line.text);
}

/// The snapshot's places are the ones the canvas draws and hits: a
/// badge, a port, a widget, and a cable's ends.
#[test]
fn the_snapshot_places_what_the_canvas_draws() {
    use kudelma_canvas::{Hit, PortRef};
    let mut app = app();
    let (env, sine, filter, _, widget) = two_sources(&mut app);
    app.session
        .controller
        .connect_ports(sine, output!(osc::SINE, "out"), filter, input!(filter::SVF, "in"))
        .unwrap();
    app.commit();
    let snapshot = app.ui_snapshot();
    let tile = |id: ModuleId| snapshot.tiles.iter().find(|t| t.id == id.0).expect("a tile");
    let view = app.session.scene.module(env.0).unwrap();

    let output = &tile(env).outputs[0];
    let badge = output.badge_bounds.expect("the envelope drives one assignment");
    let drawn = app.session.scene.badge_bounds(env.0, 0).unwrap();
    assert_eq!(badge, drawn.into());
    let port = PortRef {
        module: env.0,
        output: true,
        index: 0,
    };
    assert_eq!(
        app.session.scene.hit(drawn.center(), snapshot.port_hit_radius),
        Hit::Badge(port)
    );
    let centre = Point::new(output.centre.x, output.centre.y);
    assert_eq!(app.session.scene.hit(centre, snapshot.port_hit_radius), Hit::Port(port));
    assert_eq!(tile(env).bounds, view.bounds().into());
    assert_eq!(tile(sine).outputs[0].badge_bounds.map(|b| b.width), Some(drawn.width));

    let knob = tile(filter).widgets[widget].bounds.expect("a shown knob");
    let filter_view = app.session.scene.module(filter.0).unwrap();
    assert_eq!(knob, filter_view.widget_bounds(widget).unwrap().into());

    let cable = snapshot
        .cables
        .iter()
        .find(|c| c.to.module == filter.0)
        .expect("a cable");
    assert_eq!((cable.from.module, cable.from.index), (sine.0, 0));
    assert_eq!(cable.from.point, tile(sine).outputs[0].centre);
    assert_eq!(cable.to.point, tile(filter).inputs[cable.to.index].centre);
}

/// An app with one filter, its ID, and the index of its Cutoff.
fn app_with_filter() -> (App, u32, usize) {
    let mut app = app();
    let id = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    let cutoff = param!(filter::SVF, "cutoff").index();
    (app, id.0, cutoff)
}

/// Turns the filter's Cutoff with the inspector slider.
fn slide(app: &mut App, module: u32, index: usize, values: &[f32]) {
    for &value in values {
        let _ = app.send(Message::Inspector(crate::inspector::Message::ParamValue {
            module,
            index,
            value,
        }));
    }
}

/// Undo and inspector edits close a released arrow step before the canvas
/// timer does, and its late end cannot close the next inspector gesture.
#[test]
fn pending_arrow_group_yields_to_undo_and_inspector() {
    let (mut app, module, cutoff) = app_with_filter();
    let widget = app
        .session
        .controller
        .graph()
        .node(ModuleId(module))
        .unwrap()
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("cutoff"))
        .unwrap();
    let original = app.session.controller.graph().node(ModuleId(module)).unwrap().params[cutoff];
    let set = |app: &mut App, position| {
        let at = std::time::Instant::now();
        let _ = app.send(Message::Canvas(CanvasEvent::ArrowStep { at }));
        let _ = app.send(Message::Canvas(CanvasEvent::SetControl {
            module,
            widget,
            position,
            part: kudelma_canvas::ControlPart::Main,
        }));
        let _ = app.send(Message::Canvas(CanvasEvent::ArrowReleased { at }));
    };
    let value = |app: &App| app.session.controller.graph().node(ModuleId(module)).unwrap().params[cutoff];

    set(&mut app, 0.6);
    assert!(app.session.edits.gesture_open());
    let _ = app.send(Message::Undo);
    assert_eq!(value(&app), original, "Undo must act before the 500 ms timer");
    assert!(!app.session.edits.gesture_open());
    let _ = app.send(Message::Redo);
    assert_ne!(value(&app), original, "Redo must also act before the timer");
    let _ = app.send(Message::Undo);
    let _ = app.send(Message::Canvas(CanvasEvent::EditGroupEnd));
    assert!(!app.session.edits.gesture_open());

    set(&mut app, 0.7);
    let arrow_value = value(&app);
    slide(&mut app, module, cutoff, &[800.0, 900.0]);
    assert!(app.session.edits.slider_gesture_open());
    let _ = app.send(Message::Canvas(CanvasEvent::EditGroupEnd));
    assert!(
        app.session.edits.slider_gesture_open(),
        "late arrow end must leave the slider open"
    );
    let _ = app.send(Message::SliderReleased);
    let _ = app.send(Message::Undo);
    assert_eq!(value(&app), arrow_value, "slider and arrow are separate steps");
}

/// A quick arrow press after Undo starts a fresh step, even inside the
/// previous group's 500 ms: Undo closed that group.
#[test]
fn arrow_resumed_after_undo_starts_a_new_step() {
    let (mut app, module, cutoff) = app_with_filter();
    let widget = app
        .session
        .controller
        .graph()
        .node(ModuleId(module))
        .unwrap()
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("cutoff"))
        .unwrap();
    let original = app.session.controller.graph().node(ModuleId(module)).unwrap().params[cutoff];
    let at = std::time::Instant::now();
    for event in [
        CanvasEvent::ArrowStep { at },
        CanvasEvent::SetControl {
            module,
            widget,
            position: 0.6,
            part: kudelma_canvas::ControlPart::Main,
        },
        CanvasEvent::ArrowReleased { at },
    ] {
        let _ = app.send(Message::Canvas(event));
    }
    let _ = app.send(Message::Undo);
    assert_eq!(
        app.session.controller.graph().node(ModuleId(module)).unwrap().params[cutoff],
        original
    );
    // A quick press, well inside the old group's 500 ms: Undo has closed
    // that group, so this step opens a new one.
    for event in [
        CanvasEvent::ArrowPressed { at },
        CanvasEvent::ArrowStep { at },
        CanvasEvent::SetControl {
            module,
            widget,
            position: 0.7,
            part: kudelma_canvas::ControlPart::Main,
        },
        CanvasEvent::ArrowReleased { at },
        CanvasEvent::EditGroupEnd,
    ] {
        let _ = app.send(Message::Canvas(event));
    }
    assert_eq!(app.session.edits.history.len(), 1, "the undone step was replaced");
    assert!(!app.session.edits.gesture_open());
    let _ = app.send(Message::Undo);
    assert_eq!(
        app.session.controller.graph().node(ModuleId(module)).unwrap().params[cutoff],
        original
    );
}

/// An inspector slider gesture is one step, and it closes at release,
/// at the next edit, and at undo: a slider sends no start, and arrow
/// keys on it send no release (undo.md, Gestures). Issue #170.
#[test]
fn an_inspector_slider_gesture_closes_at_release_at_the_next_edit_and_at_undo() {
    let (mut app, filter, cutoff) = app_with_filter();
    let steps = app.session.edits.history.len();

    // Release.
    slide(&mut app, filter, cutoff, &[500.0, 600.0, 700.0]);
    assert!(app.session.edits.slider_gesture_open());
    let _ = app.send(Message::SliderReleased);
    assert!(!app.session.edits.gesture_open());
    assert_eq!(app.session.edits.history.len(), steps + 1, "one drag, one step");

    // The next edit, here a canvas gesture start.
    slide(&mut app, filter, cutoff, &[800.0, 900.0]);
    let _ = app.send(Message::Canvas(CanvasEvent::GestureStart));
    assert!(!app.session.edits.slider_gesture_open());
    assert_eq!(
        app.session.edits.history.len(),
        steps + 2,
        "the start closed the slider's step"
    );
    let _ = app.send(Message::Canvas(CanvasEvent::GestureEnd));
    assert_eq!(
        app.session.edits.history.len(),
        steps + 2,
        "a gesture with no change is no step"
    );

    // Undo, which takes back the slider's step it closes.
    slide(&mut app, filter, cutoff, &[1000.0]);
    let _ = app.send(Message::Undo);
    assert!(!app.session.edits.gesture_open());
    let value = app.session.controller.graph().node(ModuleId(filter)).unwrap().params[cutoff];
    assert_eq!(value, 900.0, "undo took back the slider's last step");
    assert_eq!(app.session.edits.history.len(), steps + 3);
    assert_eq!(
        app.session.edits.history.redo_step().map(undo::Step::name),
        Some("change Multimode Filter Cutoff")
    );
}

/// A mode change during a momentary press does not leave the hold
/// stuck high: the release lets go of it in any mode (review of #402).
#[test]
fn a_release_clears_the_hold_after_a_mode_change() {
    let mut app = app();
    let id = app.session.controller.add_module(&ui::BUTTON).unwrap();
    app.commit();
    let mode = param!(ui::BUTTON, "mode").index();
    let hold = param!(ui::BUTTON, "hold").index();
    let (module, widget) = (id.0, 0);
    let held = |app: &App| app.session.controller.graph().node(id).unwrap().params[hold];

    app.session.controller.set_param(id, mode, 1.0).unwrap();
    let _ = app.send(Message::Canvas(CanvasEvent::ButtonPressed { module, widget }));
    assert_eq!(held(&app), 1.0, "the hold is down");
    app.session.controller.set_param(id, mode, 0.0).unwrap();
    let _ = app.send(Message::Canvas(CanvasEvent::ButtonReleased { module, widget }));
    assert_eq!(held(&app), 0.0, "the release let go of the hold");
    app.session.controller.set_param(id, mode, 1.0).unwrap();
    assert_eq!(held(&app), 0.0, "Momentary mode comes back released");
}

/// A momentary button hold makes no step, and a toggle press does
/// (undo.md, What is not undoable). A button sends a press and a
/// release, with no gesture around them.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads the parameter the panel's own widget binds (ADR-0080)"
)]
fn a_momentary_hold_makes_no_step_and_a_toggle_press_does() {
    let mut app = app();
    let id = app.session.controller.add_module(&ui::BUTTON).unwrap();
    app.commit();
    let node = app.session.controller.graph().node(id).unwrap();
    let mode = param!(ui::BUTTON, "mode").index();
    let on = node
        .descriptor
        .param_index(node.descriptor.panel.widgets[0].bind())
        .unwrap();
    // Momentary mode writes the transient hold, not the latch (#161).
    let hold = param!(ui::BUTTON, "hold").index();
    let (module, widget) = (id.0, 0);
    let press = |app: &mut App, param: usize, release: bool| {
        let _ = app.send(Message::Canvas(CanvasEvent::ButtonPressed { module, widget }));
        let held = app.session.controller.graph().node(id).unwrap().params[param];
        if release {
            let _ = app.send(Message::Canvas(CanvasEvent::ButtonReleased { module, widget }));
        }
        held
    };

    app.session.controller.set_param(id, mode, 1.0).unwrap();
    app.commit();
    let steps = app.session.edits.history.len();
    assert_eq!(press(&mut app, hold, false), 1.0, "the hold is down");
    assert_eq!(app.session.edits.history.len(), steps, "a momentary press is no step");
    let _ = app.send(Message::Canvas(CanvasEvent::ButtonReleased { module, widget }));
    assert_eq!(app.session.controller.graph().node(id).unwrap().params[hold], 0.0);
    assert_eq!(app.session.edits.history.len(), steps, "nor is its release");

    app.session.controller.set_param(id, mode, 0.0).unwrap();
    app.commit();
    let steps = app.session.edits.history.len();
    assert_eq!(press(&mut app, on, true), 1.0, "the toggle is on");
    assert_eq!(app.session.edits.history.len(), steps + 1, "a toggle press is a step");
    assert_eq!(
        app.session.controller.graph().node(id).unwrap().params[on],
        1.0,
        "and stays on"
    );
}

/// File > New on a saved patch starts an empty one and says so.
#[test]
fn new_says_it_started_an_empty_patch() {
    let (mut app, id, _) = app_with_filter();
    let _ = app.send(Message::File(FileAction::New));
    assert_eq!(app.alerts.status(), "new patch");
    let filters = app
        .session
        .controller
        .graph()
        .nodes()
        .filter(|(_, n)| n.descriptor.id == filter::SVF.id);
    assert_eq!(filters.count(), 0, "module {id} went with the old patch");
}

/// A help link to a document that is not bundled leaves the help as it is
/// and says so.
#[test]
fn an_unbundled_help_link_says_so() {
    let mut app = app();
    let _ = app.send(Message::HelpLink("nowhere.md".to_string()));
    assert!(app.overlays.help.is_none());
    assert_eq!(app.alerts.status(), "Linked document is not bundled: nowhere.md");
}

/// Clicking the armed control again disarms it, and a parameter the
/// module does not have changes nothing but the status line.
#[test]
fn learn_disarms_on_a_second_click_and_bad_params_say_why() {
    let (mut app, id, cutoff) = app_with_filter();
    let _ = app.send(Message::Learn(learn::Message::Toggle));
    let _ = app.send(Message::Learn(learn::Message::Arm((id, cutoff))));
    assert!(app.session.learn.is_armed((id, cutoff)));
    let _ = app.send(Message::Learn(learn::Message::Arm((id, cutoff))));
    assert!(!app.session.learn.is_armed((id, cutoff)));
    assert_eq!(app.alerts.status(), "MIDI learn: click a control to map it");

    app.set_param(id, 999, 0.5);
    assert_eq!(
        app.alerts.severity(),
        alerts::Severity::Warning,
        "{}",
        app.alerts.status()
    );
}

/// The matrix Add form needs both ends before it adds anything.
#[test]
fn the_matrix_add_form_needs_a_source_and_a_target() {
    let (mut app, _, _) = app_with_filter();
    let _ = app.send(Message::Matrix(matrix::Event::AddOpen));
    let _ = app.send(Message::Matrix(matrix::Event::AddApply));
    assert_eq!(app.alerts.status(), "Choose a source and a target");
    assert!(app.session.controller.graph().assignments().next().is_none());
}

/// With no free module slot, Duplicate and an Undo that brings a module
/// back change nothing and say why.
#[test]
fn a_full_patch_refuses_duplicate_and_undo() {
    let mut app = app();
    let config = EngineConfig {
        max_modules: 1,
        ..EngineConfig::default()
    };
    let parts = create_engine(registry(true), config);
    app.session.controller = parts.controller;
    app.session.engine.stream.keep_idle(parts.engine);
    app.session.engine.stream.set_running(None);
    let sine = app.session.controller.add_module(&osc::SINE).unwrap();
    assert!(app.commit());
    app.session.selection = BTreeSet::from([sine.0]);
    app.duplicate();
    assert!(
        app.alerts.status().starts_with("Cannot duplicate: "),
        "{}",
        app.alerts.status()
    );
    assert_eq!(app.session.controller.graph().nodes().count(), 1);

    app.edit(|app| {
        app.session.controller.remove_module(sine).unwrap();
        app.commit();
    });
    // Something else takes the freed slot.
    app.session.controller.add_module(&osc::SAW).unwrap();
    assert!(app.commit());
    let _ = app.send(Message::Undo);
    assert!(
        app.alerts.status().starts_with("Cannot undo "),
        "{}",
        app.alerts.status()
    );
    assert!(app.session.controller.graph().node(sine).is_none());
}

/// A help example that does not parse leaves the patch and says why.
#[test]
fn a_broken_help_example_says_why() {
    let mut app = app();
    let descriptor = *app.modules.first().unwrap();
    let mut help = help::Help::new(descriptor);
    help.model.example = Some("not a patch".to_string());
    app.overlays.help = Some(help);
    let _ = app.send(Message::HelpExample);
    assert!(
        app.alerts.status().starts_with("Could not open example: "),
        "{}",
        app.alerts.status()
    );
}

/// An app on an idle engine built with `config`, so a test can fill its
/// module table or command queue.
pub(crate) fn app_with_engine(config: EngineConfig) -> App {
    let mut app = app();
    let parts = create_engine(registry(true), config);
    app.session.controller = parts.controller;
    app.session.engine.stream.keep_idle(parts.engine);
    app.session.engine.stream.set_running(None);
    app
}

/// When the module table is full, adding a module says so on the status
/// line, and the patch keeps the modules it had.
#[test]
fn a_full_module_table_says_the_module_was_not_added() {
    let mut app = app_with_engine(EngineConfig {
        max_modules: 1,
        ..EngineConfig::default()
    });
    let sine = &osc::SINE;
    app.add_module(sine, Point::ORIGIN);
    let count = app.session.controller.graph().nodes().count();

    app.add_module(sine, Point::new(200.0, 0.0));

    let status = app.alerts.status();
    assert!(status.starts_with(&format!("Could not add {}:", sine.name)), "{status}");
    assert_eq!(app.session.controller.graph().nodes().count(), count);
}

/// Panic runs with the command queue full (panic.md, rule 1): the status
/// line says it ran every time, as no queue can refuse it.
#[test]
fn a_panic_runs_with_a_full_command_queue() {
    let mut app = app_with_engine(EngineConfig {
        command_capacity: 1,
        ..EngineConfig::default()
    });
    while app.session.controller.set_running(true).is_ok() {}
    for _ in 0..2 {
        app.panic();
        assert!(
            app.alerts.status().starts_with("Panic: every note"),
            "{}",
            app.alerts.status()
        );
    }
}

/// The bar shows a kept error beside a later message, each with its word, and
/// the snapshot reports both. The same text never shows twice.
#[test]
fn the_status_bar_shows_a_kept_error_beside_later_messages() {
    let mut ui = crate::ui_test::Ui::with_app(app());
    ui.app_mut().alerts.error(alerts::Cause::File, "save failed");
    ui.redraw();
    assert!(ui.text("Error: save failed").is_some());
    assert_eq!(
        ui.app().ui_snapshot().status_severity,
        alerts::Severity::Alarm,
        "the latest message is the error"
    );
    // By the ×'s UI ID: the inspector shows × buttons of its own too.
    let status_x: kudelma_ui_core::UiId = crate::bars::STATUS_DISMISS_ID.parse().unwrap();
    ui.lay_out_panels();
    assert!(
        ui.runtime().bounds(&status_x).is_some(),
        "the latest message can be dismissed too"
    );

    ui.app_mut().alerts.say("saved");
    ui.redraw();
    assert!(ui.text("Error: save failed").is_some(), "it stays after info");
    assert!(ui.text("saved").is_some());
    let snapshot = ui.app().ui_snapshot();
    assert_eq!(snapshot.status, "saved");
    assert_eq!(snapshot.status_severity, alerts::Severity::Normal);
    assert_eq!(snapshot.errors.len(), 1);
    assert_eq!(snapshot.errors[0].text, "save failed");

    ui.app_mut().alerts.warn("refused");
    ui.redraw();
    assert!(ui.text("Warning: refused").is_some());
    assert_eq!(ui.app().ui_snapshot().status_severity, alerts::Severity::Warning);
}

/// The × takes a kept error off the bar. A lost output has no ×, and its
/// severity is in the snapshot's words.
#[test]
fn pressing_x_dismisses_a_kept_error_but_a_lost_output_has_none() {
    let mut ui = crate::ui_test::Ui::with_app(app());
    ui.app_mut().alerts.error(alerts::Cause::Other, "the recording stopped");
    ui.app_mut().alerts.say("saved");
    ui.redraw();
    // By the ×'s UI ID: the inspector shows × buttons of its own too.
    let kept_x: kudelma_ui_core::UiId = crate::bars::KEPT_DISMISS_ID.parse().unwrap();
    let status_x: kudelma_ui_core::UiId = crate::bars::STATUS_DISMISS_ID.parse().unwrap();
    ui.lay_out_panels();
    let x = ui
        .runtime()
        .bounds(&kept_x)
        .expect("a kept error can be dismissed")
        .center();
    ui.move_to(x);
    ui.press();
    ui.release();
    assert!(ui.app().alerts.kept().is_empty());
    assert!(ui.text("Error: the recording stopped").is_none());

    ui.app_mut().alerts.error(alerts::Cause::AudioOutput, "Audio: lost");
    ui.redraw();
    assert!(ui.text("Error: Audio: lost").is_some());
    ui.lay_out_panels();
    assert!(
        ui.runtime().bounds(&kept_x).is_none() && ui.runtime().bounds(&status_x).is_none(),
        "only sound or a choice ends a lost output"
    );
    let json = serde_json::to_value(ui.app().ui_snapshot()).unwrap();
    assert_eq!(json["status_severity"], "error");
    assert_eq!(json["errors"][0]["cause"], "audio_output");
    assert_eq!(json["errors"][0]["dismissible"], false);
}

/// Learn mode shows its word for as long as it is on, whatever the status
/// message says.
#[test]
fn the_status_bar_says_learning_while_learn_mode_is_on() {
    let mut ui = crate::ui_test::Ui::with_app(app());
    assert!(ui.text("Learning").is_none());
    assert!(!ui.app().ui_snapshot().learning);
    ui.send(Message::Learn(learn::Message::Toggle));
    ui.app_mut().alerts.say("Mapped CC 74 to Multimode Filter Cutoff");
    ui.redraw();
    assert!(ui.text("Learning").is_some(), "the next message does not hide it");
    assert!(ui.app().ui_snapshot().learning);
    ui.send(Message::Learn(learn::Message::Toggle));
    ui.redraw();
    assert!(ui.text("Learning").is_none());
}

/// A disabled toolbar button says why in its hover text. The harness does
/// not reach tooltips, so this reads what the view passes to them.
#[test]
fn disabled_toolbar_buttons_say_why_in_hover_text() {
    let app = app();
    assert!(app.session.engine.midi.is_none(), "no audio in this test");
    assert_eq!(app.hold_hover(), Some(crate::view::HOLD_DISABLED));
    assert!(app.rig.recent.files().is_empty());
    assert!(app.recent_hover().contains("disabled"), "{}", app.recent_hover());
}

/// Presses a key as a real keyboard does, with its text, and returns the
/// messages it sends.
fn press_key(ui: &mut crate::ui_test::Ui, key: Key, text: Option<&str>, modifiers: Modifiers) -> Vec<Message> {
    ui.step(&[crate::ui_test::key_press(key, modifiers, text, false)])
}

/// A new patch with its Authors box in focus. It leaves the pointer over the
/// canvas when `over_canvas` is true, as after a person clicks the box and
/// moves the mouse away, and over the box otherwise.
fn typing_in_authors(over_canvas: bool) -> crate::ui_test::Ui {
    let mut ui = crate::ui_test::Ui::open("../../examples/dev/blank-info.ron");
    let _ = ui
        .app_mut()
        .send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(Vec::new())));
    ui.redraw();
    let label = ui.text("Authors, one per line").expect("the patch form shows");
    let field = Point::new(label.center_x(), label.y + label.height + 14.0);
    ui.move_to(field);
    ui.press();
    ui.release();
    assert!(ui.text_field_focused(), "the click focused the box");
    if over_canvas {
        ui.move_to(Point::new(400.0, 700.0));
    }
    ui
}

/// Messages the canvas sent.
fn from_canvas(messages: &[Message]) -> Vec<String> {
    messages
        .iter()
        .filter(|m| matches!(m, Message::Canvas(_)))
        .map(|m| format!("{m:?}"))
        .collect()
}

/// Typing in a text box acts on the text alone, wherever the pointer is. A
/// space used to toggle Run as well, which stopped the music, and Tab and A
/// acted on the patch behind the box (clipboard.md, rule 7; panels.md,
/// Keyboard without a mouse).
#[test]
fn keys_stay_out_of_the_canvas_while_typing() {
    use kudelma_ui_core::{Key, Modifiers};
    let keys = [
        ("Space", Key::Space, Some(" "), Modifiers::NONE),
        ("A", Key::Character('a'), Some("a"), Modifiers::NONE),
        ("F", Key::Character('f'), Some("f"), Modifiers::NONE),
        ("Tab", Key::Tab, None, Modifiers::NONE),
        ("Backspace", Key::Backspace, None, Modifiers::NONE),
        ("Enter", Key::Enter, None, Modifiers::NONE),
        ("Left", Key::Left, None, Modifiers::NONE),
        ("Cmd+V", Key::Character('v'), None, Modifiers::platform_shortcut()),
    ];
    for over_canvas in [false, true] {
        for (name, key, text, modifiers) in keys {
            let mut ui = typing_in_authors(over_canvas);
            let messages = press_key(&mut ui, key, text, modifiers);
            assert_eq!(
                from_canvas(&messages),
                Vec::<String>::new(),
                "{name}, pointer over canvas: {over_canvas}"
            );
        }
    }
}

/// The space still reaches the text, and Escape hands the keys back: focus
/// is read on each press, so Space is the Run shortcut again.
#[test]
fn escape_from_a_text_box_gives_keys_back_to_the_canvas() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = typing_in_authors(true);
    let typed = press_key(&mut ui, Key::Space, Some(" "), Modifiers::NONE);
    assert!(
        typed.iter().any(|m| matches!(m, Message::PatchInfo(_))),
        "the box took the space: {typed:?}"
    );

    let escaped = press_key(&mut ui, Key::Escape, None, Modifiers::NONE);
    assert_eq!(from_canvas(&escaped), Vec::<String>::new(), "Escape only left the box");
    assert!(!ui.text_field_focused(), "Escape left the box");

    let after = press_key(&mut ui, Key::Space, Some(" "), Modifiers::NONE);
    assert!(
        after
            .iter()
            .any(|m| matches!(m, Message::Canvas(kudelma_canvas::CanvasEvent::ToggleRun))),
        "Space toggles Run again: {after:?}"
    );
}

/// Tab moves through one view's stops, sent as a real key. On the main
/// view, past patch info's last stop it goes on: with the bar empty, to
/// the toolbar's first (ui-layer.md, section 6, rule 3). It stays inside the patch browser, which loops, so
/// focus cannot land on the form behind it. The browser focuses its search field by a task, which sends no message,
/// so the key cannot wait for the app to have heard of the focus.
#[test]
fn tab_moves_between_the_fields_of_one_view() {
    use kudelma_ui_core::{Key, Modifiers};
    let tab = Key::Tab;
    let [authors, tags] = crate::patch_info::text_fields();
    let mut ui = typing_in_authors(false);
    assert_eq!(ui.focused_field(), Some(authors.clone()), "the click focused Authors");

    ui.tap(tab, Modifiers::NONE);
    assert_eq!(
        ui.runtime().focused(),
        Some(&crate::patch_info::credits::add_id()),
        "Tab goes to Add credit"
    );
    ui.tap(tab, Modifiers::NONE);
    assert_eq!(ui.focused_field(), Some(tags.clone()), "and to Tags");
    // On through patch info's buttons, the runtime's stops since plan 3.2,
    // row 4d, then past its last.
    let patch = crate::inspector::ids::patch();
    for key in ["choose_licence", "shortcuts"] {
        ui.tap(tab, Modifiers::NONE);
        assert_eq!(ui.runtime().focused(), Some(&crate::inspector::ids::part(&patch, key)));
    }
    ui.tap(tab, Modifiers::NONE);
    assert_eq!(ui.focused_field(), None, "past patch info, no field");
    assert_eq!(
        ui.runtime().focused(),
        Some(&crate::toolbar::toolbar_id().with("file")),
        "on to the toolbar"
    );
    let _ = authors;

    let _ = press_key(&mut ui, Key::Escape, None, Modifiers::NONE);
    ui.app_mut()
        .overlays
        .open(crate::overlays::Overlay::Patches(crate::patches::PatchBrowser::new(
            1,
            PathBuf::from("unread"),
        )));
    ui.redraw();
    let [search, author] = crate::patches::text_fields();
    ui.focus(&search);
    ui.tap(tab, Modifiers::NONE);
    assert_eq!(ui.focused_field(), Some(author));
    // Tab goes on to the licence filters, which the keyboard reaches now
    // (patch-metadata.md, Keys; row 5b), not back to the search field.
    ui.tap(tab, Modifiers::NONE);
    assert_eq!(
        ui.runtime().focused(),
        Some(&crate::patches::licence_id("lets-me-change")),
        "on to the licence filters"
    );
    let _ = search;
}

/// Tab goes forward and Shift-Tab back, wrapping at both ends. It takes three
/// fields to see this: with two, both directions land on the same one.
#[test]
fn tab_steps_forward_and_shift_tab_back() {
    use crate::editing::field_after;
    let field = |name: &'static str| kudelma_ui_core::UiId::panel("form").with(name);
    let fields = [field("one"), field("two"), field("three")];
    let step = |from: &'static str, backwards| field_after(&fields, &field(from), backwards);
    assert_eq!(step("one", false), Some(field("two")));
    assert_eq!(step("three", false), Some(field("one")), "forward wraps");
    assert_eq!(step("two", true), Some(field("one")));
    assert_eq!(step("one", true), Some(field("three")), "backward wraps");
    assert_eq!(step("other", false), None, "a field not listed moves nothing");
}

/// The shortcuts that act on the selection leave the patch alone while a
/// text field has focus (ui-layer.md, section 6, rule 6; Brylie's
/// decision, 2026-11-19). On main before this rule, Cmd+D duplicated the
/// selected module and Cmd+G made a sub-patch while the user typed in an
/// inspector value field. With the field let go, both work again.
#[test]
fn selection_shortcuts_do_nothing_while_a_field_has_focus() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    for key in ['d', 'g'] {
        ui.app_mut().session.selection = [4].into_iter().collect();
        ui.redraw();
        ui.open_value_field(4, 0);
        assert!(ui.text_field_focused(), "the value field has focus");
        let before = ui.app().session.controller.graph().nodes().count();
        let step = ui.app().session.edits.history.undo_step().map(|s| s.name().to_owned());
        ui.tap(Key::Character(key), Modifiers::platform_shortcut());
        assert_eq!(ui.app().session.controller.graph().nodes().count(), before, "Cmd+{key}");
        assert_eq!(
            ui.app().session.edits.history.undo_step().map(|s| s.name().to_owned()),
            step,
            "Cmd+{key} made no step while typing"
        );
        ui.unfocus_all();
    }
    ui.app_mut().session.selection = [4].into_iter().collect();
    ui.redraw();
    let before = ui.app().session.controller.graph().nodes().count();
    ui.tap(Key::Character('d'), Modifiers::platform_shortcut());
    assert_eq!(
        ui.app().session.controller.graph().nodes().count(),
        before + 1,
        "with no field, Cmd+D duplicates"
    );
}
