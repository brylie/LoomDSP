//! What is said of a wavetable build the player waits on
//! (`docs/design/wavetables.md`, Words, and the criterion The words).

use super::table::{app_with_table, choose_length, choose_table, row};
use super::*;
use crate::clock::Clock;
use crate::files::fake as files;
use kudelma_core::Builtin;
use std::time::Duration;

/// An app with a table of 64 frames of 1,024 loaded in frames of 2,048, its
/// levels built, work held, and a stepped clock.
fn app_with_file() -> (App, ModuleId, usize, crate::dialogs::fake::HeldWork) {
    let (mut app, module, slot) = app_with_table();
    app.clock = Clock::stepped(Instant::now());
    let audio = Buffer::new(vec![vec![0.25; 64 * 1_024]], 48_000.0).with_frame_length(Some(2_048));
    app.set_module_data(module, slot, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    let _ = app.send(AppMessage::Tick);
    app.alerts.announce("ready");
    let held = crate::dialogs::fake::hold_work();
    (app, module, slot, held)
}

/// Moves the stepped clock on by `ms`, and sends what its deadline sends.
fn wait(app: &mut App, ms: u64) {
    app.clock.advance(Duration::from_millis(ms));
    let _ = app.send(AppMessage::AudioData(Message::BuildDue));
}

/// A build of 250 ms or less says nothing.
#[test]
fn a_short_build_says_nothing() {
    let (mut app, module, slot, _held) = app_with_file();
    choose_length(&mut app, module, slot, 1_024);
    assert!(app.build_deadline().is_some());
    wait(&mut app, 250);
    assert!(app.run_held_work(0));
    assert_eq!(app.alerts.status(), "ready");
    assert_eq!(row(&app, module, slot).0, "64 frames of 1,024, mono");
    assert!(app.build_deadline().is_none());
}

/// A longer build says `Building "wavetable"`, then `Built "wavetable"`, as
/// spoken info. Its deadline is just past 250 ms after the change.
#[test]
fn a_long_build_says_its_two_messages() {
    let (mut app, module, slot, _held) = app_with_file();
    let start = app.clock.now();
    choose_table(&mut app, module, slot, 1);
    assert_eq!(app.build_deadline(), Some(start + Duration::from_millis(251)));
    wait(&mut app, 251);
    assert_eq!(app.alerts.status(), "Building \"wavetable\"");
    assert!(app.build_deadline().is_none(), "said once");
    assert!(app.run_held_work(0));
    assert_eq!(app.alerts.status(), "Built \"wavetable\"");
    assert!(matches!(
        super::table::held(&app, module, slot),
        SlotData::Builtin(Builtin::Harmonics)
    ));
}

/// A build that a second change of frame length replaces says nothing: only
/// the second says `Built`.
#[test]
fn a_replaced_build_says_nothing() {
    let (mut app, module, slot, _held) = app_with_file();
    choose_length(&mut app, module, slot, 1_024);
    wait(&mut app, 300);
    assert_eq!(app.alerts.status(), "Building \"wavetable\"");
    choose_length(&mut app, module, slot, 512);
    // The first build ends: its levels play nowhere, and nothing is said.
    assert!(app.run_held_work(0));
    assert_eq!(app.alerts.status(), "Building \"wavetable\"");
    assert_eq!(row(&app, module, slot).0, "Building 128 frames");
    wait(&mut app, 300);
    assert!(app.run_held_work(0));
    assert_eq!(app.alerts.status(), "Built \"wavetable\"");
    assert_eq!(row(&app, module, slot).0, "128 frames of 512, mono");
}

/// A load says `Loading "pad.wav"` while its file is read and while its
/// levels are built, however long, then its Loaded message.
#[test]
fn a_load_is_loading_until_its_table_plays() {
    let dir = TempDir::new("table-load");
    let (mut app, module, slot, _held) = app_with_file();
    let path = dir.join("pad.wav");
    write_wav(&path, 1, 48_000, 32 * 2_048, 0.25);
    files::answer_open(Some(path));
    let _ = app.send(AppMessage::AudioData(Message::Choose {
        module: module.0,
        index: slot,
    }));
    assert_eq!(app.alerts.status(), "Loading \"pad.wav\"");
    assert!(app.run_held_work(0), "the file is read");
    assert_eq!(row(&app, module, slot).0, "Building 32 frames");
    wait(&mut app, 1_000);
    assert_eq!(app.alerts.status(), "Loading \"pad.wav\"", "a load says no Building");
    assert!(app.run_held_work(0), "its levels are built");
    assert_eq!(
        app.alerts.status(),
        "Loaded \"pad.wav\" into \"wavetable\": 32 frames of 2,048, kept as 24 bits. Change Frame length if it sounds wrong."
    );
}

/// A build that fails is a warning, the row says so, and the old table
/// plays on.
#[test]
fn a_failed_build_is_a_warning() {
    let (mut app, module, slot, _held) = app_with_file();
    choose_length(&mut app, module, slot, 1_024);
    let key = app.session.controller.table_key(module, slot).unwrap();
    app.levels_arrived(&key, &Err(LoadError::Memory)).unwrap();
    app.pump_audio();
    assert_eq!(
        app.alerts.status(),
        "Could not build \"wavetable\": there is not enough memory. It plays the table it played before."
    );
    assert_eq!(app.alerts.severity(), Severity::Warning);
    assert_eq!(row(&app, module, slot).0, "Could not build 64 frames");
    assert!(app.build_deadline().is_none());
}

/// An undo while a build runs replaces it: the status bar keeps the undo's
/// words, and no `Built` follows.
#[test]
fn an_undo_replaces_a_build() {
    let (mut app, module, slot, _held) = app_with_file();
    choose_length(&mut app, module, slot, 1_024);
    wait(&mut app, 300);
    assert_eq!(app.alerts.status(), "Building \"wavetable\"");
    app.undo();
    let undone = app.alerts.status().to_string();
    assert_ne!(undone, "Building \"wavetable\"");
    assert_eq!(
        row(&app, module, slot).0,
        "32 frames of 2,048, mono",
        "the old table plays"
    );
    while app.run_held_work(0) {}
    wait(&mut app, 300);
    assert_eq!(app.alerts.status(), undone);
    assert!(app.build_deadline().is_none());
}

/// A load whose table a list choice replaces before it plays still says that
/// it was loaded.
#[test]
fn a_load_replaced_before_it_plays_says_it_was_loaded() {
    let dir = TempDir::new("table-load-replaced");
    let (mut app, module, slot, _held) = app_with_file();
    let path = dir.join("pad.wav");
    write_wav(&path, 1, 48_000, 32 * 2_048, 0.25);
    files::answer_open(Some(path));
    let _ = app.send(AppMessage::AudioData(Message::Choose {
        module: module.0,
        index: slot,
    }));
    assert!(app.run_held_work(0), "the file is read");
    choose_length(&mut app, module, slot, 1_024);
    assert!(
        app.alerts.status().starts_with("Loaded \"pad.wav\""),
        "{}",
        app.alerts.status()
    );
}
