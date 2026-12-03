//! Audio and the engine's sample rate (module-data.md, Another sample rate).

use super::*;
use crate::devices::fake::{self as devices, Fake};
use crate::preferences::RateChoice;
use crate::settings::tests::{args, start};
use crate::settings::{Change, Message as Settings};
use std::rc::Rc;

/// The app at 48 kHz with the test modules and one `test.data`, on fake
/// devices, with its preferences in `dir`.
fn playing_app(dir: &Path) -> (App, ModuleId, Rc<Fake>) {
    // Its devices play only what a test steps, so a lost one stands still.
    let fake = Rc::new(Fake {
        tape: Some(loom_host_desktop::Tape::new()),
        ..Fake::new(&[devices::device("Fake A"), devices::device("Fake B")], &[])
    });
    let mut args = args(dir);
    args.test_modules = true;
    let mut app = start(args, &fake);
    let module = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    (app, module, fake)
}

/// Picks another sample rate, and gives back the work that starts.
fn at_rate(app: &mut App, rate: u32) -> Vec<loom_ui::effect::Job<AppMessage>> {
    app.preferences(Settings::Open);
    let change = Settings::Audio(Change::Rate(RateChoice::Hz(rate)));
    let jobs = held_work(app, AppMessage::Preferences(change));
    assert_eq!(app.session.controller.config().sample_rate, rate as f32);
    jobs
}

/// The rate a slot's audio is played at.
fn played_rate(app: &App, module: ModuleId) -> f32 {
    buffer(app, module, 0).unwrap().sample_rate()
}

/// Another rate starts playing at once, and its audio follows. It is made from
/// the original, so going back gives the same samples. None of it is an edit.
#[test]
fn another_rate_converts_the_audio() {
    let dir = TempDir::new("audio-rate");
    let (mut app, module, _) = playing_app(&dir);
    load(&mut app, module, 0, &kick(&dir));
    app.session.edits.history.mark_saved();
    let first = buffer(&app, module, 0).unwrap();
    let steps = app.session.edits.history.len();

    let jobs = at_rate(&mut app, 44_100);
    assert!(app.session.engine.stream.is_playing(), "sound comes first");
    assert_eq!(app.alerts.status(), "Converting audio for 44.1 kHz");
    assert_eq!(played_rate(&app, module), 48_000.0, "silent until it is converted");
    run(&mut app, jobs);
    assert_eq!(app.alerts.status(), "Converted audio for 44.1 kHz");
    let converted = buffer(&app, module, 0).unwrap();
    assert_eq!((converted.sample_rate(), converted.frames()), (44_100.0, 52_920));
    assert!(Arc::ptr_eq(converted.source(), first.source()), "the original is kept");
    assert_eq!(app.session.edits.history.len(), steps);
    assert!(app.session.edits.history.is_saved());

    // The undo history has the converted audio, not the old copy of it.
    app.undo();
    assert_eq!(buffer(&app, module, 0), None);
    app.redo();
    assert!(Arc::ptr_eq(&buffer(&app, module, 0).unwrap(), &converted));

    let jobs = at_rate(&mut app, 48_000);
    run(&mut app, jobs);
    let back = buffer(&app, module, 0).unwrap();
    assert_eq!((back.sample_rate(), back.channel(0)), (48_000.0, first.channel(0)));
}

/// A file picked while audio is converted loads after it, at the new rate.
#[test]
fn a_load_waits_for_the_conversion() {
    let dir = TempDir::new("audio-rate-load");
    let (mut app, module, _) = playing_app(&dir);
    let other = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    load(&mut app, module, 0, &kick(&dir));
    let jobs = at_rate(&mut app, 44_100);
    let none = start_load(&mut app, other, 0, &kick(&dir));
    assert!(none.is_empty(), "one job at a time");
    run(&mut app, jobs);
    assert_eq!(played_rate(&app, module), 44_100.0);
    assert_eq!(played_rate(&app, other), 44_100.0);
    assert_eq!(undo_name(&app).unwrap(), "load audio file into Test Data 3");
}

/// A load that is undone while its audio is converted stays undone. Redo
/// brings it back, and converts it then.
#[test]
fn undo_during_a_conversion_stays_undone() {
    let dir = TempDir::new("audio-rate-undo");
    let (mut app, module, _) = playing_app(&dir);
    load(&mut app, module, 0, &kick(&dir));
    let jobs = at_rate(&mut app, 44_100);
    app.undo();
    run(&mut app, jobs);
    assert_eq!(buffer(&app, module, 0), None);
    app.redo();
    let _ = app.send(AppMessage::Tick);
    assert_eq!(played_rate(&app, module), 44_100.0);
}

/// Audio converted for a rate that changed again meanwhile is dropped.
#[test]
fn a_conversion_for_an_old_rate_is_dropped() {
    let dir = TempDir::new("audio-rate-twice");
    let (mut app, module, _) = playing_app(&dir);
    load(&mut app, module, 0, &kick(&dir));
    let first = at_rate(&mut app, 44_100);
    let second = at_rate(&mut app, 48_000);
    assert!(second.is_empty());
    run(&mut app, first);
    assert_eq!(played_rate(&app, module), 48_000.0);
    assert!(app.session.audio.is_idle());
}

/// A patch loading from disk when the rate changes ends up at the new rate.
#[test]
fn a_file_that_loads_during_a_rate_change_is_converted() {
    let dir = TempDir::new("audio-rate-open");
    let (mut app, module, _) = playing_app(&dir);
    let jobs = start_load(&mut app, module, 0, &kick(&dir));
    let none = at_rate(&mut app, 44_100);
    assert!(none.is_empty());
    run(&mut app, jobs);
    assert_eq!(played_rate(&app, module), 44_100.0);
}

/// A lost device goes over to the next one with sound at once. That it was
/// lost stays on the status line while audio is converted for the new one.
#[test]
fn a_lost_device_is_still_said_while_audio_is_converted() {
    let dir = TempDir::new("audio-rate-lost");
    let (mut app, module, fake) = playing_app(&dir);
    load(&mut app, module, 0, &kick(&dir));
    fake.outputs.borrow_mut().devices[1].default_rate = 44_100;
    fake.remove_device("Fake A");
    app.check_audio(Instant::now());
    assert!(app.session.engine.stream.is_playing());
    let lost = "Audio: \"Fake A\" was lost: it was unplugged. Now playing on \"Fake B\".";
    assert_eq!(app.alerts.status(), lost);
    let jobs = held_work(&mut app, AppMessage::Tick);
    assert_eq!(app.alerts.status(), format!("{lost} Converting audio for 44.1 kHz"));
    run(&mut app, jobs);
    assert_eq!(app.alerts.status(), format!("{lost} Converted audio for 44.1 kHz"));
    assert_eq!(played_rate(&app, module), 44_100.0);
}
