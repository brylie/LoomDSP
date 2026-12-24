//! One count of a patch's audio (module-data.md, One count).

use super::*;
use kudelma_codecs::flac::{Format, Writer};
use kudelma_host_desktop::audio_file::Amounts;
use kudelma_host_desktop::opening::ReadPatch;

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

/// What the patch at `path` holds when it opens, and what adding it to an empty patch
/// takes.
fn looked(app: &App, path: &Path) -> (Amounts, Amounts) {
    let looked = ReadPatch::file(path, None).unwrap().look_now();
    let registry = app.session.controller.registry();
    let added = looked.added(registry, RATE, Amounts::default(), None).amounts;
    let opening = looked.decide(registry, RATE).expect("it is within the limits");
    (opening.amounts(), added)
}

/// The look, the load, and adding give the same amounts, whatever the patch holds.
#[test]
fn there_is_one_count() {
    let entry = |rest: &str| format!("Buffer(file: \"Song.audio/a.flac\"{rest})");
    let module = |id: i32, slot: &str, rest: &str| {
        let entry = entry(rest);
        format!("(id: {id}, kind: \"test.data@1\", data: {{\"{slot}\": {entry}}})")
    };
    let scaled = |id: i32| module(id, "audio", &format!(", scale: {}", 2.0_f32.powi(11 - id)));
    let in_part = format!(
        "(id: 1, kind: \"core.struct.slot@1\", slot: Some(Slot(role: \"core.role.source@1\", \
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

/// The open app counts the built-in tables as a patch that opens does: Basic
/// once for any wavetable slot, and a chosen table once however many places
/// play it (`docs/design/wavetables.md`, rule 27).
#[test]
fn the_app_counts_builtin_tables_as_opening_does() {
    let (mut app, _) = app_with_module();
    let slot = data_index!(test_modules::WAVETABLE, "wavetable");
    let before = app.audio_count().amounts.originals;
    for _ in 0..2 {
        let module = app.session.controller.add_module(&test_modules::WAVETABLE).unwrap();
        app.session
            .controller
            .set_data(module, slot, SlotData::Builtin(kudelma_core::Builtin::Harmonics))
            .unwrap();
    }
    app.commit();
    let now = app.audio_count().amounts.originals;
    let mb = |bytes: u64| bytes as f64 / 1e6;
    assert!((mb(now - before) - (6.3 + 0.4)).abs() < 0.05, "{}", mb(now - before));
    let rate = app.session.controller.config().sample_rate;
    let store = &app.session.audio.store;
    let opened = store.count(app.current_patch(), app.session.controller.registry(), rate);
    assert_eq!(opened.amounts.originals, now);
}
