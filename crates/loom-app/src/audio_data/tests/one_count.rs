//! One count of a patch's audio (module-data.md, One count).

use super::*;
use loom_codecs::flac::{Format, Writer};
use loom_host_desktop::audio_file::Amounts;
use loom_host_desktop::opening::{Decision, ReadPatch};

/// The engine's rate in the tests.
const RATE: f32 = 48_000.0;

/// A stereo file of 3 s at 44.1 kHz. That is longer than a slot of `test.data`.
fn write_long(path: &Path) {
    let format = Format {
        sample_rate: 44_100,
        channels: 2,
        bits: 16,
    };
    let mut writer = Writer::new(format).unwrap();
    let ramp: Vec<i32> = (0..132_300).map(|frame| frame % 30_000).collect();
    writer.write(&[&ramp, &ramp]).unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, writer.finish().unwrap()).unwrap();
}

/// What the player is asked about before the patch at `path` opens, and what adding it
/// to an empty patch takes.
fn looked(app: &App, path: &Path) -> (Amounts, Amounts) {
    let mut read = ReadPatch::file(path, None).unwrap();
    read.limits.ask_files = 0;
    let looked = read.look_now();
    let registry = app.session.controller.registry();
    let added = looked.added(registry, RATE, Amounts::default(), None).amounts;
    let Ok(Decision::Ask(asked)) = looked.decide(registry, RATE, None) else {
        panic!("every file asks");
    };
    (asked.needs().amounts, added)
}

/// The look, the load, and adding give the same amounts, whatever the patch holds.
#[test]
fn there_is_one_count() {
    let entry = |rest: &str| format!("Buffer(file: \"Song.audio/a.flac\"{rest})");
    let module = |id: i32, slot: &str, rest: &str| {
        let entry = entry(rest);
        format!("(id: {id}, kind: \"test.data@1\", data: {{\"{slot}\": {entry}}})")
    };
    let scaled = |id: i32| module(id, "audio", &format!(", scale: {}", 2.0_f32.powi(10 - id)));
    let in_part = format!(
        "(id: 1, kind: \"loom.struct.slot@1\", slot: Some(Slot(role: \"loom.role.source@1\", \
         held: {{Module(\"test.data@1\"): Held(data: {{\"audio\": {}}})}})))",
        entry("")
    );
    let rows = [
        ("35 scales", (1..=35).map(scaled).collect()),
        (
            "other slice points",
            vec![
                module(1, "audio", ", slices: [10]"),
                module(2, "audio", ", slices: [20]"),
            ],
        ),
        ("100 places", (1..=100).map(|id| module(id, "audio", "")).collect()),
        ("a slot of mono frames", vec![module(1, "table", "")]),
        ("a part that is not in use", vec![in_part]),
        (
            "an unknown module",
            vec![format!("(id: 1, kind: \"none@1\", data: {{\"audio\": {}}})", entry(""))],
        ),
    ];
    for (row, modules) in rows {
        let modules: Vec<String> = modules;
        let dir = TempDir::new("one-count");
        let path = dir.join("Song.ron");
        write_long(&dir.join("Song.audio/a.flac"));
        std::fs::write(&path, format!("Patch(version: 1, modules: [{}])", modules.join(", "))).unwrap();
        let mut app = app();
        let (look, added) = looked(&app, &path);
        assert_eq!(look.places, modules.len() as u64, "{row}");
        assert_eq!(added, look, "{row}: adding");

        app.replace(Source::File(&path));
        assert_eq!(app.audio_count().amounts, look, "{row}: before the load");
        let _ = app.send(AppMessage::Tick);
        assert!(app.session.audio.is_idle(), "{row}");
        assert_eq!(app.audio_count().amounts, look, "{row}: the load");
    }
}
