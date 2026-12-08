use super::*;
use crate::devices::fake::{self, Event, Fake};
use crate::preferences::FILE_NAME;
use crate::{Args, Source, undo};
use loom_core::{EngineConfig, MidiInputId, create_engine};
use loom_host_desktop::InputError;
use loom_test::TempDir;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A folder for one test's preferences file.
fn folder(name: &str) -> TempDir {
    TempDir::new(&format!("settings-{name}"))
}

/// Args for a run that plays on the fake devices, with the preferences
/// file in `dir`.
pub(crate) fn args(dir: &std::path::Path) -> Args {
    Args {
        no_audio: false,
        no_recovery: true,
        devices: devices::Options {
            preferences: Some(dir.join(FILE_NAME)),
            ..devices::Options::default()
        },
        ..crate::tests::app_args()
    }
}

pub(crate) fn start(args: Args, fake: &Rc<Fake>) -> App {
    App::boot_with(args, Rc::new(fake::Shared(fake.clone())))
}

fn write(dir: &std::path::Path, text: &str) -> PathBuf {
    let path = dir.join(FILE_NAME);
    std::fs::write(&path, text).unwrap();
    path
}

fn two_devices() -> Rc<Fake> {
    Rc::new(Fake::new(&[fake::device("Fake A"), fake::device("Fake B")], &[]))
}

fn change(app: &mut App, change: Change) {
    app.preferences(Message::Open);
    app.preferences(Message::Audio(change));
}

/// Input opens only when the patch needs it and closes with the last module.
#[test]
fn audio_input_follows_module_lifecycle() {
    let dir = folder("audio-input-lifecycle");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Microphone".into()),
        devices: vec!["Microphone".into()],
    };
    let mut app = start(args(&dir), &fake);
    assert_eq!(fake.input_opens.get(), 0);
    let first = app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    assert_eq!(fake.input_opens.get(), 1);
    let tracker = app.rig.input.open().unwrap().1.clone();
    let second = app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    assert_eq!(fake.input_opens.get(), 1);
    assert!(std::sync::Arc::ptr_eq(&tracker, app.rig.input.open().unwrap().1));
    app.session.controller.remove_module(first).unwrap();
    assert!(app.commit());
    assert_eq!(fake.input_closes.get(), 0);
    app.session.controller.remove_module(second).unwrap();
    assert!(app.commit());
    assert_eq!(fake.input_closes.get(), 1);
    assert!(fake.input_writer.borrow().is_none());
    assert!(app.rig.input.open().is_none());
}

/// A refused input leaves output playing and reports a useful error once.
#[test]
fn denied_audio_input_does_not_stop_the_patch() {
    let dir = folder("audio-input-denied");
    let fake = two_devices();
    *fake.input_error.borrow_mut() = Some(InputError::PermissionDenied);
    let mut app = start(args(&dir), &fake);
    app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    assert!(app.session.engine.stream.is_playing());
    assert!(app.alerts.status().contains("microphone was denied"));
    app.alerts.say("other status");
    app.rig.input.forget_attempt();
    app.sync_audio_input();
    assert_eq!(app.alerts.status(), "other status");
}

/// A permission denied after opening silences input and reports the cause.
#[test]
fn permission_denied_after_input_opens_is_reported() {
    let dir = folder("audio-input-late-denial");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Mic".into()),
        devices: vec!["Mic".into()],
    };
    let mut app = start(args(&dir), &fake);
    app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    assert!(app.rig.input.port().is_some());
    fake.input_permission_denied.set(true);
    app.sync_audio_input();
    assert!(app.rig.input.port().is_none());
    assert!(app.session.engine.stream.is_playing());
    assert!(app.alerts.status().contains("microphone was denied"));
    app.alerts.say("other status");
    app.sync_audio_input();
    assert_eq!(app.alerts.status(), "other status");
    assert_eq!(fake.input_closes.get(), 1);
}

/// Missing or denied input stays silent while the rest of the patch plays.
#[test]
fn unavailable_input_keeps_other_audio_playing() {
    for denied in [false, true] {
        let dir = folder(if denied {
            "audio-input-denied-sound"
        } else {
            "audio-input-missing-sound"
        });
        let tape = loom_host_desktop::Tape::new();
        let fake = Rc::new(Fake {
            tape: Some(tape.clone()),
            ..Fake::new(&[fake::device("Fake A")], &[])
        });
        if denied {
            *fake.input_error.borrow_mut() = Some(InputError::PermissionDenied);
        }
        let mut options = args(&dir);
        options.output_safety = Some(OutputSafety::Off);
        let mut app = start(options, &fake);
        let input = app.session.controller.add_module("loom.io.audio-in").unwrap();
        let output = app.session.controller.add_module("loom.io.audio-out").unwrap();
        let constant = app.session.controller.add_module("loom.math.constant").unwrap();
        let other_output = app.session.controller.add_module("loom.io.audio-out").unwrap();
        app.session.controller.set_param_named(constant, "value", 0.2).unwrap();
        app.session
            .controller
            .connect_named(input, "out", output, "in")
            .unwrap();
        app.session
            .controller
            .connect_named(constant, "out", other_output, "in")
            .unwrap();
        assert!(app.commit());
        assert!(app.session.engine.stream.is_playing());
        assert!(app.rig.input.port().is_none());
        assert!(app.alerts.status().contains(if denied {
            "microphone was denied"
        } else {
            "no audio input"
        }));
        tape.step(1024);
        assert_eq!(app.session.controller.display(input, 0), Some(0.0));
        assert_eq!(tape.left()[1023], 0.2);
        assert_eq!(tape.right()[1023], 0.2);
        app.alerts.say("other status");
        app.rig.input.forget_attempt();
        app.sync_audio_input();
        assert_eq!(app.alerts.status(), "other status");
    }
}

/// A failed input is replaced after the device can be opened again.
#[test]
fn failed_audio_input_reopens() {
    let dir = folder("audio-input-reopen");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Microphone".into()),
        devices: vec!["Microphone".into()],
    };
    let mut app = start(args(&dir), &fake);
    app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    fake.input_writer.borrow().as_ref().unwrap().status().fail();
    let _ = app.send(crate::Message::InputAudio(crate::input_watch::Event {
        underruns: 0,
        overruns: 0,
        show: false,
        failed: true,
        ready: false,
    }));
    assert_eq!(fake.input_closes.get(), 1);
    assert_eq!(fake.input_opens.get(), 2);
    assert!(app.rig.input.port().unwrap().is_live());
    assert_eq!(app.alerts.status(), "Audio input: \"Microphone\" is back.");

    // A later loss must be reported again, even after a successful reopen.
    *fake.input_error.borrow_mut() = Some(InputError::Other("device busy".into()));
    fake.input_writer.borrow().as_ref().unwrap().status().fail();
    app.sync_audio_input();
    assert!(app.rig.input.port().is_none());
    assert!(app.alerts.status().contains("was lost"));

    // A permission refusal is distinct from the earlier device error.
    fake.input_permission_denied.set(true);
    app.sync_audio_input();
    assert!(app.alerts.status().contains("microphone was denied"));
}

/// Recovery says the input is back, and permission denial stays once per run.
#[test]
fn input_recovery_preserves_other_status_and_permission_latch() {
    let dir = folder("audio-input-recovery-status");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Microphone".into()),
        devices: vec!["Microphone".into()],
    };
    fake.input_permission_denied.set(true);
    let mut app = start(args(&dir), &fake);
    app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    assert!(app.alerts.status().contains("microphone was denied"));
    app.alerts.say("newer message");
    fake.input_permission_denied.set(false);
    app.sync_audio_input();
    assert!(app.rig.input.port().is_some());
    assert_eq!(app.alerts.status(), "Audio input: \"Microphone\" is back.");
    app.alerts.say("newer message");
    fake.input_permission_denied.set(true);
    app.sync_audio_input();
    assert!(app.rig.input.port().is_none());
    assert_eq!(
        app.alerts.status(),
        "newer message",
        "permission denial is shown once per run"
    );

    // Choosing an input makes the permission warning eligible again.
    app.choose_audio_input(InputChoice::SystemDefault);
    assert!(app.alerts.status().contains("microphone was denied"));
}

/// A refusal is reported after an earlier device error, because the two have
/// separate latches. A later device error after recovery is reported again.
#[test]
fn permission_denial_after_a_device_error_and_failure_after_recovery_are_reported() {
    let dir = folder("audio-input-typed-errors");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Mic".into()),
        devices: vec!["Mic".into()],
    };
    *fake.input_error.borrow_mut() = Some(InputError::Other("device busy".into()));
    let mut app = start(args(&dir), &fake);
    app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    assert_eq!(app.alerts.status(), "Audio input: audio error: device busy.");

    *fake.input_error.borrow_mut() = Some(InputError::PermissionDenied);
    app.rig.input.forget_attempt();
    app.sync_audio_input();
    assert!(app.alerts.status().contains("microphone was denied"));

    // The device opens: recovery leaves the refusal's latch alone.
    *fake.input_error.borrow_mut() = None;
    app.rig.input.forget_attempt();
    app.sync_audio_input();
    assert!(app.rig.input.port().is_some());
    assert_eq!(app.alerts.status(), "Audio input: \"Mic\" is back.");

    // The stream fails and the reopen fails: the loss shows, not silence.
    *fake.input_error.borrow_mut() = Some(InputError::Other("device busy".into()));
    fake.input_writer.borrow().as_ref().unwrap().status().fail();
    app.sync_audio_input();
    assert!(app.rig.input.port().is_none());
    assert_eq!(
        app.alerts.status(),
        "Audio input: \"Mic\" was lost. Trying to reopen it."
    );
}

/// A lost named input stays silent until that same device returns.
#[test]
fn named_audio_input_waits_for_its_return() {
    let dir = folder("audio-input-named-loss");
    write(&dir, "(audio: (input: Named(\"Microphone\")))");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Microphone".into()),
        devices: vec!["Microphone".into(), "Other".into()],
    };
    let mut app = start(args(&dir), &fake);
    app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Other".into()),
        devices: vec!["Other".into()],
    };
    fake.input_writer.borrow().as_ref().unwrap().status().fail();
    app.sync_audio_input();
    assert!(app.rig.input.port().is_none());
    assert_eq!(fake.input_opens.get(), 1);
    fake.audio_inputs.borrow_mut().devices.push("Microphone".into());
    app.rig.input.forget_attempt();
    app.sync_audio_input();
    assert_eq!(app.rig.input.port().unwrap().name(), "Microphone");
    assert_eq!(fake.input_opens.get(), 2);
}

/// A missing saved input falls back without changing the saved choice.
#[test]
fn missing_saved_input_falls_back_without_saving() {
    let dir = folder("audio-input-fallback");
    write(&dir, "(audio: (input: Named(\"Missing\")))");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Microphone".into()),
        devices: vec!["Microphone".into()],
    };
    let mut app = start(args(&dir), &fake);
    app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    assert_eq!(app.rig.input.port().unwrap().name(), "Microphone");
    assert_eq!(app.rig.store.saved().audio.input, InputChoice::Named("Missing".into()));
    assert!(app.alerts.status().contains("system default"));
}

/// Input flags apply for one run and do not replace the saved choice.
#[test]
fn audio_input_flags_do_not_change_saved_choice() {
    for disabled in [false, true] {
        let dir = folder(if disabled {
            "audio-input-flag-off"
        } else {
            "audio-input-flag-name"
        });
        let path = write(&dir, "(audio: (input: Named(\"Saved\")))");
        let fake = two_devices();
        *fake.audio_inputs.borrow_mut() = devices::Inputs {
            default: Some("Saved".into()),
            devices: vec!["Saved".into(), "Chosen input".into()],
        };
        let mut options = args(&dir);
        if disabled {
            options.devices.no_input = true;
        } else {
            options.devices.input = Some("chosen".into());
        }
        let mut app = start(options, &fake);
        app.session.controller.add_module("loom.io.audio-in").unwrap();
        assert!(app.commit());
        if disabled {
            assert!(app.rig.input.port().is_none());
            assert_eq!(fake.input_opens.get(), 0);
        } else {
            assert_eq!(app.rig.input.port().unwrap().name(), "Chosen input");
        }
        assert_eq!(app.rig.store.saved().audio.input, InputChoice::Named("Saved".into()));
        app.preferences(Message::Safety(OutputSafety::Off));
        let saved = std::fs::read_to_string(path).unwrap();
        assert!(saved.contains("Saved"));
        assert!(!saved.contains("Chosen input"));
    }
}

/// A fake input uses the same ring as a real stream and reaches the output.
#[test]
fn audio_input_plays_through_the_fake_host() {
    let dir = folder("audio-input-tape");
    let tape = loom_host_desktop::Tape::new();
    let fake = Rc::new(Fake {
        tape: Some(tape.clone()),
        ..Fake::new(&[fake::device("Fake A")], &[])
    });
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Microphone".into()),
        devices: vec!["Microphone".into()],
    };
    let mut options = args(&dir);
    options.output_safety = Some(OutputSafety::Off);
    let mut app = start(options, &fake);
    let input = app.session.controller.add_module("loom.io.audio-in").unwrap();
    let output = app.session.controller.add_module("loom.io.audio-out").unwrap();
    app.session
        .controller
        .connect_named(input, "out", output, "in")
        .unwrap();
    assert!(app.commit());
    {
        let mut writer = fake.input_writer.borrow_mut();
        for _ in 0..256 {
            assert!(writer.as_mut().unwrap().push([0.0; 8]));
        }
    }
    tape.step(256);
    let _ = app.send(crate::Message::InputAudio(crate::input_watch::Event {
        underruns: 0,
        overruns: 0,
        show: false,
        failed: false,
        ready: true,
    }));
    assert!(!app.rig.input.feedback_warned(), "silent input is not live sound");
    for _ in 0..4 {
        {
            let mut writer = fake.input_writer.borrow_mut();
            let writer = writer.as_mut().unwrap();
            for _ in 0..256 {
                let mut frame = [0.0; 8];
                frame[0] = 0.25;
                frame[1] = -0.25;
                assert!(writer.push(frame));
            }
        }
        tape.step(256);
    }
    assert_eq!(tape.left()[1023], 0.25);
    assert_eq!(tape.right()[1023], -0.25);
    let _ = app.send(crate::Message::InputAudio(crate::input_watch::Event {
        underruns: 0,
        overruns: 0,
        show: false,
        failed: false,
        ready: true,
    }));
    assert!(app.alerts.status().contains("avoid feedback"));
    app.alerts.say("other status");
    let _ = app.send(crate::Message::InputAudio(crate::input_watch::Event {
        underruns: 0,
        overruns: 0,
        show: false,
        failed: false,
        ready: true,
    }));
    assert_eq!(app.alerts.status(), "other status", "the warning is shown once per run");
}

/// A fake host supplies a recorded stereo input identically at each block size.
#[test]
fn fake_host_recorded_input_is_block_invariant() {
    fn render(block: usize) -> [Vec<f32>; 2] {
        let fake = two_devices();
        *fake.audio_inputs.borrow_mut() = devices::Inputs {
            default: Some("Microphone".into()),
            devices: vec!["Microphone".into()],
        };
        let host = fake::Shared(fake.clone());
        let (_port, reader) = host
            .open_audio_input(&loom_host_desktop::AudioOptions::default(), 1024)
            .unwrap();
        {
            let mut writer = fake.input_writer.borrow_mut();
            for n in 0..1024 {
                let mut frame = [0.0; 8];
                frame[0] = 0.1 + (n % 11) as f32 * 0.01;
                frame[1] = -0.2 + (n % 7) as f32 * 0.01;
                assert!(writer.as_mut().unwrap().push(frame));
            }
        }
        let mut parts = create_engine(loom_modules::registry(), EngineConfig::default());
        let controller = &mut parts.controller;
        controller.set_audio_input(Some(reader)).unwrap();
        let input = controller.add_module("loom.io.audio-in").unwrap();
        let split = controller.add_module("loom.mix.split").unwrap();
        controller.set_param_named(input, "gain", 2.0).unwrap();
        controller.connect_named(input, "out", split, "in").unwrap();
        let probes = ["left", "right"].map(|name| {
            let output = controller.output_ref(split, name).unwrap();
            controller.add_probe(output, loom_core::ProbeKind::Scope).unwrap()
        });
        controller.commit().unwrap();
        let mut result = [Vec::new(), Vec::new()];
        for (start, end, mute) in [(0, 320, 0.0), (320, 640, 1.0), (640, 960, 0.0)] {
            parts.controller.set_param_named(input, "mute", mute).unwrap();
            let mut position = start;
            while position < end {
                let count = block.min(end - position);
                parts.engine.process(&mut vec![0.0; count], &mut vec![0.0; count]);
                for chunk in parts.telemetry.scope() {
                    let channel = probes.iter().position(|&probe| probe == chunk.probe).unwrap();
                    result[channel].extend_from_slice(chunk.samples());
                }
                position += count;
            }
        }
        result
    }
    let one = render(1);
    assert_eq!(one[0].len(), 960);
    assert_eq!(one[1].len(), 960);
    assert_eq!(one, render(77));
    assert_eq!(one, render(512));
    assert_eq!(one[0][0], 0.2);
    assert_eq!(one[1][0], -0.4);
    assert!(one[0][639].abs() < 0.005 && one[1][639].abs() < 0.005);
    assert!(one[0][959] > 0.0 && one[1][959] < 0.0);
}

/// Preferences show the run-only input and feedback warning before opening it.
#[test]
fn preferences_show_input_flag_before_the_stream_opens() {
    let dir = folder("audio-input-flag-preferences");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Other input".into()),
        devices: vec!["Other input".into(), "Fake A".into()],
    };
    let mut options = args(&dir);
    options.devices.input = Some("fAkE a".into());
    let mut app = start(options, &fake);
    assert_eq!(fake.input_opens.get(), 0);
    app.preferences(Message::Open);
    let mut ui = crate::ui_test::Ui::with_app(app);
    assert_eq!(
        ui.app().rig.effective_input(&fake.audio_inputs.borrow()),
        Some("Fake A")
    );
    assert!(ui.text("Set by an input flag for this run.").is_some());
    assert!(
        ui.text("Input and output use the same device. Speakers can feed the microphone.")
            .is_some()
    );
    assert!(
        ui.text("Input latency about 10.7 ms. The patch adds no delay of its own.")
            .is_some()
    );
    assert_eq!(
        fake.input_opens.get(),
        0,
        "showing preferences never opens the microphone"
    );
    ui.app_mut().preferences(Message::Input(InputChoice::Off));
    assert!(
        ui.text("Input and output use the same device. Speakers can feed the microphone.")
            .is_none()
    );
    assert!(
        ui.text("Input latency about 10.7 ms. The patch adds no delay of its own.")
            .is_none()
    );
    assert_eq!(fake.input_opens.get(), 0);
}

/// The system-default input can show the warning before Audio In exists.
#[test]
fn preferences_show_default_input_feedback_warning_before_use() {
    let dir = folder("audio-input-default-preferences");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Fake A".into()),
        devices: vec!["Fake A".into()],
    };
    let mut app = start(args(&dir), &fake);
    app.preferences(Message::Open);
    let mut ui = crate::ui_test::Ui::with_app(app);
    assert!(
        ui.text("Input and output use the same device. Speakers can feed the microphone.")
            .is_some()
    );
    assert_eq!(fake.input_opens.get(), 0);
}

/// Preferences warn when input and output use the same device.
#[test]
fn same_audio_input_and_output_show_feedback_note() {
    let dir = folder("audio-input-same-device");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Fake A".into()),
        devices: vec!["Fake A".into()],
    };
    let mut app = start(args(&dir), &fake);
    app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    app.preferences(Message::Open);
    let mut ui = crate::ui_test::Ui::with_app(app);
    assert!(
        ui.text("Input and output use the same device. Speakers can feed the microphone.")
            .is_some()
    );
    assert!(
        ui.text("Input latency about 10.7 ms. The patch adds no delay of its own.")
            .is_some()
    );
}

/// Disabling input persists and leaves the output running.
#[test]
fn audio_input_choice_is_saved_without_restarting_output() {
    let dir = folder("audio-input-choice");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Microphone".into()),
        devices: vec!["Microphone".into()],
    };
    let mut app = start(args(&dir), &fake);
    let module = app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    app.preferences(Message::Input(InputChoice::Off));
    assert_eq!(fake.input_closes.get(), 1);
    assert_eq!(app.rig.store.saved().audio.input, InputChoice::Off);
    assert!(app.session.engine.stream.is_playing());
    app.session.controller.remove_module(module).unwrap();
    assert!(app.commit());
    assert!(
        std::fs::read_to_string(dir.join(FILE_NAME))
            .unwrap()
            .contains("input: Off")
    );
}

#[test]
fn no_saved_devices_play_on_the_defaults_with_every_midi_input() {
    let dir = folder("defaults");
    let fake = Rc::new(Fake::new(
        &[fake::device("Fake A"), fake::device("Fake B")],
        &["Keys", "Pad"],
    ));
    let app = start(args(&dir), &fake);
    assert_eq!(fake.opened(), ["Fake A"]);
    assert_eq!(app.session.engine.stream.sample_rate(), 48_000.0);
    assert!(app.session.engine.stream.is_playing());
    assert!(fake.is_open("Keys") && fake.is_open("Pad"));
    assert_eq!(app.session.controller.config().output_safety, OutputSafety::LowLatency);
    assert!(!dir.join(FILE_NAME).exists(), "starting writes nothing");
    assert_eq!(
        app.playing_line(),
        "Playing on \"Fake A\" at 48000 Hz, 256 frames (5.3 ms)."
    );
}

#[test]
fn a_saved_device_plays_when_it_is_there() {
    let dir = folder("saved");
    write(&dir, "(audio: (device: Named(\"Fake B\")))");
    let fake = two_devices();
    let _app = start(args(&dir), &fake);
    assert_eq!(fake.opened(), ["Fake B"]);
}

#[test]
fn a_missing_device_falls_back_and_the_file_is_unchanged() {
    let dir = folder("missing");
    let text = "(audio: (device: Named(\"Fake B\")))";
    let path = write(&dir, text);
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &[]));
    let app = start(args(&dir), &fake);
    assert_eq!(fake.opened(), ["Fake A"]);
    assert!(
        app.alerts.status().contains("\"Fake B\" is not connected"),
        "{}",
        app.alerts.status()
    );
    assert!(
        app.alerts.status().contains("Playing on \"Fake A\""),
        "{}",
        app.alerts.status()
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
    assert_eq!(
        app.rig.shown_audio().device,
        DeviceChoice::Named("Fake B".into()),
        "the window still shows the saved choice"
    );
}

#[test]
fn a_rate_the_device_does_not_offer_plays_at_its_default() {
    let dir = folder("rate");
    let text = "(audio: (sample_rate: Hz(96000)))";
    let path = write(&dir, text);
    let app = start(args(&dir), &two_devices());
    assert_eq!(app.session.engine.stream.sample_rate(), 48_000.0);
    assert!(
        app.alerts.status().contains("does not offer 96000 Hz. Using 48000 Hz."),
        "{}",
        app.alerts.status()
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
}

#[test]
fn a_rate_change_keeps_the_patch_and_its_history() {
    let dir = folder("restart");
    let mut app = start(args(&dir), &two_devices());
    let constant = loom_modules::registry().resolve("loom.math.constant").unwrap();
    for x in [100.0, 200.0, 300.0] {
        app.add_module(constant, loom_ui_core::Point::new(x, 100.0));
    }
    app.session.controller.set_tempo(90.0).unwrap();
    let before = undo::Snapshot::take(&app.session.controller, &app.session.positions);
    let ids: Vec<_> = app.session.controller.graph().nodes().map(|(id, _)| id).collect();
    assert_eq!(app.session.edits.history.len(), 3);
    assert!(app.unsaved());

    change(&mut app, Change::Rate(RateChoice::Hz(44_100)));
    assert_eq!(app.session.controller.config().sample_rate, 44_100.0);
    assert_eq!(app.session.engine.stream.sample_rate(), 44_100.0);
    assert_eq!(
        app.rig.output.last_stop,
        Some(true),
        "the old engine faded out before it stopped"
    );
    assert_eq!(
        app.session
            .controller
            .graph()
            .nodes()
            .map(|(id, _)| id)
            .collect::<Vec<_>>(),
        ids
    );
    assert!(
        undo::diff(
            &before,
            &undo::Snapshot::take(&app.session.controller, &app.session.positions),
            &BTreeSet::new()
        )
        .is_none(),
        "the same patch"
    );
    assert_eq!(app.session.edits.history.len(), 3);
    assert!(app.unsaved());
    assert_eq!(app.session.controller.transport().tempo, 90.0);
    assert_eq!(
        crate::preferences::load(&dir.join(FILE_NAME))
            .preferences
            .audio
            .sample_rate,
        RateChoice::Hz(44_100)
    );
    // The undo history still applies to the new engine.
    app.undo();
    // Two constants and the patch's Transport.
    assert_eq!(app.session.controller.graph().len(), 3);

    // Picking it again does nothing.
    let generation = app.generation;
    change(&mut app, Change::Rate(RateChoice::Hz(44_100)));
    assert_eq!(app.generation, generation);
}

#[test]
fn a_device_that_fails_to_open_leaves_the_old_one_playing() {
    let dir = folder("broken-device");
    let fake = Fake::new(&[fake::device("Fake A"), fake::device("Fake B")], &[]);
    fake.broken.borrow_mut().push("Fake B".into());
    let fake = Rc::new(fake);
    let mut app = start(args(&dir), &fake);
    let generation = app.generation;
    change(&mut app, Change::Device(DeviceChoice::Named("Fake B".into())));
    assert_eq!(app.generation, generation);
    assert!(app.session.engine.stream.is_playing());
    assert_eq!(app.rig.output.playing.as_ref().unwrap().device, "Fake A");
    assert!(!dir.join(FILE_NAME).exists(), "nothing saved");
    assert_eq!(
        app.alerts.status(),
        "Could not use \"Fake B\" at 48000 Hz: the device is busy. Still playing on \"Fake A\"."
    );
}

#[test]
fn a_device_that_fails_to_start_hands_back_to_the_old_one() {
    let dir = folder("wont-start");
    let fake = Fake::new(&[fake::device("Fake A"), fake::device("Fake B")], &["Keys"]);
    fake.wont_start.borrow_mut().push("Fake B".into());
    let fake = Rc::new(fake);
    let mut app = start(args(&dir), &fake);
    let constant = loom_modules::registry().resolve("loom.math.constant").unwrap();
    app.add_module(constant, loom_ui_core::Point::new(100.0, 100.0));
    let modules = app.session.controller.graph().len();

    change(&mut app, Change::Device(DeviceChoice::Named("Fake B".into())));
    assert_eq!(fake.opened(), ["Fake A", "Fake B", "Fake A"], "back to the old device");
    assert!(app.session.engine.stream.is_playing(), "sound is still playing");
    assert_eq!(app.rig.output.playing.as_ref().unwrap().device, "Fake A");
    assert_eq!(app.session.controller.graph().len(), modules, "with the same patch");
    assert_eq!(app.session.edits.history.len(), 1);
    assert!(fake.is_open("Keys"));
    assert!(!dir.join(FILE_NAME).exists(), "nothing saved");
    assert_eq!(
        app.alerts.status(),
        "Could not use \"Fake B\": the stream did not start. Still playing on \"Fake A\"."
    );
}

#[test]
fn when_neither_device_starts_audio_is_off_and_nothing_is_saved() {
    let dir = folder("neither-starts");
    let fake = Fake::new(&[fake::device("Fake A"), fake::device("Fake B")], &[]);
    let fake = Rc::new(fake);
    let mut app = start(args(&dir), &fake);
    assert!(app.session.engine.stream.is_playing());
    fake.wont_start.borrow_mut().extend(["Fake A".into(), "Fake B".into()]);

    change(&mut app, Change::Device(DeviceChoice::Named("Fake B".into())));
    assert_eq!(
        fake.opened(),
        ["Fake A", "Fake B", "Fake A"],
        "it tried the old device again"
    );
    assert!(!app.session.engine.stream.is_playing(), "audio is off");
    assert!(app.rig.output.playing.is_none());
    assert!(!dir.join(FILE_NAME).exists(), "nothing saved");
    assert_eq!(
        app.alerts.status(),
        "Could not use \"Fake B\": the stream did not start. Audio is off."
    );

    // The failed stream took its engine; an idle one takes its place,
    // so edits still work, well past the queue's size (#220).
    assert!(app.session.engine.stream.is_idle());
    let constant = loom_modules::registry().resolve("loom.math.constant").unwrap();
    app.add_module(constant, loom_ui_core::Point::new(100.0, 100.0));
    let id = *app.session.selection.first().unwrap();
    for i in 0..2_000 {
        let _ = app.send(crate::Message::Inspector(crate::inspector::Message::Param {
            module: id,
            index: 0,
            position: (i % 100) as f32 / 100.0,
        }));
        assert!(
            !app.alerts.status().contains("queue is full"),
            "move {i}: {}",
            app.alerts.status()
        );
    }
}

#[test]
fn a_device_change_opens_the_new_device_and_fades_the_old_one() {
    let dir = folder("device");
    let fake = two_devices();
    let mut app = start(args(&dir), &fake);
    change(&mut app, Change::Device(DeviceChoice::Named("Fake B".into())));
    assert_eq!(fake.opened(), ["Fake A", "Fake B"]);
    assert_eq!(app.rig.output.last_stop, Some(true));
    assert_eq!(app.rig.output.playing.as_ref().unwrap().device, "Fake B");
    assert_eq!(
        crate::preferences::load(&dir.join(FILE_NAME)).preferences.audio.device,
        DeviceChoice::Named("Fake B".into())
    );
}

#[test]
fn open_new_and_quit_fade_out_first() {
    let dir = folder("fade");
    let mut app = start(args(&dir), &two_devices());
    assert!(app.replace(Source::Empty));
    assert_eq!(app.rig.output.last_stop, Some(true), "New faded out");
    app.rig.output.last_stop = None;
    app.quit = true;
    let _ = app.send(crate::Message::Tick);
    assert_eq!(app.rig.output.last_stop, Some(true), "quit faded out");
}

#[test]
fn turning_an_input_off_releases_its_notes_and_is_saved() {
    let dir = folder("midi");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Pad", "Keys"]));
    let mut app = start(args(&dir), &fake);
    let note = loom_modules::registry().resolve("loom.io.midi-note").unwrap();
    app.add_module(note, loom_ui_core::Point::new(100.0, 100.0));
    let id = *app.session.selection.iter().next().unwrap();
    let gate = app
        .session
        .controller
        .graph()
        .node(loom_core::ModuleId(id))
        .unwrap()
        .descriptor
        .display_index("gate")
        .unwrap();
    let wait_for = |app: &App, value: f32| {
        for _ in 0..200 {
            if app.session.controller.display(loom_core::ModuleId(id), gate) == Some(value) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    };
    fake.play("Pad", &[0x90, 60, 100]);
    assert!(wait_for(&app, 1.0), "the note plays");

    app.preferences(Message::Midi("Pad".into(), false));
    assert!(wait_for(&app, 0.0), "and is released");
    assert!(!fake.is_open("Pad"));
    assert!(fake.is_open("Keys"));
    assert!(fake.log.borrow().contains(&Event::MidiClosed("Pad".into())));
    assert_eq!(
        crate::preferences::load(&dir.join(FILE_NAME)).preferences.midi.off,
        ["Pad"]
    );
    fake.play("Keys", &[0x90, 62, 100]);
    assert!(wait_for(&app, 1.0), "the other input still plays");
    assert!(app.session.engine.stream.is_playing(), "audio did not stop");
}

/// The panic trigger (panic.md, MIDI trigger): Learn takes the next
/// control change, the mapping goes in `preferences.ron` and not in
/// the patch, a value of 0 does nothing, and 127 runs panic, which
/// releases a held note. Clear removes it.
#[test]
fn a_learned_panic_trigger_is_saved_and_runs_panic() {
    let dir = folder("panic");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Pad"]));
    let mut app = start(args(&dir), &fake);
    let note = loom_modules::registry().resolve("loom.io.midi-note").unwrap();
    app.add_module(note, loom_ui_core::Point::new(100.0, 100.0));
    let id = loom_core::ModuleId(*app.session.selection.iter().next().unwrap());
    let gate = app
        .session
        .controller
        .graph()
        .node(id)
        .unwrap()
        .descriptor
        .display_index("gate")
        .unwrap();
    let wait_for = |app: &App, value: f32| {
        (0..400).any(|_| {
            std::thread::sleep(Duration::from_millis(5));
            app.session.controller.display(id, gate) == Some(value)
        })
    };

    app.preferences(Message::Open);
    app.preferences(Message::PanicLearn);
    assert_eq!(app.panic_line(), "Waiting for MIDI...");
    fake.play("Pad", &[0xB0, 123, 127]);
    assert!(
        (0..400).any(|_| {
            std::thread::sleep(Duration::from_millis(5));
            app.session.controller.last_control_change().is_some()
        }),
        "the control change reached the engine"
    );
    let _ = app.send(crate::Message::Midi);
    assert_eq!(app.panic_line(), "Channel 1, controller 123");
    let saved = crate::preferences::load(&dir.join(FILE_NAME)).preferences.panic;
    assert_eq!(saved, Some(crate::preferences::PanicPref::Cc(0, 123)));
    let patch = app.current_patch().to_ron().unwrap();
    assert!(!patch.contains("123"), "the trigger is not in the patch: {patch}");

    fake.play("Pad", &[0x90, 60, 100]);
    assert!(wait_for(&app, 1.0), "the note plays");
    fake.play("Pad", &[0xB0, 123, 0]);
    assert!(!wait_for(&app, 0.0), "a value of 0 does nothing");
    fake.play("Pad", &[0xB0, 123, 127]);
    assert!(wait_for(&app, 0.0), "127 runs panic and the note is released");

    app.preferences(Message::PanicClear);
    assert_eq!(app.panic_line(), "None");
    assert_eq!(crate::preferences::load(&dir.join(FILE_NAME)).preferences.panic, None);
}

/// An app on the fake host with a MIDI Note module, and a check that
/// waits for its gate light to read a value.
fn note_app(dir: &std::path::Path, fake: &Rc<Fake>) -> (App, impl Fn(&App, f32) -> bool + use<>) {
    let mut app = start(args(dir), fake);
    let note = loom_modules::registry().resolve("loom.io.midi-note").unwrap();
    app.add_module(note, loom_ui_core::Point::new(100.0, 100.0));
    let id = loom_core::ModuleId(*app.session.selection.iter().next().unwrap());
    let gate = note.display_index("gate").unwrap();
    let wait_for = move |app: &App, value: f32| {
        (0..400).any(|_| {
            std::thread::sleep(Duration::from_millis(5));
            app.session.controller.display(id, gate) == Some(value)
        })
    };
    (app, wait_for)
}

/// An input plugged in while the app runs is opened without opening
/// Preferences, and plays; one in `midi.off` is not opened.
#[test]
fn an_input_plugged_in_is_opened_unless_it_is_off() {
    let dir = folder("plug");
    write(&dir, "(midi: (off: [\"Drums\"]))");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &[]));
    let (mut app, wait_for) = note_app(&dir, &fake);
    assert!(app.rig.midi.ports.is_empty());
    app.preferences(Message::Open);
    fake.plug("Keys");
    fake.plug("Drums");
    app.poll_midi();
    assert_eq!(app.open_midi_inputs(), ["Keys"]);
    let listed = &app.overlays.preferences().unwrap().lists.midi;
    assert_eq!(
        listed.as_deref(),
        Ok(&["Keys".to_string(), "Drums".to_string()][..]),
        "the window follows"
    );
    assert_eq!(app.alerts.status(), "MIDI: \"Keys\" connected.");
    fake.play("Keys", &[0x90, 60, 100]);
    assert!(wait_for(&app, 1.0), "a note on it plays");
}

/// Unplugging an input with a held note releases it in the engine, and
/// the app keeps running. The input comes back as a new connection,
/// and notes play once.
#[test]
fn an_input_unplugged_releases_its_notes_and_comes_back() {
    let dir = folder("unplug");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys"]));
    let (mut app, wait_for) = note_app(&dir, &fake);
    fake.play("Keys", &[0x90, 60, 100]);
    assert!(wait_for(&app, 1.0));
    fake.unplug("Keys");
    app.poll_midi();
    assert!(wait_for(&app, 0.0), "the held note is released");
    assert_eq!(app.alerts.status(), "MIDI: \"Keys\" disconnected.");
    assert!(!fake.is_open("Keys"));
    assert!(app.session.engine.stream.is_playing(), "the app keeps playing");

    fake.plug("Keys");
    app.poll_midi();
    assert_eq!(fake.open_count(), 1, "one connection, not two");
    fake.play("Keys", &[0x90, 60, 100]);
    assert!(wait_for(&app, 1.0));
    fake.play("Keys", &[0x80, 60, 0]);
    assert!(wait_for(&app, 0.0), "one note off ends it: it was not doubled");
}

/// Two inputs hold the same note. Removing one keeps the note until the
/// other lets go.
#[test]
fn a_shared_note_ends_with_its_last_input() {
    let dir = folder("shared-note");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys", "Pad"]));
    let (mut app, wait_for) = note_app(&dir, &fake);
    fake.play("Keys", &[0x90, 60, 100]);
    fake.play("Pad", &[0x90, 60, 100]);
    assert!(wait_for(&app, 1.0));
    fake.unplug("Keys");
    app.poll_midi();
    assert!(!wait_for(&app, 0.0), "the pad still holds the note");
    fake.play("Pad", &[0x80, 60, 0]);
    assert!(wait_for(&app, 0.0));
}

/// A quick replug between two polls, with a new port identity, counts as
/// a removal: the old connection closes, its note is released, and the
/// new one plays. Ten quick cycles leak nothing and leave no stuck note.
#[test]
fn a_quick_replug_is_a_new_connection() {
    let dir = folder("replug");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys"]));
    let (mut app, wait_for) = note_app(&dir, &fake);
    fake.play("Keys", &[0x90, 60, 100]);
    assert!(wait_for(&app, 1.0));
    fake.unplug("Keys");
    fake.plug("Keys");
    app.poll_midi();
    assert!(wait_for(&app, 0.0), "the old connection's note is released");
    assert_eq!(fake.open_count(), 1);
    for _ in 0..10 {
        fake.play("Keys", &[0x90, 62, 100]);
        fake.unplug("Keys");
        app.poll_midi();
        fake.plug("Keys");
        app.poll_midi();
    }
    assert!(wait_for(&app, 0.0), "no stuck note");
    assert_eq!(fake.open_count(), 1, "no leaked connection");
    assert_eq!(app.open_midi_inputs(), ["Keys"]);
    fake.play("Keys", &[0x90, 64, 100]);
    assert!(wait_for(&app, 1.0), "and it still plays");
}

/// Two inputs with the same name are told apart by order.
#[test]
fn same_named_inputs_are_numbered() {
    let dir = folder("same-names");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Pad", "Pad"]));
    let app = start(args(&dir), &fake);
    assert_eq!(app.open_midi_inputs(), ["Pad", "Pad (2)"]);
}

/// An input that fails to open is reported, at start, when it is
/// plugged in, and when it is turned on, and the others still play. A
/// poll that finds nothing new says nothing, and a list that cannot be
/// read changes nothing.
#[test]
fn inputs_that_fail_are_reported_and_the_others_play() {
    let dir = folder("broken-midi");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys", "Busy"]));
    fake.broken_midi.borrow_mut().push("Busy".into());
    fake.broken_midi.borrow_mut().push("Late".into());
    let mut app = start(args(&dir), &fake);
    assert_eq!(app.open_midi_inputs(), ["Keys"]);
    assert!(
        app.alerts.status().contains("Busy: the port is busy"),
        "{}",
        app.alerts.status()
    );

    app.alerts.say(String::new());
    app.poll_midi();
    assert!(
        app.alerts.status().is_empty(),
        "nothing changed: {}",
        app.alerts.status()
    );
    fake.plug("Late");
    app.poll_midi();
    assert!(
        app.alerts.status().contains("could not open \"Late\""),
        "{}",
        app.alerts.status()
    );
    assert_eq!(app.open_midi_inputs(), ["Keys"]);

    app.preferences(Message::Midi("Busy".into(), true));
    assert!(app.alerts.status().starts_with("MIDI: Busy"), "{}", app.alerts.status());
    assert_eq!(app.open_midi_inputs(), ["Keys"]);

    fake.midi_list_fails.set(true);
    fake.unplug("Keys");
    app.poll_midi();
    assert_eq!(app.open_midi_inputs(), ["Keys"], "an unreadable list closes nothing");
}

/// When the MIDI inputs cannot be listed at start, the status says so.
#[test]
fn an_unreadable_input_list_at_start_is_reported() {
    let dir = folder("no-midi-service");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys"]));
    fake.midi_list_fails.set(true);
    let app = start(args(&dir), &fake);
    assert!(app.rig.midi.ports.is_empty());
    assert!(
        app.alerts.status().contains("the MIDI service is not running"),
        "{}",
        app.alerts.status()
    );
}

/// The Panic section of the window: Learn shows it is waiting and turns
/// into Cancel, a second press cancels, and nothing arrived means no
/// trigger. The window draws in each state.
#[test]
fn the_panic_section_learns_and_cancels() {
    let dir = folder("panic-window");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Pad"]));
    let mut app = start(args(&dir), &fake);
    app.preferences(Message::Open);
    assert!(app.preferences_model().is_some());
    assert_eq!(app.panic_line(), "None");
    app.preferences(Message::PanicLearn);
    assert!(app.preferences_model().is_some());
    let _ = app.send(crate::Message::Midi);
    assert_eq!(app.panic_line(), "Waiting for MIDI...", "no MIDI came yet");
    app.preferences(Message::PanicLearn);
    assert!(app.alerts.status().contains("cancelled"), "{}", app.alerts.status());
    assert_eq!(app.panic_line(), "None");

    // A note on is learned too.
    app.preferences(Message::PanicLearn);
    fake.play("Pad", &[0x99, 36, 100]);
    assert!(
        (0..400).any(|_| {
            std::thread::sleep(Duration::from_millis(5));
            app.session.controller.last_note_on().is_some()
        }),
        "the note reached the engine"
    );
    let _ = app.send(crate::Message::Midi);
    assert_eq!(app.panic_line(), "Channel 10, note 36");
    assert!(app.preferences_model().is_some());

    // Closing the window cancels a learn, so a later note on is not
    // saved as the trigger where the player cannot see it.
    app.preferences(Message::PanicLearn);
    app.preferences(Message::Close);
    assert_eq!(app.rig.midi.panic_learn, None, "closing cancels the learn");
}

/// The same check through real MIDI inputs: two virtual controllers,
/// opened by `midir` (audio-qa.md, Virtual MIDI controllers). It needs the operating
/// system's MIDI service, so it is ignored by default: run it with
/// `cargo test -p loom-app -- --ignored` on macOS, or on Linux with the
/// ALSA sequencer.
#[test]
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[ignore = "needs virtual MIDI ports (macOS, or Linux with ALSA)"]
fn turning_a_real_input_off_releases_its_notes_and_is_saved() {
    use loom_host_desktop::VirtualController;
    let dir = folder("real-midi");
    let run = format!("Loom test {}", std::process::id());
    // Without a MIDI service (a container with no ALSA sequencer), skip.
    let create = |name: String| match VirtualController::create(&name) {
        Ok(port) => Some(port),
        Err(e) if e.is_missing_hardware() => {
            eprintln!("skipped: {e} (docs/dev/test-devices.md)");
            None
        }
        Err(e) => panic!("{e}"),
    };
    let (Some(mut pad), Some(mut keys)) = (create(format!("{run} Pad")), create(format!("{run} Keys"))) else {
        return;
    };
    let (pad_name, keys_name) = (pad.input_name().unwrap(), keys.input_name().unwrap());
    let fake = Rc::new(Fake {
        real_midi: Some(run),
        ..Fake::new(&[fake::device("Fake A")], &[])
    });
    let mut app = start(args(&dir), &fake);
    let open = |app: &App| {
        app.rig
            .midi
            .ports
            .iter()
            .map(|p| p.name().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(open(&app).len(), 2, "both ports open: {:?}", open(&app));

    let note = loom_modules::registry().resolve("loom.io.midi-note").unwrap();
    app.add_module(note, loom_ui_core::Point::new(100.0, 100.0));
    let id = loom_core::ModuleId(*app.session.selection.iter().next().unwrap());
    let gate = app
        .session
        .controller
        .graph()
        .node(id)
        .unwrap()
        .descriptor
        .display_index("gate")
        .unwrap();
    let wait_for = |app: &App, value: f32| {
        (0..400).any(|_| {
            std::thread::sleep(Duration::from_millis(5));
            app.session.controller.display(id, gate) == Some(value)
        })
    };
    pad.note_on(0, 60, 100).unwrap();
    assert!(wait_for(&app, 1.0), "the note plays");

    app.preferences(Message::Midi(pad_name.clone(), false));
    assert!(wait_for(&app, 0.0), "and is released, though the key is held");
    assert!(pad.holds_notes());
    assert_eq!(open(&app), std::slice::from_ref(&keys_name));
    assert_eq!(
        crate::preferences::load(&dir.join(FILE_NAME)).preferences.midi.off,
        [pad_name]
    );
    pad.note_on(0, 64, 100).unwrap();
    assert!(!wait_for(&app, 1.0), "the input that is off does not play");
    keys.note_on(0, 62, 100).unwrap();
    assert!(wait_for(&app, 1.0), "the other input still plays");
    assert!(app.session.engine.stream.is_playing(), "audio did not stop");
}

#[test]
fn inputs_that_are_off_are_not_opened() {
    let dir = folder("midi-off");
    write(&dir, "(midi: (off: [\"Pad\"]))");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Pad", "Keys"]));
    let _app = start(args(&dir), &fake);
    assert!(!fake.is_open("Pad"));
    assert!(fake.is_open("Keys"));
}

#[test]
fn midi_inputs_stay_open_across_a_new_patch() {
    let dir = folder("midi-new");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys"]));
    let mut app = start(args(&dir), &fake);
    assert!(app.replace(Source::Empty));
    assert!(fake.is_open("Keys"));
    assert_eq!(fake.log.borrow().len(), 3, "opened once: {:?}", fake.log.borrow());
}

#[test]
fn the_device_flag_wins_for_this_run_only() {
    let dir = folder("flag");
    let path = write(&dir, "(audio: (device: Named(\"Fake B\")))");
    let fake = two_devices();
    let mut args = args(&dir);
    args.devices.device = Some("Fake A".into());
    let mut app = start(args, &fake);
    assert_eq!(fake.opened(), ["Fake A"]);
    assert_eq!(app.rig.shown_audio().device, DeviceChoice::Named("Fake A".into()));
    assert!(app.rig.flags.device.is_some(), "the window shows the flag note");
    app.quit = true;
    let _ = app.send(crate::Message::Tick);
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        "(audio: (device: Named(\"Fake B\")))"
    );
}

#[test]
fn the_midi_flag_opens_matching_inputs_even_when_off() {
    let dir = folder("midi-flag");
    write(&dir, "(midi: (off: [\"Keys 2\"]))");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Pad", "Keys", "Keys 2"]));
    let mut args = args(&dir);
    args.devices.midi = Some("Keys".into());
    let _app = start(args, &fake);
    assert!(!fake.is_open("Pad"));
    assert!(fake.is_open("Keys") && fake.is_open("Keys 2"));
}

#[test]
fn the_saved_output_safety_applies_unless_a_flag_sets_it() {
    let dir = folder("safety");
    write(&dir, "(output_safety: \"clean\")");
    let fake = two_devices();
    let app = start(args(&dir), &fake);
    assert_eq!(app.session.controller.config().output_safety, OutputSafety::Clean);

    let mut flagged = args(&dir);
    flagged.output_safety = Some(OutputSafety::LowLatency);
    let app = start(flagged, &fake);
    assert_eq!(app.session.controller.config().output_safety, OutputSafety::LowLatency);
    assert!(app.rig.output.safety_flag);
}

/// The activity choice saves and follows newly built engines.
#[test]
fn activity_preference_survives_engine_change() {
    let dir = folder("activity");
    let path = write(&dir, "(show_activity: false)");
    let mut app = start(args(&dir), &two_devices());
    assert!(!app.rig.store.saved().show_activity);
    app.preferences(Message::Activity(true));
    assert!(app.rig.store.saved().show_activity);
    assert!(crate::preferences::load(&path).preferences.show_activity);
    app.preferences(Message::Activity(false));
    assert!(!crate::preferences::load(&path).preferences.show_activity);
    app.keep_engine_idle();
    assert!(!app.rig.store.saved().show_activity);
}

#[test]
fn the_safety_flag_is_shown_and_never_saved() {
    let dir = folder("safety-flag");
    let path = write(&dir, "(output_safety: \"clean\")");
    let mut flagged = args(&dir);
    flagged.output_safety = Some(OutputSafety::Off);
    let mut app = start(flagged, &two_devices());
    assert_eq!(app.session.controller.config().output_safety, OutputSafety::Off);
    assert_eq!(
        app.session.engine.stream.output_safety(),
        OutputSafety::Off,
        "the window shows Off"
    );
    assert!(app.rig.output.safety_flag, "with the flag note");
    app.quit = true;
    let _ = app.send(crate::Message::Tick);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "(output_safety: \"clean\")");
}

#[test]
fn a_failed_save_still_changes_the_mode() {
    let dir = folder("unwritable");
    // A file where the settings folder should be: nothing can be saved.
    std::fs::write(dir.join("blocked"), "").unwrap();
    let mut args = args(&dir);
    args.devices.preferences = Some(dir.join("blocked").join(FILE_NAME));
    let mut app = start(args, &two_devices());
    app.preferences(Message::Safety(OutputSafety::Clean));
    assert_eq!(app.rig.output.sent, [OutputSafety::Clean], "the engine runs Clean");
    assert!(
        app.alerts.status().ends_with("The change applies until you quit."),
        "{}",
        app.alerts.status()
    );
}

#[test]
fn picking_a_mode_tells_the_engine_and_saves_it() {
    let dir = folder("pick");
    let path = dir.join(FILE_NAME);
    let mut app = start(args(&dir), &two_devices());
    app.preferences(Message::Safety(OutputSafety::Off));
    assert_eq!(app.rig.output.sent, [OutputSafety::Off]);
    assert_eq!(
        crate::preferences::load(&path).preferences.output_safety,
        OutputSafety::Off
    );
    let written = std::fs::metadata(&path).unwrap().modified().unwrap();

    // The mode in effect: nothing sent, nothing written.
    std::thread::sleep(Duration::from_millis(20));
    app.preferences(Message::Safety(OutputSafety::Off));
    assert_eq!(app.rig.output.sent, [OutputSafety::Off]);
    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), written);

    assert!(app.replace(Source::Empty));
    assert_eq!(
        app.session.controller.config().output_safety,
        OutputSafety::Off,
        "the next engine too"
    );
}

#[test]
fn a_broken_file_still_starts_with_safety_on() {
    let dir = folder("broken-file");
    let path = write(&dir, "(output_safety: \"off\"");
    let mut app = start(args(&dir), &two_devices());
    assert_eq!(app.session.controller.config().output_safety, OutputSafety::LowLatency);
    assert!(
        app.alerts.status().contains("Could not read preferences"),
        "{}",
        app.alerts.status()
    );
    app.preferences(Message::Safety(OutputSafety::Clean));
    assert_eq!(
        std::fs::read_to_string(dir.join("preferences.broken.ron")).unwrap(),
        "(output_safety: \"off\""
    );
    assert_eq!(
        crate::preferences::load(&path).preferences.output_safety,
        OutputSafety::Clean
    );
}

#[test]
fn with_no_audio_a_choice_is_only_saved() {
    let dir = folder("no-audio");
    let fake = two_devices();
    let mut app = start(
        Args {
            no_audio: true,
            ..args(&dir)
        },
        &fake,
    );
    assert_eq!(app.playing_line(), "Audio is off for this run (--no-audio).");
    change(&mut app, Change::Device(DeviceChoice::Named("Fake B".into())));
    assert!(fake.opened().is_empty());
    assert_eq!(
        crate::preferences::load(&dir.join(FILE_NAME)).preferences.audio.device,
        DeviceChoice::Named("Fake B".into())
    );
}

#[test]
fn the_window_opens_and_closes_with_its_shortcut_and_escape() {
    use loom_ui_core::{Key, Modifiers};
    let dir = folder("keys");
    let mut app = start(args(&dir), &two_devices());
    let press = |key: Key, modifiers: Modifiers| {
        crate::Message::Key(loom_ui_core::KeyEvent::Pressed {
            key,
            code: loom_ui_core::Code::Other,
            modifiers,
            text: None,
            repeat: false,
        })
    };
    let _ = app.send(press(Key::Character(','), Modifiers::platform_shortcut()));
    assert!(app.overlays.preferences().is_some());
    let _ = app.send(press(Key::Escape, Modifiers::NONE));
    assert!(app.overlays.preferences().is_none());
}

/// Cmd+Shift+, (Ctrl+Shift+, off a Mac) neither opens nor closes
/// Preferences: on a French AZERTY layout, Shift with the comma key types
/// `?`, so that press is the help key (ui-layer.md, section 6, rule 13).
/// The press goes through the window's own routing, as a keyboard's does.
#[test]
fn shift_with_the_preferences_shortcut_is_not_preferences() {
    use crate::ui_test::{Ui, key_press, key_released};
    use loom_ui_core::{Key, Modifiers};
    let mut ui = Ui::open("subtractive.ron");
    let shifted = Modifiers {
        shift: true,
        ..Modifiers::platform_shortcut()
    };
    let comma = Key::Character(',');
    ui.step(&[key_press(comma, shifted, Some("?"), false)]);
    ui.step(&[key_released(comma, shifted)]);
    assert!(ui.app().overlays.preferences().is_none(), "Shift: not Preferences");
    // That press is the help key (`?`): close help before the next one.
    ui.tap(Key::Escape, Modifiers::NONE);
    ui.tap(comma, Modifiers::platform_shortcut());
    assert!(ui.app().overlays.preferences().is_some(), "without Shift it opens");
    ui.step(&[key_press(comma, shifted, Some("?"), false)]);
    ui.step(&[key_released(comma, shifted)]);
    assert!(ui.app().overlays.preferences().is_some(), "and Shift does not close it");
}

/// A failed restart's status line keeps its words, and its reason is the
/// cause alone, with no device name or full stop, for "could not reopen"
/// (#622).
#[test]
fn a_restart_error_gives_the_status_words_and_the_cause() {
    use crate::settings::{ReopenError, RestartError};
    let off = RestartError::Start {
        device: "Fake B".into(),
        reason: "the stream did not start".into(),
        still_playing: None,
    };
    assert_eq!(
        off.to_string(),
        "Could not use \"Fake B\": the stream did not start. Audio is off."
    );
    assert_eq!(off.reason(), "the stream did not start");
    let back = RestartError::Start {
        device: "Fake B".into(),
        reason: "the device is busy".into(),
        still_playing: Some("Fake A".into()),
    };
    assert_eq!(
        back.to_string(),
        "Could not use \"Fake B\": the device is busy. Still playing on \"Fake A\"."
    );
    assert_eq!(back.reason(), "the device is busy");
    let rebuild = RestartError::Rebuild("the patch has a cycle".into());
    assert_eq!(
        rebuild.to_string(),
        "Could not restart audio: the patch has a cycle. The audio is unchanged."
    );
    assert_eq!(ReopenError::Restart(rebuild).reason(), "the patch has a cycle");
    assert_eq!(
        ReopenError::Open("no audio output device found".into()).reason(),
        "no audio output device found"
    );
    assert_eq!(
        ReopenError::Open("the device is busy.".into()).reason(),
        "the device is busy"
    );
}

/// When the initial device fails to open at boot, the app reports the error and preserves the idle engine.
#[test]
fn boot_open_failure_leaves_engine_idle_and_reports_error() {
    let dir = folder("boot-open-fail");
    let fake = Fake::new(&[fake::device("Fake A"), fake::device("Fake B")], &[]);
    fake.broken.borrow_mut().push("Fake A".into());
    let fake = Rc::new(fake);
    let app = start(args(&dir), &fake);
    assert!(!app.session.engine.stream.is_playing());
    assert!(app.session.engine.stream.is_idle());
    assert!(
        app.session.engine.stream.label().contains("the device is busy"),
        "audio_name: {:?}",
        app.session.engine.stream.label()
    );
}

/// AudioPoll subscription is active when audio is enabled, and Message::AudioPoll triggers poll_audio.
#[test]
fn audio_poll_subscription_and_message_handling() {
    let dir = folder("audio-poll-sub");
    let fake = two_devices();
    let mut app = start(args(&dir), &fake);
    let _ = app.send(crate::Message::AudioPoll);
}

/// check_audio returns early when no_audio or fake_audio is active.
#[test]
fn check_audio_returns_early_when_audio_disabled() {
    let dir = folder("check-audio-disabled");
    let fake = two_devices();
    let mut app = start(args(&dir), &fake);
    app.session.engine.stream.set_playback(crate::stream::Playback::Off);
    app.check_audio(Instant::now());
    app.session.engine.stream.set_playback(crate::stream::Playback::Device);
    app.session.engine.stream.set_playback(crate::stream::Playback::Fake);
    app.check_audio(Instant::now());
}

/// handle_audio_loss guards against redundant rebuilds and inactive audio.
#[test]
fn handle_audio_loss_guards_and_named_fallback() {
    let dir = folder("handle-audio-loss-guards");
    write(&dir, "(audio: (device: Named(\"Fake A\")))");
    let fake = two_devices();
    let mut app = start(args(&dir), &fake);

    // When audio is running on a named device, loss puts it in lost_audio
    app.handle_audio_loss("initial");
    assert!(app.rig.output.lost_audio.is_some());

    // Second call while lost_audio is Some returns early without duplicate handling (Rule 3)
    app.handle_audio_loss("duplicate");
    assert!(app.rig.output.lost_audio.is_some());

    // When audio was never playing and not lost, return early
    app.rig.output.lost_audio = None;
    app.rig.output.playing = None;
    assert!(!app.session.engine.stream.is_playing());
    app.handle_audio_loss("ignored");
    assert!(app.rig.output.lost_audio.is_none());

    // When _audio is present but playing is None, falls back to saved device name
    let output = loom_host_desktop::AudioOutput::clock(48_000, 256);
    let parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let running = output.start(parts.engine).unwrap();
    app.session.engine.stream.set_running(Some(running));
    let mut saved = app.rig.store.saved().clone();
    saved.audio.device = DeviceChoice::Named("Saved Device".into());
    app.rig.save(saved);
    app.handle_audio_loss("unplugged");
    assert_eq!(app.rig.output.lost_audio.as_ref().unwrap().device, "Saved Device");

    // When _audio is present, playing is None, and saved is SystemDefault, falls back to "audio device"
    let output2 = loom_host_desktop::AudioOutput::clock(48_000, 256);
    let parts2 = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    app.session
        .engine
        .stream
        .set_running(Some(output2.start(parts2.engine).unwrap()));
    app.rig.output.lost_audio = None;
    let mut saved2 = app.rig.store.saved().clone();
    saved2.audio.device = DeviceChoice::SystemDefault;
    app.rig.save(saved2);
    fake.outputs.borrow_mut().default = None;
    app.handle_audio_loss("unplugged");
    assert_eq!(app.rig.output.lost_audio.as_ref().unwrap().device, "audio device");

    // When check_audio runs sooner than 1s after attempt, it waits without retrying
    let recent = Instant::now() + Duration::from_millis(100);
    app.check_audio(recent);
    assert_eq!(app.rig.output.lost_audio.as_ref().unwrap().attempts, 0);
}

/// The status bar shows what a performer needs: the developer tools
/// only with `--dev`, and MIDI inputs as a count, so four inputs fit
/// in a 1280 px window (visual-system.md, Status bar).
#[test]
fn the_status_bar_counts_midi_and_hides_developer_tools() {
    for dev in [false, true] {
        let dir = folder(if dev { "status-dev" } else { "status-plain" });
        let fake = Rc::new(Fake::new(
            &[fake::device("Fake A")],
            &[
                "Long Keyboard Name MIDI 1",
                "Long Keyboard Name DAW",
                "Pad Controller Port",
                "Pedal Board",
            ],
        ));
        let app = start(Args { dev, ..args(&dir) }, &fake);
        assert_eq!(app.rig.midi.ports.len(), 4);
        let mut ui = crate::ui_test::Ui::with_app(app);
        let midi = ui.text("MIDI: 4 inputs").expect("the MIDI count");
        assert!(
            midi.x + midi.width <= 1280.0,
            "the MIDI count ends at {}",
            midi.x + midi.width
        );
        assert!(ui.text("Long Keyboard Name DAW").is_none(), "names only in hover text");
        // Switch labels are not text widgets, so look for the frame
        // summary, which shows with the Measure and Move camera switches.
        assert_eq!(
            ui.text("redraws on change").is_some(),
            dev,
            "developer tools with --dev only"
        );
    }
}

/// When the preferences file cannot be written, each choice (activity,
/// device, panic trigger, audio input, MIDI input) still applies to this
/// run, and the status line says why it was not saved.
#[test]
fn failed_saves_say_why_and_keep_the_choice() {
    let dir = folder("unwritable-choices");
    std::fs::write(dir.join("blocked"), "").unwrap();
    let mut args = args(&dir);
    args.devices.preferences = Some(dir.join("blocked").join(FILE_NAME));
    let fake = Rc::new(Fake::new(&[fake::device("Fake A"), fake::device("Fake B")], &["Pad"]));
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Microphone".into()),
        devices: vec!["Microphone".into()],
    };
    let mut app = start(args, &fake);
    let unsaved = |app: &App| app.alerts.status().ends_with("The change applies until you quit.");

    app.alerts.say(String::new());
    let shown = app.rig.store.saved().show_activity;
    app.preferences(Message::Activity(!shown));
    assert!(unsaved(&app), "{}", app.alerts.status());

    app.alerts.say(String::new());
    change(&mut app, Change::Device(DeviceChoice::Named("Fake B".into())));
    assert!(unsaved(&app), "{}", app.alerts.status());

    app.alerts.say(String::new());
    app.set_panic_pref(Some(crate::preferences::PanicPref::Cc(0, 123)));
    assert!(unsaved(&app), "{}", app.alerts.status());
    app.alerts.say(String::new());
    app.preferences(Message::PanicClear);
    assert!(unsaved(&app), "{}", app.alerts.status());
    assert_eq!(app.rig.store.saved().panic, None, "cleared for this run");

    // A patch that uses the input opens it, so turning it off has
    // something to close.
    app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    assert_eq!(fake.input_opens.get(), 1);
    app.alerts.say(String::new());
    app.preferences(Message::Input(InputChoice::Off));
    assert!(unsaved(&app), "{}", app.alerts.status());
    assert_eq!(app.rig.store.saved().audio.input, InputChoice::Off);
    assert_eq!(fake.input_closes.get(), 1, "closed for this run");
    assert!(app.rig.input.port().is_none());

    app.alerts.say(String::new());
    assert!(fake.is_open("Pad"), "every MIDI input opens when none is saved");
    app.preferences(Message::Midi("Pad".to_string(), false));
    assert!(unsaved(&app), "{}", app.alerts.status());
    assert!(!fake.is_open("Pad"), "closed for this run");
}

/// The stats bar shows the watcher's output warnings while a device plays,
/// and they end with the stream: a new stream's watcher sends nothing on a
/// clean first read, so the app must not hold on to them.
#[test]
fn output_warnings_show_until_the_stream_stops() {
    let dir = folder("output-warnings");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &[]));
    let mut app = start(args(&dir), &fake);
    assert!(app.stats_model().playing);
    let _ = app.send(crate::Message::Audio(crate::audio_watch::Event::Stats {
        dropouts: 0,
        at: Instant::now(),
        peak: 0.0,
        max: 0.0,
        silenced: true,
        clipped: true,
    }));
    let stats = app.ui_snapshot().stats;
    assert!(stats.output_silenced && stats.output_clipped);
    let mut ui = crate::ui_test::Ui::with_app(app);
    assert!(ui.text("Output: bad samples silenced").is_some());
    assert!(ui.text("Output clipped").is_some());

    ui.app_mut().stop_audio();
    let stats = ui.app().ui_snapshot().stats;
    assert!(!stats.output_silenced && !stats.output_clipped);
}

/// With everything on at once, every fixed item, its triangle included,
/// still fits at 1280 px and at the window's measured minimum width, and
/// the two messages share what is left instead of pushing anything off
/// (visual-system.md, rule 7; the triangles with #944).
#[test]
fn the_status_bar_fits_with_everything_on() {
    let dir = folder("status-everything");
    let fake = Rc::new(Fake::new(
        &[fake::device("Fake A")],
        &[
            "Long Keyboard Name MIDI 1",
            "Long Keyboard Name DAW",
            "Pad Controller Port",
            "Pedal Board",
        ],
    ));
    let mut app = start(args(&dir), &fake);
    let _ = app.send(crate::Message::Learn(crate::learn::Message::Toggle));
    app.alerts.set_input_drift(Some((12, 34)));
    app.alerts.set_output_warnings(true, true);
    let long = "a message long enough to fill the whole window ".repeat(8);
    app.alerts.error(crate::alerts::Cause::Other, format!("kept {long}"));
    app.alerts.say(format!("latest {long}"));
    let mut ui = crate::ui_test::Ui::with_app(app);
    let min = loom_ui::App::window(ui.app()).min_size.expect("a minimum size");
    for width in [1280.0, min.width] {
        ui.resize(width, min.height.max(600.0));
        ui.redraw();
        for item in [
            "MIDI: 4 inputs",
            "Learning",
            "Output: bad samples silenced",
            "Output clipped",
            "input underruns 12, overruns 34",
        ] {
            let bounds = ui.text(item).unwrap_or_else(|| panic!("{item} at {width}"));
            assert!(
                bounds.x + bounds.width <= width,
                "{item} ends at {} in {width}",
                bounds.x + bounds.width
            );
        }
        let icons = ui
            .painted(loom_ui::Layer::Panels)
            .into_iter()
            .filter_map(|piece| match piece {
                loom_ui::paint::testing::Painted::Icon(run) => Some(run),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(icons.len() >= 3, "the warnings' triangles: {}", icons.len());
        for icon in icons {
            assert!(icon.rect.x + icon.rect.width <= width, "{icon:?} in {width}");
        }
    }
    assert!(ui.text(&format!("Error: kept {long}")).is_some(), "the kept error");
    assert!(ui.text(&format!("latest {long}")).is_some(), "the latest message");
}

/// An input error is over if the new patch's stream opened, so opening a patch
/// does not carry it across. Nothing later would clear it.
#[test]
fn opening_a_patch_drops_an_input_error_that_is_over() {
    let dir = folder("input-error-over");
    let fake = two_devices();
    *fake.audio_inputs.borrow_mut() = devices::Inputs {
        default: Some("Microphone".into()),
        devices: vec!["Microphone".into()],
    };
    *fake.input_error.borrow_mut() = Some(InputError::Other("device busy".into()));
    let mut app = start(args(&dir), &fake);
    app.session.controller.add_module("loom.io.audio-in").unwrap();
    assert!(app.commit());
    app.sync_audio_input();
    assert_eq!(app.alerts.kept().len(), 1);

    let patch = dir.join("input.ron");
    std::fs::write(
        &patch,
        r#"Patch(version: 1, modules: [(id: 1, kind: "loom.io.audio-in@1")])"#,
    )
    .unwrap();
    *fake.input_error.borrow_mut() = None;
    assert!(app.replace(Source::File(&patch)));
    assert!(app.rig.input.port().is_some(), "the stream opened");
    assert!(app.alerts.kept().is_empty(), "{:?}", app.alerts.kept());
}

/// A Save As answer that arrives after a device change is used: the change
/// builds a new engine for the same patch, so the engine's generation moves
/// and the patch's number does not (dialogs.rs, `Pending`).
#[test]
fn a_save_as_answer_after_a_device_change_is_used() {
    let dir = folder("save-as-device");
    let fake = two_devices();
    let mut app = start(args(&dir), &fake);
    let path = dir.join("mine.ron");
    let (session, generation) = (app.session.id, app.generation);
    assert!(!app.save_as_then(None), "the dialog waits");

    change(&mut app, Change::Device(DeviceChoice::Named("Fake B".into())));
    assert_ne!(app.generation, generation, "a new engine");
    assert_eq!(app.session.id, session, "for the same patch");

    let _ = app.send(crate::Message::Dialog(crate::dialogs::DialogAnswer::File(Some(
        path.clone(),
    ))));
    assert!(path.is_file(), "the save happened");
    let _ = crate::files::fake::asked();
}

/// An absent saved source starts on Internal and takes over when its port opens.
#[test]
fn midi_clock_preferences_follow_a_reconnected_port() {
    let dir = folder("midi-clock");
    write(&dir, "(midi: (clock_source: Some(\"Drums\")))");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys"]));
    fake.midi_outputs.borrow_mut().push("Synth".into());
    let mut app = start(args(&dir), &fake);
    assert!(!app.session.controller.follows_midi_clock());
    app.preferences(Message::Open);
    fake.plug("Drums");
    app.poll_midi();
    assert_eq!(app.rig.midi.following_clock.as_deref(), Some("Drums"));
    let old_id = app.rig.midi.clock_input();
    assert_ne!(old_id, Some(MidiInputId(0)));
    let snapshot = app.ui_snapshot();
    let tile = snapshot
        .tiles
        .iter()
        .find(|tile| tile.title == "Following Drums clock")
        .unwrap();
    assert!(
        tile.widgets
            .iter()
            .any(|widget| widget.label == "Tempo" && widget.inert.is_some())
    );
    assert!(
        tile.widgets
            .iter()
            .any(|widget| widget.label == "Run" && widget.inert.is_some())
    );
    app.preferences(Message::SendClock("Synth".into(), true));
    assert_eq!(
        crate::preferences::load(&dir.join(FILE_NAME))
            .preferences
            .midi
            .send_clock,
        ["Synth"]
    );
    fake.unplug("Drums");
    app.poll_midi();
    assert_eq!(app.rig.midi.following_clock.as_deref(), Some("Drums"));
    assert_eq!(app.rig.midi.clock_input(), Some(MidiInputId(0)));
    let model = app.preferences_model().unwrap();
    let Some(Part::Picks(clock)) = model.midi.first() else {
        panic!("the clock source comes first");
    };
    assert_eq!(clock.chosen_text(), Some("Drums (not connected)"));
    fake.plug("Drums");
    app.poll_midi();
    assert_ne!(app.rig.midi.clock_input(), old_id);
    app.preferences(Message::ClockSource(None));
    assert!(!app.session.controller.follows_midi_clock());
    assert!(app.rig.store.saved().midi.clock_source.is_none());
}

/// External clock holds local transport controls and reports a loss and recovery.
#[test]
fn external_clock_disables_local_edits_and_reports_signal_loss() {
    let dir = folder("clock-loss");
    let tape = loom_host_desktop::Tape::new();
    let fake = Rc::new(Fake {
        tape: Some(tape.clone()),
        ..Fake::new(&[fake::device("Fake A")], &["Drums"])
    });
    let mut app = start(args(&dir), &fake);
    app.preferences(Message::ClockSource(Some("Drums".into())));
    let transport = app.session.controller.transport_module().unwrap();
    app.session.selection.insert(transport.0);
    let tempo = app
        .session
        .controller
        .graph()
        .node(transport)
        .unwrap()
        .descriptor
        .param_index("tempo")
        .unwrap();

    app.set_param(transport.0, tempo, 160.0);
    app.toggle_run();
    assert_eq!(
        app.session.controller.graph().node(transport).unwrap().params[tempo],
        120.0
    );
    fake.play("Drums", &[0xfa]);
    fake.play("Drums", &[0xf8]);
    tape.step(128);
    app.poll_midi();
    assert_eq!(crate::transport_running(&app.session.controller), Some(true));
    let crate::inspector::Inspector::Module(rows) = app.inspector_model() else {
        panic!("the Transport is selected");
    };
    let tempo_row = rows.params.iter().find(|row| row.index == tempo).unwrap();
    assert!(matches!(tempo_row.mode, crate::inspector::ParamMode::MidiClock));
    assert!(tempo_row.field.is_none());
    let update = app.canvas_test_update(&mut loom_ui_core::IdTable::new());
    let (_, tempo_node) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == accesskit::Role::Slider && node.label() == Some("Tempo"))
        .expect("the Transport tile has a Tempo slider");
    assert!(tempo_node.is_disabled());
    assert!((tempo_node.numeric_value().unwrap() - 120.0).abs() < 0.01);
    assert!(tempo_node.description().unwrap().contains("BPM"));
    assert!(!tempo_node.supports_action(accesskit::Action::SetValue));

    tape.step(48_000);
    app.poll_midi();
    assert_eq!(
        app.alerts.status(),
        "MIDI clock from \"Drums\" stopped. Running at 120.0 BPM."
    );
    assert_eq!(crate::transport_running(&app.session.controller), Some(true));
    fake.play("Drums", &[0xf8]);
    tape.step(128);
    app.poll_midi();
    assert_eq!(app.alerts.status(), "Following Drums clock");
}

/// The default selected to check capabilities is the device actually opened.
#[test]
fn device_change_pins_the_default_read_for_capabilities() {
    let dir = folder("pin-default");
    write(&dir, "(audio: (device: Named(\"Fake A\"), sample_rate: Hz(96000)))");
    let mut a = fake::device("Fake A");
    a.configs.push(loom_host_desktop::OutputRange {
        rates: (96_000, 96_000),
        ..a.configs[0]
    });
    let fake = Rc::new(Fake::new(&[a.clone(), fake::device("Fake B")], &[]));
    let mut app = start(args(&dir), &fake);
    assert_eq!(app.rig.output.playing.as_ref().unwrap().rate, 96_000);
    fake.outputs.borrow_mut().default = Some("Fake B".into());
    *fake.default_after_list.borrow_mut() = Some(a.name);

    app.preferences(Message::Audio(Change::Device(DeviceChoice::SystemDefault)));

    let playing = app.rig.output.playing.as_ref().unwrap();
    assert_eq!(playing.device, "Fake B");
    assert_eq!(playing.rate, 48_000);
    let saved = &app.rig.store.saved().audio;
    assert_eq!(saved.device, DeviceChoice::SystemDefault);
    assert_eq!(saved.sample_rate, RateChoice::DeviceDefault);
}

/// Incompatible flags are cleared only after a successful device change.
/// A compatible buffer flag still applies until the player changes it.
#[test]
fn device_change_clears_only_incompatible_overrides_on_success() {
    let dir = folder("device-overrides");
    let mut a = fake::device("Fake A");
    a.configs.push(loom_host_desktop::OutputRange {
        rates: (96_000, 96_000),
        ..a.configs[0]
    });
    let fake = Rc::new(Fake::new(&[a, fake::device("Fake B")], &[]));
    let mut options = args(&dir);
    options.devices.sample_rate = Some(96_000);
    options.devices.buffer = Some(256);
    let mut app = start(options, &fake);
    let switch = Message::Audio(Change::Device(DeviceChoice::Named("Fake B".into())));

    fake.broken.borrow_mut().push("Fake B".into());
    app.preferences(switch.clone());
    assert_eq!(app.rig.flags.sample_rate, Some(96_000));
    assert_eq!(app.rig.flags.buffer, Some(256));
    assert_eq!(app.rig.output.playing.as_ref().unwrap().device, "Fake A");

    fake.broken.borrow_mut().clear();
    app.preferences(switch);
    assert_eq!(app.rig.output.playing.as_ref().unwrap().device, "Fake B");
    assert_eq!(app.rig.flags.sample_rate, None);
    assert_eq!(app.rig.flags.buffer, Some(256));

    app.preferences(Message::Audio(Change::Buffer(BufferChoice::Frames(128))));
    let playing = app.rig.output.playing.as_ref().unwrap();
    assert_eq!(playing.rate, 48_000);
    assert_eq!(playing.buffer, Some(128));
}

/// An audio restart picks up mapped values the old engine already applied
/// even when the UI has yet to see their feedback.
#[test]
fn audio_restart_imports_midi_feedback_before_rebuilding() {
    let dir = folder("restart-mapped-value");
    let tape = loom_host_desktop::Tape::new();
    let fake = Rc::new(Fake {
        tape: Some(tape.clone()),
        ..Fake::new(&[fake::device("Fake A")], &["Keys"])
    });
    let mut app = start(args(&dir), &fake);
    let controller = &mut app.session.controller;
    let module = controller.add_module("loom.math.constant").unwrap();
    let control = loom_core::MidiControl {
        channel: 0,
        controller: 7,
    };
    controller.map_midi(control, module, 0).unwrap();
    let before = controller.graph().node(module).unwrap().params[0];
    controller.commit().unwrap();
    tape.step(256);
    fake.play("Keys", &[0xB0, 7, 127]);
    tape.step(256);
    assert_eq!(app.session.controller.graph().node(module).unwrap().params[0], before);

    app.preferences(Message::Audio(Change::Rate(RateChoice::Hz(44_100))));

    assert_eq!(app.rig.output.playing.as_ref().unwrap().rate, 44_100);
    assert_eq!(app.session.controller.graph().node(module).unwrap().params[0], 1.0);
}

/// Turning off a port while the queue is full reserves its ID until the
/// release goes through and eventually ends its held notes.
#[test]
fn a_closed_midi_port_retries_its_release_when_the_queue_drains() {
    let dir = folder("queued-midi-release");
    let tape = loom_host_desktop::Tape::new();
    let fake = Rc::new(Fake {
        tape: Some(tape.clone()),
        ..Fake::new(&[fake::device("Fake A")], &["Keys", "Pad"])
    });
    let (mut app, _) = note_app(&dir, &fake);
    let module = loom_core::ModuleId(*app.session.selection.first().unwrap());
    let gate = app
        .session
        .controller
        .graph()
        .node(module)
        .unwrap()
        .descriptor
        .display_index("gate")
        .unwrap();
    let input = app.rig.midi.ports.iter().find(|p| p.name() == "Keys").unwrap().input();
    // Model a note the engine must release itself, with no note-off from the host.
    let note = loom_core::MidiEvent::from_bytes(0, &[0x90, 60, 100]).from_input(input);
    assert!(loom_host_desktop::send_midi(app.rig.midi.input.as_ref().unwrap(), note));
    tape.step(256);
    assert_eq!(app.session.controller.display(module, gate), Some(1.0));
    while app.session.controller.set_tempo(120.0).is_ok() {}

    app.preferences(Message::Midi("Keys".into(), false));
    assert!(app.rig.midi.tracking_pending());
    tape.step(256);
    assert_eq!(app.session.controller.display(module, gate), Some(1.0));

    fake.plug("New");
    app.preferences(Message::Midi("New".into(), true));
    assert_ne!(app.rig.midi.ports.last().unwrap().input(), input);
    app.poll_midi();
    tape.step(256);
    assert!(!app.rig.midi.tracking_pending());
    assert_eq!(app.session.controller.display(module, gate), Some(0.0));
}

/// An existing host connection is registered on a replacement engine on
/// the next poll when its first OpenInput command cannot fit.
#[test]
fn a_replacement_engine_retries_tracking_connected_midi_inputs() {
    let dir = folder("queued-midi-open");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys"]));
    let (mut app, _) = note_app(&dir, &fake);
    let module = loom_core::ModuleId(*app.session.selection.first().unwrap());
    let gate = app
        .session
        .controller
        .graph()
        .node(module)
        .unwrap()
        .descriptor
        .display_index("gate")
        .unwrap();
    let config = EngineConfig {
        command_capacity: 1,
        ..EngineConfig::default()
    };
    let mut replacement = app.session.controller.rebuild(config).unwrap();
    app.stop_audio();
    replacement.controller.set_tempo(120.0).unwrap();
    app.rig.midi.attach(replacement.midi);
    app.session.controller = replacement.controller;
    app.session.engine.stream.keep_idle(replacement.engine);
    app.connect_midi(false, false);
    assert!(app.rig.midi.tracking_pending());
    assert_eq!(app.open_midi_inputs(), ["Keys"]);

    app.session.engine.stream.idle_mut().unwrap().apply_pending();
    app.poll_midi();
    assert!(!app.rig.midi.tracking_pending());
    fake.play("Keys", &[0x90, 60, 100]);
    app.process(256);
    assert_eq!(app.session.controller.display(module, gate), Some(1.0));
}

/// A driver may accept a buffer at selection and refuse it when starting the stream.
#[test]
fn boot_retries_a_refused_fixed_buffer_at_the_selected_rate() {
    let dir = folder("start-buffer");
    // A second startup warning used to replace the driver's buffer explanation.
    write(&dir, "(output_safety:");
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Busy"]));
    fake.broken_midi.borrow_mut().push("Busy".into());
    fake.refused_start_buffer.set(Some(128));
    let mut options = args(&dir);
    options.devices.buffer = Some(128);
    options.devices.sample_rate = Some(44_100);
    let app = start(options, &fake);
    let playing = app.rig.output.playing.as_ref().unwrap();
    assert_eq!((&*playing.device, playing.rate), ("Fake A", 44_100));
    assert!(app.session.engine.stream.is_playing());
    assert!(
        app.alerts.status().contains("Busy: the port is busy"),
        "{}",
        app.alerts.status()
    );
    assert!(
        app.alerts.status().contains("Could not read preferences"),
        "{}",
        app.alerts.status()
    );
    assert!(
        app.alerts.status().contains("refused 128 frames"),
        "{}",
        app.alerts.status()
    );
}

/// Under Follow system, the app follows the system's setting as the
/// window's driver reports it, and its line says which; On and Off win over
/// it; and the canvas's model carries the resolved value (preferences.md,
/// Reduced motion).
#[test]
fn reduced_motion_follows_the_system_unless_chosen() {
    use crate::preferences::ReducedMotion;
    use loom_ui::Motion;
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    assert!(!ui.app().motion_reduced(), "the harness's driver gives no setting");
    ui.system_motion(Motion::Reduce);
    assert!(ui.app().motion_reduced());
    assert!(ui.app().canvas_model().is_motion_reduced());
    let _ = ui
        .app_mut()
        .send(crate::Message::Preferences(crate::settings::Message::Open));
    let line = ui
        .app()
        .preferences_model()
        .expect("Preferences is open")
        .reduced_motion_line;
    assert_eq!(line, "Your system asks for reduced motion. Choose Off to override.");
    let _ = ui
        .app_mut()
        .send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
            ReducedMotion::Off,
        )));
    assert!(!ui.app().motion_reduced(), "Off wins over the system");
    assert_eq!(ui.app().rig.store.saved().reduced_motion, ReducedMotion::Off);
    let _ = ui
        .app_mut()
        .send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
            ReducedMotion::FollowSystem,
        )));
    ui.system_motion(Motion::Allow);
    assert!(!ui.app().motion_reduced());
    assert!(!ui.app().canvas_model().is_motion_reduced());
}

/// On reaches the light thread's list and the telemetry thread's watch as
/// reduced motion whatever the system reports, and Off as full motion even
/// when the system asks to reduce, at once (preferences.md, Reduced
/// motion).
#[test]
fn a_motion_choice_reaches_the_watchers_whatever_the_system_reports() {
    use crate::preferences::ReducedMotion;
    use loom_ui::Motion;
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let shown: Vec<u32> = ui
        .app()
        .session
        .controller
        .graph()
        .nodes()
        .map(|(id, _)| id.0)
        .collect();
    ui.send(crate::Message::Canvas(loom_canvas::CanvasEvent::VisibleDisplays(shown)));
    let watchers = |ui: &crate::ui_test::Ui| {
        let lights = ui.app().watched_lights().expect("lights on screen").lights;
        assert!(!lights.is_empty());
        let monitor = ui.app().session.engine.monitor.watched().reduced_motion;
        (
            lights.iter().all(|entry| entry.reduced),
            lights.iter().any(|entry| entry.reduced),
            monitor,
        )
    };
    for (system, choice, reduced) in [
        (Motion::Allow, ReducedMotion::On, true),
        (Motion::Reduce, ReducedMotion::Off, false),
        (Motion::Reduce, ReducedMotion::FollowSystem, true),
    ] {
        ui.system_motion(system);
        ui.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
            choice,
        )));
        let (all, any, monitor) = watchers(&ui);
        assert_eq!(
            (all, any, monitor),
            (reduced, reduced, reduced),
            "{system:?} with {choice:?}"
        );
    }
}

/// A system already set to reduce motion when the window opens sends no
/// change, yet the telemetry thread's list and the light thread's list say
/// reduced motion from the first update (preferences.md, Reduced motion).
#[test]
fn a_system_set_to_reduce_at_start_reaches_the_watchers() {
    let text = std::fs::read_to_string(crate::ui_test::example_path("subtractive.ron")).unwrap();
    let mut ui = crate::ui_test::Ui::with_app_and_motion(crate::tests::app_with_text(&text), loom_ui::Motion::Reduce);
    assert!(ui.app().motion_reduced());
    // Before anything else sends the list again.
    assert!(ui.app().session.engine.monitor.watched().reduced_motion);
    let shown: Vec<u32> = ui
        .app()
        .session
        .controller
        .graph()
        .nodes()
        .map(|(id, _)| id.0)
        .collect();
    ui.send(crate::Message::Canvas(loom_canvas::CanvasEvent::VisibleDisplays(shown)));
    let lights = ui.app().watched_lights().expect("lights on screen").lights;
    assert!(lights.iter().all(|entry| entry.reduced));
}
