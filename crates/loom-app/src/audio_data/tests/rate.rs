//! Audio and the engine's sample rate (module-data.md, Another sample rate).

use super::*;
use crate::devices::fake::{self as devices, Fake};
use crate::preferences::RateChoice;
use crate::settings::tests::{args, start};
use crate::settings::{Change, Message as Settings};
use loom_host_desktop::audio_file::{CONVERTED, memory_text};
use std::rc::Rc;

/// The app at 48 kHz with the test modules and one `test.data`, on fake
/// devices, with its preferences in `dir`.
fn playing_app(dir: &Path) -> (App, ModuleId, Rc<Fake>) {
    // Its devices play only what a test steps, so a lost one stands still.
    let mut outputs = [devices::device("Fake A"), devices::device("Fake B")];
    for output in &mut outputs {
        output.configs[0].rates.1 = 96_000;
    }
    let fake = Rc::new(Fake {
        tape: Some(loom_host_desktop::Tape::new()),
        ..Fake::new(&outputs, &[])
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

    // The undo history has the audio as it was loaded, and what is made of it goes.
    app.undo();
    assert_eq!(buffer(&app, module, 0), None);
    app.redo();
    let _ = app.send(AppMessage::Tick);
    let again = buffer(&app, module, 0).unwrap();
    assert_eq!((again.sample_rate(), again.frames()), (44_100.0, 52_920));
    assert!(Arc::ptr_eq(again.source(), first.source()));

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
    let most = memory_text(CONVERTED);
    let reason = format!(
        "for 44.1 kHz: the patch's audio would need more than {most} of memory. \
         It is silent until the rate is lower"
    );
    assert_eq!(said, format!("Could not convert the audio of \"Test Data 3\" {reason}"));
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
        format!("Could not load \"kick.wav\": {}", Limit::Rate(44_100))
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
    // It is the conversion that another module plays, so a paste takes no more memory,
    // also when the copied module is gone.
    let played = buffer(&app, module, 0).unwrap();
    assert!(Arc::ptr_eq(&converted, &played));
    app.session.selection = [module.0].into();
    app.edit(|app| {
        app.delete_modules(&[module.0]);
    });
    let again = super::clipboard::paste(&mut app, &text);
    let _ = app.send(AppMessage::Tick);
    assert!(Arc::ptr_eq(&buffer(&app, again, 0).unwrap(), &played));
}

/// Two modules at 44.1 kHz, with room for what is made of one of them. The first has
/// audio that plays.
fn room_for_one(dir: &Path) -> (App, ModuleId, ModuleId) {
    let (mut app, first, _) = playing_app(dir);
    let second = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    load(&mut app, first, 0, &kick(dir));
    assert_eq!(played_rate(&app, first), 44_100.0);
    app.session.audio.store.limits.converted = 500_000;
    (app, first, second)
}

/// Puts the audio of `from` into `to`, as a file that the patch names arrives: no edit.
fn arrive(app: &mut App, from: &Arc<Buffer>, to: ModuleId) {
    let bare = SlotData::Buffer(Arc::new(from.unconverted()));
    app.session.controller.set_data(to, 0, bare).unwrap();
    let _ = app.send(AppMessage::Tick);
}

/// Bytes of memory that all converted audio takes: in the engine's graph, in held parts,
/// in the history, and in the last copy.
fn converted_bytes(app: &mut App) -> u64 {
    let mut blocks = std::collections::HashMap::new();
    let mut note = |audio: &Arc<Buffer>| {
        if audio.is_converted() {
            let of_one = audio.frames() * audio.channels() * size_of::<f32>();
            blocks.insert(audio.channel(0).as_ptr(), of_one as u64);
        }
    };
    for (_, node) in app.session.controller.graph().nodes() {
        let data = (0..node.descriptor.data.len()).filter_map(|index| node.data(index));
        data.filter_map(SlotData::buffer).for_each(&mut note);
    }
    let mut note_held = |_: &HeldEntry<'_>, entry: &PatchData| {
        if let PatchData::Buffer(PatchBuffer { audio: Some(audio), .. }) = entry {
            note(audio);
        }
    };
    app.session.hierarchy.each_held_entry(&mut note_held);
    app.session.edits.history.each_audio(&mut note);
    let copied = app.copied.audio.iter().flat_map(|copied| copied.buffers());
    copied.for_each(&mut note);
    blocks.values().sum()
}

/// The memory, the rows, and the count that the app keeps say the same as a count of
/// the patch made anew: `plays` plays, and `silent` does not.
fn check_silent(app: &mut App, plays: ModuleId, silent: ModuleId) {
    assert_eq!(played_rate(app, plays), 44_100.0);
    // A file with no room is not read.
    let rate = buffer(app, silent, 0).map(|audio| audio.sample_rate());
    assert_ne!(rate, Some(44_100.0));
    assert_eq!(rows(app, plays)[0].0, "1.20 s, stereo");
    assert_eq!(rows(app, silent)[0].0, "1.20 s, stereo, silent at 44.1 kHz");
    let count = app.audio_count();
    assert_eq!(app.session.audio.counted.as_ref().unwrap().count, count);
    assert_eq!((count.silent.len(), count.amounts.converted), (1, 423_360));
    assert_eq!(converted_bytes(app), 423_360);
}

/// An undo brings a module back whose room other audio took meanwhile. What plays goes
/// on, what comes back is silent, and the message names it, each time. It plays when
/// there is room again.
#[test]
fn an_undo_silences_nothing_that_plays() {
    let dir = TempDir::new("audio-rate-keeps");
    let (mut app, first, second) = room_for_one(&dir);
    app.session.selection = [first.0].into();
    let _ = super::clipboard::taken(&mut app, App::copy);
    let other = dir.join("other.wav");
    write_wav(&other, 2, 48_000, 57_600, 0.5);
    load(&mut app, second, 0, &other);
    assert!(app.alerts.status().starts_with("Could not load \"other.wav\""));
    app.session.audio.store.limits.converted = 1_000_000;
    load(&mut app, second, 0, &other);
    let audio = buffer(&app, second, 0).unwrap();
    app.session.controller.set_data(second, 0, SlotData::Empty).unwrap();
    app.session.audio.store.limits.converted = 500_000;
    for _ in 0..2 {
        app.edit(|app| {
            app.delete_modules(&[first.0]);
        });
        arrive(&mut app, &audio, second);
        assert_eq!(played_rate(&app, second), 44_100.0);
        app.undo();
        let _ = app.send(AppMessage::Tick);
        check_silent(&mut app, second, first);
        let said = app.alerts.status().to_string();
        assert!(
            said.contains("Could not convert the audio of \"Test Data 2\" for 44.1 kHz"),
            "{said}"
        );
        app.session.controller.set_data(second, 0, SlotData::Empty).unwrap();
        let _ = app.send(AppMessage::Tick);
        assert_eq!(played_rate(&app, first), 44_100.0, "there is room again");
    }
}

/// A sound that is made part of a sub-patch comes later in the patch, and still keeps
/// its room. What is silent stays silent.
#[test]
fn a_group_silences_nothing_that_plays() {
    let dir = TempDir::new("audio-rate-group");
    let (mut app, first, second) = room_for_one(&dir);
    let audio = buffer(&app, first, 0).unwrap();
    arrive(&mut app, &audio, second);
    check_silent(&mut app, first, second);
    app.session.selection = [first.0].into();
    app.make_subpatch();
    let _ = app.send(AppMessage::Tick);
    let place = app.session.hierarchy.data_place(first, "audio").unwrap();
    assert!(place.definition.is_some(), "it is in a sub-patch");
    check_silent(&mut app, first, second);
    app.undo();
    let _ = app.send(AppMessage::Tick);
    check_silent(&mut app, first, second);
}

/// When a patch opens, nothing plays, so the order in the patch decides which sound has
/// room. A silent sound takes no more memory than it was counted with.
#[test]
fn the_order_decides_which_sound_of_an_opened_patch_plays() {
    let dir = TempDir::new("audio-rate-order");
    let (mut app, first, second) = room_for_one(&dir);
    let audio = buffer(&app, first, 0).unwrap();
    app.session.controller.set_data(first, 0, SlotData::Empty).unwrap();
    let _ = app.send(AppMessage::Tick);
    arrive(&mut app, &audio, second);
    arrive(&mut app, &audio, first);
    check_silent(&mut app, second, first);
    let path = dir.join("Song.ron");
    assert!(app.write_to(path.clone()));
    app.replace(Source::File(&path));
    app.session.audio.store.limits.converted = 500_000;
    let _ = app.send(AppMessage::Tick);
    check_silent(&mut app, first, second);
}

/// What was made for the old rate is let go of where there is no room at the new one, so
/// no more is in memory than is counted: of a module that played, and of a held part.
#[test]
fn what_was_made_for_another_rate_is_let_go() {
    let dir = TempDir::new("audio-rate-let-go");
    let (mut app, first, _) = playing_app(&dir);
    let second = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    for module in [first, second] {
        load(&mut app, module, 0, &kick(&dir));
        assert_eq!(played_rate(&app, module), 44_100.0);
    }
    assert_eq!(converted_bytes(&mut app), 2 * 423_360);
    // Room for what is made of one of them at 96 kHz.
    app.session.audio.store.limits.converted = 1_000_000;
    let jobs = at_rate(&mut app, 96_000);
    run(&mut app, jobs);
    let _ = app.send(AppMessage::Tick);
    assert_eq!(played_rate(&app, first), 96_000.0);
    assert_eq!(rows(&mut app, second)[0].0, "1.20 s, stereo, silent at 96 kHz");
    let count = app.audio_count();
    assert_eq!((count.silent.len(), count.amounts.converted), (1, 921_600));
    assert_eq!(converted_bytes(&mut app), 921_600);
    let engine = app.session.controller.audio_to_convert();
    assert_eq!(engine.len(), 1, "the engine has none of it");

    // A part that is not in use has only what is made for the engine's rate.
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    let _ = app.send(AppMessage::Tick);
    let _ = app.send(AppMessage::MakeSlot {
        module: second.0,
        role: "loom.role.source".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(second).unwrap();
    let _ = app.send(AppMessage::SwapSlot {
        slot: slot.0,
        to: crate::slots::SwapTarget::Module("loom.osc.sine@1".to_string()),
    });
    // Audio that fades out of its slot is held already, so it counts once.
    let fading = app.session.audio.counted.as_ref().unwrap().count.clone();
    assert_eq!(fading, app.audio_count());
    assert!(fading.silent.is_empty());
    app.finish_all_fades();
    let _ = app.send(AppMessage::Tick);
    assert_eq!(converted_bytes(&mut app), 2 * 423_360, "the part is ready to play");
    let jobs = at_rate(&mut app, 96_000);
    run(&mut app, jobs);
    let _ = app.send(AppMessage::Tick);
    assert_eq!(played_rate(&app, first), 96_000.0);
    assert_eq!(converted_bytes(&mut app), 921_600);
}

/// Undo steps hold the original of audio that plays at another rate, so they take no
/// memory of their own, and no step is lost for it.
#[test]
fn undo_memory_counts_no_audio_that_plays_at_another_rate() {
    let dir = TempDir::new("audio-rate-undo-memory");
    let (mut app, first, _) = playing_app(&dir);
    let second = app.session.controller.add_module("test.data").unwrap();
    app.commit();
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    load(&mut app, first, 0, &kick(&dir));
    let audio = buffer(&app, first, 0).unwrap();
    // One step holds the first sound, and a later one does not. Another module plays it.
    for level in [0.5, 0.25] {
        let other = dir.join("other.wav");
        write_wav(&other, 2, 48_000, 57_600, level);
        load(&mut app, first, 0, &other);
    }
    arrive(&mut app, &audio, second);
    assert_eq!(converted_bytes(&mut app), 2 * 423_360, "of the two that play");
    app.session.audio.limited = None;
    app.limit_undo_audio(0);
    assert!(!app.alerts.status().contains("Undo memory"), "{}", app.alerts.status());
    for _ in 0..2 {
        app.undo();
        let _ = app.send(AppMessage::Tick);
    }
    let back = buffer(&app, first, 0).unwrap();
    assert!(Arc::ptr_eq(back.source(), audio.source()), "the first sound is back");
}

/// Audio is counted again only when some of it changed, and never when there is none.
#[test]
fn audio_is_counted_when_some_changed() {
    let dir = TempDir::new("audio-rate-counts");
    let (mut app, module, _) = playing_app(&dir);
    let counts = |app: &App| app.session.audio.counts;
    let curve = app.session.controller.add_module("test.sequence").unwrap();
    app.commit();
    let index = app
        .session
        .controller
        .graph()
        .node(curve)
        .unwrap()
        .descriptor
        .data_index("curve")
        .unwrap();
    let drag = |app: &mut App, y: f32| {
        app.set_module_data(curve, index, super::drawn::level(y)).unwrap();
        let _ = app.send(AppMessage::Tick);
    };
    for step in 0..5 {
        drag(&mut app, step as f32 / 10.0);
    }
    assert_eq!(counts(&app), 0, "there is no audio");
    load(&mut app, module, 0, &kick(&dir));
    let loaded = counts(&app);
    assert!(loaded > 0);
    for step in 0..5 {
        drag(&mut app, step as f32 / 20.0);
    }
    assert_eq!(counts(&app), loaded, "no audio changed");
    app.session.audio.store.limits.converted = 1;
    drag(&mut app, 0.9);
    assert_eq!(counts(&app), loaded + 1, "the limits changed");
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    assert!(counts(&app) > loaded + 1, "the rate changed");
    let known = counts(&app);
    app.edit(|app| {
        app.delete_modules(&[module.0]);
    });
    let _ = app.send(AppMessage::Tick);
    assert_eq!(counts(&app), known, "there is no audio");
}

/// The audio of the only part that is held.
fn held_audio(app: &App) -> Arc<Buffer> {
    let mut audio = Vec::new();
    app.session.hierarchy.each_held_entry(&mut |_, entry| {
        if let PatchData::Buffer(held) = entry {
            audio.extend(held.audio.clone());
        }
    });
    assert_eq!(audio.len(), 1);
    audio.remove(0)
}

/// The app at 44.1 kHz with a part in a slot that was swapped away, and its audio as it
/// was converted: the app, the part, and its audio.
fn held_at_another_rate(dir: &Path) -> (App, ModuleId, Arc<Buffer>) {
    let (mut app, part, _) = playing_app(dir);
    load(&mut app, part, 0, &kick(dir));
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    let _ = app.send(AppMessage::MakeSlot {
        module: part.0,
        role: "loom.role.source".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(part).unwrap();
    swap_to(
        &mut app,
        slot,
        crate::slots::SwapTarget::Module("loom.osc.sine@1".to_string()),
    );
    let held = held_audio(&app);
    assert!(held.is_converted());
    (app, part, held)
}

/// Undo of a change that has nothing to do with a held part leaves what was made of its
/// audio, and the history has none of it.
#[test]
fn an_undo_leaves_what_a_held_part_has() {
    let dir = TempDir::new("audio-rate-held-undo");
    let (mut app, _, held) = held_at_another_rate(&dir);
    let pair = ["loom.osc.sine", "loom.osc.saw"].map(|kind| app.session.new_module(kind).unwrap());
    app.commit();
    app.session.selection = pair.iter().map(|module| module.0).collect();
    app.make_subpatch();
    assert_eq!(app.current_patch().subpatches.len(), 1);
    for forward in [false, true, false] {
        if forward {
            app.redo();
        } else {
            app.undo();
        }
        assert_eq!(app.current_patch().subpatches.len(), usize::from(forward));
        assert!(Arc::ptr_eq(&held_audio(&app), &held));
        let none = held_work(&mut app, AppMessage::Tick);
        assert!(none.is_empty(), "there is nothing to convert");
        app.session
            .edits
            .history
            .each_audio(&mut |audio| assert!(!audio.is_converted()));
    }
}

/// Undo of a swap plays the part that comes back at once, as it was converted.
#[test]
fn a_part_that_undo_brings_back_plays_at_once() {
    let dir = TempDir::new("audio-rate-swap-undo");
    let (mut app, part, held) = held_at_another_rate(&dir);
    app.undo();
    assert!(Arc::ptr_eq(&buffer(&app, part, 0).unwrap(), &held));
    let none = held_work(&mut app, AppMessage::Tick);
    assert!(none.is_empty(), "there is nothing to convert");
    assert!(app.session.controller.audio_to_convert().is_empty());
}

/// A library with two parts: `Choir`, which nests the sub-patch `core` with a place for
/// audio, and a part that is called `core` itself.
fn parts_with_a_core(app: &mut App, dir: &Path) {
    let outputs = "PatchModule(id: 3, kind: \"loom.struct.output@1\", label: Some(\"out\"))";
    let inside = format!(
        "modules: [PatchModule(id: 1, kind: \"test.data@1\"), {outputs}], \
                          cables: [PatchCable(from: (1, \"out\"), to: (3, \"in\"))]"
    );
    let choir = format!(
        "Patch(version: 1, metadata: Metadata(name: \"Choir\"), roles: [\"loom.role.source@1\"], \
         subpatches: {{\"core\": SubPatch(metadata: Metadata(name: \"core\"), {inside})}}, \
         modules: [PatchModule(id: 2, kind: \"loom.struct.subpatch@1\", subpatch: Some(\"core\")), {outputs}], \
         cables: [PatchCable(from: (2, \"out\"), to: (3, \"in\"))])"
    );
    let core =
        format!("Patch(version: 1, metadata: Metadata(name: \"core\"), roles: [\"loom.role.source@1\"], {inside})");
    let library = dir.join("library");
    std::fs::create_dir_all(&library).unwrap();
    std::fs::write(library.join("Choir.ron"), choir).unwrap();
    std::fs::write(library.join("core.ron"), core).unwrap();
    let mut preferences = app.rig.store.saved().clone();
    preferences.library = Some(library);
    app.rig.store.save(preferences).unwrap();
    app.refresh_library_items();
}

/// A slot for a sound source.
fn source_slot(app: &mut App) -> ModuleId {
    let module = app.session.new_module("loom.osc.sine").unwrap();
    app.commit();
    let _ = app.send(AppMessage::MakeSlot {
        module: module.0,
        role: "loom.role.source".to_string(),
    });
    app.session.hierarchy.slot_of_part(module).unwrap()
}

/// Puts another part into a slot, and waits for its fade. The part.
fn swap_to(app: &mut App, slot: ModuleId, to: crate::slots::SwapTarget) -> ModuleId {
    let _ = app.send(AppMessage::SwapSlot { slot: slot.0, to });
    app.finish_all_fades();
    let _ = app.send(AppMessage::Tick);
    app.session.hierarchy.part_of_slot(slot).unwrap()
}

/// The `test.data` in the `core` of a Choir.
fn core_of(app: &App, choir: ModuleId) -> ModuleId {
    let hierarchy = &app.session.hierarchy;
    let core = hierarchy.path_of(choir).child(2);
    hierarchy.id_at(&core, 1).unwrap()
}

/// What a held part nests never has the place of what plays, though both have the same
/// key. So the one that has no room silences no other.
#[test]
fn a_held_part_silences_nothing_of_the_same_key() {
    use crate::slots::SwapTarget;
    let dir = TempDir::new("audio-rate-keys");
    let (mut app, _, _) = playing_app(&dir);
    parts_with_a_core(&mut app, &dir);
    let slot = source_slot(&mut app);
    let part = swap_to(&mut app, slot, SwapTarget::Library("Choir.ron".to_string()));
    let held = core_of(&app, part);
    load(&mut app, held, 0, &kick(&dir));
    swap_to(&mut app, slot, SwapTarget::Module("loom.osc.sine@1".to_string()));
    let items = crate::browser::library_items(&dir.join("library"));
    let choir = items.iter().find(|item| item.name == "Choir").unwrap();
    app.insert_library_item(choir, false, loom_ui_core::Point::new(0.0, 0.0).into());
    let tile = ModuleId(*app.session.selection.first().unwrap());
    let live = core_of(&app, tile);
    load(&mut app, live, 0, &kick(&dir));
    // Room for what is made of one of them.
    app.session.audio.store.limits.converted = 500_000;
    let jobs = at_rate(&mut app, 44_100);
    run(&mut app, jobs);
    let _ = app.send(AppMessage::Tick);
    assert_eq!(played_rate(&app, live), 44_100.0);
    assert_eq!(rows(&mut app, live)[0].0, "1.20 s, stereo");
    assert!(!app.alerts.status().contains("Could not"), "{}", app.alerts.status());
    let count = app.audio_count();
    assert_eq!(app.session.audio.counted.as_ref().unwrap().count, count);
    assert_eq!((count.silent.len(), count.amounts.places), (1, 2));
    let place = app.session.hierarchy.data_place(live, "audio").unwrap();
    assert!(!count.silent.contains(&place));
}

/// A held part whose key another held part nests is written too, and both come back.
#[test]
fn held_parts_with_one_key_are_both_saved() {
    use crate::slots::SwapTarget;
    let dir = TempDir::new("audio-rate-held-keys");
    let (mut app, _, _) = playing_app(&dir);
    parts_with_a_core(&mut app, &dir);
    let slots = [source_slot(&mut app), source_slot(&mut app)];
    for (slot, name) in slots.into_iter().zip(["Choir.ron", "core.ron"]) {
        let part = swap_to(&mut app, slot, SwapTarget::Library(name.to_string()));
        let module = match name {
            "Choir.ron" => core_of(&app, part),
            _ => app
                .session
                .hierarchy
                .id_at(&app.session.hierarchy.path_of(part), 1)
                .unwrap(),
        };
        load(&mut app, module, 0, &kick(&dir));
        swap_to(&mut app, slot, SwapTarget::Module("loom.osc.sine@1".to_string()));
    }
    assert_eq!(app.audio_count().amounts.places, 2);
    let patch = app.current_patch();
    assert_eq!(patch.subpatches.len(), 3);
    let path = dir.join("Song.ron");
    assert!(app.write_to(path.clone()));
    app.replace(Source::File(&path));
    let _ = app.send(AppMessage::Tick);
    assert_eq!(app.audio_count().amounts.places, 2);
    assert_eq!(app.current_patch().subpatches.len(), 3);
}

/// A sound that plays can be replaced by one as large while another sound is silent:
/// the silent one has no room to keep, so the new one takes the room of the old.
#[test]
fn a_sound_that_plays_is_replaced_beside_a_silent_one() {
    let dir = TempDir::new("audio-rate-replace");
    let (mut app, first, second) = room_for_one(&dir);
    let audio = buffer(&app, first, 0).unwrap();
    arrive(&mut app, &audio, second);
    check_silent(&mut app, first, second);
    let other = dir.join("other.wav");
    write_wav(&other, 2, 48_000, 57_600, 0.5);
    load(&mut app, first, 0, &other);
    assert!(
        !app.alerts.status().starts_with("Could not load"),
        "{}",
        app.alerts.status()
    );
    assert!(
        !Arc::ptr_eq(&buffer(&app, first, 0).unwrap(), &audio),
        "the new sound is in"
    );
    check_silent(&mut app, first, second);
}
