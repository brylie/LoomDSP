//! The question about large audio when a patch opens (module-data.md, The question).

use super::looking::{opened, run_all, status};
use super::*;
use crate::FileAction;
use crate::audio_data::tests::saved_song;
use crate::devices::fake::{self as devices, Fake};
use crate::overlays::access::{answer_id, question_id};
use crate::preferences::RateChoice;
use crate::question::Model;
use crate::recent;
use crate::settings::tests as settings_tests;
use accesskit::Role;
use loom_ui_core::{Key, Modifiers};
use std::rc::Rc;

/// The bytes that go without a question here. The audio of `Own.ron` has more.
const POINT: u64 = 100;

/// A window with an empty patch, beside `Own.ron`, whose audio is large here.
fn large(name: &str) -> (TempDir, PathBuf, Ui) {
    let dir = TempDir::new(name);
    let own = saved_song(&dir, "Own.ron");
    let mut app = empty_app(&dir);
    assert!(app.replace_with_empty_patch());
    app.session.audio.store.limits.ask_files = POINT;
    (dir, own, Ui::with_app(app))
}

/// What is asked, if something is.
fn model(ui: &Ui) -> Option<Model> {
    Some(ui.app().overlays.question.as_ref()?.model())
}

/// The title of the question.
fn title(ui: &Ui) -> String {
    model(ui).map(|model| model.title).unwrap_or_default()
}

/// Answers the question.
fn press(ui: &mut Ui, answer: Answer) {
    assert!(model(ui).is_some(), "{}", status(ui));
    ui.send(AppMessage::Question(QuestionMessage::Answer(answer)));
}

/// Asks to open the patch at `path`. Its work runs, up to the question.
fn ask(ui: &mut Ui, path: &Path) {
    ui.app_mut().open_path(path);
    ui.send(AppMessage::Tick);
    run_all(ui);
}

/// The frames that the app has of the audio of `Own.ron`.
fn frames(ui: &Ui) -> Option<usize> {
    buffer(ui.app(), ModuleId(6), 0).map(|buffer| buffer.frames())
}

/// What is asked before `Own.ron` opens.
const ASKED: &str = "Open \"Own.ron\" with large audio?";
/// What is said when it does not open.
const NOT_OPENED: &str = "\"Own.ron\" was not opened.";

/// Each way to open a file asks. Nothing of its audio is read before the answer. Cancel
/// keeps the patch, and says so. Open anyway opens it.
#[test]
fn each_way_in_asks() {
    let dialog = |ui: &mut Ui, path: &Path| {
        fake::answer_open(Some(path.to_path_buf()));
        ui.send(AppMessage::File(FileAction::Open));
        fake::answer_open(None);
    };
    let recent = |ui: &mut Ui, path: &Path| {
        ui.app_mut().rig.recent.remember(path).unwrap();
        ui.app_mut().open_recent_list();
        ui.send(AppMessage::Recent(recent::Message::Pick(0)));
    };
    let drop = |ui: &mut Ui, path: &Path| {
        ui.app_mut().file_dropped(path.to_path_buf());
        ui.send(AppMessage::DropsDone);
    };
    let example = |ui: &mut Ui, path: &Path| {
        let folder = path.parent().unwrap().to_path_buf();
        ui.app_mut().run_files.set_examples(Some(folder));
        ask(ui, path);
    };
    type Way<'a> = (&'a str, &'a dyn Fn(&mut Ui, &Path));
    let ways: [Way<'_>; 5] = [
        ("dialog", &dialog),
        ("recent", &recent),
        ("patches", &pick_in_your_patches),
        ("drop", &drop),
        ("example", &example),
    ];
    for (way, opens) in ways {
        let (_dir, own, mut ui) = large("asking-ways");
        let session = ui.app().session.id;
        let held = hold_work();
        opens(&mut ui, &own);
        run_all(&mut ui);
        assert_eq!(title(&ui), ASKED, "{way}: {}", status(&ui));
        assert_eq!(held.len(), 0, "{way}: no work without an answer");
        press(&mut ui, Answer::Cancel);
        assert_eq!(status(&ui), NOT_OPENED, "{way}");
        assert_eq!(ui.app().session.id, session, "{way}");
        assert!(!ui.app().checks.open_waits(), "{way}");

        opens(&mut ui, &own);
        run_all(&mut ui);
        press(&mut ui, Answer::OpenAnyway);
        assert_eq!(frames(&ui), None, "{way}: it is loaded after it opened");
        run_all(&mut ui);
        assert_eq!(frames(&ui), Some(FRAMES), "{way}");
        assert_eq!(model(&ui), None, "{way}");
        // An example is an untitled copy.
        let file = (way != "example").then_some(&*own);
        assert_eq!(opened(&ui), file, "{way}");
    }
}

/// The question has its sentences in order, and Cancel first. It says which patch goes
/// only when that has content.
#[test]
fn the_question_says_what_it_replaces() {
    let (dir, own, mut ui) = large("asking-words");
    ask(&mut ui, &own);
    let trust = "Open it only if you trust where it came from.";
    let asked = model(&ui).unwrap();
    assert_eq!(asked.buttons, ["cancel", "open-anyway"]);
    assert_eq!((asked.highlight, asked.primary), ("cancel", "cancel"));
    assert!(
        asked.text.starts_with("\"Own.ron\" holds 1 MB of audio."),
        "{}",
        asked.text
    );
    assert!(asked.text.ends_with(&format!("of memory. {trust}")), "{}", asked.text);
    press(&mut ui, Answer::Cancel);

    edit(ui.app_mut());
    assert!(ui.app_mut().write_to(dir.join("Mine.ron")));
    ask(&mut ui, &own);
    let replaces = format!("Opening it replaces \"Mine.ron\". {trust}");
    let asked = model(&ui).unwrap();
    assert!(asked.text.ends_with(&replaces), "{}", asked.text);
}

/// The question about unsaved changes comes after this one. Cancel in each says that the
/// patch was not opened.
#[test]
fn unsaved_changes_come_after_large_audio() {
    let (_dir, own, mut ui) = large("asking-both");
    edit(ui.app_mut());
    let before = ui.app().current_patch();
    ask(&mut ui, &own);
    assert_eq!(title(&ui), ASKED);
    press(&mut ui, Answer::OpenAnyway);
    assert_eq!(title(&ui), "Save changes to \"Untitled\" before opening \"Own.ron\"?");
    press(&mut ui, Answer::Cancel);
    assert_eq!(status(&ui), NOT_OPENED);
    assert_eq!(ui.app().current_patch(), before);

    ask(&mut ui, &own);
    press(&mut ui, Answer::OpenAnyway);
    press(&mut ui, Answer::DontSave);
    assert_eq!(opened(&ui), Some(&*own));
}

/// The focus is on Cancel, Enter and Escape give it, Tab stays inside, and a screen
/// reader hears the title and the text. Then the focus is where it was.
#[test]
fn the_question_is_for_the_keyboard_and_the_reader() {
    for key in [Key::Enter, Key::Escape] {
        let (_dir, own, mut ui) = large("asking-keys");
        let before = ui.a11y_tree().focused().ui_id().cloned();
        ask(&mut ui, &own);
        let _ = ui.redraw();
        let asked = model(&ui).unwrap();
        let tree = ui.a11y_tree();
        assert_eq!(tree.focused().ui_id(), Some(&answer_id("cancel")));
        let node = tree.node_by_id(&question_id());
        assert_eq!((node.role(), node.name()), (Role::AlertDialog, Some(&*asked.title)));
        let text = tree.node_by_id(&question_id().with("text"));
        assert_eq!(text.value(), Some(&*asked.text));
        for stop in ["open-anyway", "cancel"] {
            ui.tap(Key::Tab, Modifiers::default());
            assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&answer_id(stop)));
        }
        ui.tap(key, Modifiers::default());
        let _ = ui.redraw();
        assert_eq!(model(&ui), None);
        let said = spoken(&mut ui).map(|(said, _)| said);
        assert_eq!(said.as_deref(), Some(NOT_OPENED));
        assert_eq!(ui.a11y_tree().focused().ui_id().cloned(), before);
    }
}

/// A yes is kept when a save makes the app read the files again, and the app asks again
/// only for more.
#[test]
fn a_yes_is_for_as_much() {
    let (dir, own, mut ui) = large("asking-more");
    edit(ui.app_mut());
    let to_the_save = |ui: &mut Ui| {
        ask(ui, &own);
        press(ui, Answer::OpenAnyway);
        assert!(title(ui).starts_with("Save changes"), "{}", title(ui));
        ui.app_mut().checks.saved();
    };
    to_the_save(&mut ui);
    press(&mut ui, Answer::DontSave);
    run_all(&mut ui);
    assert_eq!(opened(&ui), Some(&*own), "{}", title(&ui));

    edit(ui.app_mut());
    to_the_save(&mut ui);
    // A larger one takes its place. Its header is the same.
    let audio = dir.join("Own.audio/a-6-audio.1.flac");
    let file = std::fs::OpenOptions::new().write(true).open(audio).unwrap();
    file.set_len(2_000_000).unwrap();
    press(&mut ui, Answer::DontSave);
    run_all(&mut ui);
    assert_eq!(title(&ui), ASKED, "for more");
    let text = model(&ui).unwrap().text;
    assert!(text.contains("holds 2 MB of audio"), "{text}");
    press(&mut ui, Answer::OpenAnyway);
    assert_eq!(model(&ui), None, "changes that were given up are not asked about again");
    assert_eq!(opened(&ui), Some(&*own));
}

/// A patch file that is replaced after the yes, with no save by the app, does not open:
/// what was read does.
#[test]
fn what_was_asked_about_is_what_opens() {
    let (_dir, own, mut ui) = large("asking-replaced");
    ask(&mut ui, &own);
    std::fs::write(&own, "Patch(version: 1, metadata: Metadata(name: \"Other\"))").unwrap();
    press(&mut ui, Answer::OpenAnyway);
    run_all(&mut ui);
    assert_eq!(frames(&ui), Some(FRAMES));
    assert_ne!(ui.app().session.document.name(), "Other");
}

/// A newer open takes the question of the older one away, and a yes to one is none for
/// the other.
#[test]
fn a_newer_open_asks_for_itself() {
    let (dir, own, mut ui) = large("asking-newer");
    let other = saved_song(&dir, "Other.ron");
    ask(&mut ui, &own);
    assert_eq!(title(&ui), ASKED);
    ask(&mut ui, &other);
    assert_eq!(title(&ui), "Open \"Other.ron\" with large audio?");
    press(&mut ui, Answer::OpenAnyway);
    run_all(&mut ui);
    assert_eq!(opened(&ui), Some(&*other));
    ask(&mut ui, &own);
    assert_eq!(title(&ui), ASKED, "the yes went with its patch");
}

/// Of 100 opens in a row, one waits, with one look, and one question is asked.
#[test]
fn many_opens_leave_one_question() {
    let (_dir, own, mut ui) = large("asking-many");
    let asked = ui.app().overlays.questions_asked();
    let held = hold_work();
    for _ in 0..100 {
        ui.app_mut().open_path(&own);
        ui.deliver(AppMessage::Tick);
    }
    assert_eq!(held.len(), 1, "one look in the folder");
    run_all(&mut ui);
    assert_eq!(title(&ui), ASKED);
    assert_eq!(ui.app().overlays.questions_asked(), asked + 1);
    press(&mut ui, Answer::OpenAnyway);
    assert_eq!(opened(&ui), Some(&*own));
}

/// A window on fake devices at 48 kHz, which can be at 96 kHz, beside `Own.ron`.
fn playing(name: &str) -> (TempDir, PathBuf, Ui, Rc<Fake>) {
    let dir = TempDir::new(name);
    let own = saved_song(&dir, "Own.ron");
    let mut output = devices::device("Fake A");
    output.configs[0].rates.1 = 96_000;
    let fake = Rc::new(Fake {
        tape: Some(loom_host_desktop::Tape::new()),
        ..Fake::new(&[output], &[])
    });
    let mut args = settings_tests::args(&dir);
    args.test_modules = true;
    let ui = Ui::with_app(settings_tests::start(args, &fake));
    (dir, own, ui, fake)
}

/// The rate that counts is the one of the device that will play. A new rate between the
/// question and the opening counts again, and asks when more files will be silent. They
/// are silent then, and no other.
#[test]
fn the_rate_of_the_next_output_counts() {
    let (_dir, own, mut ui, fake) = playing("asking-rate");
    // No converted audio has room, and at 48 kHz there is none.
    ui.app_mut().session.audio.store.limits.converted = 0;
    edit(ui.app_mut());
    ask(&mut ui, &own);
    assert!(title(&ui).starts_with("Save changes"), "{}", title(&ui));
    fake.outputs.borrow_mut().devices[0].default_rate = 96_000;
    press(&mut ui, Answer::DontSave);
    assert_eq!(title(&ui), "Open \"Own.ron\" with some audio silent?");
    let text = model(&ui).unwrap().text;
    assert!(text.starts_with("At 96 kHz, 1 file will be silent."), "{text}");
    press(&mut ui, Answer::OpenAnyway);
    run_all(&mut ui);
    assert_eq!(model(&ui), None);
    assert_eq!(opened(&ui), Some(&*own));
    assert_eq!(ui.app().session.controller.config().sample_rate, 96_000.0);
    assert_eq!(ui.app().audio_count().silent_sounds, 1);
    assert_eq!(frames(&ui), None, "what is silent is not loaded");
}

/// With a preference for another rate, the app counts at that rate too, and with a lost
/// device at the rate that the engine had.
#[test]
fn a_lost_device_keeps_its_rate() {
    let (_dir, _own, mut ui, fake) = playing("asking-lost");
    assert_eq!(ui.app().next_output().map(|next| next.rate), Ok(48_000.0));
    let app = ui.app_mut();
    app.preferences(crate::settings::Message::Open);
    let change = crate::settings::Change::Rate(RateChoice::Hz(96_000));
    app.preferences(crate::settings::Message::Audio(change));
    assert_eq!(app.next_output().map(|next| next.rate), Ok(96_000.0));
    fake.remove_device("Fake A");
    app.check_audio(Instant::now());
    assert!(!app.session.engine.stream.is_playing());
    assert_eq!(app.next_output().map(|next| next.rate), Ok(96_000.0));
}

/// The open patch plays on while the question is there, also after Cancel.
#[test]
fn the_open_patch_plays_on() {
    let (_dir, own, mut ui, fake) = playing("asking-tape");
    ui.app_mut().session.audio.store.limits.ask_files = POINT;
    let tape = fake.tape.clone().unwrap();
    let controller = &mut ui.app_mut().session.controller;
    let sine = controller.add_module("loom.osc.sine").unwrap();
    let out = controller.add_module("loom.io.audio-out").unwrap();
    controller.connect_named(sine, "out", out, "in").unwrap();
    controller.commit().unwrap();
    let is_silent = |ui: &Ui| {
        assert!(ui.app().session.engine.stream.is_playing());
        let before = tape.len();
        tape.step(4_800);
        tape.left()[before..].iter().all(|sample| *sample == 0.0)
    };
    assert!(!is_silent(&ui), "it plays");
    ask(&mut ui, &own);
    assert_eq!(title(&ui), ASKED);
    assert!(!is_silent(&ui), "under the question");
    press(&mut ui, Answer::Cancel);
    assert!(!is_silent(&ui), "after Cancel");
}

/// The command line for `Own.ron` in `dir`, whose audio file has more than 64 MB. Its end
/// is empty, so it takes no disk.
fn large_args(dir: &TempDir) -> crate::Args {
    let own = saved_song(dir, "Own.ron");
    let audio = dir.join("Own.audio/a-6-audio.1.flac");
    let file = std::fs::OpenOptions::new().write(true).open(audio).unwrap();
    file.set_len(70_000_000).unwrap();
    crate::Args {
        patch: Some(own),
        ..start_args(dir)
    }
}

/// A patch on the command line asks in the empty window, also with `--large-audio`, as
/// the player can answer. Cancel stays empty, and a yes opens it.
#[test]
fn a_patch_at_the_start_asks() {
    for large_audio in [false, true] {
        for yes in [false, true] {
            let dir = TempDir::new("asking-start");
            let mut args = large_args(&dir);
            args.large_audio = large_audio;
            let mut ui = Ui::with_app(App::new(args));
            ui.send(AppMessage::Tick);
            assert_eq!(title(&ui), ASKED);
            let text = model(&ui).unwrap().text;
            assert!(text.contains("The usual limit is 64 MB."), "{text}");
            assert!(!text.contains("replaces"), "{text}");
            press(&mut ui, if yes { Answer::OpenAnyway } else { Answer::Cancel });
            let own = dir.join("Own.ron");
            assert_eq!(opened(&ui), yes.then_some(&*own));
            if !yes {
                assert_eq!(status(&ui), NOT_OPENED);
            }
        }
    }
}

/// A run that the control channel drives starts with the question, and the terminal says
/// why its patch is not open yet. Its client answers with `toolbar`: a yes opens it, and
/// Cancel leaves the window empty.
#[test]
fn a_driven_run_starts_with_the_question() {
    for yes in [false, true] {
        let dir = TempDir::new("asking-driven");
        let mut args = large_args(&dir);
        args.control.control_script = Some(dir.join("none.jsonl"));
        // It is for a run that nobody answers.
        args.large_audio = true;
        terminal::fake::take();
        let mut ui = Ui::with_app(App::new(args));
        assert_eq!(title(&ui), ASKED);
        let lines = terminal::fake::take();
        let line = lines.last().unwrap();
        assert!(
            line.starts_with("loom-app: \"Own.ron\" is not open yet: it holds 70 MB"),
            "{line}"
        );
        assert!(line.ends_with("Answer with open-anyway or cancel."), "{line}");
        assert_eq!(opened(&ui), None);
        use crate::control::tests::{show_frames, start};
        let button = if yes { "open-anyway" } else { "cancel" };
        let line = serde_json::json!({ "cmd": "toolbar", "button": button }).to_string();
        let answered = start(ui.app_mut(), &line);
        show_frames(ui.app_mut());
        assert!(answered.try_recv().unwrap().is_ok());
        let own = dir.join("Own.ron");
        assert_eq!(opened(&ui), yes.then_some(&*own));
    }
}

/// The question does not come up during a drag. It comes up after it.
#[test]
fn the_question_waits_for_a_drag() {
    let (_dir, own, mut ui) = large("asking-drag");
    ui.send(AppMessage::Canvas(CanvasEvent::GestureStart));
    ask(&mut ui, &own);
    assert!(model(&ui).is_none(), "{}", title(&ui));
    ui.send(AppMessage::Canvas(CanvasEvent::GestureEnd));
    assert_eq!(title(&ui), ASKED);
}

/// After Cancel and after Escape, the focus is on the button where it was.
#[test]
fn the_focus_goes_back_to_a_button() {
    for by_key in [false, true] {
        let (_dir, own, mut ui) = large("asking-button");
        let button = crate::toolbar::toolbar_id().with("new");
        ui.send(AppMessage::ToolbarFocus(Some(button.clone())));
        let _ = ui.redraw();
        assert_eq!(ui.runtime().focused(), Some(&button));
        ask(&mut ui, &own);
        assert_ne!(ui.runtime().focused(), Some(&button));
        if by_key {
            ui.tap(Key::Escape, Modifiers::NONE);
        } else {
            press(&mut ui, Answer::Cancel);
        }
        let _ = ui.redraw();
        assert_eq!(status(&ui), NOT_OPENED);
        assert_eq!(ui.runtime().focused(), Some(&button));
    }
}
