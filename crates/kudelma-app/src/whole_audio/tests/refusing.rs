//! A patch past a limit is refused when it opens, as a safety net for files from
//! elsewhere (module-data.md, Before a patch opens, and Every way in).

use super::looking::{opened, run_all, status};
use super::*;
use crate::FileAction;
use crate::audio_data::tests::saved_song;
use crate::devices::fake::{self as devices, Fake};
use crate::preferences::RateChoice;
use crate::question::Kind;
use crate::recent;
use crate::settings::tests as settings_tests;
use kudelma_core::{input, output};
use kudelma_host_desktop::audio_file::{FILES, Limit};
use kudelma_modules::{io, osc};
use std::rc::Rc;

/// The bytes of files that a patch holds here. The audio of `Own.ron` has more.
const LIMIT: u64 = 100;

/// A window with an empty patch, beside `Own.ron`, whose audio is past the limit here.
fn too_large(name: &str) -> (TempDir, PathBuf, Ui) {
    let dir = TempDir::new(name);
    let own = saved_song(&dir, "Own.ron");
    let mut app = empty_app(&dir);
    assert!(app.replace_with_empty_patch());
    app.session.audio.store.limits.files = LIMIT;
    (dir, own, Ui::with_app(app))
}

/// Asks to open the patch at `path`. Its work runs.
fn ask(ui: &mut Ui, path: &Path) {
    ui.app_mut().open_path(path);
    ui.send(AppMessage::Tick);
    run_all(ui);
}

/// The frames that the app has of the audio of `Own.ron`.
fn frames(ui: &Ui) -> Option<usize> {
    buffer(ui.app(), ModuleId(6), 0).map(|buffer| buffer.frames())
}

/// What the status bar says when `Own.ron` is past the limit of files.
fn refused() -> String {
    format!(
        "Could not open \"Own.ron\": {}. The current patch is unchanged.",
        Limit::Files.of_opened()
    )
}

/// Whether the window shows the refusal of `Own.ron` in its error box, and asks
/// nothing else.
fn shows_the_refusal(ui: &Ui) -> bool {
    let shown = ui.app().overlays.question.as_ref().map(|question| question.kind());
    matches!(shown, Some(Kind::Error { message }) if *message == refused())
}

/// Each way to open a file refuses a patch past a limit. Nothing of its audio is read,
/// nothing is asked, and the open patch stays.
#[test]
fn each_way_in_refuses() {
    let dialog = |ui: &mut Ui, path: &Path| {
        fake::answer_open(Some(path.to_path_buf()));
        ui.send(AppMessage::File(FileAction::Open));
        fake::answer_open(None);
    };
    let recent = |ui: &mut Ui, path: &Path| {
        ui.app_mut().rig.recent.remember(path).unwrap();
        ui.app_mut().open_recent(false);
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
        let (_dir, own, mut ui) = too_large("refusing-ways");
        let session = ui.app().session.id;
        let held = hold_work();
        opens(&mut ui, &own);
        run_all(&mut ui);
        assert_eq!(status(&ui), refused(), "{way}");
        assert_eq!(held.len(), 0, "{way}: nothing is decoded");
        assert!(shows_the_refusal(&ui), "{way}: nothing is asked");
        assert_eq!(ui.app().session.id, session, "{way}");
        assert!(!ui.app().checks.open_waits(), "{way}");
    }
}

/// A window on fake devices at 48 kHz, which can be at 96 kHz, beside `Own.ron`.
fn playing(name: &str) -> (TempDir, PathBuf, Ui, Rc<Fake>) {
    let dir = TempDir::new(name);
    let own = saved_song(&dir, "Own.ron");
    let mut output = devices::device("Fake A");
    output.configs[0].rates.1 = 96_000;
    let fake = Rc::new(Fake {
        tape: Some(kudelma_host_desktop::Tape::new()),
        ..Fake::new(&[output], &[])
    });
    let mut args = settings_tests::args(&dir);
    args.test_modules = true;
    let ui = Ui::with_app(settings_tests::start(args, &fake));
    (dir, own, ui, fake)
}

/// The rate that counts is the one of the device that will play. A new rate between the
/// look and the opening counts again. The patch opens with the audio that has no room
/// at that rate silent, and that is said. Nothing is asked about it.
#[test]
fn the_rate_of_the_next_output_counts() {
    let (_dir, own, mut ui, fake) = playing("refusing-rate");
    // No converted audio has room, and at 48 kHz there is none.
    ui.app_mut().session.audio.store.limits.converted = 0;
    edit(ui.app_mut());
    ask(&mut ui, &own);
    let question = ui
        .app()
        .overlays
        .question
        .as_ref()
        .map(|question| question.model().title);
    assert!(
        question
            .as_deref()
            .is_some_and(|title| title.starts_with("Save changes")),
        "{question:?}"
    );
    fake.outputs.borrow_mut().devices[0].default_rate = 96_000;
    ui.send(AppMessage::Question(QuestionMessage::Answer(Answer::DontSave)));
    run_all(&mut ui);
    assert!(ui.app().overlays.question.is_none());
    assert_eq!(opened(&ui), Some(&*own));
    assert_eq!(ui.app().session.controller.config().sample_rate, 96_000.0);
    assert_eq!(ui.app().audio_count().silent_sounds, 1);
    assert_eq!(frames(&ui), None, "what is silent is not loaded");
    assert!(status(&ui).contains("for 96 kHz"), "{}", status(&ui));
}

/// With a preference for another rate, the app counts at that rate too, and with a lost
/// device at the rate that the engine had.
#[test]
fn a_lost_device_keeps_its_rate() {
    let (_dir, _own, mut ui, fake) = playing("refusing-lost");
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

/// The open patch plays on while the look runs, and after the refusal.
#[test]
fn the_open_patch_plays_on() {
    let (_dir, own, mut ui, fake) = playing("refusing-tape");
    ui.app_mut().session.audio.store.limits.files = LIMIT;
    let tape = fake.tape.clone().unwrap();
    let controller = &mut ui.app_mut().session.controller;
    let sine = controller.add_module(&osc::OSCILLATOR).unwrap();
    let out = controller.add_module(&io::AUDIO_OUT).unwrap();
    controller
        .connect_ports(sine, output!(osc::OSCILLATOR, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    controller.commit().unwrap();
    let is_silent = |ui: &Ui| {
        assert!(ui.app().session.engine.stream.is_playing());
        let before = tape.len();
        tape.step(4_800);
        tape.left()[before..].iter().all(|sample| *sample == 0.0)
    };
    assert!(!is_silent(&ui), "it plays");
    ui.app_mut().open_path(&own);
    assert!(!is_silent(&ui), "during the look");
    ui.send(AppMessage::Tick);
    run_all(&mut ui);
    assert_eq!(status(&ui), refused());
    assert!(!is_silent(&ui), "after the refusal");
}

/// The command line for `Own.ron` in `dir`, whose audio file is one byte past the limit
/// of files. Its end is empty, so it takes no disk.
fn too_large_args(dir: &TempDir) -> crate::Args {
    let own = saved_song(dir, "Own.ron");
    let audio = dir.join("Own.audio/a-6-audio.1.flac");
    let file = std::fs::OpenOptions::new().write(true).open(audio).unwrap();
    file.set_len(FILES + 1).unwrap();
    crate::Args {
        patch: Some(own),
        ..start_args(dir)
    }
}

/// A patch past a limit on the command line leaves the window with an empty patch, and
/// the status bar says why.
#[test]
fn a_patch_at_the_start_is_refused() {
    let dir = TempDir::new("refusing-start");
    let mut ui = Ui::with_app(App::new(too_large_args(&dir)));
    ui.send(AppMessage::Tick);
    run_all(&mut ui);
    assert_eq!(opened(&ui), None);
    assert!(shows_the_refusal(&ui));
    assert_eq!(status(&ui), refused());
}

/// A run that the control channel drives starts with an empty patch, and the terminal
/// says why its patch did not open.
#[test]
fn a_driven_run_says_why_it_starts_empty() {
    let dir = TempDir::new("refusing-driven");
    let mut args = too_large_args(&dir);
    args.control.control_script = Some(dir.join("none.jsonl"));
    terminal::fake::take();
    let ui = Ui::with_app(App::new(args));
    let lines = terminal::fake::take();
    let line = format!("kudelma-app: Could not open \"Own.ron\": {}.", Limit::Files.of_opened());
    assert!(lines.contains(&line), "{lines:?}");
    assert_eq!(opened(&ui), None);
    assert!(ui.app().overlays.question.is_none());
}

/// With no output device at start, the rate that counts is 48 kHz. `Own.ron`'s audio is
/// at 48 kHz, so it needs no converted audio, and it opens with nothing silent even
/// when there is no room for converted audio (module-data.md, The rate that counts).
#[test]
fn no_device_at_start_counts_48_khz() {
    let dir = TempDir::new("refusing-no-device");
    let own = saved_song(&dir, "Own.ron");
    let fake = Rc::new(Fake::new(&[], &[]));
    let mut args = settings_tests::args(&dir);
    args.test_modules = true;
    let mut ui = Ui::with_app(settings_tests::start(args, &fake));
    assert_eq!(ui.app().next_output().map(|next| next.rate), Ok(48_000.0));
    ui.app_mut().session.audio.store.limits.converted = 0;
    ask(&mut ui, &own);
    assert_eq!(opened(&ui), Some(&*own));
    assert_eq!(ui.app().audio_count().silent_sounds, 0);
    assert!(frames(&ui).is_some(), "the audio is loaded");
}

/// A device that starts at another rate counts at that rate, not at 48 kHz. A patch
/// opened on it opens with the audio that has no room at that rate silent, and that
/// is said (module-data.md, The rate that counts).
#[test]
fn a_device_that_starts_at_another_rate_opens_the_rest() {
    let dir = TempDir::new("refusing-start-rate");
    let own = saved_song(&dir, "Own.ron");
    let mut output = devices::device("Fake A");
    output.configs[0].rates.1 = 96_000;
    output.default_rate = 96_000;
    let fake = Rc::new(Fake::new(&[output], &[]));
    let mut args = settings_tests::args(&dir);
    args.test_modules = true;
    let mut ui = Ui::with_app(settings_tests::start(args, &fake));
    assert_eq!(ui.app().next_output().map(|next| next.rate), Ok(96_000.0));
    ui.app_mut().session.audio.store.limits.converted = 0;
    ask(&mut ui, &own);
    assert_eq!(opened(&ui), Some(&*own));
    assert_eq!(ui.app().session.controller.config().sample_rate, 96_000.0);
    assert_eq!(ui.app().audio_count().silent_sounds, 1);
    assert_eq!(frames(&ui), None, "what is silent is not loaded");
    assert!(status(&ui).contains("for 96 kHz"), "{}", status(&ui));
}
