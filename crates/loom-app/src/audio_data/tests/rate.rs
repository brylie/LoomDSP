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

/// Audio that the slot refuses after a conversion is not converted again after
/// every message, and the warning says why.
#[test]
fn a_refused_conversion_is_tried_once() {
    let dir = TempDir::new("audio-rate-refused");
    let (mut app, module, _) = playing_app(&dir);
    load(&mut app, module, 0, &kick(&dir));
    let jobs = at_rate(&mut app, 44_100);
    drop(jobs);
    let Some(job) = app.session.audio.job.clone() else {
        panic!("nothing is converted");
    };
    let empty = Loaded {
        buffer: Arc::new(Buffer::new(vec![Vec::new()], 44_100.0)),
        path: PathBuf::new(),
        stamp: None,
        changes: audio_file::Changes::default(),
        encoded: None,
        digest: None,
    };
    let arrived = Arrived {
        session: app.session.id,
        job,
        result: Ok(empty),
    };
    let next = held_work(&mut app, AppMessage::AudioData(Message::Arrived(Box::new(arrived))));
    assert!(next.is_empty(), "it is not tried again");
    assert!(held_work(&mut app, AppMessage::Tick).is_empty());
    assert!(
        app.alerts.status().contains("the audio is empty"),
        "{}",
        app.alerts.status()
    );
    assert_eq!(played_rate(&app, module), 48_000.0);
}

/// Audio that has no room at the new rate is silent: its row says so, and the
/// message names the module. It is converted once other audio leaves, and the
/// message does not come twice.
#[test]
fn audio_without_room_says_so_and_is_tried_again() {
    let dir = TempDir::new("audio-rate-full");
    let (mut app, first, _) = playing_app(&dir);
    let second = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    for module in [first, second] {
        load(&mut app, module, 0, &kick(&dir));
    }
    // Room for the copies of one of them at 44.1 kHz, not of both.
    app.session.audio.store.limits.converted = 500_000;
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    let said = app.alerts.status().to_string();
    let reason = "for 44.1 kHz: the patch's audio would need more than 1 GB of memory. \
                  It is silent until the rate is lower";
    assert_eq!(said, format!("Could not convert the audio of Test Data 3 {reason}"));
    assert_eq!(rows(&mut app, first)[0].0, "1.20 s, stereo");
    assert_eq!(rows(&mut app, second)[0].0, "1.20 s, stereo, silent at 44.1 kHz");
    // An edit that frees no room tries nothing again, and one that does, does.
    app.session.controller.add_module("test.data").unwrap();
    app.commit();
    assert!(held_work(&mut app, AppMessage::Tick).is_empty());
    app.edit(|app| {
        app.delete_modules(&[first.0]);
    });
    let _ = app.send(AppMessage::Tick);
    assert_eq!(played_rate(&app, second), 44_100.0);
    assert_eq!(rows(&mut app, second)[0].0, "1.20 s, stereo");
    assert!(!app.alerts.status().contains("Could not"), "{}", app.alerts.status());
}

/// Audio that would take the room of a part that is not in use is refused, also in an
/// earlier module. A short sound that still has room goes in.
#[test]
fn a_held_part_keeps_its_room() {
    let dir = TempDir::new("audio-rate-held");
    let (mut app, earlier, _) = playing_app(&dir);
    let part = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    load(&mut app, part, 0, &kick(&dir));
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    let _ = app.send(AppMessage::MakeSlot {
        module: part.0,
        role: "loom.role.source".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(part).unwrap();
    let _ = app.send(AppMessage::SwapSlot {
        slot: slot.0,
        to: crate::slots::SwapTarget::Module("loom.osc.sine@1".to_string()),
    });
    app.finish_all_fades();
    let held = app.audio_count().amounts;
    assert!(held.converted > 0 && held.places == 1, "{held:?}");

    // The held part just fits, with a few samples to spare.
    app.session.audio.store.limits.converted = held.converted + 64;
    load(&mut app, earlier, 0, &kick(&dir));
    assert_eq!(
        app.alerts.status(),
        "Could not load kick.wav: the patch's audio would need more than 1 GB of memory at 44.1 kHz. \
         Choose a lower sample rate in Preferences"
    );
    assert_eq!(buffer(&app, earlier, 0), None);
    let click = dir.join("click.wav");
    write_wav(&click, 1, 48_000, 1, 1.0);
    load(&mut app, earlier, 0, &click);
    assert!(app.alerts.status().starts_with("Loaded"), "{}", app.alerts.status());
    assert!(app.audio_count().silent.is_empty());
}

/// A click of one sample at a high rate survives a lower one.
#[test]
fn a_one_sample_click_is_converted() {
    let dir = TempDir::new("audio-rate-click");
    let (mut app, module, _) = playing_app(&dir);
    let click = dir.join("click.wav");
    write_wav(&click, 1, 192_000, 1, 1.0);
    load(&mut app, module, 0, &click);
    assert_eq!(buffer(&app, module, 0).unwrap().frames(), 1);
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    let click = buffer(&app, module, 0).unwrap();
    assert_eq!((click.frames(), click.sample_rate()), (1, 44_100.0));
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

/// Audio that was copied at one rate and pasted at another is converted from its
/// original, as the audio in the patch is.
#[test]
fn a_paste_after_a_rate_change_is_converted() {
    let dir = TempDir::new("audio-rate-paste");
    let (mut app, module, _) = playing_app(&dir);
    load(&mut app, module, 0, &kick(&dir));
    let first = buffer(&app, module, 0).unwrap();
    app.session.selection = [module.0].into();
    let text = super::clipboard::taken(&mut app, App::copy);
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    let pasted = super::clipboard::paste(&mut app, &text);
    let _ = app.send(AppMessage::Tick);
    let converted = buffer(&app, pasted, 0).unwrap();
    assert_eq!((converted.sample_rate(), converted.frames()), (44_100.0, 52_920));
    assert!(
        Arc::ptr_eq(converted.source(), first.source()),
        "the original is shared"
    );
    assert!(app.session.controller.audio_to_convert().is_empty());
    // It is the patch's own conversion, so each paste takes no more memory, also
    // when the copied module is gone.
    let played = buffer(&app, module, 0).unwrap();
    assert!(Arc::ptr_eq(&converted, &played));
    app.session.selection = [module.0].into();
    app.edit(|app| {
        app.delete_modules(&[module.0]);
    });
    let again = super::clipboard::paste(&mut app, &text);
    assert!(Arc::ptr_eq(&buffer(&app, again, 0).unwrap(), &played));
}
