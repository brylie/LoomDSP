//! Tests for the control channel. The tests that send `cc` play their app
//! on a stepped output that only the test advances ([`stepped_app`]), so
//! they never wait on a real-time engine; the output is cleared when the
//! app is dropped, since one thread may run many tests in turn.

use super::run::{Region, crop, crop_region, save_screenshot, search};
use super::transport::*;
use super::*;
use kudelma_core::{input, output, param};
use kudelma_modules::{display, env, filter, io, lfo, logic, math, midi, osc, test_modules, time, transport};
use kudelma_test::TempDir;
use kudelma_ui_core::{Key, Modifiers};
use std::cell::RefCell;

thread_local! {
    /// The stepped output the running test's app plays on, while a
    /// [`Stepped`] app holds it: [`run`] then plays a frame's worth of audio
    /// on it at each control frame, in place of sleeping a frame. A `cc`
    /// then waits on the test, not on a real-time clock that a busy machine
    /// can starve. [`Stepped`] clears it when dropped, because with
    /// `--test-threads=1` one thread runs every test in turn, and a later
    /// test must not step an earlier test's output.
    static TAPE: RefCell<Option<kudelma_host_desktop::Tape>> = const { RefCell::new(None) };
}

/// Frames of audio in one control frame: 48 kHz at 60 frames a second.
const FRAMES_PER_CONTROL_FRAME: usize = 48_000 / 60;

/// An app playing on a stepped output, which this thread's [`run`] steps
/// while it lives. Use it as the [`App`] it holds.
struct Stepped(App);

impl std::ops::Deref for Stepped {
    type Target = App;

    fn deref(&self) -> &App {
        &self.0
    }
}

impl std::ops::DerefMut for Stepped {
    fn deref_mut(&mut self) -> &mut App {
        &mut self.0
    }
}

impl Drop for Stepped {
    /// Clears the output, so no later test on this thread steps it.
    fn drop(&mut self) {
        TAPE.with(|kept| *kept.borrow_mut() = None);
    }
}

/// The subtractive patch, playing on a fake device that plays only when
/// [`run`] steps it, so the engine takes each `cc` on the test's own time.
fn stepped_app() -> Stepped {
    let tape = kudelma_host_desktop::Tape::new();
    let host = std::rc::Rc::new(crate::devices::fake::Fake {
        tape: Some(tape.clone()),
        ..crate::devices::fake::Fake::new(&[crate::devices::fake::device("Fake A")], &[])
    });
    let app = App::boot_with(
        crate::Args {
            patch: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron")),
            no_audio: false,
            ..crate::tests::app_args()
        },
        std::rc::Rc::new(crate::devices::fake::Shared(host)),
    );
    assert!(tape.is_playing(), "the patch plays on the stepped device");
    TAPE.with(|kept| *kept.borrow_mut() = Some(tape));
    Stepped(app)
}

/// A stepped app's output is cleared when the app is dropped, so a later
/// test on the same thread waits on its own clock, not on this output.
#[test]
fn a_stepped_output_is_cleared_with_its_app() {
    let app = stepped_app();
    assert!(step_audio(), "the output steps while its app lives");
    drop(app);
    assert!(!step_audio(), "and not after");
}

/// Plays a frame's worth on this test's stepped output. False when the
/// test has none.
fn step_audio() -> bool {
    TAPE.with(|kept| {
        kept.borrow()
            .as_ref()
            .map(|tape| tape.step(FRAMES_PER_CONTROL_FRAME))
            .is_some()
    })
}

/// Runs a command, and returns its answer.
fn run(app: &mut App, line: &str) -> Answer {
    let receiver = start(app, line);
    // As the window would: answers wait for the change to be drawn, and
    // a `cc` for the engine to take it. Frames come about 60 a second.
    for _ in 0..u32::from(FRAMES_BEFORE_ANSWER) + u32::from(FRAMES_FOR_ENGINE) {
        if let Ok(answer) = receiver.try_recv() {
            return answer;
        }
        let _ = app.send(Message::ControlFrame(Instant::now()));
        if app.control_waiting() && !step_audio() {
            std::thread::sleep(Duration::from_millis(16));
        }
    }
    receiver.try_recv().expect("answered after drawing")
}

/// Sends a command, whose answer comes later.
pub(crate) fn start(app: &mut App, line: &str) -> std::sync::mpsc::Receiver<Answer> {
    let command: Command = serde_json::from_str(line).unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command,
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    let _ = app.send(Message::Control(call));
    receiver
}

/// In the runtime, a command waiting to be drawn asks for the frame after
/// its draw (`Effects::after_draw`), and answers once two frames have been
/// shown, counted by `Presented`. A turn with no frame shown counts none.
#[test]
fn a_command_answers_after_two_frames_shown() {
    use kudelma_ui::DriverEvent;
    let window = kudelma_ui::WindowState::new(crate::WINDOW);
    let mut runtime = kudelma_ui::Runtime::new(crate::tests::app(), window, Arc::new(|| {}));
    let mut driver = kudelma_ui::headless::Headless::new();
    let now = Instant::now();
    let (sender, answers) = std::sync::mpsc::channel();
    let call = Call {
        command: serde_json::from_str(r#"{"cmd": "wait", "ms": 0}"#).unwrap(),
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    runtime.waker().send(Message::Control(call));
    let _ = runtime.handle(DriverEvent::Woken, now, &mut driver);
    assert!(runtime.app().control_waiting(), "it waits for the draw");
    for frame in 0..FRAMES_BEFORE_ANSWER {
        let _ = runtime.handle(DriverEvent::Woken, now, &mut driver);
        assert!(answers.try_recv().is_err(), "no answer before frame {frame} is shown");
        let _ = runtime.handle(DriverEvent::Presented, now, &mut driver);
    }
    assert!(answers.try_recv().expect("answered after two frames").is_ok());
    assert!(!runtime.app().control_waiting());
}

#[test]
fn parses_commands_and_rejects_unknown_ones() {
    let parse = |s: &str| serde_json::from_str::<Command>(s);
    assert!(matches!(
        parse(r#"{"cmd": "set", "module": 4, "param": "cutoff", "value": 800}"#),
        Ok(Command::Set { module: 4, .. })
    ));
    assert!(parse(r#"{"cmd": "fly"}"#).is_err());
    assert!(parse(r#"{"cmd": "select", "modules": [1], "extra": 1}"#).is_err());
}

/// File shortcuts would open a dialog nobody can close (rule 9).
#[test]
fn file_shortcuts_are_refused() {
    let cmd = Modifiers::platform_shortcut();
    for c in ['o', 's'] {
        let key = Key::Character(c);
        assert!(refuse_dialog_keys(&key, cmd).is_err(), "{c}");
        assert!(refuse_dialog_keys(&key, cmd | Modifiers::SHIFT).is_err(), "{c}");
        assert!(refuse_dialog_keys(&key, Modifiers::NONE).is_ok(), "{c}");
    }
    assert!(refuse_dialog_keys(&Key::Character('z'), cmd).is_ok());
}

/// A mistaken `--control` path that names a regular file is never
/// deleted, when the app closes or otherwise.
#[test]
fn closing_leaves_other_files_alone() {
    let dir = TempDir::new("control-not-a-socket");
    let path = dir.join("not-a-socket");
    std::fs::write(&path, "keep me").unwrap();
    close(&[Listener::Socket(path.clone())]);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "keep me");
}

#[test]
fn targets_split_into_module_and_name() {
    assert_eq!(split_target("4:cutoff"), Some((4, Some("cutoff"))));
    assert_eq!(split_target("4"), Some((4, None)));
    assert_eq!(split_target("Cutoff"), None);
}

#[test]
fn keys_and_modifiers_by_name() {
    assert_eq!(key("z"), Ok(Key::Character('z')));
    assert_eq!(key("Z"), Ok(Key::Character('z')), "a letter is its key, with no Shift");
    assert_eq!(key("Escape"), Ok(Key::Escape));
    assert!(key("hyper").is_err());
    for (name, named) in [
        ("escape", Key::Escape),
        ("enter", Key::Enter),
        ("tab", Key::Tab),
        ("space", Key::Space),
        ("delete", Key::Delete),
        ("backspace", Key::Backspace),
        ("up", Key::Up),
        ("down", Key::Down),
        ("left", Key::Left),
        ("right", Key::Right),
        ("home", Key::Home),
        ("end", Key::End),
        ("pageup", Key::PageUp),
        ("pagedown", Key::PageDown),
        ("f1", Key::F1),
        ("f2", Key::F2),
        ("f6", Key::F6),
    ] {
        assert_eq!(key(name), Ok(named), "{name}");
    }
    assert_eq!(
        modifiers(&["cmd".to_string(), "shift".to_string()]),
        Ok(Modifiers::platform_shortcut() | Modifiers::SHIFT)
    );
    for (name, held) in [
        ("command", Modifiers::platform_shortcut()),
        ("ctrl", Modifiers::CONTROL),
        ("control", Modifiers::CONTROL),
        ("alt", Modifiers::ALT),
        ("option", Modifiers::ALT),
    ] {
        assert_eq!(modifiers(&[name.to_string()]), Ok(held), "{name}");
    }
    assert!(modifiers(&["hyper".to_string()]).is_err());
}

/// A scripted `[` or `]` carries its place on a US layout, through `key`
/// and through `type` alike, so a script follows a cable as a real bracket
/// does on any layout (ui-layer.md, section 1, Keys in `kudelma-ui-core`,
/// rule 5). Other keys sit at no place anything reads.
#[test]
fn scripted_brackets_carry_their_place() {
    use kudelma_ui_core::{Code, KeyEvent};
    let code_of = |event: &KeyEvent| match event {
        KeyEvent::Pressed { code, .. } | KeyEvent::Released { code, .. } => *code,
        KeyEvent::ModifiersChanged(_) => Code::Other,
    };
    for (name, place) in [("[", Code::BracketLeft), ("]", Code::BracketRight), ("a", Code::Other)] {
        let events = resolve::key_events(key(name).unwrap(), Modifiers::NONE);
        assert!(events.iter().all(|event| code_of(event) == place), "key {name}");
    }
    let typed = resolve::type_events("[a]").unwrap();
    let places: Vec<Code> = typed.iter().map(code_of).collect();
    assert_eq!(
        places,
        [
            Code::BracketLeft,
            Code::BracketLeft,
            Code::Other,
            Code::Other,
            Code::BracketRight,
            Code::BracketRight
        ]
    );
}

/// A scripted `]` with a tile selected follows its cable to the next tile,
/// as the real key does (outline/tests.rs). Before P2 a scripted bracket
/// carried no place and did nothing.
#[test]
fn a_scripted_bracket_follows_a_cable() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let named = |ui: &crate::ui_test::Ui, title: &str| {
        let map = &ui.app().session.patch_map;
        map.structure
            .tiles
            .iter()
            .find(|(_, tile)| tile.name == title)
            .map(|(id, _)| *id)
            .expect("a tile with that name")
    };
    let (saw, filter) = (named(&ui, "Oscillator"), named(&ui, "Multimode Filter"));
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![saw])));
    ui.redraw();
    run_ui(&mut ui, r#"{"cmd": "key", "key": "]"}"#).unwrap();
    assert_eq!(ui.app().session.selection, [filter].into());
}

/// Serves a script through a fake app thread that answers every call.
#[test]
fn serve_writes_one_reply_per_command_with_its_id() {
    let (outlet, inlet) = crate::watcher::channel::<Call>(1);
    // Only the snapshot reaches the app: the bad line fails to parse, and
    // `wait` is the listener's own. The app stays open until the script
    // ends, since a closed outlet stops `serve`.
    let (done, ended) = std::sync::mpsc::channel::<()>();
    let app = std::thread::spawn(move || {
        let call = inlet.recv().expect("the snapshot arrives");
        call.answer(Ok(fields(json!({ "seen": matches!(call.command, Command::Snapshot) }))));
        let _ = ended.recv();
    });
    let input =
        "{\"id\": 1, \"cmd\": \"snapshot\"}\n\n{\"cmd\": \"fly\"}\n{\"id\": \"w\", \"cmd\": \"wait\", \"ms\": 1}\n";
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output, &outlet, None);
    drop(done);
    app.join().unwrap();
    let lines: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], json!({ "id": 1, "ok": true, "seen": true }));
    assert_eq!(lines[1]["ok"], json!(false));
    assert_eq!(lines[2], json!({ "id": "w", "ok": true }));
}

/// Serves `script` with the variables in `vars` to a real app, as
/// `--control-script` does, and returns the replies.
fn serve_script(app: &mut App, script: &'static str, vars: &'static [(&'static str, &'static str)]) -> Vec<Value> {
    let (outlet, inlet) = crate::watcher::channel::<Call>(1);
    let client = std::thread::spawn(move || {
        let env = |name: &str| vars.iter().find(|(k, _)| *k == name).map(|(_, v)| v.to_string());
        let mut output = Vec::new();
        serve(script.as_bytes(), &mut output, &outlet, Some(&env));
        output
    });
    // The app's side: take each call and draw frames until it is answered.
    while !client.is_finished() {
        if let Some(call) = inlet.try_recv() {
            let _ = app.send(Message::Control(call));
        }
        let _ = app.send(Message::ControlFrame(Instant::now()));
        std::thread::sleep(Duration::from_millis(1));
    }
    String::from_utf8(client.join().unwrap())
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// A script's `${NAME}` takes its value from the environment, as a
/// number when the whole string is one variable, and the reply names
/// the variables used (Script variables, V3 and V6).
#[test]
fn a_script_takes_values_from_the_environment() {
    let mut app = App::new(crate::Args {
        patch: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron")),
        ..crate::tests::app_args()
    });
    let script = r#"{"cmd": "set", "module": 4, "param": "cutoff", "value": "${KUDELMA_TEST_VALUE}"}"#;
    let replies = serve_script(&mut app, script, &[("KUDELMA_TEST_VALUE", "800")]);
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0]["ok"], json!(true), "{}", replies[0]);
    assert_eq!(replies[0]["vars"], json!({"KUDELMA_TEST_VALUE": "800"}));
    let cutoff = app.session.controller.graph().node(ModuleId(4)).unwrap().params[0];
    assert!((cutoff - 800.0).abs() < 0.01, "cutoff is {cutoff}");
}

/// An unset variable ends the script with an error naming it, asks the
/// app to quit, and sets exit status 2; later lines do not run (V4).
#[test]
fn an_unset_variable_stops_the_script() {
    let mut app = App::new(crate::tests::app_args());
    let script = "{\"cmd\": \"audio\", \"device\": \"${KUDELMA_TEST_UNSET}\"}\n{\"cmd\": \"snapshot\"}\n";
    let replies = serve_script(&mut app, script, &[]);
    assert_eq!(replies.len(), 1, "the snapshot never ran");
    assert_eq!(replies[0]["ok"], json!(false));
    assert!(
        replies[0]["error"].as_str().unwrap().contains("KUDELMA_TEST_UNSET"),
        "{}",
        replies[0]
    );
    assert!(app.quit, "the app was asked to quit");
    assert_eq!(exit_status(), COULD_NOT_RUN);
}

/// Output that refuses every write, like a closed stdout.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
}

/// An unset variable still quits the app with status 2 when its reply
/// cannot be written (V4).
#[test]
fn an_unset_variable_quits_even_when_stdout_is_closed() {
    let (outlet, inlet) = crate::watcher::channel::<Call>(1);
    // The unset variable stops the script before its command is sent, so
    // the one call that arrives is the quit.
    let app = std::thread::spawn(move || {
        let call = inlet.recv().expect("the quit arrives");
        let quit = matches!(call.command, Command::Quit);
        call.answer(Ok(Map::new()));
        quit
    });
    let env = |_: &str| None;
    serve(
        "{\"cmd\": \"audio\", \"device\": \"${KUDELMA_TEST_UNSET}\"}\n".as_bytes(),
        Closed,
        &outlet,
        Some(&env),
    );
    assert!(app.join().unwrap(), "the app was asked to quit");
    assert_eq!(exit_status(), COULD_NOT_RUN);
}

/// `select` and `remove` take the tiles of the level the canvas shows, as
/// clicks and Delete do: a sub-patch tile, which the engine's flattened
/// graph does not hold, and inside a level its own tiles, but not a tile
/// of another level.
#[test]
fn select_and_remove_take_the_tiles_of_the_level_shown() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/nested-subtractive.ron");
    let mut app = crate::tests::app_with_text(&std::fs::read_to_string(path).unwrap());

    // The Voice is tile 2 at the top: a sub-patch tile.
    assert_eq!(run(&mut app, r#"{"cmd": "select", "modules": [2]}"#), Ok(Map::new()));
    assert_eq!(app.session.selection, [2].into());

    // Inside the Voice, its Filter is a sub-patch tile too, and the
    // Voice's own tile is not on the canvas there.
    let _ = app.send(Message::OpenLevel(kudelma_patch::ModulePath::top(2)));
    let filter = app
        .session
        .scene
        .modules()
        .iter()
        .find(|tile| tile.title == "Filter")
        .expect("the Voice shows its Filter")
        .id;
    let select = format!(r#"{{"cmd": "select", "modules": [{filter}]}}"#);
    assert_eq!(run(&mut app, &select), Ok(Map::new()));
    assert_eq!(app.session.selection, [filter].into());
    assert_eq!(
        run(&mut app, r#"{"cmd": "select", "modules": [2]}"#),
        Err("no module 2 on the canvas".to_string())
    );

    let remove = format!(r#"{{"cmd": "remove", "modules": [{filter}]}}"#);
    assert_eq!(run(&mut app, &remove), Ok(Map::new()));
    assert!(app.session.scene.module(filter).is_none(), "the Filter tile is gone");
}

/// `connect` and `disconnect` reach a sub-patch tile's ports, as a dragged
/// cable does, though the engine's flattened graph does not hold the tile.
/// A port the tile lacks is named in the error.
#[test]
fn connect_reaches_a_sub_patch_tiles_ports() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/nested-subtractive.ron");
    let mut app = crate::tests::app_with_text(&std::fs::read_to_string(path).unwrap());
    let cables = |app: &App| app.session.controller.graph().cables().count();
    let before = cables(&app);

    // The Voice is tile 2: its `filter` output feeds the scope already, and
    // now also the Audio Out's input, in place of its `out`.
    assert_eq!(
        run(&mut app, r#"{"cmd": "connect", "from": "2:filter", "to": "9:in"}"#),
        Ok(Map::new())
    );
    assert_eq!(cables(&app), before, "the new cable takes the old one's place");
    assert_eq!(
        run(&mut app, r#"{"cmd": "disconnect", "to": "2:gate"}"#),
        Ok(Map::new())
    );
    assert_eq!(
        run(&mut app, r#"{"cmd": "connect", "from": "1:gate", "to": "2:gate"}"#),
        Ok(Map::new())
    );
    assert_eq!(cables(&app), before);
    assert_eq!(
        run(&mut app, r#"{"cmd": "connect", "from": "2:nope", "to": "9:in"}"#),
        Err("module 2 has no output `nope`".to_string())
    );
    assert_eq!(
        run(&mut app, r#"{"cmd": "connect", "from": "99:out", "to": "9:in"}"#),
        Err("no module 99".to_string())
    );
}

#[test]
fn commands_change_the_app_as_the_ui_would() {
    let mut app = stepped_app();

    assert_eq!(run(&mut app, r#"{"cmd": "select", "modules": [4]}"#), Ok(Map::new()));
    assert_eq!(app.session.selection, [4].into());
    assert!(run(&mut app, r#"{"cmd": "select", "modules": [99]}"#).is_err());

    let set = run(
        &mut app,
        r#"{"cmd": "set", "module": 4, "param": "cutoff", "value": 800}"#,
    )
    .unwrap();
    assert_eq!(set["value"], json!(800.0));
    assert_eq!(
        app.session.controller.graph().node(ModuleId(4)).unwrap().params[0],
        800.0
    );
    let set = run(
        &mut app,
        r#"{"cmd": "set", "module": 4, "param": "cutoff", "position": 0}"#,
    )
    .unwrap();
    assert_eq!(set["value"], json!(20.0));
    let error = run(
        &mut app,
        r#"{"cmd": "set", "module": 4, "param": "nonsense", "value": 1}"#,
    )
    .unwrap_err();
    assert!(error.contains("no parameter `nonsense`"), "{error}");

    // Each set is one undo step, as a knob turn.
    let undone = run(&mut app, r#"{"cmd": "undo"}"#).unwrap();
    assert!(undone["redo"].is_string(), "{undone:?}");
    let cutoff = app.session.controller.graph().node(ModuleId(4)).unwrap().params[0];
    assert_eq!(cutoff, 800.0);

    let snapshot = run(&mut app, r#"{"cmd": "snapshot"}"#).unwrap();
    assert_eq!(snapshot["snapshot"]["selection"], json!([4]));

    assert_eq!(
        run(&mut app, r#"{"cmd": "note", "note": 60, "on": true}"#),
        Ok(Map::new())
    );
    assert_eq!(
        run(&mut app, r#"{"cmd": "cc", "controller": 1, "value": 64}"#),
        Ok(Map::new())
    );
    // Another control change queued just before, as from a MIDI port:
    // `cc` still waits for its own.
    assert_eq!(app.send_midi(MidiEvent::control_change(0, 0, 2, 10)), Ok(Map::new()));
    assert_eq!(
        run(&mut app, r#"{"cmd": "cc", "controller": 3, "value": 99}"#),
        Ok(Map::new())
    );
    let seen = app.session.controller.last_control_change().unwrap();
    assert_eq!((seen.control.controller, seen.value), (3, 99));

    let added = run(&mut app, r#"{"cmd": "add", "kind": "core.filter.multimode@2"}"#).unwrap();
    let module = added["module"].as_u64().unwrap();
    let from = run(
        &mut app,
        &format!(r#"{{"cmd": "connect", "from": "3:out", "to": "{module}:in"}}"#),
    );
    assert_eq!(from, Ok(Map::new()));
    assert!(
        run(&mut app, r#"{"cmd": "connect", "from": "3:nope", "to": "4:in"}"#)
            .unwrap_err()
            .contains("no output `nope`")
    );
    assert_eq!(
        run(&mut app, &format!(r#"{{"cmd": "remove", "modules": [{module}]}}"#)),
        Ok(Map::new())
    );
    assert!(app.session.controller.graph().node(ModuleId(module as u32)).is_none());

    // `probe` adds a scope fed by the output, as the probe menu does.
    let scope = run(&mut app, r#"{"cmd": "probe", "from": "3:out", "kind": "scope"}"#).unwrap();
    let scope = ModuleId(scope["module"].as_u64().unwrap() as u32);
    assert_eq!(
        app.session.controller.graph().node(scope).unwrap().descriptor.id,
        display::SCOPE.id
    );
    assert!(
        app.session
            .controller
            .graph()
            .cables()
            .any(|(from, to)| from.module == ModuleId(3) && to.module == scope)
    );
    assert!(
        run(&mut app, r#"{"cmd": "probe", "from": "3:out", "kind": "spectrum"}"#)
            .unwrap_err()
            .contains("not scope or meter")
    );
    assert_eq!(run(&mut app, r#"{"cmd": "undo"}"#).map(|_| ()), Ok(()));
    assert!(app.session.controller.graph().node(scope).is_none());

    assert_eq!(run(&mut app, r#"{"cmd": "quit"}"#), Ok(Map::new()));
    assert!(app.quit);
}

/// `toolbar sidebar` opens and closes the sidebar, as its button does. The
/// app starts with it closed (visual-system.md, The sidebar).
#[test]
fn a_script_opens_and_closes_the_sidebar() {
    let mut app = stepped_app();
    assert!(!app.sidebar_open);
    for open in [true, false] {
        assert_eq!(
            run(&mut app, r#"{"cmd": "toolbar", "button": "sidebar"}"#),
            Ok(Map::new())
        );
        assert_eq!(app.sidebar_open, open);
    }
}

/// The MIDI learn check from #256: turn learn mode on, arm a control,
/// send a control change, turn learn mode off, and read the mapping.
#[test]
fn a_script_maps_a_control_in_learn_mode() {
    let mut app = stepped_app();
    let ok = Ok(Map::new());
    assert!(
        run(&mut app, r#"{"cmd": "arm", "target": "4:cutoff"}"#)
            .unwrap_err()
            .contains("press `learn` first")
    );
    assert_eq!(run(&mut app, r#"{"cmd": "toolbar", "button": "learn"}"#), ok);
    assert!(app.session.learn.is_on());
    assert_eq!(run(&mut app, r#"{"cmd": "select", "modules": [4]}"#), ok);
    assert_eq!(run(&mut app, r#"{"cmd": "arm", "target": "4:cutoff"}"#), ok);
    let row = &run(&mut app, r#"{"cmd": "snapshot"}"#).unwrap()["snapshot"]["inspector"]["module"]["params"][0];
    assert_eq!(row["mode"]["learn"]["armed"], json!(true), "{row}");

    // `cc` answers once the engine has taken the change and the armed
    // parameter has learned it, so turning learn mode off next cannot
    // lose the mapping.
    assert_eq!(run(&mut app, r#"{"cmd": "cc", "controller": 21, "value": 64}"#), ok);
    assert!(
        app.session.learn.armed().is_none(),
        "the armed parameter learned the control"
    );
    assert_eq!(run(&mut app, r#"{"cmd": "toolbar", "button": "learn"}"#), ok);
    assert!(!app.session.learn.is_on());
    assert_eq!(run(&mut app, r#"{"cmd": "toolbar", "button": "hold"}"#), ok);
    assert!(app.session.engine.holding);

    let row = &run(&mut app, r#"{"cmd": "snapshot"}"#).unwrap()["snapshot"]["inspector"]["module"]["params"][0];
    let mapping = row["mapping"].as_str().unwrap_or_default();
    assert!(mapping.contains("21"), "{row}");
}

/// The app on the subtractive patch, with `cc` 21 learned on the filter's
/// cutoff (module 4).
fn app_with_mapped_cutoff() -> Stepped {
    let mut app = stepped_app();
    let ok = Ok(Map::new());
    assert_eq!(run(&mut app, r#"{"cmd": "toolbar", "button": "learn"}"#), ok);
    assert_eq!(run(&mut app, r#"{"cmd": "select", "modules": [4]}"#), ok);
    assert_eq!(run(&mut app, r#"{"cmd": "arm", "target": "4:cutoff"}"#), ok);
    assert_eq!(run(&mut app, r#"{"cmd": "cc", "controller": 21, "value": 64}"#), ok);
    assert_eq!(run(&mut app, r#"{"cmd": "toolbar", "button": "learn"}"#), ok);
    app
}

/// The inspector row of the filter's cutoff, from the snapshot.
fn cutoff_row(app: &mut App) -> Value {
    run(app, r#"{"cmd": "snapshot"}"#).unwrap()["snapshot"]["inspector"]["module"]["params"][0].clone()
}

/// A script changes a mapping's options as the inspector rows do, as one undo
/// step, and options that do not pass are refused with the reason
/// (control-channel.md, `midi_options`).
#[test]
fn a_script_changes_a_mappings_options() {
    let mut app = app_with_mapped_cutoff();
    let ok = Ok(Map::new());
    assert_eq!(cutoff_row(&mut app)["mapping_options"]["mode"], json!("Absolute"));

    let change =
        r#"{"cmd": "midi_options", "target": "4:cutoff", "mode": "pickup", "low": 0.1, "high": 0.9, "invert": true}"#;
    assert_eq!(run(&mut app, change), ok);
    let row = cutoff_row(&mut app);
    assert_eq!(row["mapping_options"]["mode"], json!("Pickup"), "{row}");
    assert_eq!(row["mapping_options"]["low"], json!("0.1"), "{row}");
    assert_eq!(row["mapping_options"]["high"], json!("0.9"), "{row}");
    assert_eq!(row["mapping_options"]["invert"], json!(true), "{row}");
    assert_eq!(
        run(&mut app, r#"{"cmd": "snapshot"}"#).unwrap()["snapshot"]["undo"],
        json!("change MIDI mapping")
    );

    run(&mut app, r#"{"cmd": "undo"}"#).unwrap();
    assert_eq!(cutoff_row(&mut app)["mapping_options"]["mode"], json!("Absolute"));
    run(&mut app, r#"{"cmd": "redo"}"#).unwrap();
    assert_eq!(cutoff_row(&mut app)["mapping_options"]["mode"], json!("Pickup"));

    // Moving to Relative resets what it does not have.
    let relative = r#"{"cmd": "midi_options", "target": "4:cutoff", "mode": "relative", "encoding": "sign_bit"}"#;
    assert_eq!(run(&mut app, relative), ok);
    let row = cutoff_row(&mut app);
    assert_eq!(row["mapping_options"]["encoding"], json!("Sign bit"), "{row}");
    assert_eq!(row["mapping_options"]["invert"], json!(false), "{row}");

    for (line, reason) in [
        (
            r#"{"cmd": "midi_options", "target": "4:cutoff", "low": 0.5}"#,
            "no range or invert",
        ),
        (
            r#"{"cmd": "midi_options", "target": "4:cutoff", "mode": "sideways"}"#,
            "no mode",
        ),
        (
            r#"{"cmd": "midi_options", "target": "4:cutoff", "encoding": "morse"}"#,
            "no encoding",
        ),
        (
            r#"{"cmd": "midi_options", "target": "4:cutoff", "mode": "pickup", "encoding": "sign_bit"}"#,
            "only for a Relative",
        ),
        (
            r#"{"cmd": "midi_options", "target": "4:resonance", "mode": "pickup"}"#,
            "has no MIDI mapping",
        ),
        (
            r#"{"cmd": "midi_options", "target": "4", "mode": "pickup"}"#,
            "not a parameter",
        ),
        (
            r#"{"cmd": "midi_options", "target": "4:nothing", "mode": "pickup"}"#,
            "has no parameter",
        ),
    ] {
        let error = run(&mut app, line).unwrap_err();
        assert!(error.contains(reason), "{line}: {error}");
    }
    assert_eq!(
        run(
            &mut app,
            r#"{"cmd": "midi_options", "target": "4:cutoff", "mode": "absolute"}"#
        ),
        ok
    );
    let bad = r#"{"cmd": "midi_options", "target": "4:cutoff", "low": 0.9, "high": 0.1}"#;
    assert!(run(&mut app, bad).unwrap_err().contains("below the high end"));
}

/// While a pickup waits, the hardware's position shows as a ghost mark on the
/// tile's knob, and the value stays. When the pickup catches,
/// the ghost goes and the value moves, on the tile and in the inspector, by
/// the time the app answers: the first redraw after the control change
/// (midi-learn.md, Acceptance criteria).
#[test]
fn a_waiting_pickup_shows_a_ghost_until_it_catches() {
    let mut app = app_with_mapped_cutoff();
    let ok = Ok(Map::new());
    assert_eq!(
        run(
            &mut app,
            r#"{"cmd": "midi_options", "target": "4:cutoff", "mode": "pickup"}"#
        ),
        ok
    );
    let knob = app
        .session
        .controller
        .graph()
        .node(ModuleId(4))
        .unwrap()
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|widget| widget.binds("cutoff"))
        .unwrap();
    let start = cutoff_row(&mut app)["mode"]["edit"]["position"].as_f64().unwrap();
    assert_eq!(app.session.values.get(4, knob).unwrap().ghost, None, "no move yet");

    // Far away on one side: it waits.
    let (far, other) = if start < 0.5 { (127_u8, 0_u8) } else { (0_u8, 127_u8) };
    assert_eq!(
        run(
            &mut app,
            &format!(r#"{{"cmd": "cc", "controller": 21, "value": {far}}}"#)
        ),
        ok
    );
    let row = cutoff_row(&mut app);
    assert_eq!(
        row["mode"]["edit"]["position"].as_f64().unwrap(),
        start,
        "the value stays"
    );
    let ghost = f32::from(far) / 127.0;
    assert_eq!(app.session.values.get(4, knob).unwrap().ghost, Some(ghost));
    assert!(app.session.values.get(4, knob).unwrap().position as f64 == start);

    // Across to the other side: it catches, with no ghost and a new value.
    assert_eq!(
        run(
            &mut app,
            &format!(r#"{{"cmd": "cc", "controller": 21, "value": {other}}}"#)
        ),
        ok
    );
    let row = cutoff_row(&mut app);
    let position = f32::from(other) / 127.0;
    assert_eq!(
        row["mode"]["edit"]["position"].as_f64().unwrap() as f32,
        position,
        "{row}"
    );
    assert_eq!(app.session.values.get(4, knob).unwrap().ghost, None);
    assert_eq!(app.session.values.get(4, knob).unwrap().position, position);
    assert!(
        crate::learn::INTERVAL <= Duration::from_millis(15),
        "the criterion's poll"
    );
}

/// An inspector row draws no ghost mark for a waiting pickup: a row with
/// choice names has no travel, and a number's value box shows its value as
/// text, so the mark stays on the tile's knob (midi-learn.md, Seeing a
/// waiting pickup).
#[test]
fn an_inspector_row_shows_no_ghost() {
    let mut app = app_with_mapped_cutoff();
    let ok = Ok(Map::new());
    let (module, index) = app
        .session
        .controller
        .graph()
        .nodes()
        .find_map(|(id, node)| {
            let index = node
                .descriptor
                .params
                .iter()
                .position(|spec| !spec.options.choices.is_empty() && !spec.is_transient())?;
            (node.descriptor.params[index].normalize(node.params[index]) < 0.5).then_some((id, index))
        })
        .expect("a parameter with choice names, in its lower half");
    app.session
        .controller
        .map_midi_with(
            kudelma_core::MidiControl {
                channel: 0,
                controller: 22,
            },
            module,
            index,
            kudelma_core::MidiMappingOptions {
                mode: kudelma_core::MidiMode::Pickup,
                ..kudelma_core::MidiMappingOptions::DEFAULT
            },
        )
        .unwrap();
    app.commit();
    let select = format!(r#"{{"cmd": "select", "modules": [{}]}}"#, module.0);
    assert_eq!(run(&mut app, &select), ok);
    // One buffer for the engine to take the new mapping, as `cc` waits for.
    assert_eq!(run(&mut app, r#"{"cmd": "cc", "controller": 22, "value": 127}"#), ok);
    assert!(
        app.session.learn.ghosts().shown().contains_key(&(module.0, index)),
        "the pickup is waiting and its hardware moved"
    );
    let row =
        run(&mut app, r#"{"cmd": "snapshot"}"#).unwrap()["snapshot"]["inspector"]["module"]["params"][index].clone();
    assert_eq!(row["mapping_options"]["mode"], json!("Pickup"), "{row}");
    assert!(row["mapping_options"]["ghost"].is_null(), "{row}");

    // A number's row has none either, while the knob's ghost waits.
    let mut app = app_with_mapped_cutoff();
    assert_eq!(
        run(
            &mut app,
            r#"{"cmd": "midi_options", "target": "4:cutoff", "mode": "pickup"}"#
        ),
        ok
    );
    let start = cutoff_row(&mut app)["mode"]["edit"]["position"].as_f64().unwrap();
    let far = if start < 0.5 { 127 } else { 0 };
    assert_eq!(
        run(
            &mut app,
            &format!(r#"{{"cmd": "cc", "controller": 21, "value": {far}}}"#)
        ),
        ok
    );
    let cutoff = param!(filter::SVF, "cutoff").index();
    assert!(
        app.session.learn.ghosts().shown().contains_key(&(4, cutoff)),
        "the knob's ghost waits"
    );
    let row = cutoff_row(&mut app);
    assert_eq!(row["mapping_options"]["mode"], json!("Pickup"), "{row}");
    assert!(row["mapping_options"]["ghost"].is_null(), "{row}");
}

/// `sample` records a knob's live value once per frame (#255): with a
/// held envelope modulating a filter's Resonance, the live dot moves.
/// Then the app asks for no more frames (rule 7).
#[test]
fn sample_follows_a_live_value_frame_by_frame() {
    // The idle engine, run by `run_playing` between frames, so the
    // frame count does not depend on how fast this machine draws. A
    // held envelope stands in for a played note, which needs audio.
    let (mut app, env) = held_envelope();
    let filter = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    let resonance = param!(filter::SVF, "resonance").index();
    let _ = app.send(Message::Modulation(crate::modulation::Message::Assign {
        source: kudelma_core::OutputRef {
            module: ModuleId(env),
            port: 0,
        },
        module: filter.0,
        index: resonance,
    }));

    let line = format!(r#"{{"cmd": "sample", "target": "{}:resonance", "ms": 300}}"#, filter.0);
    let sample = run_playing(&mut app, &line).unwrap();
    assert!(!app.control_waiting());
    let frames = sample["frames"].as_array().unwrap();
    // One entry per test-clock frame inside the 300 ms: at 0, 16.667,
    // and so on up to 283.3 ms. The count does not depend on the machine.
    assert_eq!(frames.len(), 18, "{sample:?}");
    let times: Vec<f64> = frames.iter().map(|f| f["t"].as_f64().unwrap()).collect();
    assert_eq!(times[0], 0.0);
    assert!(times.windows(2).all(|t| t[0] < t[1]), "{times:?}");
    assert!(times.iter().all(|&t| t < 300.0), "{times:?}");
    let live: Vec<f64> = frames.iter().map(|f| f["live"].as_f64().unwrap()).collect();
    assert!(
        live.windows(2).any(|l| l[0] != l[1]),
        "the live value did not move: {live:?}"
    );
    assert!(
        frames.iter().all(|f| f.get("peak").is_none()),
        "only meters have a peak"
    );

    let line = format!(r#"{{"cmd": "sample", "target": "{}:nonsense", "ms": 100}}"#, filter.0);
    let error = run(&mut app, &line).unwrap_err();
    assert!(error.contains("no control, light, or meter `nonsense`"), "{error}");
    let line = format!(r#"{{"cmd": "sample", "target": "{}:resonance", "ms": 0}}"#, filter.0);
    let error = run(&mut app, &line).unwrap_err();
    assert!(error.contains("from 1 to"), "{error}");
    assert!(!app.control_waiting());
}

/// `sample` reads the value it names on a widget with two: `pad_y` gives its
/// own position and no live value, while `pad_x` is modulated and has one.
#[test]
fn sample_reads_the_named_value_of_a_two_value_widget() {
    let (mut app, env) = held_envelope();
    let pad = app.session.controller.add_module(&test_modules::PANEL).unwrap();
    app.session
        .controller
        .set(pad, param!(test_modules::PANEL, "pad_x"), 0.2)
        .unwrap();
    app.commit();
    let node = app.session.controller.graph().node(pad).unwrap();
    let pad_x = param!(test_modules::PANEL, "pad_x").index();
    let y_position = node
        .spec(param!(test_modules::PANEL, "pad_y").index())
        .unwrap()
        .normalize(1_000.0);
    let _ = app.send(Message::Modulation(crate::modulation::Message::Assign {
        source: kudelma_core::OutputRef {
            module: ModuleId(env),
            port: 0,
        },
        module: pad.0,
        index: pad_x,
    }));

    let mut frames = |name: &str| {
        let line = format!(r#"{{"cmd": "sample", "target": "{}:{name}", "ms": 100}}"#, pad.0);
        let sample = run_playing(&mut app, &line).unwrap();
        sample["frames"].as_array().unwrap().clone()
    };
    let x = frames("pad_x");
    assert!(
        x.iter().all(|f| (f["position"].as_f64().unwrap() - 0.2).abs() < 1e-4),
        "{x:?}"
    );
    assert!(x.iter().all(|f| f.get("live").is_some()), "{x:?}");
    let y = frames("pad_y");
    assert!(!y.is_empty());
    assert!(
        y.iter()
            .all(|f| (f["position"].as_f64().unwrap() - f64::from(y_position)).abs() < 1e-4),
        "{y:?}"
    );
    assert!(y.iter().all(|f| f.get("live").is_none()), "{y:?}");
}

/// Removing the sampled module ends the sample with an error, not with
/// the last values it drew, which the value table still holds.
#[test]
fn removing_the_sampled_module_ends_the_sample() {
    let mut app = App::new(crate::Args {
        patch: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron")),
        ..crate::tests::app_args()
    });
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command: Command::Sample {
            target: "4:resonance".to_string(),
            ms: 10_000,
        },
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    let _ = app.send(Message::Control(call));
    for _ in 0..=FRAMES_BEFORE_ANSWER {
        let _ = app.send(Message::ControlFrame(Instant::now()));
    }
    assert!(receiver.try_recv().is_err(), "still sampling");
    let _ = app.send(Message::Canvas(CanvasEvent::Delete(vec![4])));
    let _ = app.send(Message::ControlFrame(Instant::now()));
    let error = receiver.try_recv().unwrap().unwrap_err();
    assert!(error.contains("removed while sampling"), "{error}");
    assert!(!app.control_waiting());
}

/// An idle-engine app with an envelope whose gate is held, so its
/// light and output move. Returns the app and the envelope's ID.
fn held_envelope() -> (App, u32) {
    let mut app = App::new(crate::tests::app_args());
    let gate = app.session.controller.add_module(&math::CONSTANT).unwrap();
    app.session
        .controller
        .set(gate, param!(math::CONSTANT, "value"), 1.0)
        .unwrap();
    let env = app.session.controller.add_module(&env::ENVELOPE).unwrap();
    app.session
        .controller
        .set(env, param!(env::ENVELOPE, "decay"), 0.3)
        .unwrap();
    app.session
        .controller
        .set(env, param!(env::ENVELOPE, "sustain"), 0.2)
        .unwrap();
    app.session
        .controller
        .connect_ports(gate, output!(math::CONSTANT, "out"), env, input!(env::ENVELOPE, "gate"))
        .unwrap();
    app.commit();
    (app, env.0)
}

/// The time between two frames of [`run_playing`]: 60 frames a second,
/// as a window draws.
const TEST_FRAME: Duration = Duration::from_micros(16_667);

/// Runs a command like `run`, and between frames runs the idle engine
/// and hands the app its lights and meter levels, as a playing stream
/// and the window's subscriptions would. A `sample` of a live value, a
/// light, or a meter needs both; the tests have no subscriptions.
///
/// The frames come from a test clock, not the wall clock: each one is
/// [`TEST_FRAME`] after the last, with that much sound run before it.
/// So a `sample` of `ms` milliseconds always records the same number
/// of frames, however busy the machine is (#328).
fn run_playing(app: &mut App, line: &str) -> Answer {
    let command: Command = serde_json::from_str(line).unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command,
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    let _ = app.send(Message::Control(call));
    let sound = (app.session.controller.config().sample_rate * TEST_FRAME.as_secs_f32()).round() as usize;
    let mut now = Instant::now();
    // Enough frames for the longest `sample` in these tests.
    for _ in 0..500 {
        if let Ok(answer) = receiver.try_recv() {
            return answer;
        }
        app.run_engine(sound);
        let _ = app.send(Message::ControlFrame(now));
        now += TEST_FRAME;
    }
    receiver.try_recv().expect("answered")
}

/// An idle-engine app with the test panel module, whose `lit` light shows
/// its `on` parameter, which an 8 Hz LFO moves. Returns the app and the
/// panel module's ID.
fn lit_by_an_lfo() -> (App, u32) {
    let mut app = App::new(crate::tests::app_args());
    let lfo = app.session.controller.add_module(&lfo::LFO).unwrap();
    app.session.controller.set(lfo, param!(lfo::LFO, "rate"), 8.0).unwrap();
    let panel = app.session.controller.add_module(&test_modules::PANEL).unwrap();
    app.session
        .controller
        .assign(
            lfo,
            output!(lfo::LFO, "out"),
            panel,
            param!(test_modules::PANEL, "on"),
            1.0,
        )
        .unwrap();
    app.commit();
    (app, panel.0)
}

/// `sample` records a light: its brightness (`position`) changes while an
/// LFO moves the value behind it.
#[test]
fn sample_records_a_light() {
    let (mut app, panel) = lit_by_an_lfo();
    let line = format!(r#"{{"cmd": "sample", "target": "{panel}:lit", "ms": 400}}"#);
    let sample = run_playing(&mut app, &line).unwrap();
    let frames = sample["frames"].as_array().unwrap();
    assert!(frames.len() >= 2, "{sample:?}");
    let light: Vec<f64> = frames.iter().map(|f| f["position"].as_f64().unwrap()).collect();
    assert!(
        light.windows(2).any(|l| l[0] != l[1]),
        "the light did not change: {light:?}"
    );
    assert!(
        frames.iter().all(|f| f.get("peak").is_none()),
        "only meters have a peak"
    );
}

/// `sample` records a meter on a patch with sound: every entry has a
/// `peak` at or above its `position` (the RMS level).
#[test]
fn sample_records_a_meter() {
    let (mut app, env) = held_envelope();
    let added = run(
        &mut app,
        &format!(r#"{{"cmd": "probe", "from": "{env}:out", "kind": "meter"}}"#),
    )
    .unwrap();
    let meter = added["module"].as_u64().unwrap();
    let line = format!(r#"{{"cmd": "sample", "target": "{meter}:out", "ms": 400}}"#);
    let sample = run_playing(&mut app, &line).unwrap();
    let frames = sample["frames"].as_array().unwrap();
    assert!(frames.len() >= 2, "{sample:?}");
    for frame in frames {
        let position = frame["position"].as_f64().unwrap();
        let peak = frame["peak"].as_f64().unwrap_or_else(|| panic!("no peak: {frame}"));
        assert!(peak >= position, "{frame}");
    }
    assert!(
        frames.iter().any(|f| f["peak"].as_f64().unwrap() > 0.0),
        "the meter saw no sound: {sample:?}"
    );
}

/// Opening a patch ends a running `sample`, even when the new patch has
/// a module with the same ID and widget name (#270).
#[test]
fn opening_a_patch_ends_a_running_sample() {
    let mut app = App::new(crate::Args {
        patch: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron")),
        ..crate::tests::app_args()
    });
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command: Command::Sample {
            target: "4:resonance".to_string(),
            ms: 10_000,
        },
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    let _ = app.send(Message::Control(call));
    for _ in 0..=FRAMES_BEFORE_ANSWER {
        let _ = app.send(Message::ControlFrame(Instant::now()));
    }
    assert!(receiver.try_recv().is_err(), "still sampling");
    // Module 4 of this patch also has a `resonance` control.
    let patch = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron");
    assert!(app.replace(crate::Source::File(&patch)));
    assert_eq!(
        receiver.try_recv().unwrap().unwrap_err(),
        "another patch was opened while sampling"
    );
    assert!(!app.control_waiting());
    // The new patch can be sampled again.
    let sample = run(&mut app, r#"{"cmd": "sample", "target": "4:resonance", "ms": 50}"#).unwrap();
    assert!(!sample["frames"].as_array().unwrap().is_empty());
}

/// The `open` command on a file in the bundled examples folder gives an
/// untitled copy, as File > Open does (`docs/design/files.md`).
#[test]
fn the_open_command_opens_an_example_as_a_copy() {
    let mut app = App::new(crate::tests::app_args());
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches");
    app.run_files.set_examples(Some(examples.clone()));
    let path = examples.join("subtractive.ron");
    let line = serde_json::json!({ "cmd": "open", "path": path }).to_string();
    run(&mut app, &line).unwrap();
    assert!(app.session.document.file().is_none());
    assert_eq!(app.ui_snapshot().title, "subtractive (example) - Kudelma");
}

/// `open` answers once the patch is open, or is not, also when its audio has to be
/// checked first. One that another takes the place of fails.
#[test]
fn the_open_command_answers_after_the_check() {
    use crate::whole_audio::tests::{empty_app, library};

    /// The answer, once frames were shown. Nothing here waits for the engine.
    fn drawn(app: &mut App, receiver: &std::sync::mpsc::Receiver<Answer>) -> Answer {
        for _ in 0..FRAMES_BEFORE_ANSWER {
            let _ = app.send(Message::ControlFrame(Instant::now()));
        }
        receiver.try_recv().expect("answered after drawing")
    }

    let dir = library("control-open");
    let mut app = empty_app(&dir);
    let path = dir.join("Linked.ron");
    let line = serde_json::json!({ "cmd": "open", "path": path }).to_string();
    let loud = crate::audio_data::tests::saved_song(&dir, "Loud.ron");
    let held = crate::dialogs::fake::hold_work();
    let first = start(&mut app, &line);
    let second = start(&mut app, &line);
    assert_eq!(
        first.try_recv(),
        Ok(Err("the open was dropped for something newer".to_string())),
        "a newer one"
    );
    assert!(app.run_held_work(0), "the first one's look");
    assert!(app.run_held_work(0), "the second one's");
    assert!(app.run_held_work(0), "its check");
    drawn(&mut app, &second).unwrap();
    assert_eq!(app.session.document.file(), Some(&*path));

    // One that the player cancels fails.
    let cancelled = start(&mut app, &line);
    assert!(cancelled.try_recv().is_err(), "not yet");
    app.cancel_waiting();
    assert_eq!(cancelled.try_recv(), Ok(Err("the open was cancelled".to_string())));
    while app.run_held_work(0) {}

    // It opens as it was read, whatever its file is by then.
    while app.run_held_work(0) {}
    let third = start(&mut app, &line);
    std::fs::write(&path, "Patch(").unwrap();
    assert!(third.try_recv().is_err(), "not yet");
    while app.run_held_work(0) {}
    drawn(&mut app, &third).unwrap();

    // One with too much audio does not open.
    let open_loud = serde_json::json!({ "cmd": "open", "path": loud }).to_string();
    app.session.audio.store.limits.originals = 1;
    let refused = start(&mut app, &open_loud);
    assert!(refused.try_recv().is_err(), "not yet");
    while app.run_held_work(0) {}
    let why = drawn(&mut app, &refused).unwrap_err();
    let memory = kudelma_host_desktop::audio_file::Limit::Memory.of_opened();
    let said = format!("Could not open \"Loud.ron\": {memory}. The current patch is unchanged.");
    assert_eq!(why, said);
    app.session.audio.store.limits = Default::default();
    // The refusal is a question, as no channel is on in this test. An open
    // is refused while a question is open, so the question is answered first.
    run(&mut app, r#"{"cmd": "toolbar", "button": "ok"}"#).unwrap();
    std::fs::write(&path, "Patch(").unwrap();

    // An item that waits is not this command's. So one that fails answers at once.
    let item = crate::browser::LibraryItem {
        path: dir.join("Outer.ron"),
        library: "Outer.ron".to_string(),
        name: "Outer".to_string(),
        roles: Vec::new(),
        group: false,
    };
    let place = kudelma_canvas::BrowserPlacement::Pointer(kudelma_ui_core::Point::new(0.0, 0.0));
    app.insert_library_item(&item, false, place);
    let _ = app.send(Message::Tick);
    assert_eq!(held.len(), 1, "the item's look");
    let failed = start(&mut app, &line);
    let why = drawn(&mut app, &failed).unwrap_err();
    assert!(why.starts_with("Could not open the patch"), "{why}");
    while app.run_held_work(0) {}
    // The error is a question, as no channel is on in this test.
    run(&mut app, r#"{"cmd": "toolbar", "button": "ok"}"#).unwrap();

    // New takes its place too.
    std::fs::write(&path, crate::audio_data::tests::sampler_host(true, 1)).unwrap();
    let fourth = start(&mut app, &line);
    start(&mut app, r#"{"cmd":"new"}"#);
    assert!(fourth.try_recv().unwrap().is_err());
    drop(held);
}

/// An app whose patch has audio that no file has yet, with work held from here on,
/// and a command that saves it to `Song.ron`.
fn app_with_audio(dir: &TempDir) -> (App, crate::dialogs::fake::HeldWork, String) {
    use crate::audio_data::tests::{app_with_module, kick, load};
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(dir));
    let line = serde_json::json!({ "cmd": "save", "path": dir.join("Song.ron") }).to_string();
    (app, crate::dialogs::fake::hold_work(), line)
}

/// Shows the frames that an answer waits for. Nothing here waits for the engine.
pub(crate) fn show_frames(app: &mut App) {
    for _ in 0..FRAMES_BEFORE_ANSWER {
        let _ = app.send(Message::ControlFrame(Instant::now()));
    }
}

/// `save` answers once the patch is written, or the save failed, also when its audio
/// has to be made first. One that joins a save answers with it.
#[test]
fn the_save_command_answers_when_the_save_has_ended() {
    let dir = TempDir::new("control-save");
    let (mut app, held, line) = app_with_audio(&dir);
    let first = start(&mut app, &line);
    let second = start(&mut app, &line);
    show_frames(&mut app);
    assert!(first.try_recv().is_err() && second.try_recv().is_err(), "not yet");
    assert!(app.run_held_work(0));
    show_frames(&mut app);
    assert!(first.try_recv().unwrap().is_ok() && second.try_recv().unwrap().is_ok());
    assert!(dir.join("Song.ron").is_file());
    drop(held);

    let (mut app, _held, line) = app_with_audio(&dir);
    let third = start(&mut app, &line);
    std::fs::remove_dir_all(dir.join("Song.audio")).unwrap();
    std::fs::write(dir.join("Song.audio"), "in the way").unwrap();
    assert!(app.run_held_work(0));
    show_frames(&mut app);
    let why = third.try_recv().unwrap().unwrap_err();
    assert!(why.starts_with("Could not save \"Song.ron\""), "{why}");
    assert!(!app.run_held_work(0));
}

/// `save_selection` writes the selection as a saved group at a path, with no
/// dialog, and answers once the file and its audio are written. A selection
/// with nothing to save is an error, and so is an empty one
/// (sub-patches.md, Saved groups).
#[test]
fn save_selection_writes_a_group_and_answers_when_written() {
    use crate::audio_data::tests::{app_with_module, kick, load};
    let dir = TempDir::new("control-save-selection");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let path = dir.join("Drum.ron");
    let line = serde_json::json!({ "cmd": "save_selection", "path": path }).to_string();

    let refused = run(&mut app, &line).unwrap_err();
    assert_eq!(refused, "Nothing selected to save");
    let transport = app
        .session
        .controller
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.kind().starts_with(transport::TRANSPORT.id))
        .map(|(id, _)| id.0)
        .expect("a patch has a Transport");
    app.session.selection = [transport].into();
    assert_eq!(run(&mut app, &line).unwrap_err(), crate::library_group::NOTHING_TO_SAVE);
    app.session.selection.clear();
    assert!(!path.exists());

    app.session.selection = [module.0].into();
    let held = crate::dialogs::fake::hold_work();
    let answer = start(&mut app, &line);
    show_frames(&mut app);
    assert!(answer.try_recv().is_err(), "it waits for the audio");
    assert!(app.run_held_work(0));
    show_frames(&mut app);
    assert_eq!(
        answer.try_recv().unwrap(),
        Ok(serde_json::Map::new()),
        "a save answers with no fields"
    );
    drop(held);
    let saved = kudelma_patch::Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(saved.group);
    assert_eq!(saved.metadata.name, "Drum");
    assert!(dir.join("Drum.audio").is_dir(), "the audio is beside the file");
}

/// A group save to the path of a sub-patch save that waits for its audio is
/// asked again as it is written: the sub-patch is there by then, so the
/// group is refused and the sub-patch stays (sub-patches.md, Saved groups).
#[test]
fn a_group_queued_behind_a_sub_patch_save_does_not_replace_it() {
    use crate::audio_data::tests::{app_with_module, kick, load};
    let dir = TempDir::new("control-queued-group");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    app.session.selection = [module.0].into();
    app.make_subpatch();
    let instance = *app.session.selection.iter().next().unwrap();
    let path = dir.join("Pad.ron");
    let held = crate::dialogs::fake::hold_work();
    crate::files::fake::answer_save(Some(path.clone()));
    let _ = app.send(Message::SaveToLibrary(instance));
    assert!(!path.exists(), "the sub-patch save waits: {}", app.alerts.status());
    let line = serde_json::json!({ "cmd": "save_selection", "path": path }).to_string();
    let answer = start(&mut app, &line);
    show_frames(&mut app);
    for _ in 0..8 {
        if crate::dialogs::fake::held_work() == 0 {
            break;
        }
        assert!(app.run_held_work(0));
        show_frames(&mut app);
    }
    drop(held);
    show_frames(&mut app);
    let why = answer.try_recv().unwrap().unwrap_err();
    assert!(
        why.ends_with("Pad.ron already exists and is not a saved group. Choose another name."),
        "{why}"
    );
    let saved = kudelma_patch::Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(!saved.group, "the sub-patch is still there");
}

/// At most 16 commands wait for one save. One more fails, and the others are answered.
#[test]
fn at_most_sixteen_commands_wait_for_a_save() {
    let dir = TempDir::new("control-save-many");
    let (mut app, _held, line) = app_with_audio(&dir);
    let calls: Vec<_> = (0..16).map(|_| start(&mut app, &line)).collect();
    let refused = start(&mut app, &line);
    let why = "16 commands wait for this save already".to_string();
    assert_eq!(refused.try_recv(), Ok(Err(why)));
    assert!(app.run_held_work(0));
    show_frames(&mut app);
    assert!(calls.iter().all(|call| call.try_recv().unwrap().is_ok()));
}

/// `save` fails at once during a drag, which a script can then release.
#[test]
fn the_save_command_fails_during_a_drag() {
    use kudelma_canvas::CanvasEvent;
    let dir = TempDir::new("control-save-drag");
    let (mut app, held, line) = app_with_audio(&dir);
    let _ = app.send(Message::Canvas(CanvasEvent::GestureStart));
    let refused = start(&mut app, &line);
    assert_eq!(refused.try_recv(), Ok(Err("cannot save during a drag".to_string())));
    assert_eq!(held.len(), 0);

    let _ = app.send(Message::Canvas(CanvasEvent::GestureEnd));
    let saved = start(&mut app, &line);
    assert!(app.run_held_work(0));
    show_frames(&mut app);
    assert!(saved.try_recv().unwrap().is_ok());
}

/// So does `open`, which would wait for the drag.
#[test]
fn the_open_command_fails_during_a_drag() {
    use kudelma_canvas::CanvasEvent;
    let dir = TempDir::new("control-open-drag");
    let path = crate::audio_data::tests::saved_song(&dir, "Song.ron");
    let line = serde_json::json!({ "cmd": "open", "path": path }).to_string();
    let mut app = crate::audio_data::tests::app_with_module().0;
    let _ = app.send(Message::Canvas(CanvasEvent::GestureStart));
    let refused = start(&mut app, &line);
    assert_eq!(refused.try_recv(), Ok(Err("cannot open during a drag".to_string())));
    assert!(!app.checks.open_waits());

    let _ = app.send(Message::Canvas(CanvasEvent::GestureEnd));
    let opened = start(&mut app, &line);
    let _ = app.send(Message::Tick);
    show_frames(&mut app);
    assert!(opened.try_recv().unwrap().is_ok());
    assert_eq!(app.session.document.file(), Some(&*path));
}

/// A question of the player's refuses `open`, as it does other commands: the script must
/// answer it first.
#[test]
fn the_open_command_fails_while_a_question_is_open() {
    let dir = TempDir::new("control-open-question");
    let plain = dir.join("Plain.ron");
    std::fs::write(&plain, "Patch(version: 1)").unwrap();
    let song = crate::audio_data::tests::saved_song(&dir, "Song.ron");
    for path in [plain, song] {
        let mut app = crate::audio_data::tests::app_with_module().0;
        let question = crate::question::Question::discard("Mine".to_string(), crate::question::AfterDiscard::New);
        let error = question_open_error(&question);
        app.overlays.ask(question);
        let refused = run(
            &mut app,
            &serde_json::json!({ "cmd": "open", "path": path }).to_string(),
        );
        assert_eq!(refused, Err(error));
        assert!(!app.checks.open_waits());
        run(&mut app, r#"{"cmd": "toolbar", "button": "cancel"}"#).unwrap();
        let opened = start(
            &mut app,
            &serde_json::json!({ "cmd": "open", "path": path }).to_string(),
        );
        let _ = app.send(Message::Tick);
        show_frames(&mut app);
        let answer = opened.try_recv().unwrap().unwrap();
        assert_eq!(answer, fields(serde_json::json!({ "opened": true })));
        assert_eq!(app.session.document.file(), Some(&*path));
    }
}

/// `open` of a patch past a limit fails with the words for opening, asks nothing, and
/// leaves the old patch.
#[test]
fn the_open_command_refuses_too_much_audio() {
    let dir = TempDir::new("control-open-refuses");
    let path = crate::audio_data::tests::saved_song(&dir, "Song.ron");
    let line = serde_json::json!({ "cmd": "open", "path": path }).to_string();
    let (mut app, _) = crate::audio_data::tests::app_with_module();
    app.control.push(Listener::Script(PathBuf::from("unused")));
    app.session.audio.store.limits.files = 1;
    let before = app.session.id;
    let asked = start(&mut app, &line);
    let _ = app.send(Message::Tick);
    show_frames(&mut app);
    let refused = asked.try_recv().unwrap().unwrap_err();
    let why = kudelma_host_desktop::audio_file::Limit::Files.of_opened();
    assert_eq!(
        refused,
        format!("Could not open \"Song.ron\": {why}. The current patch is unchanged.")
    );
    assert!(app.overlays.question.is_none());
    assert_eq!(app.session.id, before);
}

/// `open` waits longer for the app than other commands do, and ends at its own limit.
#[test]
fn commands_that_open_wait_longer() {
    let commands = [
        (r#"{"cmd": "open", "path": "a.ron"}"#, 90),
        (r#"{"cmd": "toolbar", "button": "cancel"}"#, 60),
        (r#"{"cmd": "snapshot"}"#, 60),
    ];
    let (outlet, inlet) = crate::watcher::channel::<Call>(8);
    let small = Waits {
        open: Duration::from_millis(1),
        other: Duration::from_secs(600),
    };
    for (line, seconds) in commands {
        let command: Command = serde_json::from_str(line).unwrap();
        assert_eq!(Waits::REAL.of(&command).as_secs(), seconds, "{line}");
        if seconds == 90 {
            let answer = send(command, &outlet, small);
            assert_eq!(answer, Err("the app did not answer".to_string()), "{line}");
        }
    }
    drop(inlet);
}

/// `new`, `open`, and `quit` stop a save that a button started, and leave nothing of
/// it.
#[test]
fn commands_that_drop_the_patch_stop_its_save() {
    let dir = TempDir::new("control-stop");
    std::fs::write(dir.join("Choir.ron"), "Patch(version: 1)").unwrap();
    let open = serde_json::json!({ "cmd": "open", "path": dir.join("Choir.ron") }).to_string();
    for line in [r#"{"cmd":"new"}"#, &open, r#"{"cmd":"quit"}"#] {
        let (mut app, _held, save) = app_with_audio(&dir);
        let _ = app.begin_save(crate::saving::Target::known(dir.join("Song.ron")), None);
        // Its command, when it was one, has an answer too.
        let saving = start(&mut app, &save);
        let _ = start(&mut app, line);
        assert_eq!(saving.try_recv(), Ok(Err("the save was stopped".to_string())), "{line}");
        while app.run_held_work(0) {}
        assert!(!dir.join("Song.ron").exists(), "{line}");
        assert!(!dir.join("Song.audio").exists(), "{line}");
        assert_eq!(app.alerts.status().find("Saving"), None, "{line}");
    }
}

/// `quit` stops a save to the library too. `new` does not.
#[test]
fn only_quit_stops_a_save_to_the_library() {
    let dir = TempDir::new("control-library");
    for (line, kept) in [(r#"{"cmd":"new"}"#, true), (r#"{"cmd":"quit"}"#, false)] {
        let (mut app, _held, _) = app_with_audio(&dir);
        let file = app.current_patch();
        let target = crate::saving::Target::known(dir.join("library/Voice.ron"));
        assert!(app.save_library_file(file, target, "Voice".to_string()));
        let _ = start(&mut app, line);
        while app.run_held_work(0) {}
        assert_eq!(dir.join("library/Voice.ron").exists(), kept, "{line}");
        assert_eq!(dir.join("library/Voice.audio").exists(), kept, "{line}");
        let _ = std::fs::remove_dir_all(dir.join("library"));
    }
}

/// `panic` and `toolbar` with `button: "panic"` run panic, also with no
/// audio device (panic.md, rule 4).
#[test]
fn the_panic_command_and_button_run_panic() {
    let mut app = App::new(crate::tests::app_args());
    let ok = Ok(Map::new());
    assert_eq!(run(&mut app, r#"{"cmd": "panic"}"#), ok);
    assert!(app.alerts.status().starts_with("Panic"), "{}", app.alerts.status());
    app.alerts.say(String::new());
    assert_eq!(run(&mut app, r#"{"cmd": "toolbar", "button": "panic"}"#), ok);
    assert!(app.alerts.status().starts_with("Panic"), "{}", app.alerts.status());
}

/// `toolbar` presses Undo while an arrow edit is released, as a click can:
/// the edit is not a step yet, but Undo closes the group first.
#[test]
fn toolbar_undo_works_while_an_arrow_group_is_released() {
    let mut app = App::new(crate::tests::app_args());
    assert!(run(&mut app, r#"{"cmd": "toolbar", "button": "undo"}"#).is_err());
    app.session.edits.set_arrow_group(crate::edits::ArrowGroup::Released {
        due: std::time::Instant::now() + std::time::Duration::from_secs(60),
    });
    assert!(run(&mut app, r#"{"cmd": "toolbar", "button": "undo"}"#).is_ok());
    assert_eq!(app.session.edits.arrow_group(), crate::edits::ArrowGroup::Closed);
}

/// `toolbar` refuses Undo and Redo while an arrow key is held, as the
/// disabled buttons do, and says an edit is in progress.
#[test]
fn toolbar_refuses_undo_while_an_arrow_is_held() {
    let mut app = App::new(crate::tests::app_args());
    app.arrow_event(crate::edits::ArrowEvent::Step(std::time::Instant::now()));
    assert_eq!(app.session.edits.arrow_group(), crate::edits::ArrowGroup::Held);
    for name in ["undo", "redo"] {
        let error = run(&mut app, &format!(r#"{{"cmd": "toolbar", "button": "{name}"}}"#)).unwrap_err();
        assert!(error.contains("an edit is in progress"), "{name}: {error}");
    }
}

/// `toolbar` refuses what a click could not do: dialogs (rule 9),
/// disabled buttons, and unknown names.
#[test]
fn toolbar_refuses_dialogs_disabled_buttons_and_unknown_names() {
    // No audio: Hold note is disabled. Nothing done yet: nor are Undo
    // and Redo.
    let mut app = App::new(crate::tests::app_args());
    for name in ["open", "save", "save-as"] {
        let error = run(&mut app, &format!(r#"{{"cmd": "toolbar", "button": "{name}"}}"#)).unwrap_err();
        assert!(error.contains("opens a dialog"), "{name}: {error}");
    }
    for (name, reason) in [
        ("hold", "Hold note is disabled"),
        ("undo", "nothing to undo"),
        ("redo", "nothing to redo"),
    ] {
        let error = run(&mut app, &format!(r#"{{"cmd": "toolbar", "button": "{name}"}}"#)).unwrap_err();
        assert!(error.contains(reason), "{name}: {error}");
    }
    let error = run(&mut app, r#"{"cmd": "toolbar", "button": "MIDI learn"}"#).unwrap_err();
    assert!(
        error.contains("buttons: new, learn, hold, panic, undo, redo"),
        "{error}"
    );
    let error = run(&mut app, r#"{"cmd": "toolbar", "button": "add"}"#).unwrap_err();
    assert!(error.contains("`add` command"), "{error}");
}

/// Every button the script can press has the same availability as the view,
/// with no history, during an edit, and on either side of an undo.
#[test]
fn toolbar_commands_follow_the_visible_button_model() {
    let assert_matches_view = |app: &App| {
        let toolbar = app.toolbar_model();
        for name in super::resolve::BUTTONS {
            let model_name = if name == "learn" { "midi_learn" } else { name };
            let button = toolbar.buttons.iter().find(|button| button.name == model_name).unwrap();
            let press = super::resolve::press_message(app, name);
            assert_eq!(press.is_ok(), button.enabled, "{name}");
            assert_eq!(press.err().as_deref(), button.disabled, "{name}");
        }
    };
    let mut app = crate::tests::app();
    assert_matches_view(&app);
    app.arrow_event(crate::edits::ArrowEvent::Step(std::time::Instant::now()));
    assert_matches_view(&app);
    app.end_gesture();
    let module = app.session.controller.add_module(&filter::SVF).unwrap().0;
    app.commit();
    app.edit(|app| app.set_param(module, 0, 0.25));
    assert_matches_view(&app);
    app.undo();
    assert_matches_view(&app);
}

/// A command waiting to be drawn keeps its answer when another patch
/// is opened before the frame comes.
#[test]
fn opening_a_patch_keeps_waiting_answers() {
    let mut app = App::new(crate::tests::app_args());
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command: Command::Select { modules: Vec::new() },
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    let _ = app.send(Message::Control(call));
    assert!(app.control_waiting());
    let patch = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/sine.ron");
    assert!(app.replace(crate::Source::File(&patch)));
    for _ in 0..FRAMES_BEFORE_ANSWER {
        let _ = app.send(Message::ControlFrame(Instant::now()));
    }
    assert_eq!(receiver.try_recv(), Ok(Ok(Map::new())));
}

/// `locate` finds a control, a port, and a text where the headless UI
/// harness finds them.
#[test]
fn locate_agrees_with_the_ui_harness() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let found = Found {
        canvas: Some(ui.canvas()),
        places: crate::places::Places::default(),
        ours: None,
    };
    // The two sides round differently, so allow a tiny difference.
    let near = |a: Point, b: Point| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01;
    let knob = locate(ui.app(), "4:cutoff", &found).unwrap();
    assert!(near(knob.center(), ui.control(4, "cutoff")));
    let out = locate(ui.app(), "8:out", &found).unwrap();
    assert!(near(out.center(), ui.output(8, "out")));
    let input = locate(ui.app(), "9:in", &found).unwrap();
    assert!(near(input.center(), ui.input(9, "in")));
    let tile = locate(ui.app(), "4", &found).unwrap();
    assert!(tile.contains(knob.center()));
    assert!(locate(ui.app(), "4:nonsense", &found).is_err());
    let text = Found {
        ours: Some(Rect::new(Point::new(1.0, 2.0), kudelma_ui_core::Size::new(3.0, 4.0))),
        ..found
    };
    assert_eq!(locate(ui.app(), "Cutoff", &text).unwrap().x, 1.0);
    assert!(locate(ui.app(), "Cutoff", &Found::default()).is_err());
}

/// The subtractive patch in the headless UI harness, with the control
/// channel's pointer on, and the filter envelope (5) assigned to the
/// filter's Resonance, so its output has a badge and the knob a range
/// arc.
fn pointer_ui() -> crate::ui_test::Ui {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().pointer = crate::pointer::Pointer::new(true);
    let resonance = param!(filter::SVF, "resonance").index();
    let _ = ui
        .app_mut()
        .send(Message::Modulation(crate::modulation::Message::Assign {
            source: kudelma_core::OutputRef {
                module: ModuleId(5),
                port: 0,
            },
            module: 4,
            index: resonance,
        }));
    ui.redraw();
    ui
}

/// Runs a command on the harness's app as the window would: each frame
/// redraws the view, where pointer and key events go in, then counts a
/// control frame.
fn run_ui(ui: &mut crate::ui_test::Ui, line: &str) -> Answer {
    drive(ui, line).0
}

/// Runs a command as the app does: its tasks run, and so do the tasks of each
/// frame, where a step can start. Returns the answer and every message applied.
fn drive(ui: &mut crate::ui_test::Ui, line: &str) -> (Answer, Vec<Message>) {
    let command: Command = serde_json::from_str(line).unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command,
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    let mut messages = ui.deliver(Message::Control(call));
    for _ in 0..200 {
        if let Ok(answer) = receiver.try_recv() {
            return (answer, messages);
        }
        messages.extend(ui.redraw());
        let now = ui.now();
        messages.extend(ui.deliver(Message::ControlFrame(now)));
    }
    (receiver.try_recv().expect("answered after drawing"), messages)
}

/// #579: a script reads the typed field from the `snapshot` reply.
#[test]
fn a_script_reads_the_typed_field_from_the_snapshot() {
    let mut ui = typing_ui();
    let id = ui.app_mut().session.controller.add_module(&filter::SVF).unwrap();
    ui.app_mut().commit();
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::SelectModule(id.0)));
    ui.redraw();
    // The Multimode Filter's tile is tall with its face: its knob may be below the view.
    ui.centre_on(id.0);
    ui.redraw();
    let at = ui.control(id.0, "cutoff");
    ui.move_to(at);
    ui.press();
    ui.release();
    run_ui(&mut ui, r#"{"cmd": "key", "key": "4"}"#).unwrap();
    let snapshot = run_ui(&mut ui, r#"{"cmd": "snapshot"}"#).unwrap();
    let field = &snapshot["snapshot"]["typed_field"];
    assert_eq!(field["target"], format!("{}:cutoff", id.0));
    assert_eq!(field["text"], "4");
    assert!(field["reason"].is_null());
}

/// The snapshot's `pointer` field.
fn pointer_of(ui: &mut crate::ui_test::Ui) -> Value {
    run_ui(ui, r#"{"cmd": "snapshot"}"#).unwrap()["snapshot"]["pointer"].clone()
}

/// A script hovers a step grid by its slot's name, and the snapshot names
/// what is under the pointer with a name that finds the grid again: the
/// Rows grid's slot is `length`, as its knob's parameter is, so it is
/// `data:length` (control-channel.md, rule 10).
#[test]
fn a_script_hovers_a_step_grid_by_its_slot() {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.sequence@1")])"#;
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app_with_text(text));
    ui.app_mut().pointer = crate::pointer::Pointer::new(true);
    // The whole tile is in view, every grid of it.
    ui.resize(1800.0, 1400.0);
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    run_ui(&mut ui, r#"{"cmd": "hover", "target": "1:data:length"}"#).unwrap();
    assert_eq!(
        pointer_of(&mut ui)["hover"],
        json!({"kind": "display", "target": "1:data:length"})
    );
}

/// #251: hover an output, pin its badge, press Escape. The snapshot
/// shows each step, and the reply gives the pointer position.
#[test]
fn a_script_hovers_pins_a_badge_and_unpins_it_with_escape() {
    let mut ui = pointer_ui();
    let reply = run_ui(&mut ui, r#"{"cmd": "hover", "target": "5:out"}"#).unwrap();
    let out = ui.output(5, "out");
    assert!((reply["x"].as_f64().unwrap() as f32 - out.x).abs() < 0.01, "{reply:?}");
    let pointer = pointer_of(&mut ui);
    assert_eq!(
        pointer["hover"],
        json!({"kind": "output", "target": "5:out"}),
        "{pointer}"
    );
    assert_eq!(pointer["pinned"], Value::Null);
    assert_eq!(pointer["buttons"], json!([]));

    run_ui(&mut ui, r#"{"cmd": "hover", "target": "5:badge:out"}"#).unwrap();
    assert_eq!(
        pointer_of(&mut ui)["hover"],
        json!({"kind": "badge", "target": "5:badge:out"})
    );
    run_ui(&mut ui, r#"{"cmd": "press"}"#).unwrap();
    assert_eq!(pointer_of(&mut ui)["buttons"], json!(["left"]));
    run_ui(&mut ui, r#"{"cmd": "release"}"#).unwrap();
    let pointer = pointer_of(&mut ui);
    assert_eq!(pointer["pinned"], json!("5:out"), "{pointer}");
    assert_eq!(pointer["buttons"], json!([]));

    assert_eq!(run_ui(&mut ui, r#"{"cmd": "key", "key": "escape"}"#), Ok(Map::new()));
    assert_eq!(pointer_of(&mut ui)["pinned"], Value::Null, "Escape unpinned the badge");
    assert!(!ui.app().control_waiting(), "no frames asked for once done (rule 7)");
    assert!(!ui.app().pointer.waiting());
}

/// #251, as in #217: a drag on a knob's range arc, with Shift, changes
/// the assignment's depth, not the knob, as one undo step.
#[test]
fn a_script_drags_a_range_arc() {
    let mut ui = pointer_ui();
    let depth = |ui: &crate::ui_test::Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .assignments()
            .next()
            .unwrap()
            .1
            .depth
    };
    let resonance = |ui: &crate::ui_test::Ui| ui.app().session.controller.graph().node(ModuleId(4)).unwrap().params[1];
    let (before, value) = (depth(&ui), resonance(&ui));
    // On the depth ring beside the knob.
    let index = param!(filter::SVF, "resonance").index();
    let widget = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(4))
        .unwrap()
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("resonance"))
        .unwrap();
    assert_eq!(index, 1);
    let rect = ui.app().session.scene.module(4).unwrap().widget_bounds(widget).unwrap();
    let (centre, radius) = kudelma_canvas::knob_range_ring(rect, &kudelma_style::DARK);
    let ring = Point::new(centre.x + radius, centre.y);
    let from = ui.canvas().to_window(ring);
    let line = format!(
        r#"{{"cmd": "drag", "from": [{}, {}], "to": [{}, {}], "steps": 6, "modifiers": ["shift"]}}"#,
        from.x,
        from.y,
        from.x,
        from.y - 60.0
    );
    let reply = run_ui(&mut ui, &line).unwrap();
    assert!((reply["y"].as_f64().unwrap() as f32 - (from.y - 60.0)).abs() < 0.01);
    assert_ne!(depth(&ui), before, "the drag changed the depth");
    assert_eq!(resonance(&ui), value, "and not the knob");
    run_ui(&mut ui, r#"{"cmd": "undo"}"#).unwrap();
    assert_eq!(depth(&ui), before, "one undo step");
}

/// A drag from an output to a tile control makes an assignment, and one
/// undo takes it back. During the drag the snapshot shows the wire.
#[test]
fn a_script_drags_an_output_onto_a_control() {
    let mut ui = pointer_ui();
    let count = |ui: &crate::ui_test::Ui| ui.app().session.controller.graph().assignments().count();
    let before = count(&ui);
    run_ui(&mut ui, r#"{"cmd": "press", "target": "7:out"}"#).unwrap();
    run_ui(&mut ui, r#"{"cmd": "hover", "target": "4:cutoff"}"#).unwrap();
    let pointer = pointer_of(&mut ui);
    assert_eq!(
        pointer["drag"],
        json!({"kind": "wire", "from": "7:out", "pulled": false}),
        "{pointer}"
    );
    assert_eq!(pointer["hover"], json!({"kind": "control", "target": "4:cutoff"}));
    run_ui(&mut ui, r#"{"cmd": "release"}"#).unwrap();
    assert_eq!(count(&ui), before + 1, "the drop made an assignment");
    assert_eq!(pointer_of(&mut ui)["drag"], Value::Null);

    run_ui(&mut ui, r#"{"cmd": "undo"}"#).unwrap();
    assert_eq!(count(&ui), before);
    // The same in one command.
    run_ui(&mut ui, r#"{"cmd": "drag", "from": "7:out", "to": "4:cutoff"}"#).unwrap();
    assert_eq!(count(&ui), before + 1);
}

/// A script can target an inspector parameter by its window coordinates
/// and reaches the same assignment and undo path as a real pointer.
#[test]
fn a_script_drags_an_output_onto_an_inspector_row() {
    let mut ui = pointer_ui();
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::SelectModule(4)));
    ui.redraw();
    let row = ui.text("Cutoff").expect("inspector Cutoff row").center();
    let before = ui.app().session.controller.graph().assignments().count();
    let command = serde_json::json!({"cmd": "drag", "from": "7:out", "to": [row.x, row.y]}).to_string();
    run_ui(&mut ui, &command).unwrap();
    assert_eq!(ui.app().session.controller.graph().assignments().count(), before + 1);
    run_ui(&mut ui, r#"{"cmd": "undo"}"#).unwrap();
    assert_eq!(ui.app().session.controller.graph().assignments().count(), before);
}

/// A real button let go while a script drag runs: the drag
/// goes on undisturbed, the release is not lost, and nothing reads as
/// held afterwards. Then a real pointer move takes over from the
/// script's pointer.
#[test]
fn a_real_release_during_a_script_drag_is_not_lost() {
    let mut ui = pointer_ui();
    // The real button goes down before the script starts.
    ui.press();
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command: serde_json::from_str(r#"{"cmd": "drag", "from": "4:cutoff", "to": "4:resonance", "steps": 8}"#)
            .unwrap(),
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    let _ = ui.deliver(Message::Control(call));
    // The press, then two moves.
    for _ in 0..3 {
        ui.redraw();
    }
    assert!(ui.app().pointer.waiting(), "the drag is still going in");
    ui.release();
    let mut answer = None;
    for _ in 0..50 {
        ui.redraw();
        let ui_now = ui.now();
        let _ = ui.app_mut().send(Message::ControlFrame(ui_now));
        if let Ok(a) = receiver.try_recv() {
            answer = Some(a);
            break;
        }
    }
    assert!(answer.expect("answered").is_ok());
    let pointer = pointer_of(&mut ui);
    assert_eq!(pointer["buttons"], json!([]), "{pointer}");
    assert_eq!(pointer["drag"], Value::Null, "{pointer}");

    // A real move takes over: the snapshot follows the real pointer.
    let canvas = ui.canvas();
    let real = Point::new(canvas.bounds.x + 5.0, canvas.bounds.y + 5.0);
    ui.move_to(real);
    ui.redraw();
    let pointer = pointer_of(&mut ui);
    assert_eq!(
        (pointer["x"].as_f64(), pointer["y"].as_f64()),
        (Some(real.x as f64), Some(real.y as f64))
    );
}

/// A capture is saved whole, or cut to an area that is reported in
/// logical pixels. An area outside the window, or no window, is an
/// error.
#[test]
fn a_capture_is_saved_whole_or_cut_to_an_area() {
    let dir = TempDir::new("control-shot");
    let path = dir.join("shot.png");
    let shot = || Ok(kudelma_ui::effect::Image::new(40, 20, 2.0, vec![255u8; 40 * 20 * 4]).unwrap());
    let whole = save_screenshot(shot(), &path, None).unwrap();
    assert_eq!(
        (whole["width"].clone(), whole["height"].clone()),
        (json!(40), json!(20))
    );
    assert!(whole.get("area").is_none());
    let area = Rect::new(Point::new(2.0, 1.0), kudelma_ui_core::Size::new(5.0, 4.0));
    let cut = save_screenshot(shot(), &path, Some(area)).unwrap();
    assert_eq!((cut["width"].clone(), cut["height"].clone()), (json!(10), json!(8)));
    assert_eq!(cut["area"], json!({"x": 2.0, "y": 1.0, "width": 5.0, "height": 4.0}));
    let outside = Rect::new(Point::new(100.0, 0.0), kudelma_ui_core::Size::new(5.0, 4.0));
    assert!(
        save_screenshot(shot(), &path, Some(outside))
            .unwrap_err()
            .contains("outside the window")
    );
    assert!(
        save_screenshot(Err(kudelma_ui::effect::NoGpu), &path, None)
            .unwrap_err()
            .contains("no window")
    );
}

/// After the window is searched: `locate` answers, and a `screenshot`
/// of a target that is not there answers with the error at once.
#[test]
fn a_search_answers_locate_and_refuses_a_missing_screenshot_target() {
    let mut ui = pointer_ui();
    let found = Found {
        canvas: Some(ui.canvas()),
        places: crate::places::Places::default(),
        ours: None,
    };
    let ask = |ui: &mut crate::ui_test::Ui, target: &str, then: AfterSearch| {
        let (sender, receiver) = std::sync::mpsc::channel();
        let call = Call {
            command: Command::Snapshot,
            reply: Reply(Arc::new(Mutex::new(Some(sender)))),
        };
        ui.app_mut().located(call, target, &found, then);
        receiver.try_recv()
    };
    let answer = ask(&mut ui, "4:cutoff", AfterSearch::Locate).unwrap().unwrap();
    assert!(answer["width"].as_f64().unwrap() > 0.0);
    // A folder of its own, so no test writes into the crate.
    let dir = TempDir::new("control-locate-shot");
    let then = AfterSearch::Screenshot {
        path: dir.join("unused.png"),
        margin: 4.0,
    };
    let error = ask(&mut ui, "4:nope", then.clone()).unwrap().unwrap_err();
    assert!(error.contains("`nope`"), "{error}");
    // A target that is there waits for the window capture.
    assert!(ask(&mut ui, "4:cutoff", then).is_err(), "not answered yet");
    // A search reads what the window shows now and answers on the next
    // turn, where a part of the runtime's own waits for its layout. A turn
    // of the window's first, since `pointer_ui` set up through `App::send`,
    // which has no window.
    let _ = ui.deliver(Message::Tick);
    ui.app_mut().posted.clear();
    search(
        ui.app_mut(),
        Call {
            command: Command::Snapshot,
            reply: Reply(Arc::new(Mutex::new(None))),
        },
        "4".to_string(),
        AfterSearch::Locate,
    );
    assert!(matches!(
        ui.app().posted.as_slice(),
        [Message::Located { target, .. }] if target == "4"
    ));
}

/// The snapshot names a tile under a light, a knob turn, a tile move,
/// and a pan.
#[test]
fn the_snapshot_names_what_the_pointer_is_on_and_does() {
    let mut ui = pointer_ui();
    let memory = ui.app_mut().session.controller.add_module(&logic::MEMORY).unwrap().0;
    ui.app_mut().session.positions.insert(memory, (600.0, 0.0));
    ui.app_mut().commit();
    ui.redraw();
    run_ui(&mut ui, &format!(r#"{{"cmd": "hover", "target": "{memory}:state"}}"#)).unwrap();
    // The canvas hits a light as part of its tile.
    assert_eq!(
        pointer_of(&mut ui)["hover"],
        json!({"kind": "tile", "target": memory.to_string()})
    );
    run_ui(&mut ui, r#"{"cmd": "press", "target": "4:cutoff"}"#).unwrap();
    assert_eq!(
        pointer_of(&mut ui)["drag"],
        json!({"kind": "knob", "target": "4:cutoff"})
    );
    run_ui(&mut ui, r#"{"cmd": "release"}"#).unwrap();
    let tile = ui.app().session.scene.module(4).unwrap().bounds();
    let title = ui
        .canvas()
        .to_window(Point::new(tile.x + tile.width * 0.5, tile.y + 6.0));
    run_ui(
        &mut ui,
        &format!(r#"{{"cmd": "hover", "x": {}, "y": {}}}"#, title.x, title.y),
    )
    .unwrap();
    assert_eq!(pointer_of(&mut ui)["hover"], json!({"kind": "tile", "target": "4"}));
    run_ui(&mut ui, r#"{"cmd": "press"}"#).unwrap();
    assert_eq!(pointer_of(&mut ui)["drag"], json!({"kind": "move", "modules": [4]}));
    run_ui(&mut ui, r#"{"cmd": "release"}"#).unwrap();
    run_ui(&mut ui, r#"{"cmd": "press", "button": "middle"}"#).unwrap();
    assert_eq!(pointer_of(&mut ui)["drag"], json!({"kind": "pan"}));
    run_ui(&mut ui, r#"{"cmd": "release", "button": "middle"}"#).unwrap();
}

/// Pointer commands that cannot run say why.
#[test]
fn more_pointer_commands_are_refused() {
    let mut ui = pointer_ui();
    for (line, why) in [
        (r#"{"cmd": "release"}"#, "not in the window yet"),
        (r#"{"cmd": "scroll", "dy": 1}"#, "not in the window yet"),
        (r#"{"cmd": "hover"}"#, "give `target`"),
        (
            r#"{"cmd": "drag", "from": "4:cutoff", "to": "4:resonance", "steps": 0}"#,
            "from 1 to",
        ),
        (
            r#"{"cmd": "drag", "from": [1], "to": "4:resonance"}"#,
            "`from` is a target",
        ),
        (
            r#"{"cmd": "drag", "from": ["a", "b"], "to": "4:resonance"}"#,
            "`from` is a target",
        ),
        (
            r#"{"cmd": "scroll", "target": "4", "dy": 1, "modifiers": ["hyper"]}"#,
            "unknown modifier",
        ),
        (r#"{"cmd": "press", "button": "learn"}"#, "unknown mouse button"),
        (r#"{"cmd": "key", "key": "hyper"}"#, "unknown key"),
    ] {
        let error = run_ui(&mut ui, line).unwrap_err();
        assert!(error.contains(why), "{line}: {error}");
    }
    // With Shift, a press and release on a toggle-free spot work, and
    // the modifiers are let go after.
    run_ui(&mut ui, r#"{"cmd": "press", "x": 5, "y": 300, "modifiers": ["shift"]}"#).unwrap();
    run_ui(&mut ui, r#"{"cmd": "release", "button": "left", "x": 5, "y": 300}"#).unwrap();
    run_ui(&mut ui, r#"{"cmd": "press", "button": "right", "target": "4"}"#).unwrap();
    assert_eq!(pointer_of(&mut ui)["buttons"], json!(["right"]));
    run_ui(&mut ui, r#"{"cmd": "release", "button": "right"}"#).unwrap();
    run_ui(&mut ui, r#"{"cmd": "scroll", "dy": -1, "dx": 1}"#).unwrap();
}

/// With the browser open, a key goes to it as its key subscription
/// sends it, and the stats bar draws the clock with `--fake-audio`.
#[test]
fn keys_reach_the_open_browser_and_the_bar_draws_the_clock() {
    let app = App::new(crate::Args {
        patch: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron")),
        fake_audio: true,
        no_audio: false,
        ..crate::tests::app_args()
    });
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.app_mut().pointer = crate::pointer::Pointer::new(true);
    assert!(
        ui.text("no device (clock) at 48000 Hz").is_some(),
        "the bar shows the clock"
    );
    let _ = ui.app_mut().send(Message::OpenBrowser);
    ui.redraw();
    assert!(ui.app().overlays.browser().is_some());
    run_ui(&mut ui, r#"{"cmd": "key", "key": "escape"}"#).unwrap();
    assert!(ui.app().overlays.browser().is_none(), "Escape closed the browser");
}

/// Runs a `type` command as the app does: the window reports whether a text
/// field has focus, and then the keys go in, one frame at a time.
fn run_type(ui: &mut crate::ui_test::Ui, text: &str) -> Answer {
    let line = serde_json::json!({"cmd": "type", "text": text}).to_string();
    run_ui(ui, &line)
}

/// An app with the script's pointer on, for typing tests.
fn typing_ui() -> crate::ui_test::Ui {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().pointer = crate::pointer::Pointer::new(true);
    ui
}

/// The variant names of the messages an input became. The channel's own
/// messages are left out, and so are focus answers, which come from tasks.
fn routed_names(messages: Vec<Message>) -> Vec<String> {
    messages
        .iter()
        .map(|message| {
            let debug = format!("{message:?}");
            debug
                .split(|c: char| !c.is_alphanumeric())
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .filter(|name| !["Control", "ControlFrame", "Located", "FocusMoved", "Telemetry"].contains(&name.as_str()))
        .collect()
}

/// Runs a command through the channel, and returns what it applied.
fn channel_messages(ui: &mut crate::ui_test::Ui, line: &str) -> Vec<Message> {
    drive(ui, line).1
}

/// A fresh app with an overlay open, ready for the same event by either path.
fn with_overlay(owner: crate::input_owner::InputOwner) -> crate::ui_test::Ui {
    let mut ui = typing_ui();
    crate::input_owner::tests::select_first_module(&mut ui);
    crate::input_owner::tests::open_overlay(&mut ui, owner);
    ui
}

/// #569: for each overlay, a key sent by a script and the same key in the
/// headless path become the same messages, in the same order. The real window's
/// listener shares the filter and the route with both.
#[test]
fn a_scripted_key_routes_as_a_real_one_for_each_overlay() {
    use crate::input_owner::tests::OWNERS;
    use kudelma_ui_core::{Key, Modifiers};
    for owner in OWNERS {
        for (name, key) in [("escape", Key::Escape), ("tab", Key::Tab), ("up", Key::Up)] {
            let mut scripted = with_overlay(owner);
            let line = format!(r#"{{"cmd": "key", "key": "{name}"}}"#);
            let by_script = routed_names(channel_messages(&mut scripted, &line));
            let mut direct = with_overlay(owner);
            let by_step = routed_names(direct.tap(key, Modifiers::NONE));
            assert_eq!(by_script, by_step, "{owner:?}, {name}");
        }
        // A character carries its text, so a focused field can use it.
        let mut scripted = with_overlay(owner);
        let by_script = routed_names(channel_messages(&mut scripted, r#"{"cmd": "key", "key": "q"}"#));
        let mut direct = with_overlay(owner);
        let by_step = routed_names(direct.typewrite("q"));
        assert_eq!(by_script, by_step, "{owner:?}, q");
    }
}

/// #569: and the same for a press and a release, at one point in the window.
#[test]
fn a_scripted_press_routes_as_a_real_one_for_each_overlay() {
    use crate::input_owner::tests::OWNERS;
    let at = Point::new(5.0, 5.0);
    for owner in OWNERS {
        let mut scripted = with_overlay(owner);
        channel_messages(&mut scripted, r#"{"cmd": "hover", "x": 5.0, "y": 5.0}"#);
        let mut by_script = routed_names(channel_messages(&mut scripted, r#"{"cmd": "press"}"#));
        by_script.extend(routed_names(channel_messages(&mut scripted, r#"{"cmd": "release"}"#)));
        let mut direct = with_overlay(owner);
        direct.move_to(at);
        let mut by_step = routed_names(direct.press());
        by_step.extend(routed_names(direct.release()));
        assert_eq!(by_script, by_step, "{owner:?}");
    }
}

/// Every character reaches the search field, so the list filters as a person
/// typing would see it. One frame per character keeps them all.
#[test]
fn type_filters_the_open_browser() {
    let mut ui = typing_ui();
    let _ = ui.app_mut().send(Message::OpenBrowser);
    ui.redraw();
    ui.focus(&crate::browser::search_id());
    let before = ui.app().overlays.browser().unwrap().results().len();

    assert_eq!(run_type(&mut ui, "reverb"), Ok(Map::new()));

    let browser = ui.app().overlays.browser().unwrap();
    let names: Vec<&str> = browser.results().iter().map(|d| d.id).collect();
    assert!(names.len() < before, "the list was filtered");
    assert!(names.contains(&time::ALLPASS.id), "found {names:?}");
}

/// With no text field in focus nothing is typed. A letter would otherwise
/// reach the shortcuts: `a` would open the browser.
#[test]
fn type_is_refused_with_no_text_field_in_focus() {
    let mut ui = typing_ui();
    let error = run_type(&mut ui, "a").unwrap_err();
    assert!(error.contains("no text field has focus"), "{error}");
    for _ in 0..4 {
        ui.redraw();
    }
    assert!(ui.app().overlays.browser().is_none(), "no key reached the shortcuts");
}

/// An open question stops keys reaching the patch and its fields, so `type`
/// says so and does not claim it worked.
#[test]
fn type_is_refused_while_a_question_is_open() {
    let mut app = scripted_with_changes();
    run(&mut app, r#"{"cmd": "toolbar", "button": "new"}"#).unwrap();
    assert!(app.overlays.question.is_some(), "the New button raised the question");
    assert!(run(&mut app, r#"{"cmd": "type", "text": "a"}"#).is_err());
}

/// A `type` keeps case and spaces, and takes only text.
#[test]
fn typed_text_becomes_one_key_per_character() {
    use kudelma_ui_core::{Key, KeyEvent};
    let events = resolve::type_events("A b").unwrap();
    assert_eq!(events.len(), 6, "a press and a release per character");
    let pressed: Vec<(Key, String)> = events
        .iter()
        .filter_map(|e| match e {
            KeyEvent::Pressed { key, text, .. } => Some((*key, text.as_ref().unwrap().to_string())),
            _ => None,
        })
        .collect();
    assert_eq!(pressed[0], (Key::Character('A'), "A".to_string()));
    assert_eq!(pressed[1], (Key::Space, " ".to_string()));
    assert_eq!(pressed[2], (Key::Character('b'), "b".to_string()));

    assert!(resolve::type_events("").is_err());
    assert!(resolve::type_events("one\ntwo").unwrap_err().contains("use `key`"));
    assert!(resolve::type_events(&"x".repeat(501)).is_err());
    assert!(resolve::type_events(&"x".repeat(500)).is_ok());
}

/// Keys go through the view: Cmd+Z, which no widget takes, reaches the
/// app and undoes, as from the keyboard.
#[test]
fn a_key_no_widget_takes_reaches_the_app() {
    let mut ui = pointer_ui();
    assert!(ui.app().session.edits.history.undo_step().is_some());
    let before = ui.app().session.controller.graph().assignments().count();
    assert_eq!(
        run_ui(&mut ui, r#"{"cmd": "key", "key": "z", "modifiers": ["cmd"]}"#),
        Ok(Map::new())
    );
    assert_eq!(ui.app().session.controller.graph().assignments().count(), before - 1);
}

/// Bad pointer commands get an error, and nothing stays held.
#[test]
fn pointer_commands_refuse_what_they_cannot_aim_at() {
    let mut ui = pointer_ui();
    let error = run_ui(&mut ui, r#"{"cmd": "press"}"#).unwrap_err();
    assert!(error.contains("not in the window yet"), "{error}");
    let error = run_ui(&mut ui, r#"{"cmd": "hover", "target": "4:nonsense"}"#).unwrap_err();
    assert!(
        error.contains("no control, port, light, meter, or data widget `nonsense`"),
        "{error}"
    );
    let error = run_ui(&mut ui, r#"{"cmd": "hover", "target": "3:badge:out"}"#).unwrap_err();
    assert!(error.contains("no badge"), "{error}");
    let error = run_ui(&mut ui, r#"{"cmd": "hover", "x": 3}"#).unwrap_err();
    assert!(error.contains("give `target`, or `x` and `y`"), "{error}");
    let error = run_ui(&mut ui, r#"{"cmd": "press", "button": "thumb", "x": 1, "y": 1}"#).unwrap_err();
    assert!(error.contains("unknown mouse button"), "{error}");
    let error = run_ui(&mut ui, r#"{"cmd": "drag", "from": "4:cutoff", "to": 5}"#).unwrap_err();
    assert!(error.contains("`to` is a target or [x, y]"), "{error}");
    // The drag's end is not found: the press is let go again.
    let error = run_ui(&mut ui, r#"{"cmd": "drag", "from": "4:cutoff", "to": "4:nope"}"#).unwrap_err();
    assert!(error.contains("`nope`"), "{error}");
    assert_eq!(pointer_of(&mut ui)["buttons"], json!([]));
    assert_eq!(pointer_of(&mut ui)["drag"], Value::Null);
    // A wheel step over the canvas zooms it.
    let zoom = ui.canvas().camera.zoom;
    run_ui(&mut ui, r#"{"cmd": "scroll", "target": "4", "dy": 1}"#).unwrap();
    assert!(ui.canvas().camera.zoom > zoom);
}

/// #254: `locate`, and so the pointer commands, find a light by its
/// display value and a meter that shares its output's name by
/// `display:`.
#[test]
fn locate_finds_lights_and_meters() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let env = ui.app_mut().session.controller.add_module(&logic::MEMORY).unwrap().0;
    let meter = ui.app_mut().session.controller.add_module(&display::METER).unwrap().0;
    ui.app_mut().commit();
    ui.redraw();
    let found = Found {
        canvas: Some(ui.canvas()),
        places: crate::places::Places::default(),
        ours: None,
    };
    let view = found.canvas.unwrap();
    let centre = |module: u32, widget: usize| {
        view.to_window(
            ui.app()
                .session
                .scene
                .module(module)
                .unwrap()
                .widget_bounds(widget)
                .unwrap()
                .center(),
        )
    };
    let near = |a: Point, b: Point| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01;
    let light = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(env))
        .unwrap()
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("state"))
        .unwrap();
    let rect = locate(ui.app(), &format!("{env}:state"), &found).unwrap();
    assert!(near(rect.center(), centre(env, light)));
    let rect = locate(ui.app(), &format!("{meter}:display:out"), &found).unwrap();
    assert!(near(rect.center(), centre(meter, 0)));
    // Without the prefix the name is the output (rule 10).
    let rect = locate(ui.app(), &format!("{meter}:out"), &found).unwrap();
    let port = ui.output(meter, "out");
    assert!(near(rect.center(), port));
}

/// The area a `screenshot` saves, in physical pixels: scaled, and cut
/// to the image.
#[test]
fn a_screenshot_area_is_scaled_and_cut_to_the_window() {
    let rect = |x, y, w, h| Rect::new(Point::new(x, y), kudelma_ui_core::Size::new(w, h));
    let region = crop_region(200, 100, 2.0, rect(10.0, 5.0, 20.0, 10.0)).unwrap();
    assert_eq!((region.x, region.y, region.width, region.height), (20, 10, 40, 20));
    let region = crop_region(200, 100, 1.0, rect(-10.0, 90.0, 30.0, 30.0)).unwrap();
    assert_eq!((region.x, region.y, region.width, region.height), (0, 90, 20, 10));
    assert!(crop_region(200, 100, 1.0, rect(300.0, 0.0, 10.0, 10.0)).is_none());
}

/// `screenshot` takes `target` with `margin`, or `rect`, and refuses
/// what does not fit together before anything is drawn.
#[test]
fn screenshot_fields_are_checked() {
    let mut app = App::new(crate::tests::app_args());
    let bad = [
        (
            r#"{"cmd": "screenshot", "path": "x.png", "margin": 4}"#,
            "goes with `target`",
        ),
        (
            r#"{"cmd": "screenshot", "path": "x.png", "target": "4", "rect": [0, 0, 1, 1]}"#,
            "not both",
        ),
        (
            r#"{"cmd": "screenshot", "path": "x.png", "rect": [0, 0, 0, 1]}"#,
            "above 0",
        ),
        (
            r#"{"cmd": "screenshot", "path": "x.png", "target": "4", "margin": -1}"#,
            "0 or more",
        ),
    ];
    for (line, why) in bad {
        let error = run(&mut app, line).unwrap_err();
        assert!(error.contains(why), "{line}: {error}");
    }
}

/// An app on the fake host, playing the subtractive patch, with its
/// preferences file in a folder of its own. The folder comes first, so a
/// caller that binds the pair drops it after the app.
fn on_fake_devices(name: &str, fake: &std::rc::Rc<crate::devices::fake::Fake>) -> (TempDir, App) {
    let dir = TempDir::new(&format!("control-{name}"));
    let args = crate::Args {
        patch: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron")),
        no_audio: false,
        no_recovery: true,
        devices: crate::devices::Options {
            preferences: Some(dir.join(crate::preferences::FILE_NAME)),
            ..crate::devices::Options::default()
        },
        ..crate::tests::app_args()
    };
    let app = App::boot_with(args, std::rc::Rc::new(crate::devices::fake::Shared(fake.clone())));
    (dir, app)
}

/// The Preferences commands go through the window's messages: the
/// device, rate, buffer, output safety, and MIDI inputs change as a
/// click would change them, and each reply says what plays now
/// (control-channel.md, Devices and stream health).
#[test]
fn preferences_commands_change_what_the_window_shows() {
    use crate::devices::fake::{self, Fake};
    use crate::preferences::{BufferChoice, DeviceChoice, RateChoice};
    let fake = std::rc::Rc::new(Fake::new(
        &[fake::device("Fake A"), fake::device("Fake B")],
        &["Keys", "Pad"],
    ));
    let (_dir, mut app) = on_fake_devices("preferences", &fake);

    let reply = run(&mut app, r#"{"cmd": "audio", "device": "fake b"}"#).unwrap();
    assert_eq!(app.rig.shown_audio().device, DeviceChoice::Named("Fake B".into()));
    assert_eq!(fake.opened(), ["Fake A", "Fake B"]);
    assert!(
        reply["playing"]
            .as_str()
            .unwrap()
            .starts_with("Playing on \"Fake B\" at 48000 Hz"),
        "{reply:?}"
    );
    assert!(reply["status"].is_string());
    assert_eq!(reply["audio"]["device"], json!("Fake B"));

    let reply = run(&mut app, r#"{"cmd": "audio", "rate": 44100}"#).unwrap();
    assert_eq!(app.rig.shown_audio().sample_rate, RateChoice::Hz(44_100));
    assert!(reply["playing"].as_str().unwrap().contains("44100 Hz"), "{reply:?}");
    let reply = run(&mut app, r#"{"cmd": "audio", "buffer": 64}"#).unwrap();
    assert_eq!(app.rig.shown_audio().buffer, BufferChoice::Frames(64));
    assert!(reply["playing"].as_str().unwrap().contains("64 frames"), "{reply:?}");

    // What the window does not offer is refused, with what it offers.
    let error = run(&mut app, r#"{"cmd": "audio", "rate": 96000}"#).unwrap_err();
    assert!(error.contains("44100, 48000"), "{error}");
    let error = run(&mut app, r#"{"cmd": "audio", "buffer": 100}"#).unwrap_err();
    assert!(error.contains("32, 64"), "{error}");
    let error = run(&mut app, r#"{"cmd": "audio", "device": "Fake"}"#).unwrap_err();
    assert!(error.contains("several"), "{error}");
    let error = run(&mut app, r#"{"cmd": "audio", "device": "Nowhere"}"#).unwrap_err();
    assert!(error.contains("\"Fake A\", \"Fake B\""), "{error}");
    assert!(run(&mut app, r#"{"cmd": "audio", "rate": 48000, "buffer": 64}"#).is_err());
    assert!(run(&mut app, r#"{"cmd": "audio", "rate": "fast"}"#).is_err());
    assert_eq!(fake.opened().len(), 4, "a refused change opens nothing");

    run(&mut app, r#"{"cmd": "audio", "buffer": "default"}"#).unwrap();
    assert_eq!(app.rig.shown_audio().buffer, BufferChoice::DeviceDefault);
    run(&mut app, r#"{"cmd": "audio", "rate": "default"}"#).unwrap();
    assert_eq!(app.rig.shown_audio().sample_rate, RateChoice::DeviceDefault);
    run(&mut app, r#"{"cmd": "audio", "device": "default"}"#).unwrap();
    assert_eq!(app.rig.shown_audio().device, DeviceChoice::SystemDefault);
    assert_eq!(fake.opened().last().map(String::as_str), Some("Fake A"));
    assert!(
        app.overlays.preferences().is_none(),
        "the commands leave the window closed"
    );

    let reply = run(&mut app, r#"{"cmd": "output_safety", "mode": "clean"}"#).unwrap();
    assert_eq!(app.session.engine.stream.output_safety(), OutputSafety::Clean);
    assert!(
        reply["playing"].as_str().unwrap().starts_with("Playing on"),
        "{reply:?}"
    );
    assert!(run(&mut app, r#"{"cmd": "output_safety", "mode": "loud"}"#).is_err());

    let reply = run(&mut app, r#"{"cmd": "midi", "input": "pad", "on": false}"#).unwrap();
    assert_eq!(reply["inputs"], json!(["Keys"]));
    assert!(!fake.is_open("Pad"));
    let reply = run(&mut app, r#"{"cmd": "midi", "input": "Pad", "on": true}"#).unwrap();
    assert_eq!(reply["inputs"], json!(["Keys", "Pad"]));
    assert!(run(&mut app, r#"{"cmd": "midi", "input": "Drums", "on": true}"#).is_err());

    assert!(!app.session.controller.graph().is_empty());
    assert_eq!(run(&mut app, r#"{"cmd": "new"}"#), Ok(Map::new()));
    assert_eq!(
        app.session.controller.graph().len(),
        1,
        "only the new patch's Transport"
    );
    assert!(fake.is_open("Keys"), "New keeps the MIDI inputs");
}

/// With `--fake-audio` there are no device lists, so `audio` is refused
/// (rule S6). Output safety still changes.
#[test]
fn audio_is_refused_with_no_device() {
    let mut app = App::new(crate::Args {
        fake_audio: true,
        no_audio: false,
        ..crate::tests::app_args()
    });
    let error = run(&mut app, r#"{"cmd": "audio", "rate": 48000}"#).unwrap_err();
    assert!(error.contains("--fake-audio"), "{error}");
    assert!(run(&mut app, r#"{"cmd": "output_safety", "mode": "off"}"#).is_ok());
    assert_eq!(app.session.engine.stream.output_safety(), OutputSafety::Off);
}

/// A device can start, call back a few times, and then stop with no
/// error, while the app still says it plays. The snapshot's `audio`
/// field shows it: `advanced` turns false and `callbacks` stops.
#[test]
fn the_snapshot_sees_a_device_stop_calling_back() {
    use crate::devices::fake::{self, Fake, STALL_AFTER};
    let mut fake = Fake::new(&[fake::device("Fake A"), fake::device("Stuck")], &[]);
    fake.stalls = vec!["Stuck".to_string()];
    let fake = std::rc::Rc::new(fake);
    let (_dir, mut app) = on_fake_devices("stall", &fake);

    let audio = |answer: Answer| answer.unwrap()["audio"].clone();
    let first = audio(run(&mut app, r#"{"cmd": "snapshot"}"#));
    assert_eq!(first["device"], json!("Fake A"));
    assert_eq!(first["rate"], json!(48_000));

    run(&mut app, r#"{"cmd": "audio", "device": "Stuck"}"#).unwrap();
    let started = audio(run(&mut app, r#"{"cmd": "snapshot"}"#));
    assert_eq!(started["device"], json!("Stuck"));
    assert_eq!(started["callbacks"], json!(STALL_AFTER));
    assert_eq!(started["advanced"], json!(true), "a new stream counts from its start");
    assert_eq!(started["buffer"], json!(256));
    assert_eq!(started["stream_errors"], json!(0));
    assert_eq!(started["start_overloads"], json!(0));

    let midi = app.session.engine.midi.as_ref().unwrap();
    let cc = MidiEvent::control_change(0, 0, 7, 64);
    let capacity = app.session.controller.config().midi_capacity;
    let full = (0..=capacity).any(|_| !kudelma_host_desktop::send_midi(midi, cc));
    assert!(full, "the stopped stream leaves the MIDI queue full");
    assert!(kudelma_host_desktop::send_midi(midi, MidiEvent::note_off(0, 0, 60)));
    let stalled = audio(run(&mut app, r#"{"cmd": "snapshot"}"#));
    assert_eq!(stalled["callbacks"], json!(STALL_AFTER));
    assert_eq!(stalled["advanced"], json!(false));
    assert_eq!(stalled["midi"], json!({"dropped_ingress": 1, "deferred_releases": 1}));
    // The line still says it plays: only the counters show the stall.
    assert!(
        app.playing_line().starts_with("Playing on \"Stuck\""),
        "{}",
        app.playing_line()
    );
}

/// A short folder for a socket: the path limit is the operating
/// system's (rule 13).
#[cfg(unix)]
fn socket_dir(name: &str) -> TempDir {
    TempDir::new(&format!("sock-{name}"))
}

/// The socket replaces a stale one, answers each client one line per
/// command, accepts the next client, and is removed when the app closes.
#[cfg(unix)]
#[test]
fn socket_serves_clients_and_cleans_up() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    let dir = socket_dir("serve");
    let path = dir.join("s");
    // A socket file left by an earlier run.
    drop(UnixListener::bind(&path).unwrap());
    assert!(path.exists());

    let (outlet, inlet) = crate::watcher::channel::<Call>(1);
    let app = std::thread::spawn(move || {
        // Answers three commands, then closes as the app does: dropping
        // the inlet closes the outlet.
        for _ in 0..3 {
            let call = inlet.recv().expect("a command arrives");
            call.answer(Ok(fields(json!({ "seen": matches!(call.command, Command::Snapshot) }))));
        }
    });
    let listener = {
        let path = path.clone();
        std::thread::spawn(move || listen(&path, &outlet))
    };
    let ask = |lines: &str, replies: usize| -> Vec<Value> {
        let mut stream = loop {
            if let Ok(stream) = UnixStream::connect(&path) {
                break stream;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        stream.write_all(lines.as_bytes()).unwrap();
        let mut reader = BufReader::new(stream);
        (0..replies)
            .map(|_| {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                serde_json::from_str(&line).unwrap()
            })
            .collect()
    };
    let first = ask(
        "{\"id\": 1, \"cmd\": \"snapshot\"}\n{\"id\": 2, \"cmd\": \"snapshot\"}\n",
        2,
    );
    assert_eq!(first[0], json!({ "id": 1, "ok": true, "seen": true }));
    assert_eq!(first[1], json!({ "id": 2, "ok": true, "seen": true }));
    // The next client is accepted after the first one left.
    let second = ask("{\"id\": 3, \"cmd\": \"snapshot\"}\n", 1);
    assert_eq!(second[0], json!({ "id": 3, "ok": true, "seen": true }));

    app.join().unwrap();
    listener.join().unwrap();
    assert!(!path.exists(), "the socket is removed when the app closes");
}

/// A socket that answers belongs to an app that is running, and is left alone: `listen`
/// returns, and that app keeps its socket (rule 13). One that does not answer is
/// replaced (`socket_serves_clients_and_cleans_up`).
#[cfg(unix)]
#[test]
fn a_live_socket_is_left_alone() {
    let dir = socket_dir("live");
    let path = dir.join("s");
    let running = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let (outlet, _inlet) = crate::watcher::channel::<Call>(1);
    listen(&path, &outlet);
    let _ = running
        .accept()
        .expect("the check's connection reached the running app");
    assert!(
        std::os::unix::net::UnixStream::connect(&path).is_ok(),
        "it still answers"
    );
}

/// A regular file at the socket path is never touched (rule 13).
#[cfg(unix)]
#[test]
fn socket_leaves_a_regular_file_alone() {
    let dir = socket_dir("file");
    let path = dir.join("s");
    std::fs::write(&path, "precious").unwrap();
    let (outlet, _inlet) = crate::watcher::channel::<Call>(1);
    listen(&path, &outlet);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "precious");
}

/// A path longer than the operating system allows is refused, and
/// `listen` returns instead of waiting.
#[cfg(unix)]
#[test]
fn socket_refuses_a_path_that_is_too_long() {
    let dir = socket_dir("long");
    let path = dir.join("s".repeat(200));
    let (outlet, _inlet) = crate::watcher::channel::<Call>(1);
    listen(&path, &outlet);
    assert!(!path.exists());
}

/// The socket has mode 0600 right after the bind, also with a umask that would leave it
/// open to everyone, and the private folder it was bound in is gone (rule 15).
#[cfg(unix)]
#[test]
fn the_socket_is_only_for_its_user() {
    use std::os::unix::fs::PermissionsExt;
    let dir = socket_dir("mode");
    let path = dir.join("s");
    // The mask is the whole process's, so it is made loose only when this test has a
    // process of its own, as under nextest. Elsewhere the test runs with the mask it has.
    let alone = std::env::var("NEXTEST_EXECUTION_MODE").is_ok_and(|mode| mode == "process-per-test");
    let loose = if alone { 0 } else { 0o022 };
    // SAFETY: `umask` only sets the process's file mode mask and cannot fail. The old
    // mask is put back below, also when the bind fails, as `bound` is only unwrapped
    // after that, and nothing between the two calls can panic.
    let old = unsafe { libc::umask(loose) };
    let bound = bind_private(&path);
    // SAFETY: as above.
    unsafe { libc::umask(old) };
    let listener = bound.unwrap();
    let mode = std::fs::symlink_metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, [std::ffi::OsString::from("s")], "no private folder is left");
    assert!(
        std::os::unix::net::UnixStream::connect(&path).is_ok(),
        "it listens at the path"
    );
    drop(listener);
}

/// A file at the path is kept, also when it is put there after `listen` looked, and
/// the bind fails (rules 13 and 15).
#[cfg(unix)]
#[test]
fn the_socket_never_replaces_a_file() {
    let dir = socket_dir("kept");
    let path = dir.join("s");
    std::fs::write(&path, "precious").unwrap();
    let error = bind_private(&path).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "precious");
    let left = std::fs::read_dir(dir.path()).unwrap().count();
    assert_eq!(left, 1, "no private folder is left");
}

/// A path that fits a socket only without the private folder is refused before the
/// folder is made, so nothing is left (rule 13).
#[cfg(unix)]
#[test]
fn a_path_near_the_limit_is_refused_cleanly() {
    let dir = socket_dir("near");
    // The path is 103 bytes, the most macOS takes (Linux takes 107). The private
    // folder adds "/.l", the process number, "-", and the count: at least 6 bytes,
    // so its path is past both, whatever the process number.
    let room = 100 - dir.path().as_os_str().len();
    let deep = dir.join("d".repeat(room));
    std::fs::create_dir(&deep).unwrap();
    let path = deep.join("s");
    assert!(
        std::os::unix::net::SocketAddr::from_pathname(&path).is_ok(),
        "it fits alone"
    );
    assert!(bind_private(&path).is_err());
    assert_eq!(std::fs::read_dir(&deep).unwrap().count(), 0, "no folder is left");
}

/// `open` on a file that does not load, and `save` where nothing can be
/// written, answer with the status line that says why, change nothing,
/// and open no dialog.
#[test]
fn open_and_save_failures_answer_with_the_reason() {
    let mut app = App::new(crate::tests::app_args());
    // A listener turns the channel on: errors then go to the reply and
    // the status line, never to a dialog nobody can close (rule 9).
    app.control.push(Listener::Script(PathBuf::from("unused")));
    let _ = crate::files::fake::asked();
    let dir = TempDir::new("control-fail");
    let missing = dir.join("missing.ron");
    let line = serde_json::json!({ "cmd": "open", "path": missing }).to_string();
    let error = run(&mut app, &line).unwrap_err();
    assert!(error.starts_with("Could not open the patch"), "{error}");
    assert_eq!(error, app.alerts.status());

    // A file where the folder should be: the save cannot be written.
    std::fs::write(dir.join("blocked"), "").unwrap();
    let blocked = dir.join("blocked").join("patch.ron");
    let line = serde_json::json!({ "cmd": "save", "path": blocked }).to_string();
    let error = run(&mut app, &line).unwrap_err();
    assert!(error.starts_with("Could not save"), "{error}");
    assert!(error.ends_with("Your changes are not saved."), "{error}");
    assert_eq!(
        crate::files::fake::asked(),
        Vec::new(),
        "no dialog while the channel is on"
    );
}

/// `key` sends a character's text, as a real keyboard does, so a script can
/// type an exact value on a focused control (panel-widgets.md, Typing a value).
#[test]
fn a_script_types_an_exact_value() {
    let mut ui = crate::ui_test::Ui::open("sine.ron");
    let id = ui
        .app_mut()
        .session
        .controller
        .add_module(&test_modules::PANEL)
        .unwrap();
    ui.app_mut().refresh();
    ui.step::<crate::ui_test::Input>(&[]);
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::SelectModule(id.0)));
    ui.redraw();
    let target = format!("{}:cutoff", id.0);
    run_ui(&mut ui, &format!(r#"{{"cmd": "hover", "target": "{target}"}}"#)).unwrap();
    run_ui(&mut ui, r#"{"cmd": "press"}"#).unwrap();
    run_ui(&mut ui, r#"{"cmd": "release"}"#).unwrap();
    for key in ["4", "4", "0", "enter"] {
        run_ui(&mut ui, &format!(r#"{{"cmd": "key", "key": "{key}"}}"#)).unwrap();
    }
    let node = ui.app().session.controller.graph().node(id).unwrap();
    assert_eq!(node.params[param!(test_modules::PANEL, "cutoff").index()], 440.0);
}

/// An app with the control channel on and unsaved changes.
fn scripted_with_changes() -> App {
    let mut app = App::new(crate::tests::app_args());
    app.control.push(Listener::Script(PathBuf::from("unused")));
    app.edit(|app| {
        app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
        app.commit();
    });
    assert!(app.unsaved());
    app
}

/// Rule 9: the `new`, `open`, and `quit` commands never ask. They drop
/// unsaved changes (S5).
#[test]
fn commands_never_raise_the_question() {
    let mut app = scripted_with_changes();
    run(&mut app, r#"{"cmd": "new"}"#).unwrap();
    assert!(app.overlays.question.is_none());
    assert!(!app.unsaved());

    let mut app = scripted_with_changes();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/sine.ron");
    run(
        &mut app,
        &serde_json::json!({ "cmd": "open", "path": path }).to_string(),
    )
    .unwrap();
    assert!(app.overlays.question.is_none());

    let mut app = scripted_with_changes();
    run(&mut app, r#"{"cmd": "quit"}"#).unwrap();
    assert!(app.overlays.question.is_none());
    assert!(app.quit);
}

/// A failed scripted `open` answers with the reason, and leaves no question
/// that would block every later command.
#[test]
fn a_failed_open_leaves_no_question() {
    let mut app = scripted_with_changes();
    let line = serde_json::json!({ "cmd": "open", "path": "/nowhere/missing.ron" }).to_string();
    let error = run(&mut app, &line).unwrap_err();
    assert!(error.starts_with("Could not open the patch"), "{error}");
    assert!(app.overlays.question.is_none());
}

/// Rule 9: the New button raises the question, the snapshot shows it, and a
/// script can answer it by the buttons' names.
#[test]
fn a_script_can_raise_and_answer_the_question() {
    let mut app = scripted_with_changes();
    run(&mut app, r#"{"cmd": "toolbar", "button": "new"}"#).unwrap();
    let snapshot = run(&mut app, r#"{"cmd": "snapshot"}"#).unwrap();
    let question = &snapshot["snapshot"]["question"];
    assert_eq!(question["buttons"], serde_json::json!(["dont-save", "cancel", "save"]));
    assert_eq!(question["highlight"], "save");
    assert!(app.unsaved(), "it waits for the answer");

    run(&mut app, r#"{"cmd": "toolbar", "button": "cancel"}"#).unwrap();
    assert!(app.overlays.question.is_none());
    assert!(app.unsaved(), "Cancel changes nothing");

    run(&mut app, r#"{"cmd": "toolbar", "button": "new"}"#).unwrap();
    run(&mut app, r#"{"cmd": "toolbar", "button": "dont-save"}"#).unwrap();
    assert!(app.overlays.question.is_none());
    assert!(!app.unsaved());
}

/// Rule 9: what an open question blocks is refused with an error, so a reply
/// never says that something worked when nothing happened. Panic still works.
#[test]
fn what_a_question_blocks_is_refused() {
    let mut app = scripted_with_changes();
    run(&mut app, r#"{"cmd": "toolbar", "button": "new"}"#).unwrap();
    for line in [
        r#"{"cmd": "toolbar", "button": "undo"}"#,
        r#"{"cmd": "undo"}"#,
        r#"{"cmd": "select", "modules": []}"#,
        r#"{"cmd": "key", "key": "z", "modifiers": ["cmd"]}"#,
    ] {
        let error = run(&mut app, line).unwrap_err();
        assert!(error.contains("a question is open"), "{line}: {error}");
        assert!(error.contains("dont-save"), "{line}: {error}");
    }
    run(&mut app, r#"{"cmd": "panic"}"#).unwrap();
    run(&mut app, r#"{"cmd": "toolbar", "button": "panic"}"#).unwrap();
    assert!(app.overlays.question.is_some());
}

/// Rule 9: answering Save on a patch with no file cannot open a native
/// picker with nobody to close it. It stops, nothing is lost, and the reply
/// says so, because the step after it did not run.
#[test]
fn a_scripted_save_answer_opens_no_picker() {
    let mut app = scripted_with_changes();
    let _ = crate::files::fake::asked();
    run(&mut app, r#"{"cmd": "toolbar", "button": "new"}"#).unwrap();
    let error = run(&mut app, r#"{"cmd": "toolbar", "button": "save"}"#).unwrap_err();
    assert!(error.contains("use the `save` command"), "{error}");
    assert_eq!(error, app.alerts.status());
    assert_eq!(crate::files::fake::asked(), Vec::new(), "no dialog");
    assert!(app.unsaved(), "nothing is lost");
    assert!(app.overlays.question.is_none());
}

/// An app with the control channel on and a file in a folder of its own, and
/// that folder. Removing the folder makes the next write to the file fail.
fn scripted_with_a_file(name: &str) -> (App, kudelma_test::TempDir, PathBuf) {
    let dir = kudelma_test::TempDir::new(name);
    let folder = dir.0.join("folder");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("mine.ron");
    std::fs::write(&file, "Patch(version: 1)").unwrap();
    let mut app = scripted_with_changes();
    let line = serde_json::json!({ "cmd": "open", "path": file }).to_string();
    run(&mut app, &line).unwrap();
    app.edit(|app| {
        app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
        app.commit();
    });
    (app, dir, folder)
}

/// A Save answer whose write fails replies with the reason. New does not run.
#[test]
fn a_failed_scripted_save_answer_is_an_error() {
    let (mut app, _dir, folder) = scripted_with_a_file("control-answer-save");
    std::fs::remove_dir_all(&folder).unwrap();
    run(&mut app, r#"{"cmd": "toolbar", "button": "new"}"#).unwrap();
    let error = run(&mut app, r#"{"cmd": "toolbar", "button": "save"}"#).unwrap_err();
    assert!(error.starts_with("Could not save"), "{error}");
    assert_eq!(error, app.alerts.status());
    assert!(app.unsaved());
    assert!(app.session.document.file().is_some(), "New did not run");
}

/// A Replace answer whose write fails replies with the reason too, and its
/// next step does not run.
#[test]
fn a_failed_scripted_replace_answer_is_an_error() {
    use crate::question::{AfterDiscard, Question};
    let (mut app, _dir, folder) = scripted_with_a_file("control-answer-replace");
    let path = folder.join("mine.ron");
    std::fs::remove_dir_all(&folder).unwrap();
    app.overlays.question = Some(Question::replace(
        crate::saving::Target::known(path),
        Some(AfterDiscard::Close),
    ));
    let error = run(&mut app, r#"{"cmd": "toolbar", "button": "replace"}"#).unwrap_err();
    assert!(error.starts_with("Could not save"), "{error}");
    assert!(!app.quit, "the next step did not run");
    assert!(app.unsaved());
}

/// An answer that writes replies `ok`, and the next step runs.
#[test]
fn a_scripted_save_answer_that_writes_replies_ok() {
    let (mut app, _dir, folder) = scripted_with_a_file("control-answer-ok");
    run(&mut app, r#"{"cmd": "toolbar", "button": "new"}"#).unwrap();
    run(&mut app, r#"{"cmd": "toolbar", "button": "save"}"#).unwrap();
    assert_ne!(
        std::fs::read_to_string(folder.join("mine.ron")).unwrap(),
        "Patch(version: 1)"
    );
    assert_eq!(app.session.document.file(), None, "New ran");
    assert!(!app.unsaved());
}

/// The Panic key works over a question from a script, as it does from a real
/// keyboard, and so do the question's own keys. Other keys stay refused.
#[test]
fn a_scripted_panic_key_works_over_a_question() {
    use crate::question::{AfterDiscard, Question};
    let question = Question::discard("a".into(), AfterDiscard::New);
    let cmd = Modifiers::platform_shortcut();
    let refused = |key: Key, m| refuse_while_asking(Some(&question), &key, m).is_err();
    assert!(!refused(Key::Character('.'), cmd), "Panic");
    assert!(!refused(Key::Tab, Modifiers::NONE));
    assert!(!refused(Key::Space, Modifiers::NONE), "Space gives the focused answer");
    assert!(refused(Key::Character('z'), cmd));
    assert!(refused(Key::Character('.'), Modifiers::NONE));
    // With no question open, nothing is refused here.
    assert!(refuse_while_asking(None, &Key::Character('z'), cmd).is_ok());
}

/// A script's Space on the question's focused answer gives that answer, as
/// a real Space does, through the runtime's key path; Tab moves one answer
/// on, once, on the way (#878).
#[test]
fn a_scripted_space_gives_the_focused_answer() {
    let mut ui = typing_ui();
    ui.app_mut().edit(|app| {
        app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
        app.commit();
    });
    run_ui(&mut ui, r#"{"cmd": "toolbar", "button": "new"}"#).unwrap();
    ui.redraw();
    let answer = |ui: &crate::ui_test::Ui| ui.app().overlays.question.as_ref().map(|q| q.highlighted_id());
    let save = answer(&ui).expect("the question");
    assert_eq!(ui.runtime().focused(), Some(&save), "on its safe answer, Save");
    run_ui(&mut ui, r#"{"cmd": "key", "key": "tab"}"#).unwrap();
    let dont_save = answer(&ui).expect("still asking");
    assert_ne!(dont_save, save, "Tab moved one answer on");
    assert_eq!(ui.runtime().focused(), Some(&dont_save));
    run_ui(&mut ui, r#"{"cmd": "key", "key": "space"}"#).unwrap();
    assert!(ui.app().overlays.question.is_none(), "Space gave Don't Save");
    assert!(!ui.app().unsaved(), "the new patch, with nothing saved");
}

/// `open` works as File > Open does, so a patch that loads differently from
/// how it was saved names its load notes in the status line.
#[test]
fn open_keeps_load_notes_in_the_status_line() {
    let mut app = crate::tests::app();
    let dir = TempDir::new("control-open-note");
    let noted = dir.join("noted.ron");
    std::fs::write(
        &noted,
        r#"Patch(version: 1, modules: [(id: 1, kind: "core.level.depth-offset@1", params: {"depth": 5.0}, ranges: {"depth": (-0.1, 0.1)})])"#,
    )
    .unwrap();
    let line = serde_json::json!({ "cmd": "open", "path": noted }).to_string();
    run(&mut app, &line).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        app.alerts
            .status()
            .starts_with(&format!("opened {}: module 1", noted.display())),
        "{}",
        app.alerts.status()
    );
}

/// The `audio` field says where the input stream is, as a script needs when
/// it adds and removes an Audio In. Removing the last one is visible too.
#[test]
fn the_audio_field_reports_the_input_stream() {
    use crate::devices::fake::{self, Fake};
    let fake = std::rc::Rc::new(Fake::new(&[fake::device("Fake A")], &[]));
    *fake.audio_inputs.borrow_mut() = crate::devices::Inputs {
        default: Some("Fake Mic".into()),
        devices: vec!["Fake Mic".into()],
    };
    let (_dir, mut app) = on_fake_devices("input-report", &fake);
    let input = |app: &mut App| run(app, r#"{"cmd": "snapshot"}"#).unwrap()["audio"]["input"].clone();
    assert_eq!(input(&mut app), json!({"device": null, "state": "off"}));

    let module = app.session.controller.add_module(&io::AUDIO_IN).unwrap();
    assert!(app.commit());
    app.sync_audio_input();
    assert_eq!(input(&mut app), json!({"device": "Fake Mic", "state": "open"}));

    fake.input_permission_denied.set(true);
    app.sync_audio_input();
    assert_eq!(input(&mut app), json!({"device": null, "state": "denied"}));
    fake.input_permission_denied.set(false);
    app.sync_audio_input();

    app.session.controller.remove_module(module).unwrap();
    assert!(app.commit());
    app.sync_audio_input();
    assert_eq!(input(&mut app), json!({"device": null, "state": "off"}));
}

/// An `audio` command reads the device lists for itself, so it leaves the panel
/// that is open as it was.
#[test]
fn an_audio_command_leaves_an_open_panel_alone() {
    use crate::devices::fake::{self, Fake};
    use crate::input_owner::InputOwner;
    let fake = std::rc::Rc::new(Fake::new(&[fake::device("Fake A"), fake::device("Fake B")], &[]));
    let (_dir, mut app) = on_fake_devices("audio-over-panel", &fake);
    app.overlays.open_file_with_recent(Vec::new());

    run(&mut app, r#"{"cmd": "audio", "device": "fake b"}"#).unwrap();

    assert_eq!(app.input_owner(), InputOwner::TileMenu);
    assert_eq!(
        app.rig.shown_audio().device,
        crate::preferences::DeviceChoice::Named("Fake B".into())
    );
}

/// `locate` and `sample` reach a sub-patch tile's surface control by its
/// exposed name, and its ports by their names, as they reach a module's.
#[test]
fn locate_and_sample_find_a_surface_control() {
    let mut ui = crate::ui_test::Ui::open("nested-subtractive.ron");
    let found = Found {
        canvas: Some(ui.canvas()),
        places: crate::places::Places::default(),
        ours: None,
    };
    let near = |a: Point, b: Point| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01;
    let knob = locate(ui.app(), "2:cutoff", &found).unwrap();
    assert!(near(knob.center(), ui.control(2, "cutoff")));
    let pitch = locate(ui.app(), "2:pitch", &found).unwrap();
    assert!(near(pitch.center(), ui.input(2, "pitch")));
    assert!(locate(ui.app(), "2:resonance", &found).is_err(), "not exposed");

    let sample = run_playing(ui.app_mut(), r#"{"cmd": "sample", "target": "2:cutoff", "ms": 50}"#).unwrap();
    let frames = sample["frames"].as_array().unwrap();
    assert!(!frames.is_empty());
    let position = frames[0]["position"].as_f64().unwrap();
    assert!(position > 0.0 && position < 1.0, "300 Hz in 20 to 20000: {position}");
    let error = run(ui.app_mut(), r#"{"cmd": "sample", "target": "2:resonance", "ms": 50}"#).unwrap_err();
    assert!(error.contains("(Voice) has no control `resonance`"), "{error}");
}

/// `locate` takes a UI ID as text beside the short names, and both find
/// one element in one place (`docs/design/ui-layer.md`, section 4, rule
/// 5). A part outside the canvas is where the window drew it.
#[test]
fn locate_takes_a_ui_id_as_text() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let places = ui.places();
    let found = Found {
        canvas: places.canvas,
        places,
        ours: None,
    };
    let near = |a: Rect, b: Rect| {
        (a.x - b.x).abs() < 0.01
            && (a.y - b.y).abs() < 0.01
            && (a.width - b.width).abs() < 0.01
            && (a.height - b.height).abs() < 0.01
    };
    // On the canvas: a control, a tile, a port, and a badge.
    let short = locate(ui.app(), "4:cutoff", &found).unwrap();
    let by_id = locate(ui.app(), "canvas/4/param/cutoff", &found).unwrap();
    assert!(near(short, by_id), "{short:?} and {by_id:?}");
    assert!(near(
        locate(ui.app(), "4", &found).unwrap(),
        locate(ui.app(), "canvas/4", &found).unwrap()
    ));
    assert!(near(
        locate(ui.app(), "8:output:out", &found).unwrap(),
        locate(ui.app(), "canvas/8/output/out", &found).unwrap()
    ));
    assert!(near(
        locate(ui.app(), "9:input:in", &found).unwrap(),
        locate(ui.app(), "canvas/9/input/in", &found).unwrap()
    ));
    assert!(locate(ui.app(), "canvas/8/output/nonsense", &found).is_err());

    // Outside the canvas: where the window drew the part. The toolbar is
    // `kudelma-ui`'s, so the answering update fills its place from the
    // runtime's layout (`Found::ours`), as here.
    let ours = |id: &str| {
        let mut found = found.clone();
        found.ours = ui.runtime().bounds(&id.parse().unwrap());
        found
    };
    let file = locate(ui.app(), "toolbar/file", &ours("toolbar/file")).unwrap();
    let label = ui.runtime().text_bounds("File").expect("the toolbar shows File");
    assert!(file.contains(label.center()), "the button holds its label");
    assert!(file.width < 200.0, "the button, not the toolbar");
    let toolbar = locate(ui.app(), "toolbar", &ours("toolbar")).unwrap();
    assert!(toolbar.contains(file.center()));
    for id in [
        "panel/inspector",
        "panel/matrix",
        "stats/patch",
        "stats/midi",
        "stats/status",
    ] {
        // The bar is `kudelma-ui`'s: the answering update fills its place from
        // the runtime's layout (`Found::ours`), as here.
        let mut found = found.clone();
        found.ours = ui.runtime().bounds(&id.parse().unwrap());
        let rect = locate(ui.app(), id, &found).unwrap_or_else(|error| panic!("{id}: {error}"));
        assert!(rect.width > 0.0 && rect.height > 0.0, "{id}");
    }

    // A UI ID that names nothing falls back to text in the window, and
    // says so when that finds nothing either.
    let error = locate(ui.app(), "toolbar/nonsense", &found).unwrap_err();
    assert!(error.contains("UI ID `toolbar/nonsense`"), "{error}");
    let error = locate(ui.app(), "canvas/4/param/nonsense", &found).unwrap_err();
    assert!(error.contains("UI ID"), "{error}");
    let with_text = Found {
        ours: Some(Rect::new(Point::new(1.0, 2.0), kudelma_ui_core::Size::new(3.0, 4.0))),
        ..found.clone()
    };
    assert_eq!(locate(ui.app(), "toolbar/nonsense", &with_text).unwrap().x, 1.0);
    // Text that starts with no panel's name is never taken for a UI ID.
    assert_eq!(locate(ui.app(), "pads/warm", &with_text).unwrap().x, 1.0);
    assert!(locate(ui.app(), "pads/warm", &found).unwrap_err().contains("text"));
}

/// An overlay's UI ID is taken for one: `question/cancel` finds the
/// Cancel answer, not the text "question/cancel".
#[test]
fn locate_takes_an_overlay_ui_id() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().overlays.question = Some(crate::question::Question::discard(
        "Patch".to_string(),
        crate::question::AfterDiscard::New,
    ));
    let _ = ui.redraw();
    // The question is the runtime's (row 3b): `locate` finds its answer in
    // the runtime's layout.
    let reply = run_ui(&mut ui, r#"{"cmd": "locate", "target": "question/cancel"}"#).expect("found");
    let cancel = ui
        .runtime()
        .bounds(&crate::overlays::access::answer_id("cancel"))
        .expect("laid out");
    let at = kudelma_ui_core::Point::new(
        reply["x"].as_f64().expect("an x") as f32,
        reply["y"].as_f64().expect("a y") as f32,
    );
    assert!(cancel.contains(at), "{reply:?} in {cancel:?}");

    // The module browser's parts are found by UI ID too, in the runtime's
    // layout, since the browser is the runtime's (row 5).
    ui.app_mut().overlays.question = None;
    ui.send(Message::OpenBrowser);
    let _ = ui.redraw();
    ui.lay_out_panels();
    let mut find = |target: &str| {
        let places = ui.places();
        let found = Found {
            canvas: places.canvas,
            places,
            ours: ui.runtime().bounds(&target.parse().expect("a UI ID")),
        };
        locate(ui.app(), target, &found).unwrap()
    };
    let search = find("browser/search");
    let browser = find("browser");
    assert!(browser.contains(search.center()), "the field is in the browser");

    // Preferences' parts, and the chooser's over it, too.
    let _ = ui.app_mut().send(Message::Browser(crate::browser::Message::Close));
    let _ = ui.app_mut().send(Message::Preferences(crate::settings::Message::Open));
    let _ = ui.redraw();
    // Preferences is the runtime's (plan 3.2, row 8): its part is where the
    // runtime laid it out.
    let reply = run_ui(&mut ui, r#"{"cmd": "locate", "target": "preferences/close"}"#).expect("found");
    let close = ui
        .runtime()
        .bounds(&crate::settings::panel::close_id())
        .expect("laid out");
    let at = kudelma_ui_core::Point::new(
        reply["x"].as_f64().expect("an x") as f32,
        reply["y"].as_f64().expect("a y") as f32,
    );
    assert!(close.contains(at), "{reply:?} in {close:?}");
    let _ = ui
        .app_mut()
        .send(Message::Preferences(crate::settings::Message::ChooseLicence));
    let _ = ui.redraw();
    // The chooser is the runtime's (row 3c): Cancel is found in its own
    // layout, as the live window's update finds it (`Found::find_ours`).
    ui.lay_out_panels();
    let found = Found {
        canvas: None,
        places: ui.places(),
        ours: ui.runtime().bounds(&crate::licence_chooser::panel::button_id("cancel")),
    };
    let cancel = locate(ui.app(), "licence/cancel", &found).unwrap();
    let label = ui
        .painted_texts(kudelma_ui::Layer::Overlays)
        .into_iter()
        .find(|(text, _)| text == "Cancel")
        .map(|(_, rect)| rect)
        .expect("the chooser shows Cancel");
    assert!(cancel.contains(label.center()));
}

/// A part that is scrolled out of view is not located: a pointer sent
/// there would land on something else. A module with more rows than the
/// inspector shows: a row below the fold is in the runtime's layout but
/// shows none of it, so `locate` refuses it, saying so; once the inspector
/// scrolls it into view, `locate` finds it.
#[test]
fn a_part_scrolled_out_of_view_is_not_located() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let id = ui
        .app_mut()
        .session
        .controller
        .add_module(&test_modules::PANEL)
        .expect("the test modules are registered in tests")
        .0;
    ui.app_mut().commit();
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![id])));
    let _ = ui.redraw();
    ui.lay_out_panels();
    let names: Vec<&str> = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(id))
        .unwrap()
        .descriptor
        .params
        .iter()
        .map(|param| param.name)
        .collect();
    let below = names
        .iter()
        .map(|name| crate::inspector::ids::row(id, crate::inspector::ids::Kind::Param, name))
        .find(|row| ui.runtime().bounds(row).is_some() && ui.runtime().shown_bounds(row).is_none())
        .expect("a row below the fold");
    let error = run_ui(&mut ui, &format!(r#"{{"cmd": "locate", "target": "{below}"}}"#)).unwrap_err();
    assert!(error.contains("scrolled out of view"), "{error}");

    ui.app_mut()
        .effect(kudelma_ui::Effects::scroll_into_view(below.clone()));
    let _ = ui.deliver(Message::Tick);
    let _ = ui.redraw();
    let reply = run_ui(&mut ui, &format!(r#"{{"cmd": "locate", "target": "{below}"}}"#))
        .unwrap_or_else(|why| panic!("{below} after the scroll: {why}"));
    assert!(reply.contains_key("y"), "{reply:?}");
}

/// A canvas UI ID is found through the commands themselves, not only by
/// `locate` with a hand-built `Found`: the walk of the window gives the
/// places the canvas, which the tree needs to place a canvas node. Both
/// `locate` and a pointer command take one.
#[test]
fn a_canvas_ui_id_is_found_by_the_commands() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    for target in ["canvas/4/param/cutoff", "canvas/4"] {
        let reply = run_ui(&mut ui, &format!(r#"{{"cmd": "locate", "target": "{target}"}}"#))
            .unwrap_or_else(|why| panic!("{target}: {why}"));
        assert!(
            reply.contains_key("x") && reply.contains_key("y"),
            "{target}: {reply:?}"
        );
    }
    run_ui(&mut ui, r#"{"cmd": "hover", "target": "canvas/4/param/cutoff"}"#)
        .unwrap_or_else(|why| panic!("hover: {why}"));
}

/// A crop keeps the pixels inside its region, row by row, and no others.
#[test]
fn a_crop_takes_the_pixels_of_its_region() {
    // A 3 by 2 image whose every pixel says where it is.
    let rgba = (0..2u8)
        .flat_map(|y| (0..3u8).flat_map(move |x| [x, y, 0, 255]))
        .collect();
    let image = kudelma_ui::effect::Image::new(3, 2, 1.0, rgba).unwrap();
    let region = Region {
        x: 1,
        y: 0,
        width: 2,
        height: 2,
    };
    assert_eq!(
        crop(&image, region),
        [1, 0, 0, 255, 2, 0, 0, 255, 1, 1, 0, 255, 2, 1, 0, 255]
    );
}

/// A `screenshot` asks for a capture as an effect, and its answer comes
/// back as `Message::Captured`, which saves and replies: for the whole
/// window, an area, and a target's area. The harness draws the view
/// offscreen on wgpu, so the file is written. With no GPU adapter it
/// answers that there is nothing to capture, and the reply says so.
#[test]
fn a_screenshot_is_a_capture_effect_answered_by_a_message() {
    let mut ui = pointer_ui();
    let drawn = ui.draws_the_canvas();
    // Built as JSON, so a Windows path's backslashes are escaped.
    let dir = TempDir::new("capture-effect");
    let path = dir.join("capture.png").display().to_string();
    for line in [
        json!({"cmd": "screenshot", "path": path}),
        json!({"cmd": "screenshot", "path": path, "rect": [0, 0, 10, 10]}),
        json!({"cmd": "screenshot", "path": path, "target": "4:cutoff", "margin": 4}),
    ]
    .map(|command| command.to_string())
    {
        let _ = std::fs::remove_file(&path);
        let (answer, messages) = drive(&mut ui, &line);
        if drawn {
            assert!(answer.is_ok(), "{line}: {answer:?}");
            assert!(std::path::Path::new(&path).is_file(), "{line}: the image is saved");
        } else {
            assert!(
                answer.unwrap_err().contains("no window to capture"),
                "{line}: with no GPU adapter nothing draws the canvas"
            );
        }
        assert!(
            messages
                .iter()
                .any(|message| matches!(message, Message::Captured { .. })),
            "{line}: the capture's answer is a message"
        );
    }
    let _ = std::fs::remove_file(&path);
}

/// A command's UI messages are their own updates on the next turn, and its
/// answer is read only once they have run (ui-layer.md, section 2, rule 5):
/// `set` answers with the value its messages stored. Before they run,
/// nothing has changed and nothing is answered.
#[test]
fn a_command_answers_after_its_messages_ran() {
    let mut app = crate::ui_test::open_app("subtractive.ron");
    let cutoff = |app: &App| {
        let node = app.session.controller.graph().node(ModuleId(4)).unwrap();
        node.params[param!(filter::SVF, "cutoff").index()]
    };
    let before = cutoff(&app);
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command: serde_json::from_str(r#"{"cmd": "set", "module": 4, "param": "cutoff", "value": 800}"#).unwrap(),
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    app.control(call);
    let posted = app.take_posted();
    assert!(
        matches!(posted.as_slice(), [_, Message::SliderReleased, Message::ControlReply]),
        "{posted:?}"
    );
    assert_eq!(cutoff(&app), before, "the change waits for its own update");
    assert!(receiver.try_recv().is_err(), "and so does the answer");
    for message in posted {
        let _ = app.send(message);
    }
    for _ in 0..FRAMES_BEFORE_ANSWER {
        let _ = app.send(Message::ControlFrame(Instant::now()));
    }
    let answer = receiver.try_recv().expect("answered once drawn").unwrap();
    assert!((answer["value"].as_f64().unwrap() - 800.0).abs() < 1.0, "{answer:?}");
}

/// The control channel's watcher hands each call from a script to the app
/// and waits for its answer before the next line, as the listener does.
#[test]
fn the_control_watcher_hands_each_call_to_the_app() {
    let dir = kudelma_test::TempDir::new("control-watch");
    let script = dir.0.join("one.jsonl");
    std::fs::write(&script, "{\"cmd\": \"snapshot\"}\n").unwrap();
    let listener = Listener::Script(script);
    let calls = crate::watcher::run_for_test(1, move |outlet| watch(&listener, outlet));
    let call = calls.recv().expect("the script's one command");
    assert!(matches!(call.command, Command::Snapshot));
    call.answer(Ok(Map::new()));
    assert!(
        calls.recv_timeout(Duration::from_millis(200)).is_none(),
        "one line, one call"
    );
}

/// Control-channel count edits and UI edits use the same mode change and undo step.
#[test]
fn voice_count_crossings_switch_mode_and_undo_together() {
    let mut app = crate::tests::app();
    app.add_module(&midi::NOTE_IN, kudelma_ui_core::Point::new(100.0, 100.0));
    let module = *app.session.selection.iter().next().unwrap();
    let values = |app: &App| {
        let node = app.session.controller.graph().node(ModuleId(module)).unwrap();
        (
            node.params[param!(midi::NOTE_IN, "voices").index()],
            node.params[param!(midi::NOTE_IN, "mode").index()],
        )
    };
    let set = |app: &mut App, param: &str, value: f32| {
        run(
            app,
            &format!(r#"{{"cmd":"set","module":{module},"param":"{param}","value":{value}}}"#),
        )
        .unwrap();
    };
    assert_eq!(values(&app), (1.0, 2.0));
    set(&mut app, "voices", 8.0);
    assert_eq!(values(&app), (8.0, 0.0));
    run(&mut app, r#"{"cmd":"undo"}"#).unwrap();
    assert_eq!(values(&app), (1.0, 2.0));
    run(&mut app, r#"{"cmd":"redo"}"#).unwrap();
    assert_eq!(values(&app), (8.0, 0.0));
    // Setting mode alone is allowed to store a combination that falls back at runtime.
    set(&mut app, "mode", 3.0);
    assert_eq!(values(&app), (8.0, 3.0));
    let node = app.session.controller.graph().node(ModuleId(module)).unwrap();
    let mode = param!(midi::NOTE_IN, "mode").index();
    assert_eq!(
        node.control_spec(mode).unwrap().options.choices,
        &["Oldest", "Quietest"]
    );
    set(&mut app, "mode", 1.0);
    set(&mut app, "voices", 1.0);
    assert_eq!(values(&app), (1.0, 2.0));
}

/// An empty folder of its own for a test's script files, on any platform.
fn script_dir(name: &str) -> TempDir {
    TempDir::new(&format!("script-{name}"))
}

/// `watch` serves a script file to its end and returns. A script of blank
/// lines sends no call, so nothing reaches the app and nothing is written.
#[test]
fn watch_serves_a_script_file_to_its_end() {
    let dir = script_dir("watch-script");
    let path = dir.join("blank.jsonl");
    std::fs::write(&path, "\n\n").unwrap();
    let (outlet, inlet) = crate::watcher::channel::<Call>(1);
    watch(&Listener::Script(path), outlet);
    assert!(inlet.try_recv().is_none(), "a blank script sends nothing");
}

/// `watch` returns at once for a script that cannot be opened, sending
/// nothing.
#[test]
fn watch_returns_for_a_missing_script() {
    let dir = script_dir("watch-missing");
    let (outlet, inlet) = crate::watcher::channel::<Call>(1);
    watch(&Listener::Script(dir.join("missing.jsonl")), outlet);
    assert!(inlet.try_recv().is_none(), "a missing script sends nothing");
}

/// `watch` runs a socket listener, which returns at once for a path the
/// operating system refuses.
#[cfg(unix)]
#[test]
fn watch_runs_a_socket_listener() {
    let dir = socket_dir("watch-socket");
    let path = dir.join("s".repeat(200));
    let (outlet, _inlet) = crate::watcher::channel::<Call>(1);
    watch(&Listener::Socket(path.clone()), outlet);
    assert!(!path.exists());
}

/// `locate` on a part of the runtime's own, answered in the turn after one
/// that rebuilt it (here learn mode adds its word to the bar) and before
/// any draw, waits for the draw that lays the bar out, through the
/// after-draw effect, and is answered then: once, with real bounds, and
/// with no second wait (ui-layer.md, section 10, rule 6).
#[test]
fn locate_waits_once_for_the_draw_after_a_rebuild() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let found = Found {
        canvas: Some(ui.canvas()),
        ..Default::default()
    };
    let _ = ui.deliver(Message::Learn(crate::learn::Message::Toggle));
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command: serde_json::from_str(r#"{"cmd": "locate", "target": "stats/learning"}"#).unwrap(),
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    let heard = ui.deliver(Message::Located {
        call,
        target: "stats/learning".to_string(),
        found: Box::new(found),
        then: crate::control::AfterSearch::Locate,
    });
    assert!(receiver.try_recv().is_err(), "not answered before the draw: {heard:?}");
    let heard = ui.redraw();
    let reply = receiver
        .try_recv()
        .expect("answered after one draw")
        .unwrap_or_else(|why| panic!("stats/learning: {why}"));
    assert!(reply["width"].as_f64().unwrap_or(0.0) > 0.0, "real bounds: {reply:?}");
    let again = heard.iter().filter(|m| matches!(m, Message::Located { .. })).count();
    assert_eq!(again, 1, "one retry, after the draw");
    let later = ui.redraw();
    assert!(
        !later.iter().any(|m| matches!(m, Message::Located { .. })),
        "and no second one"
    );
}

/// The bar's parts are found by their new UI IDs through the `locate`
/// command itself, which reads the runtime's layout (`Found::find_ours`),
/// inside the bar; the old names, from before the bar moved under `stats`,
/// give an error rather than a wrong place.
#[test]
fn locate_takes_the_bars_new_names_and_refuses_the_old() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().alerts.error(crate::alerts::Cause::File, "save failed");
    ui.app_mut().alerts.say("saved");
    let _ = ui.redraw();
    let bar_top = f64::from(crate::WINDOW.height - crate::style::STATS_BAR_HEIGHT);
    for name in [
        "stats",
        "stats/status",
        "stats/kept",
        "stats/kept/dismiss",
        "stats/patch",
    ] {
        let reply = run_ui(&mut ui, &format!(r#"{{"cmd": "locate", "target": "{name}"}}"#))
            .unwrap_or_else(|why| panic!("{name}: {why}"));
        let number = |key: &str| reply[key].as_f64().unwrap_or(0.0);
        assert!(number("width") > 0.0 && number("height") > 0.0, "{name}: {reply:?}");
        assert!(number("y") >= bar_top, "{name} is in the bar: {reply:?}");
    }
    for old in ["status", "status/kept", "status/dismiss", "status/kept/dismiss"] {
        assert!(
            run_ui(&mut ui, &format!(r#"{{"cmd": "locate", "target": "{old}"}}"#)).is_err(),
            "`{old}` names nothing now"
        );
    }
}

/// A `locate` that the canvas answers needs nothing of the runtime's
/// layout, so it is answered at once, even in the turn after a rebuild of
/// the bar and before the draw that lays it out.
#[test]
fn locate_on_the_canvas_does_not_wait_for_a_rebuild() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let found = Found {
        canvas: Some(ui.canvas()),
        ..Default::default()
    };
    let _ = ui.deliver(Message::Learn(crate::learn::Message::Toggle));
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command: serde_json::from_str(r#"{"cmd": "locate", "target": "4"}"#).unwrap(),
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    let _ = ui.deliver(Message::Located {
        call,
        target: "4".to_string(),
        found: Box::new(found),
        then: crate::control::AfterSearch::Locate,
    });
    let reply = receiver
        .try_recv()
        .expect("answered before any draw")
        .unwrap_or_else(|why| panic!("4: {why}"));
    assert!(reply["width"].as_f64().unwrap_or(0.0) > 0.0, "{reply:?}");
}

/// A script's pointer reaches the stats bar, which `kudelma-ui` draws, by its
/// UI ID, as `locate` does: a hover over the × hovers it, and a press and a
/// release on it dismiss the error (section 10, rule 6).
#[test]
fn scripted_pointer_commands_reach_the_bar() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().alerts.error(crate::alerts::Cause::File, "save failed");
    let _ = ui.redraw();
    let x: kudelma_ui_core::UiId = "stats/status/dismiss".parse().unwrap();
    run_ui(&mut ui, r#"{"cmd": "hover", "target": "stats/status/dismiss"}"#)
        .unwrap_or_else(|why| panic!("hover: {why}"));
    assert_eq!(ui.runtime().hovered(), Some(&x), "the script's hover reached the ×");
    run_ui(&mut ui, r#"{"cmd": "press", "target": "stats/status/dismiss"}"#)
        .unwrap_or_else(|why| panic!("press: {why}"));
    run_ui(
        &mut ui,
        r#"{"cmd": "release", "button": "left", "target": "stats/status/dismiss"}"#,
    )
    .unwrap_or_else(|why| panic!("release: {why}"));
    let _ = ui.redraw();
    assert!(
        ui.app().alerts.kept().is_empty(),
        "the script's click dismissed the error"
    );
}

/// A `locate` whose answer could never come from the runtime's layout, a
/// module that does not exist, answers at once with its error, even in the
/// turn after a rebuild and before the draw.
#[test]
fn locate_on_a_missing_module_answers_at_once() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let found = Found {
        canvas: Some(ui.canvas()),
        ..Default::default()
    };
    let _ = ui.deliver(Message::Learn(crate::learn::Message::Toggle));
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command: serde_json::from_str(r#"{"cmd": "locate", "target": "999999"}"#).unwrap(),
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    let _ = ui.deliver(Message::Located {
        call,
        target: "999999".to_string(),
        found: Box::new(found),
        then: crate::control::AfterSearch::Locate,
    });
    let reply = receiver.try_recv().expect("answered before any draw");
    assert!(reply.is_err(), "no such module: {reply:?}");
}

/// A pointer command aimed at text that a rebuilt view shows waits for the
/// draw that lays it out, as `locate` does: a script that turns learn mode
/// on and hovers "Learning" in the same turn hovers the bar's word.
#[test]
fn a_pointer_command_waits_for_text_a_rebuild_shows() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let _ = ui.deliver(Message::Learn(crate::learn::Message::Toggle));
    run_ui(&mut ui, r#"{"cmd": "hover", "target": "Learning"}"#).unwrap_or_else(|why| panic!("hover: {why}"));
    let learning: kudelma_ui_core::UiId = "stats/learning".parse().unwrap();
    assert_eq!(
        ui.runtime().hovered(),
        Some(&learning),
        "the hover found the bar's word"
    );
}

/// A pointer command aimed at a module's control goes to the control, as
/// `locate` resolves it, even while the stats bar shows the same text.
#[test]
fn a_pointer_command_aims_a_module_target_at_the_canvas() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().alerts.say("4:cutoff");
    let _ = ui.redraw();
    let at = run_ui(&mut ui, r#"{"cmd": "locate", "target": "4:cutoff"}"#).unwrap();
    let pointer =
        run_ui(&mut ui, r#"{"cmd": "hover", "target": "4:cutoff"}"#).unwrap_or_else(|why| panic!("hover: {why}"));
    for key in ["x", "y"] {
        let (want, got) = (at[key].as_f64().unwrap(), pointer[key].as_f64().unwrap());
        assert!(
            (want - got).abs() < 1.0,
            "{key}: the hover went to the knob, {got} for {want}"
        );
    }
}

/// `locate` finds a breadcrumb entry and a toolbar button by UI ID, from
/// the runtime's layout, where the window's root panel puts them
/// (control-channel.md).
#[test]
fn locate_finds_the_toolbar_and_the_breadcrumb_by_ui_id() {
    let mut ui = crate::ui_test::Ui::open("nested-subtractive.ron");
    ui.send(Message::OpenLevel(kudelma_patch::ModulePath::top(2)));
    for (target, id) in [
        ("breadcrumb/2", crate::breadcrumb::breadcrumb_id().with(2u32)),
        ("breadcrumb/patch", crate::breadcrumb::breadcrumb_id().with("patch")),
        ("toolbar/undo", crate::toolbar::toolbar_id().with("undo")),
    ] {
        let reply = run_ui(&mut ui, &format!(r#"{{"cmd": "locate", "target": "{target}"}}"#))
            .unwrap_or_else(|why| panic!("{target}: {why}"));
        let laid = ui.runtime().bounds(&id).expect("laid out");
        let x = reply["x"].as_f64().unwrap();
        let y = reply["y"].as_f64().unwrap();
        assert!(
            (x - f64::from(laid.center_x())).abs() < 0.5,
            "{target}: {reply:?} against {laid:?}"
        );
        assert!(
            (y - f64::from(laid.center_y())).abs() < 0.5,
            "{target}: {reply:?} against {laid:?}"
        );
    }
}

/// A scripted `hover` shows hover text as a real pointer does: the
/// runtime draws it from the pointer it is given, so the script's pointer
/// reaches it (control-channel.md, Pointer commands; before phase 4, the
/// toolkit gave its overlays the real cursor instead).
#[test]
fn a_scripted_hover_shows_hover_text() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut()
        .alerts
        .say("a long status line that a person hovers to read");
    ui.redraw();
    run_ui(&mut ui, r#"{"cmd": "hover", "target": "stats/status"}"#).unwrap();
    ui.lay_out_panels();
    assert_eq!(
        ui.runtime().hover_text().map(|(id, _)| id.clone()),
        Some(crate::stats_bar::stats_id().with("status"))
    );
}

/// Text that looks like a nonexistent UI ID can still be found after layout.
#[test]
fn locate_falls_back_to_status_text_that_looks_like_a_ui_id() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().alerts.say("toolbar/no-such-widget");
    let answer = run_ui(&mut ui, r#"{"cmd":"locate","target":"toolbar/no-such-widget"}"#).unwrap();
    assert!(answer["width"].as_f64().unwrap() > 0.0);
}

/// A physical move cancels the runtime's scripted press before a physical release.
#[test]
fn real_pointer_takeover_cancels_a_scripted_bar_hold() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().alerts.error(crate::alerts::Cause::File, "save failed");
    ui.redraw();
    run_ui(&mut ui, r#"{"cmd":"press","target":"stats/status/dismiss"}"#).unwrap();
    let id = "stats/status/dismiss".parse().unwrap();
    let point = ui.runtime().bounds(&id).unwrap().center();
    ui.move_to(point);
    ui.release();
    assert!(!ui.app().alerts.kept().is_empty());
    ui.press();
    ui.release();
    assert!(ui.app().alerts.kept().is_empty());
}

/// A physical release dropped by the injector leaves the scripted drag intact.
#[test]
fn a_physical_release_during_a_scripted_drag_does_not_cancel_the_bar_press() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().alerts.error(crate::alerts::Cause::File, "save failed");
    ui.redraw();
    ui.move_to(kudelma_ui_core::Point::new(30.0, 100.0));
    let command =
        serde_json::from_str(r#"{"cmd":"drag","from":"stats/status/dismiss","to":"stats/status/dismiss","steps":3}"#)
            .unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    ui.deliver(Message::Control(Call {
        command,
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    }));
    ui.redraw();
    ui.redraw();
    ui.release();
    for _ in 0..9 {
        ui.redraw();
    }
    assert!(receiver.try_recv().unwrap().is_ok());
    assert!(ui.app().alerts.kept().is_empty(), "the script completed its click");
}

/// A named drag end follows a runtime target when resizing moves it.
#[test]
fn a_named_drag_destination_is_resolved_after_resize() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().alerts.error(crate::alerts::Cause::File, "save failed");
    ui.redraw();
    let id = "stats/status/dismiss".parse().unwrap();
    let before = ui.runtime().bounds(&id).unwrap().center();
    let command =
        serde_json::from_str(r#"{"cmd":"drag","from":"stats/status/dismiss","to":"stats/status/dismiss","steps":3}"#)
            .unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    ui.deliver(Message::Control(Call {
        command,
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    }));
    ui.redraw();
    ui.redraw();
    ui.resize(1360.0, 810.0);
    for _ in 0..9 {
        ui.redraw();
    }
    assert!(receiver.try_recv().unwrap().is_ok());
    assert!(ui.app().alerts.kept().is_empty());
    assert_ne!(ui.app().pointer.position().unwrap().y, before.y);
}

/// A captured scripted press cancels the runtime's held Space.
#[test]
fn a_scripted_canvas_press_cancels_space_held_on_the_bar() {
    use kudelma_ui_core::Key;
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().alerts.error(crate::alerts::Cause::File, "save failed");
    ui.redraw();
    let id = "stats/status/dismiss".parse().unwrap();
    let point = ui.runtime().bounds(&id).unwrap().center();
    ui.move_to(point);
    ui.press();
    ui.key_down(Key::Space, false);
    run_ui(&mut ui, r#"{"cmd":"press","target":"4:cutoff"}"#).unwrap();
    ui.key_up(Key::Space);
    assert!(!ui.app().alerts.kept().is_empty());
}

/// The headless GPU capture includes runtime keyboard focus around a bar control.
#[test]
fn a_capture_uses_the_live_runtime_focus_ring() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    if !ui.draws_the_canvas() {
        return;
    }
    ui.app_mut().alerts.error(crate::alerts::Cause::File, "save failed");
    ui.redraw();
    let dir = TempDir::new("bar-focus");
    let path = dir.join("bar.png");
    let command = json!({
        "cmd": "screenshot", "path": path, "target": "stats/status/dismiss", "margin": 2
    })
    .to_string();
    run_ui(&mut ui, &command).unwrap();
    let plain = std::fs::read(&path).unwrap();
    let id: kudelma_ui_core::UiId = "stats/status/dismiss".parse().unwrap();
    ui.a11y_action(&id, accesskit::Action::Focus);
    assert_eq!(ui.runtime().focused(), Some(&id));
    run_ui(&mut ui, &command).unwrap();
    let focused = std::fs::read(&path).unwrap();
    assert_ne!(plain, focused, "focus changes the painted control");
}

/// A script's F1 opens help over the licence chooser opened from Preferences,
/// as a real F1 does, so a script can check help over a dialog (#607,
/// control-channel.md, the `key` row).
#[test]
fn a_scripted_f1_opens_help_over_a_chooser_from_preferences() {
    use crate::input_owner::InputOwner;
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.send(Message::Preferences(crate::settings::Message::Open));
    ui.send(Message::Preferences(crate::settings::Message::ChooseLicence));
    ui.redraw();
    assert_eq!(ui.app().input_owner(), InputOwner::Chooser);
    run_ui(&mut ui, r#"{"cmd": "key", "key": "f1"}"#).unwrap();
    assert_eq!(ui.app().input_owner(), InputOwner::Help);
}

/// A script's Tab in Preferences takes the runtime's path, as a real key
/// does: it moves the focus from Close to the next stop (preferences.md,
/// Keys and focus; control-channel.md).
#[test]
fn a_scripted_tab_moves_the_focus_in_preferences() {
    let mut ui = typing_ui();
    ui.tap(Key::Character(','), Modifiers::platform_shortcut());
    ui.redraw();
    let close = crate::settings::panel::close_id();
    assert_eq!(ui.runtime().focused(), Some(&close));
    let stops = ui.app().preferences_stops();
    run_ui(&mut ui, r#"{"cmd": "key", "key": "tab"}"#).unwrap();
    assert_eq!(ui.runtime().focused(), stops.get(1), "Tab went to the next stop");
}

/// A script's Tab and Shift+Tab move the runtime's focus as a real one
/// does, step by step, in help on a page with links and in the licence
/// chooser: scripted keys take the runtime's key path (#894), so neither
/// overlay needs a route of its own.
#[test]
fn a_scripted_tab_moves_the_focus_as_a_real_one_in_help_and_the_chooser() {
    use kudelma_ui_core::{Key, Modifiers};
    /// An overlay's name, and how to open it.
    type Open = (&'static str, fn(&mut crate::ui_test::Ui));
    let opens: [Open; 2] = [
        ("the chooser", |ui| {
            ui.app_mut().session.document.edit_info(|info| info.license = None);
            ui.send(Message::PatchInfo(crate::patch_info::Message::ChooseLicence));
        }),
        ("help", |ui| {
            ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![4])));
            ui.send(Message::ShowHelp);
        }),
    ];
    for (name, open) in opens {
        for back in [false, true] {
            let modifiers = if back { Modifiers::SHIFT } else { Modifiers::NONE };
            let mut real = typing_ui();
            open(&mut real);
            let _ = real.redraw();
            let start = real.runtime().focused().cloned();
            let mut seen = Vec::new();
            for _ in 0..3 {
                real.tap(Key::Tab, modifiers);
                let _ = real.redraw();
                seen.push(real.runtime().focused().cloned());
            }
            assert!(seen.iter().any(|stop| *stop != start), "{name}: a real Tab moved");
            let mut scripted = typing_ui();
            open(&mut scripted);
            let _ = scripted.redraw();
            let line = if back {
                r#"{"cmd": "key", "key": "tab", "modifiers": ["shift"]}"#
            } else {
                r#"{"cmd": "key", "key": "tab"}"#
            };
            for (step, expected) in seen.iter().enumerate() {
                run_ui(&mut scripted, line).unwrap();
                let _ = scripted.redraw();
                assert_eq!(
                    scripted.runtime().focused(),
                    expected.as_ref(),
                    "{name}, back {back}, step {step}"
                );
            }
        }
    }
}

/// A script's Tab from a control a click focused steps within the
/// inspector's column, as a real Tab does, and selects no tile: from
/// Authors in patch info, and from a module row's value field and slider
/// (UX review of #900, finding 1; control-channel.md). Shift+Tab from
/// Authors, the column's first stop, goes to the top run, as designed.
/// The harness has its own bridge, so it never meets the live window's
/// scripted-key race (a scripted key that arrives before the runtime's
/// turn), which has its own fix: this test is no proof of that one.
#[test]
fn a_scripted_tab_after_a_click_stays_in_the_column() {
    use crate::inspector::ids;
    let click = |ui: &mut crate::ui_test::Ui, id: &kudelma_ui_core::UiId| {
        ui.lay_out_panels();
        let at = ui.runtime().bounds(id).unwrap_or_else(|| panic!("no part {id}"));
        let _ = ui.move_to(kudelma_ui_core::Point::new(
            at.x + at.width / 2.0,
            at.y + at.height / 2.0,
        ));
        let _ = ui.press();
        let _ = ui.release();
        assert_eq!(ui.runtime().focused(), Some(id), "the click focuses {id}");
    };
    let selection = |ui: &crate::ui_test::Ui| format!("{:?}", ui.app().session.selection);
    let cases: [(Vec<u32>, kudelma_ui_core::UiId, kudelma_ui_core::UiId); 3] = [
        (Vec::new(), crate::patch_info::authors_part(), ids::patch()),
        (
            vec![4],
            ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), "value"),
            ids::panel(4),
        ),
        (
            vec![4],
            ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), "value"),
            ids::panel(4),
        ),
    ];
    for (select, id, column) in cases {
        for back in [false, true] {
            let mut ui = typing_ui();
            ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(select.clone())));
            let _ = ui.redraw();
            click(&mut ui, &id);
            let before = selection(&ui);
            let line = if back {
                r#"{"cmd": "key", "key": "tab", "modifiers": ["shift"]}"#
            } else {
                r#"{"cmd": "key", "key": "tab"}"#
            };
            run_ui(&mut ui, line).unwrap();
            let now = ui.runtime().focused().cloned();
            // Back from Authors, patch info's first stop, is the tab list,
            // as a real Shift+Tab goes (`tab_walks_patch_info_top_to_bottom`).
            if back && id == crate::patch_info::authors_part() {
                assert_eq!(
                    now,
                    Some(crate::tabs::tab_id(crate::matrix::Tab::Inspector)),
                    "back from Authors"
                );
                assert_eq!(
                    selection(&ui),
                    before,
                    "a scripted Shift+Tab from Authors selects no tile"
                );
                continue;
            }
            assert!(
                now.as_ref().is_some_and(|now| now.is_under(&column) && *now != id),
                "a scripted Tab from {id} (back: {back}) went to {now:?}"
            );
            assert_eq!(
                selection(&ui),
                before,
                "a scripted Tab from {id} (back: {back}) selects no tile"
            );
        }
    }
}

/// The control channel's `save` commits a draft first, as Save does, and
/// stops with the reason in its reply on one that cannot commit (files.md,
/// Text still being typed).
#[test]
fn save_commits_a_draft_or_says_why_not() {
    let dir = kudelma_test::TempDir::new("control-save-draft");
    let mut app = crate::tests::app();
    let filter = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    let index = { param!(filter::SVF, "cutoff").index() };
    let cutoff = |path: &std::path::Path| {
        crate::patch_file::load(path)
            .unwrap()
            .modules
            .iter()
            .find(|module| module.id == filter.0)
            .and_then(|module| module.params.get("cutoff").and_then(kudelma_core::SavedValue::number))
    };

    app.type_value_draft(filter.0, index, "1234".into());
    let saved = dir.0.join("saved.ron");
    let line = serde_json::json!({ "cmd": "save", "path": saved }).to_string();
    run(&mut app, &line).unwrap();
    assert!(
        cutoff(&saved).is_some_and(|hz| (hz - 1234.0).abs() < 1.0),
        "the draft is in the file"
    );
    assert!(app.session.value_draft.is_none(), "it committed");

    app.type_value_draft(filter.0, index, "abc".into());
    let refused = dir.0.join("refused.ron");
    let line = serde_json::json!({ "cmd": "save", "path": refused }).to_string();
    let error = run(&mut app, &line).unwrap_err();
    assert!(error.starts_with("Patch not saved: "), "{error}");
    assert!(!refused.exists(), "nothing written");
    assert!(app.session.value_draft.is_some(), "the draft is kept");
}

/// `select` and then `locate` on the inspector it rebuilt, fifty times
/// over, alternating two modules: each `locate` waits for the layout of
/// the inspector the `select` asked for, so it finds the new module's row,
/// never the old layout's or none. Before the cut-over settled, a turn
/// that laid out could answer between the two.
#[test]
fn select_then_locate_finds_the_new_inspector_every_time() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let first_param = |ui: &crate::ui_test::Ui, module: u32| {
        ui.app()
            .session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(module))
            .unwrap()
            .descriptor
            .params[0]
            .name
    };
    for round in 0..50 {
        let module = if round % 2 == 0 { 4 } else { 3 };
        run_ui(&mut ui, &format!(r#"{{"cmd": "select", "modules": [{module}]}}"#))
            .unwrap_or_else(|why| panic!("round {round}: select: {why}"));
        let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, first_param(&ui, module));
        let reply = run_ui(&mut ui, &format!(r#"{{"cmd": "locate", "target": "{row}"}}"#))
            .unwrap_or_else(|why| panic!("round {round}: locate {row}: {why}"));
        assert!(
            reply["width"].as_f64().is_some_and(|width| width > 0.0),
            "round {round}: {reply:?}"
        );
    }
}

/// A UI ID that is laid out but scrolled out of view finds nothing, not
/// other text in the window that reads the same as the target, so a
/// pointer command never lands on a different part. A target that names
/// no laid-out part is still found by its text.
#[test]
fn a_scrolled_out_id_is_not_taken_for_text_that_reads_the_same() {
    let target = "inspector/4/param/cutoff";
    let elsewhere = Rect::new(Point::new(5.0, 5.0), kudelma_ui_core::Size::new(40.0, 10.0));
    let laid_out = Rect::new(Point::new(0.0, 900.0), kudelma_ui_core::Size::new(100.0, 20.0));
    let mut found = Found::default();
    found.place_ours(target, |_| Some(laid_out), |_| None, |_| Some(elsewhere));
    assert_eq!(found.ours, None, "not the text elsewhere");
    assert!(found.places.scrolled_out);

    let mut found = Found::default();
    found.place_ours(target, |_| None, |_| None, |_| Some(elsewhere));
    assert_eq!(found.ours, Some(elsewhere), "no such part: its text");
    assert!(!found.places.scrolled_out);
}

/// A real pointer that is lost holds no button: the snapshot stops
/// reporting the button it pressed, as a release would.
#[test]
fn a_lost_real_pointer_holds_no_button() {
    use kudelma_ui_core::{Event, PointerButton, PointerEvent};
    let mut app = crate::tests::app();
    app.pointer = crate::pointer::Pointer::new(true);
    app.pointer.record_seen(Some(Point::new(10.0, 10.0)), None, None);
    let _ = app
        .pointer
        .gate(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)));
    let buttons = |app: &crate::App| app.pointer_state().map(|state| state.buttons).unwrap_or_default();
    assert_eq!(buttons(&app), ["left"], "the real press");
    let _ = app.pointer.gate(&Event::Pointer(PointerEvent::Lost));
    assert!(buttons(&app).is_empty(), "nothing held after the loss");
}

/// A real press, then a script, then the real pointer lost while the
/// script runs, as a cancelled touch is: the loss is held back with the
/// script's events and goes in after them, so the runtime does not keep
/// the press. A cancelled touch sends no release to do it instead.
#[test]
fn a_real_pointer_lost_during_a_script_is_lost_after_it() {
    use kudelma_ui_core::{Event, PointerButton, PointerEvent};
    let pointer = crate::pointer::Pointer::new(true);
    let lost = Event::Pointer(PointerEvent::Lost);
    let pressed = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
    assert!(
        matches!(pointer.gate(&pressed), kudelma_ui::shell::Gate::Pass),
        "the real press goes in"
    );
    let _ = pointer.push(vec![crate::pointer::Step::Wheel { dx: 0.0, dy: 1.0 }]);
    assert!(
        matches!(pointer.gate(&lost), kudelma_ui::shell::Gate::Hold),
        "held while the script runs"
    );
    let script = pointer.next_input(|_| Err("no targets".into()));
    assert!(
        !script.iter().any(|step| step.event == lost),
        "the script's own step first"
    );
    let after = pointer.next_input(|_| Err("no targets".into()));
    assert_eq!(
        after.iter().filter(|step| step.event == lost).count(),
        1,
        "the loss goes in once the script is done: {after:?}"
    );
    assert!(
        pointer.next_input(|_| Err("no targets".into())).is_empty(),
        "and only once"
    );
}

/// A release kept after a held-back loss goes in after the loss, so it
/// cannot click the press the loss cancelled: a cancelled touch, then a
/// second contact that lets go over the same part.
#[test]
fn a_release_after_a_held_back_loss_goes_in_after_it() {
    use kudelma_ui_core::{Event, PointerButton, PointerEvent};
    let pointer = crate::pointer::Pointer::new(true);
    let lost = Event::Pointer(PointerEvent::Lost);
    let released = Event::Pointer(PointerEvent::Released(PointerButton::Left));
    let _ = pointer.gate(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)));
    let _ = pointer.push(vec![crate::pointer::Step::Wheel { dx: 0.0, dy: 1.0 }]);
    let _ = pointer.gate(&lost);
    let _ = pointer.gate(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)));
    let _ = pointer.gate(&released);
    let _ = pointer.next_input(|_| Err("no targets".into()));
    let after: Vec<_> = pointer
        .next_input(|_| Err("no targets".into()))
        .into_iter()
        .map(|step| step.event)
        .collect();
    assert_eq!(after, [lost, released], "the loss first");
}

/// A real release that comes after the script is done, but before the
/// frame that would send a held-back loss, waits behind that loss: the
/// gate sends the loss first, so the release cannot click the press the
/// loss cancelled.
#[test]
fn a_release_before_the_next_frame_waits_behind_a_held_back_loss() {
    use kudelma_ui::shell::Gate;
    use kudelma_ui_core::{Event, PointerButton, PointerEvent};
    let pointer = crate::pointer::Pointer::new(true);
    let lost = Event::Pointer(PointerEvent::Lost);
    let _ = pointer.gate(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)));
    let _ = pointer.push(vec![crate::pointer::Step::Wheel { dx: 0.0, dy: 1.0 }]);
    let _ = pointer.gate(&lost);
    let _ = pointer.next_input(|_| Err("no targets".into()));
    let gate = pointer.gate(&Event::Pointer(PointerEvent::Released(PointerButton::Left)));
    let Gate::After(first) = gate else {
        panic!("the release passed before the loss: {gate:?}");
    };
    let first: Vec<_> = first.into_iter().map(|step| step.event).collect();
    assert_eq!(first, [lost], "the loss goes in first");
    assert!(
        pointer.next_input(|_| Err("no targets".into())).is_empty(),
        "and only once"
    );
}

/// A chord list is found by its name, `MODULE:chord:FIELD:SLOT`, on the
/// tile it draws on, and a press there opens it, as a click does
/// (control-channel.md, Targets).
#[test]
fn a_chord_list_is_located_and_pressed_by_name() {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.seq.chords@1")])"#;
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    let reply = run_ui(&mut ui, r#"{"cmd": "locate", "target": "1:chord:root:chords"}"#).expect("found");
    let at = kudelma_ui_core::Point::new(
        reply["x"].as_f64().expect("an x") as f32,
        reply["y"].as_f64().expect("a y") as f32,
    );
    let tile = ui.app().session.scene.module(1).unwrap().bounds();
    let mut corner = |x, y| ui.canvas().to_window(Point::new(x, y));
    let (top, bottom) = (
        corner(tile.x, tile.y),
        corner(tile.x + tile.width, tile.y + tile.height),
    );
    let on = (top.x..bottom.x).contains(&at.x) && (top.y..bottom.y).contains(&at.y);
    assert!(on, "{reply:?} on the tile");
    run_ui(&mut ui, r#"{"cmd": "press", "target": "1:chord:root:chords"}"#).unwrap();
    run_ui(&mut ui, r#"{"cmd": "release"}"#).unwrap();
    let _ = ui.redraw();
    assert_eq!(
        ui.a11y_tree().focused().expanded(),
        Some(true),
        "the press opened the list"
    );
    let _ = ui.tap(Key::Escape, Modifiers::NONE);
    // The snapshot has a row for each list, with what it shows.
    let snapshot = serde_json::to_value(ui.app().ui_snapshot()).unwrap();
    let rows = snapshot.to_string();
    for (label, text) in [("Root", "No chord"), ("Shape", "Not used"), ("Inversion", "Not used")] {
        let row = format!(r#""kind":"select","label":"{label}""#);
        let at = rows.find(&row).unwrap_or_else(|| panic!("a row for {label}"));
        let fields = &rows[at..at + rows[at..].find('}').unwrap()];
        assert!(fields.contains(&format!(r#""text":"{text}""#)), "{fields}");
    }
}
