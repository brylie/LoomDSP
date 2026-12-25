//! What the app plays, checked on a stepped output (`docs/design/audio-qa.md`:
//! Stepped test output, and the app test of Recording the whole run). The fake devices play only when the
//! test steps the tape, so every check sees every sample, and the same test
//! gives the same tape.
//!
//! The app is driven through its own code paths: `App::boot_with` with real
//! `Args` and a preferences file, and the messages the window sends.

use super::*;
use crate::alerts;
use crate::devices::fake::{self, Fake};
use crate::preferences::DeviceChoice;
use crate::settings::{Change, Message as Prefs};
use kudelma_analysis::{max_step, peak};
use kudelma_core::safety::{CEILING, FADE_SECONDS};
use kudelma_core::{EngineConfig, input, output};
use kudelma_host_desktop::{OutputInfo, Tape};
use kudelma_modules::{filter, io, level, math, mix, structure};
use kudelma_test::TempDir;
use std::rc::Rc;
use std::time::Duration;

/// The fake devices' sample rate and buffer size.
const RATE: usize = 48_000;

/// The length of the windows rule 4 compares with: 100 ms.
const WINDOW: usize = RATE / 10;

/// Frames in a fade: 10 ms.
fn fade_frames() -> usize {
    kudelma_core::safety::samples(FADE_SECONDS, RATE as f32)
}

/// A folder for one test, empty at the start.
fn folder(name: &str) -> TempDir {
    TempDir::new(&format!("qa-{name}"))
}

/// An example patch from `patch-library/patches`.
fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../patch-library/patches")
        .join(name)
}

/// Full-scale noise scaled by 4 into both outputs.
const NOISE_GAIN_4: &str = r#"Patch(version: 1, metadata: Metadata(name: "Noise gain 4"), modules: [
    PatchModule(id: 1, kind: "core.osc.noise@1"),
    PatchModule(id: 2, kind: "core.level.depth-offset@1", params: {"depth": 4.0}),
    PatchModule(id: 3, kind: "core.io.audio-out@1"),
], cables: [
    PatchCable(from: (1, "out"), to: (2, "in")),
    PatchCable(from: (2, "out"), to: (3, "in")),
])"#;

/// A Constant of 1.0 into both outputs: DC.
const CONSTANT_ONE: &str = r#"Patch(version: 1, metadata: Metadata(name: "Constant"), modules: [
    PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": 1.0}),
    PatchModule(id: 2, kind: "core.io.audio-out@1"),
], cables: [
    PatchCable(from: (1, "out"), to: (2, "in")),
])"#;

/// One test run: an app on fake devices that play on `tape`.
struct Run {
    app: App,
    tape: Tape,
    /// The test folder. Fields drop in order, so the app is gone before
    /// the folder is removed.
    dir: TempDir,
    host: Rc<Fake>,
}

/// How a run starts.
struct Setup<'a> {
    name: &'a str,
    /// The patch text, written to a file in the test folder, or an example.
    patch: PatchFrom<'a>,
    /// `--output-safety`.
    flag: Option<OutputSafety>,
    /// The preferences file's text, if any.
    preferences: Option<&'a str>,
    /// `--record`, a file name in the test folder.
    record: Option<&'a str>,
    /// The devices; the first is the default.
    devices: Vec<OutputInfo>,
    /// Devices that open, then fail to start.
    wont_start: Vec<&'a str>,
}

/// Where a run's patch comes from.
enum PatchFrom<'a> {
    Text(&'a str),
    Example(&'a str),
}

impl<'a> Setup<'a> {
    fn new(name: &'a str, patch: PatchFrom<'a>) -> Self {
        Self {
            name,
            patch,
            flag: None,
            preferences: None,
            record: None,
            devices: vec![fake::device("Fake A"), fake::device("Fake B")],
            wont_start: Vec::new(),
        }
    }

    fn preferences(mut self, text: &'a str) -> Self {
        self.preferences = Some(text);
        self
    }

    fn start(self) -> Run {
        let dir = folder(self.name);
        let patch = match self.patch {
            PatchFrom::Text(text) => {
                let path = dir.join("patch.ron");
                std::fs::write(&path, text).unwrap();
                path
            }
            PatchFrom::Example(name) => example(name),
        };
        let preferences = dir.join("preferences.ron");
        if let Some(text) = self.preferences {
            std::fs::write(&preferences, text).unwrap();
        }
        let tape = Tape::new();
        let host = Rc::new(Fake {
            tape: Some(tape.clone()),
            wont_start: std::cell::RefCell::new(self.wont_start.iter().map(|s| s.to_string()).collect()),
            ..Fake::new(&self.devices, &[])
        });
        let args = Args {
            patch: Some(patch),
            no_audio: false,
            no_recovery: true,
            output_safety: self.flag,
            record: self.record.map(|name| dir.join(name)),
            devices: devices::Options {
                preferences: Some(preferences),
                ..devices::Options::default()
            },
            ..tests::app_args()
        };
        let app = App::boot_with(args, Rc::new(fake::Shared(host.clone())));
        assert!(tape.is_playing(), "the patch plays: {}", app.alerts.status());
        Run { app, tape, dir, host }
    }
}

impl Run {
    /// Plays `seconds` more.
    fn play(&self, seconds: f64) {
        self.tape.step((seconds * RATE as f64) as usize);
    }

    /// Presses Hold note.
    fn hold(&mut self) {
        let _ = self.app.send(Message::HoldNote);
        assert!(self.app.session.engine.holding, "the note is held");
    }

    /// Opens an example patch, as File > Open does.
    fn open(&mut self, name: &str) {
        assert!(
            self.app.replace(Source::File(&example(name))),
            "{}",
            self.app.alerts.status()
        );
    }

    fn left(&self) -> Vec<f32> {
        self.tape.left()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The largest step `samples` may have under rule 4, given the steady
/// audio it is compared with: that audio's largest step, plus one fade step
/// times its peak, because the fade gain moves too.
fn step_limit(steady: &[f32]) -> f32 {
    // Broken audio would make the limit infinite and pass every check.
    assert!(steady.iter().all(|x| x.is_finite()), "the steady audio is finite");
    max_step(steady) + peak(steady) / fade_frames() as f32 + 1e-6
}

/// Checks rule 4 at a switch: the app acted when the tape held `switch`
/// frames, and the new stream started at `start`. The old stream ends at
/// 0, the new one starts at 0, the fade-out has no step larger than the
/// 100 ms before the switch allows, and the fade-in none larger than the
/// 100 ms after it allows.
fn assert_no_click(left: &[f32], switch: usize, start: usize, what: &str) {
    assert!(switch >= WINDOW && start > switch, "{what}: the switch is on the tape");
    assert_eq!(left[start - 1], 0.0, "{what}: the old stream ends at 0");
    assert_eq!(left[start], 0.0, "{what}: the new stream starts at 0");
    assert!(start - switch <= RATE / 10 + 1024, "{what}: the fade-out is quick");

    let before = step_limit(&left[switch - WINDOW..switch]);
    let fade_out = max_step(&left[switch - 1..start]);
    assert!(fade_out <= before, "{what}: fade-out step {fade_out} > {before}");

    let fade_in_end = start + fade_frames();
    let after = step_limit(&left[fade_in_end..fade_in_end + WINDOW]);
    let fade_in = max_step(&left[start - 1..=fade_in_end]);
    assert!(fade_in <= after, "{what}: fade-in step {fade_in} > {after}");
}

/// Noise at gain 4 stays under the ceiling in Low latency and Clean, and
/// clips in Off, with the mode from `--output-safety`.
#[test]
fn the_flag_sets_the_mode_for_noise_at_gain_4() {
    for mode in [OutputSafety::LowLatency, OutputSafety::Clean, OutputSafety::Off] {
        let run = Setup {
            flag: Some(mode),
            ..Setup::new("noise-flag", PatchFrom::Text(NOISE_GAIN_4))
        }
        .start();
        run.play(1.0);
        check_noise(&run.left(), mode);
    }
}

/// The same with the mode from the preferences file.
#[test]
fn the_preference_sets_the_mode_for_noise_at_gain_4() {
    for mode in [OutputSafety::LowLatency, OutputSafety::Clean, OutputSafety::Off] {
        let text = format!("(output_safety: \"{}\")", mode.name());
        let run = Setup {
            preferences: Some(&text),
            ..Setup::new("noise-prefs", PatchFrom::Text(NOISE_GAIN_4))
        }
        .start();
        run.play(1.0);
        check_noise(&run.left(), mode);
    }
}

/// Noise at gain 4: under the ceiling and steady, or clipped in Off.
fn check_noise(left: &[f32], mode: OutputSafety) {
    let level = peak(left);
    match mode {
        OutputSafety::Off => {
            assert!(left.iter().any(|x| x.abs() >= 1.0), "Off clips");
        }
        _ => {
            assert!(level <= CEILING, "{mode}: peak {level} over the ceiling");
            // Steady: every 100 ms after the fade-in comes close to the ceiling.
            for window in left[fade_frames()..].as_chunks::<WINDOW>().0 {
                assert!(peak(window) > 0.8 * CEILING, "{mode}: the level dropped");
            }
        }
    }
}

/// A Constant of 1.0 is removed in Low latency and Clean, and held in Off.
#[test]
fn dc_through_the_app() {
    for mode in [OutputSafety::LowLatency, OutputSafety::Clean, OutputSafety::Off] {
        let run = Setup {
            flag: Some(mode),
            ..Setup::new("dc", PatchFrom::Text(CONSTANT_ONE))
        }
        .start();
        run.play(2.0);
        let left = run.left();
        let tail = &left[RATE / 2..];
        match mode {
            OutputSafety::Off => assert!(tail.iter().all(|&x| x == 1.0), "Off holds 1.0"),
            _ => assert!(peak(tail) < 0.001, "{mode}: DC left: {}", peak(tail)),
        }
        // `kudelma analyze --from 0.5 --max-dc 0.001` fails on Off and passes
        // on the others: the low-pass DC lets real DC through.
        let dc = analyze_tape(&run, 0.5).channels[0]
            .dc_low_pass
            .expect("2 s is long enough");
        match mode {
            OutputSafety::Off => assert!((dc - 1.0).abs() < 1e-3, "Off reads 1.0: {dc}"),
            _ => assert!(dc.abs() < 0.001, "{mode}: low-pass DC {dc}"),
        }
    }
}

/// Measures the tape with `kudelma_analysis`, as `kudelma analyze` measures a
/// recording, from `from` seconds.
fn analyze_tape(run: &Run, from: f64) -> kudelma_analysis::Analysis {
    let audio = kudelma_analysis::Audio {
        sample_rate: RATE as u32,
        channels: vec![run.tape.left(), run.tape.right()],
    };
    kudelma_analysis::analyze(&audio, Some(from), None)
}

/// The value after `flag` on the `kudelma-cli analyze` command line in
/// `docs/dev/commands.md`, so this test checks the limits agents are told to
/// use.
fn documented_analyze_flag(flag: &str) -> f64 {
    let commands = include_str!("../../../docs/dev/commands.md");
    let line = commands
        .lines()
        .find(|line| line.contains("kudelma-cli -- analyze"))
        .expect("docs/dev/commands.md has the analyze command");
    let mut words = line.split_whitespace();
    words
        .find(|word| *word == flag)
        .unwrap_or_else(|| panic!("{flag} in: {line}"));
    words
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| panic!("{flag} value in: {line}"))
}

/// The note and the total wait, in seconds, of the control script the
/// `--record` command in `docs/dev/commands.md` plays.
fn held_note_script() -> (u8, f64) {
    let script = include_str!("../../../examples/dev/check-held-note.jsonl");
    let (mut note, mut seconds) = (None, 0.0);
    for line in script.lines().filter(|line| !line.trim().is_empty()) {
        let command: serde_json::Value = serde_json::from_str(line).unwrap();
        match command["cmd"].as_str() {
            Some("note") if command["on"] == true => note = command["note"].as_u64(),
            Some("wait") => seconds += command["ms"].as_f64().unwrap() / 1000.0,
            _ => {}
        }
    }
    (note.expect("the script plays a note") as u8, seconds)
}

/// The check `docs/dev/commands.md` gives passes on a played note (#789): `sine.ron` and
/// `subtractive.ron`, with the note and the length of
/// `examples/dev/check-held-note.jsonl`, played from the start of the tape
/// (before `--from`, as the spec's rule for a check asks), measured with
/// the `--from`, `--max-peak`, and `--max-dc` of that command.
/// Before #789 the DC check failed on both, because it measured the tone.
#[test]
fn a_held_note_passes_the_documented_check() {
    assert!(
        include_str!("../../../docs/dev/commands.md").contains("examples/dev/check-held-note.jsonl"),
        "docs/dev/commands.md records with the held-note script"
    );
    let (note, seconds) = held_note_script();
    let from = documented_analyze_flag("--from");
    let max_peak = documented_analyze_flag("--max-peak");
    let max_dc = documented_analyze_flag("--max-dc");
    for patch in ["sine.ron", "subtractive.ron"] {
        let run = Setup::new("held-note", PatchFrom::Example(patch)).start();
        let midi = run.app.session.engine.midi.as_ref().expect("the engine takes MIDI");
        kudelma_host_desktop::send_midi(midi, MidiEvent::note_on(0, 0, note, 100));
        run.play(seconds);
        let analysis = analyze_tape(&run, from);
        for (i, c) in analysis.channels.iter().enumerate() {
            assert!(c.peak > 0.05, "{patch} channel {i}: the note plays, peak {}", c.peak);
            assert!(f64::from(c.peak) <= max_peak, "{patch} channel {i}: peak {}", c.peak);
            let dc = c.dc_low_pass.expect("the script plays long enough to measure DC");
            assert!(dc.abs() <= max_dc, "{patch} channel {i}: low-pass DC {dc}");
        }
    }
}

/// The Open test: sine, then fm-feedback, then sine, each with a held note.
/// Returns the tape.
fn open_sine_fm_sine(mode: OutputSafety) -> Vec<f32> {
    let mut run = Setup {
        flag: Some(mode),
        ..Setup::new("open", PatchFrom::Example("sine.ron"))
    }
    .start();
    run.hold();
    run.play(0.5);
    for (i, name) in ["fm-feedback.ron", "sine.ron"].into_iter().enumerate() {
        let switch = run.tape.len();
        run.open(name);
        run.hold();
        run.play(0.5);
        let start = run.tape.stream_starts()[i + 1];
        assert_no_click(&run.left(), switch, start, &format!("{mode}: open {name}"));
    }
    run.left()
}

/// Opening a patch gives no click, in every mode.
#[test]
fn no_click_on_open() {
    for mode in [OutputSafety::LowLatency, OutputSafety::Clean, OutputSafety::Off] {
        open_sine_fm_sine(mode);
    }
}

/// The same Open test twice gives the same tape.
#[test]
fn the_open_test_is_repeatable() {
    assert_eq!(
        open_sine_fm_sine(OutputSafety::LowLatency),
        open_sine_fm_sine(OutputSafety::LowLatency)
    );
}

/// New gives no click: the sine fades out to an empty patch, which starts
/// at 0 and stays silent.
#[test]
fn no_click_on_new() {
    let mut run = Setup::new("new", PatchFrom::Example("sine.ron")).start();
    run.hold();
    run.play(0.5);
    let switch = run.tape.len();
    assert!(run.app.replace(Source::Empty));
    run.play(0.2);
    let left = run.left();
    let start = run.tape.stream_starts()[1];
    assert_eq!(left[start - 1], 0.0, "the old stream ends at 0");
    let limit = step_limit(&left[switch - WINDOW..switch]);
    assert!(max_step(&left[switch - 1..start]) <= limit, "the fade-out has no click");
    assert!(left[start..].iter().all(|&x| x == 0.0), "the empty patch is silent");
}

/// Quitting gives no click: the sine fades out to 0 before the stream stops.
#[test]
fn no_click_on_quit() {
    let mut run = Setup::new("quit", PatchFrom::Example("sine.ron")).start();
    run.hold();
    run.play(0.5);
    let switch = run.tape.len();
    run.app.quit = true;
    let _ = run.app.send(Message::Tick);
    assert!(!run.tape.is_playing(), "the stream stopped");
    let left = run.left();
    assert!(left.len() > switch, "the fade-out was played");
    assert_eq!(*left.last().unwrap(), 0.0, "it ends at 0");
    let limit = step_limit(&left[switch - WINDOW..switch]);
    assert!(max_step(&left[switch - 1..]) <= limit, "the fade-out has no click");
}

/// Changing the device in the Preferences window gives no click.
#[test]
fn no_click_on_a_device_change() {
    let mut run = Setup::new("device", PatchFrom::Example("sine.ron")).start();
    run.hold();
    run.play(0.5);
    let switch = run.tape.len();
    run.app.preferences(Prefs::Open);
    run.app
        .preferences(Prefs::Audio(Change::Device(DeviceChoice::Named("Fake B".into()))));
    assert_eq!(run.tape.stream_starts().len(), 2, "{}", run.app.alerts.status());
    // The new engine starts the patch again; the note is held again.
    run.hold();
    run.play(0.5);
    let start = run.tape.stream_starts()[1];
    assert_no_click(&run.left(), switch, start, "device change");
}

/// A mode change from the Preferences window dips the output to 0 and back,
/// with no click.
#[test]
fn no_click_on_a_mode_change() {
    let mut run = Setup {
        flag: Some(OutputSafety::LowLatency),
        ..Setup::new("mode", PatchFrom::Example("sine.ron"))
    }
    .start();
    run.hold();
    run.play(0.5);
    let switch = run.tape.len();
    run.app.preferences(Prefs::Safety(OutputSafety::Clean));
    run.play(0.5);
    let left = run.left();
    let dip = &left[switch..switch + 3 * fade_frames()];
    assert!(dip.contains(&0.0), "the output dips to 0");
    let limit = step_limit(&left[switch - WINDOW..switch]).max(step_limit(&left[left.len() - WINDOW..]));
    let step = max_step(&left[switch - 1..switch + 3 * fade_frames()]);
    assert!(step <= limit, "mode change step {step} > {limit}");
    assert!(
        peak(&left[left.len() - WINDOW..]) > 0.5 * peak(&left[switch - WINDOW..switch]),
        "it plays again"
    );
}

/// `--record` keeps recording across two Opens until quit: the file holds
/// every stream, in order, with nothing between them (Recording the whole run).
#[test]
fn record_covers_the_whole_run() {
    let mut run = Setup {
        record: Some("run.wav"),
        ..Setup::new("record", PatchFrom::Example("sine.ron"))
    }
    .start();
    run.hold();
    run.play(0.3);
    run.open("fm-feedback.ron");
    run.hold();
    run.play(0.3);
    run.open("sine.ron");
    run.play(0.3);
    run.app.quit = true;
    let _ = run.app.send(Message::Tick);
    assert_eq!(run.tape.stream_starts().len(), 3);
    let path = run.dir.join("run.wav");
    let tape = run.left();
    // Dropping the recorder closes the file, as closing the app does.
    let recorder = run.app.rig.output.recorder.take();
    assert!(recorder.as_ref().is_some_and(|r| r.dropped() == 0));
    drop(recorder);

    let audio = kudelma_analysis::read_wav(&path).unwrap();
    assert_eq!(audio.sample_rate, RATE as u32);
    assert_eq!(audio.channels[0], tape, "the file is what was played");
}

/// Opening a patch on a device at another sample rate than the recording ends
/// the recording, and the new patch's status line says so.
#[test]
fn opening_a_patch_reports_a_refused_recording() {
    let mut run = Setup::new("record-refused", PatchFrom::Example("sine.ron")).start();
    let path = run.dir.join("other-rate.wav");
    run.app.rig.output.recorder = Some(kudelma_host_desktop::Recorder::start(&path, 44_100).unwrap());

    run.open("fm-feedback.ron");

    assert!(
        run.app.alerts.status().contains("The recording stopped"),
        "{}",
        run.app.alerts.status()
    );
    assert!(run.app.rig.output.recorder.is_none());
}

/// A device change to another sample rate ends the recording, with a
/// message; what was recorded stays readable.
#[test]
fn a_new_sample_rate_ends_the_recording() {
    let slow = OutputInfo {
        default_rate: 44_100,
        ..fake::device("Fake B")
    };
    let mut run = Setup {
        record: Some("run.wav"),
        devices: vec![fake::device("Fake A"), slow],
        ..Setup::new("record-rate", PatchFrom::Example("sine.ron"))
    }
    .start();
    run.play(0.2);
    let played = run.tape.len();
    run.app.preferences(Prefs::Open);
    run.app
        .preferences(Prefs::Audio(Change::Device(DeviceChoice::Named("Fake B".into()))));
    assert!(
        run.app.alerts.status().contains("The recording stopped"),
        "{}",
        run.app.alerts.status()
    );
    assert!(run.app.rig.output.recorder.is_none());
    assert!(run.tape.is_playing(), "the new device plays");
    let audio = kudelma_analysis::read_wav(&run.dir.join("run.wav")).unwrap();
    assert_eq!(audio.sample_rate, RATE as u32);
    assert!(audio.frames() >= played, "the first stream is in the file");
}

/// A device at another sample rate that fails to start does not end the
/// recording: the old device plays again, and its new stream is recorded
/// into the same file.
#[test]
fn a_failed_device_change_keeps_the_recording() {
    let slow = OutputInfo {
        default_rate: 44_100,
        ..fake::device("Fake B")
    };
    let mut run = Setup {
        record: Some("run.wav"),
        devices: vec![fake::device("Fake A"), slow],
        wont_start: vec!["Fake B"],
        ..Setup::new("record-failed", PatchFrom::Example("sine.ron"))
    }
    .start();
    run.play(0.2);
    run.app.preferences(Prefs::Open);
    run.app
        .preferences(Prefs::Audio(Change::Device(DeviceChoice::Named("Fake B".into()))));
    assert!(
        run.app.alerts.status().contains("Still playing on \"Fake A\""),
        "{}",
        run.app.alerts.status()
    );
    assert!(run.app.rig.output.recorder.is_some(), "the recording goes on");
    run.play(0.2);
    assert_eq!(run.tape.stream_starts().len(), 2, "Fake A plays again");
    run.app.quit = true;
    let _ = run.app.send(Message::Tick);
    drop(run.app.rig.output.recorder.take());
    let audio = kudelma_analysis::read_wav(&run.dir.join("run.wav")).unwrap();
    assert_eq!(audio.channels[0], run.left(), "both streams are in the file");
}

/// A device selected for Open can refuse the stream. The original document
/// survives both a successful restart of its old device and a second refusal.
#[test]
fn a_late_audio_failure_on_open_preserves_the_playing_document() {
    for can_resume in [true, false] {
        let mut run = Setup {
            flag: Some(OutputSafety::Off),
            ..Setup::new("open-start-failure", PatchFrom::Text(CONSTANT_ONE))
        }
        .start();
        let constant = &math::CONSTANT;
        run.app.add_module(constant, kudelma_ui_core::Point::new(100.0, 100.0));
        let id = run.app.session.id;
        let before = run.app.current_patch();
        let selection = run.app.session.selection.clone();
        let history = run.app.session.edits.history.len();
        run.host.outputs.borrow_mut().default = Some("Fake B".into());
        run.host.wont_start.borrow_mut().push("Fake B".into());
        if !can_resume {
            run.host.wont_start.borrow_mut().push("Fake A".into());
        }
        assert!(!run.app.replace(Source::File(&example("sine.ron"))));
        assert_eq!(run.app.session.id, id);
        assert_eq!(run.app.current_patch(), before);
        assert_eq!(run.app.session.edits.history.len(), history);
        assert_eq!(run.app.session.selection, selection);
        assert!(run.app.unsaved());
        assert!(run.app.alerts.status().contains("the stream did not start"));
        assert_eq!(run.app.session.engine.stream.is_playing(), can_resume);
        if can_resume {
            run.play(0.1);
            assert_eq!(run.left().last(), Some(&1.0), "the old patch produces audio again");
        } else {
            assert!(run.app.session.engine.stream.is_idle(), "edits can still drain");
            assert!(run.app.alerts.status().contains("Audio is off"));
        }
    }
}

/// A late refusal keeps even an edit that the outgoing engine could not
/// commit. Correcting it in the idle editor enables the original patch again.
#[test]
fn a_late_audio_failure_keeps_an_over_budget_edit_repairable() {
    let mut run = Setup {
        flag: Some(OutputSafety::Off),
        ..Setup::new("open-over-budget", PatchFrom::Text(CONSTANT_ONE))
    }
    .start();
    let c = &mut run.app.session.controller;
    let join = c.add_module(&mix::JOIN).unwrap();
    let mul = c.add_module(&math::MUL).unwrap();
    while c.free_module_slots() > 0 {
        c.add_module(&math::CONSTANT).unwrap();
    }
    c.connect_ports(join, output!(mix::JOIN, "out"), mul, input!(math::MUL, "a"))
        .unwrap();
    assert!(matches!(c.commit(), Err(kudelma_core::KudelmaError::TooManyModules(_))));

    let document = run.app.session.id;
    run.host.outputs.borrow_mut().default = Some("Fake B".into());
    run.host.wont_start.borrow_mut().push("Fake B".into());
    assert!(!run.app.replace(Source::File(&example("sine.ron"))));
    assert_eq!(run.app.session.id, document);
    assert!(run.app.session.controller.has_uncommitted_changes());
    assert!(run.app.session.controller.graph().node(mul).is_some());
    assert!(!run.tape.is_playing());
    let mut left = [1.0; 1024];
    let mut right = left;
    let idle = run
        .app
        .session
        .engine
        .stream
        .idle_mut()
        .expect("an editable idle engine");
    idle.process(&mut left, &mut right);
    assert_eq!(left, [0.0; 1024], "the refused graph is silent");

    // Removing the stereo source drops the extra copy that would not fit.
    run.app.session.controller.remove_module(join).unwrap();
    assert!(run.app.commit());
    let idle = run.app.session.engine.stream.idle_mut().unwrap();
    idle.process(&mut left, &mut right);
    assert_eq!(left.last(), Some(&1.0), "the corrected graph plays when stepped");
}

/// When a Named audio device is unplugged or lost, the app survives,
/// status identifies the lost device, the engine stays idle, edits
/// made while lost are kept, and when the device returns it reconnects
/// and plays again.
#[test]
fn a_lost_named_device_survives_takes_edits_and_reconnects_when_back() {
    let mut run = Setup {
        preferences: Some("Preferences(version: 1, audio: (device: Named(\"Fake B\")))"),
        ..Setup::new("lost-named", PatchFrom::Example("sine.ron"))
    }
    .start();

    assert!(run.app.session.engine.stream.is_playing());
    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().device, "Fake B");

    // 1. Unplug Fake B
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());

    assert!(
        !run.app.session.engine.stream.is_playing(),
        "stream stopped immediately"
    );
    assert!(run.app.session.engine.stream.is_idle(), "engine preserved on idle");
    assert_eq!(
        run.app.alerts.status(),
        "Audio: \"Fake B\" was lost: it was unplugged. Plug it in again, or choose another device in Preferences."
    );

    // 2. Edits made while lost are kept and status bar continues to display the lost device message
    let initial_modules = run.app.session.controller.graph().len();
    let constant = &math::CONSTANT;
    run.app.add_module(constant, kudelma_ui_core::Point::new(50.0, 50.0));
    assert_eq!(run.app.session.controller.graph().len(), initial_modules + 1);
    assert_eq!(
        run.app.alerts.status(),
        "no feedback loops",
        "the compile report shows beside the loss"
    );
    let kept = run.app.alerts.kept_field().expect("the loss stays on screen");
    assert_eq!(kept.cause, alerts::Cause::AudioOutput);
    assert!(kept.text.contains("was lost: it was unplugged"), "{}", kept.text);
    assert!(!kept.dismissible, "only sound or a choice ends it");

    // 3. Device returns after 1 second
    run.host.add_device(fake::device("Fake B"));
    let now = Instant::now() + Duration::from_secs(1);
    run.app.check_audio(now);

    assert!(run.app.session.engine.stream.is_playing(), "reconnected to Fake B");
    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().device, "Fake B");
    assert_eq!(run.app.alerts.status(), "Audio: \"Fake B\" is back.");
    assert!(run.app.alerts.kept().is_empty(), "sound is back");

    // The newly added module is present and engine plays
    run.play(0.1);
    assert!(run.tape.is_playing());
    assert_eq!(run.tape.stream_starts().len(), 2);
    let second_start = run.tape.stream_starts()[1];
    assert_eq!(run.tape.left()[second_start], 0.0, "fades in from 0");
}

/// When the system default device is lost, the app immediately switches to
/// the new system default without a modal dialog.
#[test]
fn a_lost_system_default_switches_to_the_new_default_immediately() {
    let mut run = Setup::new("lost-default", PatchFrom::Example("sine.ron")).start();

    assert!(run.app.session.engine.stream.is_playing());
    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().device, "Fake A");

    // Remove Fake A, leaving Fake B as new default
    run.host.remove_device("Fake A");
    run.app.check_audio(Instant::now());

    assert!(run.app.session.engine.stream.is_playing(), "switched to new default");
    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().device, "Fake B");
    assert_eq!(
        run.app.alerts.status(),
        "Audio: \"Fake A\" was lost: it was unplugged. Now playing on \"Fake B\"."
    );
    assert_eq!(run.app.alerts.severity(), alerts::Severity::Warning);
    assert!(run.app.alerts.kept().is_empty(), "sound is back, so nothing stays");
}

/// Choosing another device in Preferences while a Named device is lost
/// switches to the chosen device and saves the preference.
#[test]
fn choosing_another_device_in_preferences_while_lost_switches_and_saves() {
    let mut run = Setup {
        preferences: Some("Preferences(version: 1, audio: (device: Named(\"Fake B\")))"),
        ..Setup::new("lost-choose-other", PatchFrom::Example("sine.ron"))
    }
    .start();

    // Lose Fake B
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());
    assert!(!run.app.session.engine.stream.is_playing());
    assert!(run.app.rig.output.lost_audio.is_some());

    // Switch to Fake A in Preferences
    run.app.preferences(Prefs::Open);
    run.app
        .preferences(Prefs::Audio(Change::Device(DeviceChoice::Named("Fake A".into()))));

    assert!(run.app.session.engine.stream.is_playing(), "now playing on Fake A");
    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().device, "Fake A");
    assert!(run.app.rig.output.lost_audio.is_none(), "lost audio state cleared");
    assert!(run.app.alerts.kept().is_empty(), "the player chose a device");
    assert_eq!(
        run.app.rig.store.saved().audio.device,
        DeviceChoice::Named("Fake A".into())
    );
}

/// A silent stall (> 1s without audio callbacks) is treated as a device loss.
#[test]
fn a_silent_stall_is_treated_as_audio_device_loss() {
    let mut run = Setup {
        preferences: Some("Preferences(version: 1, audio: (device: Named(\"Fake B\")))"),
        ..Setup::new("silent-stall", PatchFrom::Example("sine.ron"))
    }
    .start();

    assert!(run.app.session.engine.stream.is_playing());

    // Advance time by 2 seconds with no callbacks advancing
    let later = Instant::now() + Duration::from_secs(2);
    run.app.check_audio(later);

    assert!(
        !run.app.session.engine.stream.is_playing(),
        "stall stopped audio stream"
    );
    assert!(run.app.session.engine.stream.is_idle(), "engine preserved on idle");
    assert_eq!(
        run.app.alerts.status(),
        "Audio: \"Fake B\" was lost: the device stopped calling back. Plug it in again, or choose another device in Preferences."
    );
}

/// When a device's sample rate changes externally, a stall detects the new rate
/// and rebuilds the engine at the new sample rate.
#[test]
fn external_sample_rate_change_rebuilds_engine_at_new_rate() {
    let mut run = Setup {
        preferences: Some("Preferences(version: 1, audio: (device: Named(\"Fake B\")))"),
        ..Setup::new("external-rate", PatchFrom::Example("sine.ron"))
    }
    .start();

    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().rate, 48_000);

    // Update Fake B's rate in host devices
    let mut outputs = run.host.outputs.borrow_mut();
    let dev = outputs.devices.iter_mut().find(|d| d.name == "Fake B").unwrap();
    dev.default_rate = 96_000;
    dev.configs[0].rates = (44_100, 96_000);
    drop(outputs);

    // Callbacks stop, advance by 2 seconds
    let later = Instant::now() + Duration::from_secs(2);
    run.app.check_audio(later);

    assert!(run.app.session.engine.stream.is_playing(), "audio continues playing");
    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().rate, 96_000);
    assert_eq!(
        run.app.alerts.status(),
        "Audio: \"Fake B\" sample rate changed to 96000 Hz."
    );
}

/// A recording through a device's own change of sample rate ends, and the
/// status bar still says why after the rate-change line (audio-qa.md,
/// rule 6; #601).
#[test]
fn an_external_rate_change_keeps_the_recording_message() {
    let mut run = Setup {
        record: Some("run.wav"),
        preferences: Some("Preferences(version: 1, audio: (device: Named(\"Fake B\")))"),
        ..Setup::new("external-rate-record", PatchFrom::Example("sine.ron"))
    }
    .start();
    run.play(0.2);
    // The watch notes the callbacks played so far, so the next check sees
    // them stall.
    run.app.check_audio(Instant::now());
    let mut outputs = run.host.outputs.borrow_mut();
    let dev = outputs.devices.iter_mut().find(|d| d.name == "Fake B").unwrap();
    dev.default_rate = 96_000;
    dev.configs[0].rates = (44_100, 96_000);
    drop(outputs);

    run.app.check_audio(Instant::now() + Duration::from_secs(2));

    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().rate, 96_000);
    assert!(run.app.rig.output.recorder.is_none(), "the recording ended");
    let status = run.app.alerts.status();
    assert!(status.contains("The recording stopped"), "{status}");
    assert!(status.contains("sample rate changed to 96000 Hz"), "{status}");
}

/// A named device lost during a recording that comes back at another
/// sample rate ends the recording, and the status bar keeps "The recording
/// stopped" before "is back" (audio-qa.md, rule 6; #601).
#[test]
fn a_device_back_at_another_rate_keeps_the_recording_message() {
    let mut run = Setup {
        record: Some("run.wav"),
        preferences: Some("Preferences(version: 1, audio: (device: Named(\"Fake B\")))"),
        ..Setup::new("lost-back-record", PatchFrom::Example("sine.ron"))
    }
    .start();
    run.play(0.2);
    // The watch notes the callbacks played so far, so the next check sees
    // them stop.
    run.app.check_audio(Instant::now());
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());
    assert!(!run.app.session.engine.stream.is_playing(), "Fake B is lost");
    assert!(run.app.rig.output.recorder.is_some(), "nothing new has played yet");

    run.host.add_device(OutputInfo {
        default_rate: 44_100,
        ..fake::device("Fake B")
    });
    run.app.check_audio(Instant::now() + Duration::from_secs(1));

    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().rate, 44_100);
    assert!(run.app.rig.output.recorder.is_none(), "the recording ended");
    let status = run.app.alerts.status();
    assert!(status.contains("The recording stopped"), "{status}");
    assert!(status.ends_with("Audio: \"Fake B\" is back."), "{status}");
    assert!(run.app.alerts.kept().is_empty(), "sound is back");
}

/// The System default is lost during a recording and the new default runs
/// at another sample rate: the switch ends the recording, and the status bar
/// keeps "The recording stopped" before "Now playing on" (audio-qa.md,
/// rule 6; #601).
#[test]
fn a_lost_system_default_at_another_rate_keeps_the_recording_message() {
    let slow = OutputInfo {
        default_rate: 44_100,
        ..fake::device("Fake B")
    };
    let mut run = Setup {
        record: Some("run.wav"),
        devices: vec![fake::device("Fake A"), slow],
        ..Setup::new("lost-default-record", PatchFrom::Example("sine.ron"))
    }
    .start();

    run.host.remove_device("Fake A");
    run.app.check_audio(Instant::now());

    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().rate, 44_100);
    assert!(run.app.rig.output.recorder.is_none(), "the recording ended");
    let status = run.app.alerts.status();
    assert!(status.contains("The recording stopped"), "{status}");
    assert!(status.ends_with("Now playing on \"Fake B\"."), "{status}");
}

/// The System default is lost with no other device, and a device at another
/// sample rate appears later: the retry ends the recording, and the status
/// bar keeps "The recording stopped" before "Now playing on" (#601).
#[test]
fn a_lost_system_default_back_at_another_rate_keeps_the_recording_message() {
    let mut run = Setup {
        record: Some("run.wav"),
        ..Setup::new("lost-default-back-record", PatchFrom::Example("sine.ron"))
    }
    .start();
    run.host.remove_device("Fake A");
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());
    assert!(run.app.rig.output.lost_audio.is_some(), "nothing to switch to");

    run.host.add_device(OutputInfo {
        default_rate: 44_100,
        ..fake::device("USB DAC")
    });
    run.app.check_audio(Instant::now() + Duration::from_secs(2));

    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().rate, 44_100);
    assert!(run.app.rig.output.recorder.is_none(), "the recording ended");
    let status = run.app.alerts.status();
    assert!(status.contains("The recording stopped"), "{status}");
    assert!(status.ends_with("Now playing on \"USB DAC\"."), "{status}");
}

/// A dead stream error does not cause a second rebuild for the same loss (Rule 3).
#[test]
fn a_dead_stream_error_does_not_rebuild_twice() {
    let mut run = Setup {
        preferences: Some("Preferences(version: 1, audio: (device: Named(\"Fake B\")))"),
        ..Setup::new("dead-stream-once", PatchFrom::Example("sine.ron"))
    }
    .start();

    // Mark stream dead via host
    run.host.emit_lost("Fake B");
    run.app.check_audio(Instant::now());

    assert!(!run.app.session.engine.stream.is_playing());
    assert!(run.app.session.engine.stream.is_idle());
    let gen_after_first = run.app.generation;

    // Check again immediately with same stats
    run.app.check_audio(Instant::now());
    assert_eq!(run.app.generation, gen_after_first, "generation not changed again");
}

/// If reopening a lost device fails 10 times consecutively, the app stops retrying
/// and displays a clear error in the status bar.
#[test]
fn ten_consecutive_failed_reopens_stops_retrying() {
    let mut run = Setup {
        preferences: Some("Preferences(version: 1, audio: (device: Named(\"Fake B\")))"),
        ..Setup::new("ten-retries", PatchFrom::Example("sine.ron"))
    }
    .start();

    // Lose Fake B
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());
    assert!(!run.app.session.engine.stream.is_playing());

    // Fake B comes back, but fails to start
    run.host.add_device(fake::device("Fake B"));
    run.host.wont_start.borrow_mut().push("Fake B".into());

    let mut now = Instant::now();
    for _ in 1..=10 {
        now += Duration::from_secs(1);
        run.app.check_audio(now);
    }

    assert_eq!(
        run.app.alerts.status(),
        "Audio: could not reopen \"Fake B\": the stream did not start. Choose a device in Preferences."
    );
    assert!(!run.app.session.engine.stream.is_playing());

    // Subsequent checks do not retry
    now += Duration::from_secs(1);
    run.app.check_audio(now);
    assert_eq!(
        run.app.alerts.status(),
        "Audio: could not reopen \"Fake B\": the stream did not start. Choose a device in Preferences."
    );
}

/// When the system default device is lost and reopening fails, it retries once a second
/// and stops after 10 attempts.
#[test]
fn lost_system_default_reopen_failure_retries_and_stops() {
    let mut run = Setup::new("lost-default-fail", PatchFrom::Example("sine.ron")).start();

    // Remove Fake A, leaving Fake B as default, but make Fake B fail to start
    run.host.wont_start.borrow_mut().push("Fake B".into());
    run.host.remove_device("Fake A");
    run.app.check_audio(Instant::now());

    assert!(!run.app.session.engine.stream.is_playing());
    assert!(run.app.rig.output.lost_audio.is_some());

    let mut now = Instant::now();
    for _ in 1..=10 {
        now += Duration::from_secs(1);
        run.app.check_audio(now);
    }

    assert_eq!(
        run.app.alerts.status(),
        "Audio: could not reopen \"Fake A\": the stream did not start. Choose a device in Preferences."
    );
    assert!(!run.app.session.engine.stream.is_playing());

    // Subsequent checks do not retry
    now += Duration::from_secs(1);
    run.app.check_audio(now);
    assert_eq!(
        run.app.alerts.status(),
        "Audio: could not reopen \"Fake A\": the stream did not start. Choose a device in Preferences."
    );
}

/// When reopening a lost Named device fails at the open step (e.g. device is busy),
/// retry logic increments attempts and reports the error reason.
#[test]
fn lost_named_device_open_failure_retries_and_stops() {
    let mut run = Setup {
        preferences: Some("Preferences(version: 1, audio: (device: Named(\"Fake B\")))"),
        ..Setup::new("lost-named-busy", PatchFrom::Example("sine.ron"))
    }
    .start();

    // Lose Fake B
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());
    assert!(!run.app.session.engine.stream.is_playing());

    // Fake B comes back, but fails to open
    run.host.add_device(fake::device("Fake B"));
    run.host.broken.borrow_mut().push("Fake B".into());

    let mut now = Instant::now();
    for _ in 1..=10 {
        now += Duration::from_secs(1);
        run.app.check_audio(now);
    }

    assert_eq!(
        run.app.alerts.status(),
        "Audio: could not reopen \"Fake B\": the device is busy. Choose a device in Preferences."
    );
    assert!(!run.app.session.engine.stream.is_playing());
}

/// When SystemDefault is lost and no output devices exist, it keeps watching without counting attempts.
#[test]
fn lost_system_default_with_no_devices_continues_watching() {
    let mut run = Setup::new("lost-default-none", PatchFrom::Example("sine.ron")).start();

    // Remove Fake A and Fake B so no devices remain
    run.host.remove_device("Fake A");
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());

    assert!(!run.app.session.engine.stream.is_playing());
    assert!(run.app.rig.output.lost_audio.is_some());

    // 12 seconds pass with no output device: attempts must stay 0
    let mut now = Instant::now();
    for _ in 1..=12 {
        now += Duration::from_secs(1);
        run.app.check_audio(now);
    }
    assert_eq!(run.app.rig.output.lost_audio.as_ref().unwrap().attempts, 0);

    // When an interface is plugged in again, audio returns
    run.host.add_device(fake::device("USB DAC"));
    now += Duration::from_secs(1);
    run.app.check_audio(now);
    assert!(run.app.session.engine.stream.is_playing());
    assert!(run.app.rig.output.lost_audio.is_none());
    assert_eq!(
        run.app.alerts.status(),
        "Audio: \"Fake A\" was lost: it was unplugged. Now playing on \"USB DAC\"."
    );
    assert!(run.app.alerts.kept().is_empty(), "sound is back, so nothing stays");
}

/// When SystemDefault retry repeatedly fails to reopen, retries stop after 10 attempts.
#[test]
fn lost_system_default_failing_to_reopen_stops_after_ten_attempts() {
    let mut run = Setup::new("lost-default-broken-ten", PatchFrom::Example("sine.ron")).start();

    run.host.remove_device("Fake A");
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());

    assert!(!run.app.session.engine.stream.is_playing());
    assert!(run.app.rig.output.lost_audio.is_some());

    // A broken device is plugged in and becomes the default
    run.host.broken.borrow_mut().push("Broken DAC".into());
    run.host.add_device(fake::device("Broken DAC"));

    let mut now = Instant::now();
    for _ in 1..=10 {
        now += Duration::from_secs(1);
        run.app.check_audio(now);
    }

    assert_eq!(
        run.app.alerts.status(),
        "Audio: could not reopen \"Fake A\": the device is busy. Choose a device in Preferences."
    );
    assert!(!run.app.session.engine.stream.is_playing());
}

/// When SystemDefault is lost and a replacement device appears later, check_audio reconnects.
#[test]
fn lost_system_default_reconnects_when_device_appears() {
    let mut run = Setup::new("lost-default-reconnect", PatchFrom::Example("sine.ron")).start();

    // Remove Fake A and Fake B so no devices remain
    run.host.remove_device("Fake A");
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());

    assert!(!run.app.session.engine.stream.is_playing());
    assert!(run.app.rig.output.lost_audio.is_some());

    // Add a new device; it becomes the default
    run.host.add_device(fake::device("USB DAC"));

    let now = Instant::now() + Duration::from_secs(2);
    run.app.check_audio(now);

    assert!(run.app.session.engine.stream.is_playing());
    assert!(run.app.rig.output.lost_audio.is_none());
    assert_eq!(
        run.app.alerts.status(),
        "Audio: \"Fake A\" was lost: it was unplugged. Now playing on \"USB DAC\"."
    );
    assert!(run.app.alerts.kept().is_empty(), "sound is back, so nothing stays");
}

/// When SystemDefault retry encounters a broken device open, attempts increment with error.
#[test]
fn lost_system_default_records_open_error() {
    let mut run = Setup::new("lost-default-broken", PatchFrom::Example("sine.ron")).start();

    run.host.remove_device("Fake A");
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());

    assert!(!run.app.session.engine.stream.is_playing());
    assert!(run.app.rig.output.lost_audio.is_some());

    // Add a broken device
    run.host.broken.borrow_mut().push("Broken DAC".into());
    run.host.add_device(fake::device("Broken DAC"));

    let now = Instant::now() + Duration::from_secs(2);
    run.app.check_audio(now);

    assert!(!run.app.session.engine.stream.is_playing());
    let lost = run.app.rig.output.lost_audio.as_ref().unwrap();
    assert_eq!(lost.attempts, 1);
    let error = lost.last_error.as_ref().expect("the attempt failed");
    assert!(matches!(error, crate::settings::ReopenError::Open(_)), "{error:?}");
    assert_eq!(error.reason(), "the device is busy");
}

/// Changing device in preferences while lost keeps lost_audio if the replacement fails to start.
#[test]
fn change_audio_keeps_lost_audio_when_restart_fails() {
    let mut run = Setup::new("lost-keep-record", PatchFrom::Example("sine.ron"))
        .preferences("(audio: (device: Named(\"Fake A\")))")
        .start();
    run.host.emit_lost("Fake A");
    run.app.check_audio(Instant::now());
    assert!(run.app.rig.output.lost_audio.is_some());

    run.host.wont_start.borrow_mut().push("Fake B".into());
    run.app
        .preferences(Prefs::Audio(Change::Device(DeviceChoice::Named("Fake B".into()))));

    assert!(
        run.app.rig.output.lost_audio.is_some(),
        "lost_audio must be preserved when restart fails"
    );
    assert!(run.app.alerts.status().contains("the stream did not start"));
}

/// A lost output stays on screen across opening another patch, because
/// opening a patch does not bring the device back.
#[test]
fn a_lost_output_stays_on_screen_after_opening_another_patch() {
    let mut app = crate::tests::app();
    app.alerts.error(alerts::Cause::AudioOutput, "Audio: lost");
    app.alerts.error(alerts::Cause::File, "Could not save");
    let clean = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron");
    app.open_path(&clean);
    let kept: Vec<_> = app.alerts.kept().iter().map(|kept| kept.cause).collect();
    assert_eq!(kept, [alerts::Cause::AudioOutput], "an open clears only file errors");
}

/// A failed save stays on screen until a later save works.
#[test]
fn a_later_save_clears_a_failed_save() {
    let mut app = crate::tests::app();
    let dir = TempDir::new("app-failed-save");
    assert!(!app.write_to(dir.join("no-such-folder").join("patch.ron")));
    assert_eq!(app.alerts.top_kept().unwrap().cause, alerts::Cause::File);
    assert_eq!(app.alerts.severity(), alerts::Severity::Alarm);
    assert!(app.write_to(dir.join("patch.ron")));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(app.alerts.kept().is_empty());
    assert_eq!(app.alerts.severity(), alerts::Severity::Normal);
}

/// With a named output lost, a new patch stays idle and the wait goes on: the
/// session does not move to the system default, and the bar stays true.
#[test]
fn a_new_patch_stays_idle_while_a_named_output_is_lost() {
    let mut run = Setup {
        preferences: Some("Preferences(version: 1, audio: (device: Named(\"Fake B\")))"),
        ..Setup::new("lost-then-new", PatchFrom::Example("sine.ron"))
    }
    .start();
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());
    assert!(run.app.rig.output.lost_audio.is_some());
    let starts = run.tape.stream_starts().len();

    assert!(run.app.replace(Source::Empty));
    assert!(!run.app.session.engine.stream.is_playing(), "Fake A does not stand in");
    assert!(run.app.rig.output.lost_audio.is_some(), "still waiting");
    assert_eq!(run.app.alerts.top_kept().unwrap().cause, alerts::Cause::AudioOutput);
    assert_eq!(run.tape.stream_starts().len(), starts);

    run.host.add_device(fake::device("Fake B"));
    run.app.check_audio(Instant::now() + Duration::from_secs(2));
    assert!(
        run.app.session.engine.stream.is_playing(),
        "it comes back on the new patch"
    );
    assert_eq!(run.app.rig.output.playing.as_ref().unwrap().device, "Fake B");
    assert!(run.app.alerts.kept().is_empty());
}

/// With a system default lost and a new default present, opening a patch plays
/// there. That ends the loss, so the next poll does not restart the stream.
#[test]
fn a_new_patch_ends_the_loss_of_a_system_default() {
    let mut run = Setup::new("lost-default-then-new", PatchFrom::Example("sine.ron")).start();
    run.host.remove_device("Fake A");
    run.host.remove_device("Fake B");
    run.app.check_audio(Instant::now());
    assert!(run.app.rig.output.lost_audio.is_some());
    run.host.add_device(fake::device("USB DAC"));

    assert!(run.app.replace(Source::Empty));
    assert!(run.app.session.engine.stream.is_playing());
    assert!(run.app.rig.output.lost_audio.is_none());
    assert!(run.app.alerts.kept().is_empty());
    let starts = run.tape.stream_starts().len();
    // A stepped output calls back only when played, or this would be a stall.
    run.play(0.1);
    run.app.check_audio(Instant::now() + Duration::from_secs(2));
    assert_eq!(run.tape.stream_starts().len(), starts, "no second restart");
}

/// Noise into a Filter slot holding a Multimode Filter, out to the audio output, as
/// the player would swap it on stage.
const NOISE_SLOT: &str = r#"Patch(version: 1, metadata: Metadata(name: "Noise slot"), modules: [
    PatchModule(id: 1, kind: "core.osc.noise@1"),
    PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"cutoff": 300.0, "resonance": 0.148354}),
    PatchModule(id: 3, kind: "core.io.audio-out@1"),
    PatchModule(id: 4, kind: "core.clock.transport@1"),
    PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2)))),
], cables: [
    PatchCable(from: (1, "out"), to: (9, "in")),
    PatchCable(from: (9, "out"), to: (3, "in")),
])"#;

/// The 10 ms swap fade in frames at the test rate.
fn swap_fade_frames() -> usize {
    (structure::SWAP_FADE_SECONDS * RATE as f32).round() as usize
}

/// The largest step a swap may have, given steady audio on one side of
/// it: that audio's largest step, plus the fade's largest gain change per
/// sample times its peak, since the fade's gains move too (sub-patches.md,
/// Acceptance criteria).
fn swap_step_limit(steady: &[f32]) -> f32 {
    assert!(steady.iter().all(|x| x.is_finite()), "the steady audio is finite");
    max_step(steady) + peak(steady) * (std::f32::consts::FRAC_PI_2 / swap_fade_frames() as f32) + 1e-6
}

/// A slot swap during playback has no step larger than the crossfade
/// allows: across the swap and its fade, the largest step is within what
/// the steady audio before it, or the steady audio after it, allows, and
/// finishing the fade adds no step (sub-patches.md, Slots: click-free;
/// FR-ENCAP-08, FR-GRAPH-05).
#[test]
fn a_slot_swap_during_playback_has_no_click() {
    let mut run = Setup::new("slot_swap", PatchFrom::Text(NOISE_SLOT)).start();
    run.play(0.5);
    let switch = run.left().len();
    let _ = run.app.send(Message::SwapSlot {
        slot: 9,
        to: crate::slots::SwapTarget::Module(filter::LADDER.kind()),
    });
    assert_eq!(run.app.alerts.status(), "Swapped Filter to Ladder.");
    run.play(0.1);
    // A tick finishes the fade once every fade reports done.
    let _ = run.app.send(Message::Tick);
    assert!(
        run.app.session.hierarchy.fading_slots().is_empty(),
        "the fade finished after 100 ms of audio"
    );
    let finish = run.left().len();
    run.play(0.3);
    let left = run.left();
    assert!(left.iter().all(|x| x.is_finite()));

    let before = &left[switch - WINDOW..switch];
    let after = &left[finish + 1024..finish + 1024 + WINDOW];
    assert!(peak(after) > 1e-3, "the ladder plays");
    let limit = swap_step_limit(before).max(swap_step_limit(after));
    let across = max_step(&left[switch - 1..finish + 1024]);
    assert!(across <= limit, "swap step {across} > {limit}");
}

/// A select of two filtered noise members, member 1 playing, into the
/// audio output.
const NOISE_SELECT: &str = r#"Patch(version: 1, metadata: Metadata(name: "Noise select"),
    subpatches: {
        "select": SubPatch(
            metadata: Metadata(name: "Select"),
            mode: Select,
            members: [1, 2],
            modules: [
                PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("low")),
                PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("high")),
            ],
        ),
        "low": SubPatch(
            metadata: Metadata(name: "Low"),
            modules: [
                PatchModule(id: 1, kind: "core.osc.noise@1", params: {"seed": 1.0}),
                PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"cutoff": 300.0, "resonance": 0.148354}),
                PatchModule(id: 3, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "in")),
                PatchCable(from: (2, "low_pass"), to: (3, "in")),
            ],
        ),
        "high": SubPatch(
            metadata: Metadata(name: "High"),
            modules: [
                PatchModule(id: 1, kind: "core.osc.noise@1", params: {"seed": 2.0}),
                PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"cutoff": 900.0, "resonance": 0.148354}),
                PatchModule(id: 3, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "in")),
                PatchCable(from: (2, "low_pass"), to: (3, "in")),
            ],
        ),
    },
    modules: [
        PatchModule(id: 7, kind: "core.struct.subpatch@1", subpatch: Some("select"), params: {"member": 1.0}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
    ],
    cables: [PatchCable(from: (7, "out"), to: (3, "in"))],
)"#;

/// The largest step an equal-power fade from steady audio `a` to steady
/// audio `b` may have: per sample, `out = a·cos θ + b·sin θ` moves by each
/// signal's own step times its gain, at most √2 times the larger step, plus
/// each signal's peak times the gains' largest change per sample, π/(2N)
/// (sub-patches.md, The modules the flattener adds, Select).
fn select_step_limit(a: &[f32], b: &[f32]) -> f32 {
    let gain_step = std::f32::consts::FRAC_PI_2 / swap_fade_frames() as f32;
    std::f32::consts::SQRT_2 * max_step(a).max(max_step(b)) + gain_step * (peak(a) + peak(b)) + 1e-6
}

/// A select change during playback has no step larger than the crossfade
/// allows: Member 2 from the surface control fades over 10 ms, and across
/// the change the largest step stays within the bound the two members'
/// steady audio sets (sub-patches.md, rule 6 and Acceptance criteria).
#[test]
fn a_select_change_during_playback_has_no_click() {
    let mut run = Setup::new("select_change", PatchFrom::Text(NOISE_SELECT)).start();
    run.play(0.5);
    let switch = run.left().len();
    let member = run
        .app
        .session
        .hierarchy
        .member_module(&kudelma_patch::ModulePath::top(7))
        .expect("a select has a Member module");
    run.app.set_param(member.0, 0, 2.0);
    run.play(0.3);
    let left = run.left();
    assert!(left.iter().all(|x| x.is_finite()));
    let before = &left[switch - WINDOW..switch];
    let after = &left[switch + 2 * swap_fade_frames()..switch + 2 * swap_fade_frames() + WINDOW];
    assert!(peak(before) > 1e-3 && peak(after) > 1e-3, "both members play");
    let limit = select_step_limit(before, after);
    let across = max_step(&left[switch - 1..switch + 2 * swap_fade_frames()]);
    assert!(across <= limit, "select step {across} > {limit}");
}

/// Two constants, 0.8 into the output and 0.3 beside it, for cable
/// changes at the output with nothing but rule 9 to soften them.
const TWO_CONSTANTS: &str = r#"Patch(version: 1, metadata: Metadata(name: "Two constants"), modules: [
    PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": 0.8}),
    PatchModule(id: 2, kind: "core.math.constant@1", params: {"value": 0.3}),
    PatchModule(id: 3, kind: "core.io.audio-out@1"),
], cables: [
    PatchCable(from: (1, "out"), to: (3, "in")),
])"#;

/// Moving, pulling, and plugging the output's cable through the canvas,
/// with output safety Off so no DC blocker or limiter hides a step: the
/// tape steps no more than the 5 ms cable fade allows, `|held − new| / N`
/// (live patching spec, rule 9; FR-GRAPH-05).
#[test]
fn cable_changes_at_the_output_do_not_click() {
    let mut run = Setup {
        flag: Some(OutputSafety::Off),
        ..Setup::new("cable_fade", PatchFrom::Text(TWO_CONSTANTS))
    }
    .start();
    run.play(0.2);
    let port = |module: u32, output: bool| kudelma_canvas::PortRef {
        module,
        index: 0,
        output,
    };
    let length = (RATE as f32 * kudelma_core::cable_fade::CABLE_FADE_SECONDS).round();
    let mut last = run.left().len();
    for (event, from, to) in [
        // Move to the 0.3 constant.
        (
            Message::Canvas(CanvasEvent::Connect {
                from: port(2, true),
                to: port(3, false),
            }),
            0.8f32,
            0.3f32,
        ),
        // Pull it.
        (Message::Canvas(CanvasEvent::Disconnect(port(3, false))), 0.3, 0.0),
        // Plug the 0.8 constant back in.
        (
            Message::Canvas(CanvasEvent::Connect {
                from: port(1, true),
                to: port(3, false),
            }),
            0.0,
            0.8,
        ),
    ] {
        let _ = run.app.send(event);
        run.play(0.1);
        let left = run.left();
        assert!(left.iter().all(|x| x.is_finite()));
        let across = max_step(&left[last - 1..]);
        let limit = (from - to).abs() / length + 1e-6;
        assert!(across <= limit, "{from} to {to}: step {across} > {limit}");
        assert_eq!(*left.last().unwrap(), to, "ends on the new signal");
        last = left.len();
    }
}

/// One gesture makes one schedule swap: a cable dropped on the canvas and
/// a module deleted each commit once. Two swaps before one block would
/// leave a fade with nothing to read (live patching spec, rule 9), so a
/// gesture must not make two.
#[test]
fn one_gesture_makes_one_schedule_swap() {
    let mut run = Setup {
        flag: Some(OutputSafety::Off),
        ..Setup::new("one_swap", PatchFrom::Text(TWO_CONSTANTS))
    }
    .start();
    run.play(0.1);
    let swaps = |run: &Run| {
        run.app
            .session
            .controller
            .stats()
            .schedule_swaps
            .load(std::sync::atomic::Ordering::Relaxed)
    };
    let before = swaps(&run);
    let _ = run.app.send(Message::Canvas(CanvasEvent::Connect {
        from: kudelma_canvas::PortRef {
            module: 2,
            index: 0,
            output: true,
        },
        to: kudelma_canvas::PortRef {
            module: 3,
            index: 0,
            output: false,
        },
    }));
    run.play(0.05);
    assert_eq!(swaps(&run), before + 1, "a cable drop swaps once");
    let _ = run.app.send(Message::Canvas(CanvasEvent::Delete(vec![1])));
    run.play(0.05);
    assert_eq!(swaps(&run), before + 2, "a delete swaps once");
}

/// The Synth voice tile in `patch-library/patches/synth-voice.ron`.
const VOICE_TILE: u32 = 2;

/// Swaps the Synth voice's Filter slot to the Ladder from the voice tile's
/// menu, `Swap Filter to Ladder`, and checks the swap on the tape: no step
/// larger than the fade allows, the cables kept, and the cutoff carried.
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads the cutoff of each filter kind, a name both share (ADR-0080)"
)]
fn swap_the_voice_filter(run: &mut Run) {
    use kudelma_core::ModuleNames as _;
    let definition_cables = |app: &App| {
        let patch = app
            .session
            .hierarchy
            .unflatten(app.session.controller.graph(), |_| Default::default());
        patch.subpatches["synth voice"].cables.clone()
    };
    let cables = definition_cables(&run.app);
    let slot = run
        .app
        .session
        .hierarchy
        .id_at(&kudelma_patch::ModulePath::top(VOICE_TILE), 22)
        .expect("the Filter slot");
    let cutoff_of = |app: &App| {
        let part = app.session.hierarchy.part_of_slot(slot).expect("a part");
        let node = app.session.controller.graph().node(part).unwrap();
        (node.descriptor.id, node.params[node.parameter_index("cutoff").unwrap()])
    };
    let (svf, cutoff) = cutoff_of(&run.app);
    assert_eq!(svf, filter::SVF.id);
    let swap = run
        .app
        .tile_menu_items(VOICE_TILE)
        .into_iter()
        .find(|(label, _)| label == "Swap Filter to Ladder")
        .expect("the voice tile offers the swap")
        .1;
    let switch = run.left().len();
    let _ = run.app.send(swap);
    run.play(0.1);
    let _ = run.app.send(Message::Tick);
    assert!(run.app.session.hierarchy.fading_slots().is_empty(), "the fade finished");
    let finish = run.left().len();
    run.play(0.3);
    let left = run.left();
    assert!(left.iter().all(|x| x.is_finite()));
    let before = &left[switch - 4_800..switch];
    let after = &left[finish + 1024..finish + 1024 + 4_800];
    let limit = swap_step_limit(before).max(swap_step_limit(after));
    let across = max_step(&left[switch - 1..finish + 1024]);
    assert!(across <= limit, "swap step {across} > {limit}");
    assert_eq!(
        cutoff_of(&run.app),
        (filter::LADDER.id, cutoff),
        "the cutoff carried across"
    );
    assert_eq!(definition_cables(&run.app), cables, "the cables stay");
}

/// Inserting the Synth voice plays a held note at a sensible level, between
/// −12 and −1 dBFS, so the output limiter does not work on one note; and
/// swapping its Filter slot from the voice tile's menu keeps the cables and
/// the cutoff, with no click (#700; sub-patches.md, Built-in abstractions).
#[test]
fn the_synth_voice_plays_and_swaps_its_filter_with_no_click() {
    let mut run = Setup::new("synth_voice", PatchFrom::Example("synth-voice.ron")).start();
    run.hold();
    run.play(0.5);
    let held = run.left();
    let note = peak(&held[held.len() - 9_600..]);
    assert!(note > 0.25 && note < CEILING, "one note peaks at {note}");
    swap_the_voice_filter(&mut run);
}

/// The Synth voice stacks for unison: Mode Stack, Copies 4, and a `fine
/// tune` spread of 0.1 give each copy a spread assignment of `0.1 × o`,
/// `o` from −1 to 1, on the fine tune depth, whose knob spans 2, on one
/// semitone: ±20 and ±6.7 cents. It plays, and a filter swap in that state
/// has no click (#700; unison.md).
#[test]
fn the_synth_voice_stacks_for_unison() {
    let mut run = Setup::new("synth_voice_unison", PatchFrom::Example("synth-voice.ron")).start();
    let mode = |run: &mut Run, message: crate::modes::Message| {
        let _ = run.app.send(Message::Mode(message));
    };
    mode(
        &mut run,
        crate::modes::Message::SetMode {
            tile: VOICE_TILE,
            mode: kudelma_patch::modes::Mode::Stack,
        },
    );
    mode(
        &mut run,
        crate::modes::Message::SetCopies {
            tile: VOICE_TILE,
            copies: 4,
        },
    );
    mode(
        &mut run,
        crate::modes::Message::SetSpread {
            tile: VOICE_TILE,
            name: "fine tune".into(),
            amount: 0.1,
        },
    );
    assert_eq!(
        run.app
            .session
            .hierarchy
            .modes_of(ModuleId(VOICE_TILE))
            .unwrap()
            .copy_count(),
        4,
        "{}",
        run.app.alerts.status()
    );
    // Each copy's fine tune depth carries a spread of 0.1 × its offset.
    let graph = run.app.session.controller.graph();
    let mut cents: Vec<f32> = graph
        .assignments()
        .filter(|(_, a)| {
            graph.node(a.target).is_some_and(|n| n.descriptor.id == level::SCALE.id)
                && run.app.session.hierarchy.path_of(a.target).last() == 5
        })
        .map(|(_, a)| {
            // A share of the depth's knob, which spans 2, on a span of
            // one semitone.
            a.depth * 2.0 * 100.0
        })
        .collect();
    cents.sort_by(f32::total_cmp);
    let expected = [-20.0, -6.667, 6.667, 20.0];
    assert_eq!(cents.len(), 4, "{cents:?}");
    for (got, want) in cents.iter().zip(expected) {
        assert!((got - want).abs() < 0.01, "{cents:?}");
    }
    run.hold();
    run.play(0.5);
    let held = run.left();
    assert!(peak(&held[held.len() - 9_600..]) > 0.05, "the stack plays");
    swap_the_voice_filter(&mut run);
}

/// Generates clipping and bad samples during the first 1024 frames only.
#[derive(Default)]
struct BadOutput(usize);

impl kudelma_core::Module for BadOutput {
    fn process(&mut self, _: &kudelma_core::ProcessContext<'_>, io: &mut kudelma_core::PortIo<'_>) {
        for sample in io.output(0) {
            *sample = if self.0 >= 1024 {
                0.25
            } else if self.0.is_multiple_of(2) {
                f32::NAN
            } else {
                2.0
            };
            self.0 += 1;
        }
    }
}

/// Test-only source with an audio port so it can feed the real output.
static BAD_OUTPUT: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
    id: "test.bad-output",
    version: 1,
    name: "Bad output",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Sends a short burst of bad samples before a finite steady signal.",
    inputs: &[],
    outputs: &[kudelma_core::PortSpec {
        name: "out",
        label: "Out",
        signal: kudelma_core::SignalType::Audio,
        description: "The test signal.",
        default: kudelma_core::PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: kudelma_core::Channels::PerChannel,
    }],
    params: &[],
    role: kudelma_core::ModuleRole::Dsp(|_| Box::<BadOutput>::default()),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// The actual callback and watcher carry both warnings to the app and expire them.
#[test]
fn stepped_audio_warnings_reach_the_stats_bar_and_expire() {
    use crate::audio_watch::{Event, Watch, Watcher};
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    registry.register(&BAD_OUTPUT).unwrap();
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(RATE as f32)
    };
    let mut parts = kudelma_core::create_engine(std::sync::Arc::new(registry), config);
    let input = parts.controller.add_module(&BAD_OUTPUT).unwrap();
    let out = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    parts
        .controller
        .connect_ports(input, output!(BAD_OUTPUT, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    parts.controller.commit().unwrap();

    let mut app = crate::tests::app();
    let tape = Tape::new();
    let stream = kudelma_host_desktop::AudioOutput::stepped(RATE as u32, 64, &tape)
        .start(parts.engine)
        .unwrap();
    app.session.controller = parts.controller;
    app.session.engine.stream.prepare(RATE as f32);
    app.session.engine.stream.started(stream, "Stepped".into());
    let watch = Watch {
        stats: app.session.engine.stream.stats().unwrap().clone(),
        engine: app.session.controller.stats().clone(),
    };
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    let flags = |app: &App| {
        let stats = app.ui_snapshot().stats;
        (stats.output_silenced, stats.output_clipped)
    };
    assert_eq!(flags(&app), (false, false));
    tape.step(1024);
    assert!(tape.left().contains(&0.0) && tape.left().contains(&1.0));
    for (elapsed, expected) in [
        (Duration::ZERO, (true, true)),
        (Duration::from_millis(9_999), (true, true)),
        (Duration::from_secs(10), (false, false)),
    ] {
        // Each read has a played block since the last one. No new bad samples.
        tape.step(64);
        for event in watch.poll(&mut watcher, start + elapsed) {
            if matches!(event, Event::Stats { .. }) {
                let _ = app.send(Message::Audio(event));
            }
        }
        assert_eq!(flags(&app), expected, "{elapsed:?}");
    }
}

/// A runaway feedback loop: a Depth and Offset that adds 1 into a Depth and Offset by 4, whose
/// output feeds the first back and plays. It grows until it holds at the largest
/// finite value (ADR-0037).
const RUNAWAY_LOOP: &str = r#"Patch(version: 1, metadata: Metadata(name: "Runaway loop"), modules: [
    PatchModule(id: 1, kind: "core.level.depth-offset@1", params: {"offset": 1.0}),
    PatchModule(id: 2, kind: "core.level.depth-offset@1", params: {"depth": 4.0}),
    PatchModule(id: 3, kind: "core.io.audio-out@1"),
], cables: [
    PatchCable(from: (1, "out"), to: (2, "in")),
    PatchCable(from: (2, "out"), to: (1, "in")),
    PatchCable(from: (2, "out"), to: (3, "in")),
])"#;

/// A runaway loop with the limiter on, through the app on a stepped
/// output: the loop makes no bad samples, the limiter keeps what plays
/// under its ceiling, and the stats bar shows **Output clipped** and not
/// **bad samples silenced** (#601, from #610).
#[test]
fn a_runaway_loop_shows_output_clipped_with_the_limiter_on() {
    use crate::audio_watch::{Event, Watch, Watcher};
    for mode in [OutputSafety::LowLatency, OutputSafety::Clean] {
        let mut run = Setup {
            flag: Some(mode),
            ..Setup::new("runaway-loop", PatchFrom::Text(RUNAWAY_LOOP))
        }
        .start();
        let watch = Watch {
            stats: run.app.session.engine.stream.stats().unwrap().clone(),
            engine: run.app.session.controller.stats().clone(),
        };
        let start = Instant::now();
        let mut watcher = Watcher::new(start);
        run.play(0.5);
        for event in watch.poll(&mut watcher, start) {
            if matches!(event, Event::Stats { .. }) {
                let _ = run.app.send(Message::Audio(event));
            }
        }
        let stats = run.app.ui_snapshot().stats;
        assert!(stats.output_clipped, "{mode}: Output clipped shows");
        assert!(!stats.output_silenced, "{mode}: no bad samples");
        let left = run.left();
        assert!(left.iter().all(|x| x.is_finite()), "{mode}: what plays is finite");
        let level = peak(&left);
        assert!(level <= CEILING, "{mode}: peak {level} over the ceiling");
    }
}

/// Panic pressed while the engine's command queue is full of edits still
/// runs (panic.md, rule 1): the held note fades to silence within 10 ms
/// with no click, stays silent, and the status line shows no failure.
#[test]
fn panic_with_a_full_command_queue_still_silences() {
    let mut run = Setup::new("panic-full-queue", PatchFrom::Example("sine.ron")).start();
    run.hold();
    run.play(0.5);
    // The tape is not stepped, so nothing drains the queue meanwhile.
    while run.app.session.controller.set_running(true).is_ok() {}
    let at = run.tape.len();
    let _ = run.app.send(Message::Panic);
    assert!(!run.app.session.engine.holding, "Hold note lets go");
    assert!(
        !run.app.alerts.status().contains("queue"),
        "no failure shown: {}",
        run.app.alerts.status()
    );
    run.play(0.2);
    let left = run.left();
    let fade = fade_frames();
    assert!(peak(&left[at - fade..at]) > 0.05, "the note plays before the panic");
    let limit = step_limit(&left[at - fade..at]);
    let step = max_step(&left[at - 1..=at + fade]);
    assert!(step <= limit, "fade-out step {step} > {limit}");
    assert!(
        left[at + fade..].iter().all(|&x| x == 0.0),
        "silent from 10 ms after the press"
    );
}

/// The same run with reduced motion `on` or off: a held note on a patch
/// with modulation, its displays on screen and live frames between steps,
/// as the window would send them. Returns the tape.
fn reduced_motion_run(on: bool) -> Vec<f32> {
    use crate::preferences::ReducedMotion;
    let mut run = Setup::new(
        if on { "motion-on" } else { "motion-off" },
        PatchFrom::Example("subtractive.ron"),
    )
    .start();
    run.app.preferences(Prefs::ReducedMotion(if on {
        ReducedMotion::On
    } else {
        ReducedMotion::Off
    }));
    assert_eq!(run.app.motion_reduced(), on);
    let shown: Vec<u32> = run.app.session.controller.graph().nodes().map(|(id, _)| id.0).collect();
    let _ = run
        .app
        .send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(shown)));
    run.hold();
    for _ in 0..30 {
        run.play(0.033);
        let _ = run.app.send(Message::LiveFrame);
    }
    run.left()
}

/// Reduced motion changes what the canvas draws, never the sound: the same
/// run gives a bit-identical tape with it on and off (module-faces.md,
/// Reduced motion: it changes motion only).
#[test]
fn the_sound_is_the_same_with_reduced_motion_on_and_off() {
    let (on, off) = (reduced_motion_run(true), reduced_motion_run(false));
    assert!(peak(&on) > 0.0, "the note plays");
    assert_eq!(on.len(), off.len());
    assert!(
        on.iter().zip(&off).all(|(a, b)| a.to_bits() == b.to_bits()),
        "bit-identical"
    );
}
