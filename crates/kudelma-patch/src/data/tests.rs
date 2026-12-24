use super::*;
use crate::{Held, Patch, Slot, SubPatch};
use kudelma_core::{EngineConfig, EngineParts, Registry, create_engine, data};
use kudelma_modules::test_modules;
use std::collections::BTreeMap;

/// The test modules, and nothing else.
pub(super) fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    Arc::new(registry)
}

/// A patch with one `test.wavetable` whose `data` map is `entries`.
fn table_with(entries: &str) -> Patch {
    Patch::from_ron(&format!(
        "Patch(version: 1, modules: [(id: 6, kind: \"test.wavetable@1\", data: {{{entries}}})])"
    ))
    .unwrap()
}

/// A patch with one `test.data` whose `data` map is `entries`.
fn patch_with(entries: &str) -> Patch {
    Patch::from_ron(&format!(
        "Patch(version: 1, modules: [(id: 6, kind: \"test.data@1\", data: {{{entries}}})])"
    ))
    .unwrap()
}

/// `patch` in an engine of its own.
pub(super) fn load(patch: &Patch) -> (EngineParts, Vec<LoadWarning>) {
    let mut parts = create_engine(registry(), EngineConfig::default());
    let warnings = patch.load_into(&mut parts.controller).unwrap();
    (parts, warnings)
}

/// `patch` as it is after it was loaded and written back.
pub(super) fn through_the_graph(patch: &Patch) -> Patch {
    let (parts, _) = load(patch);
    Patch::from_graph("", parts.controller.graph())
}

/// The name in a patch becomes a value that waits for its audio, and it is
/// written back as it was.
#[test]
fn an_audio_name_survives_the_graph() {
    let entry =
        r#""table": Buffer(file: "Äänitys 2 (live).audio/a-6-table.1.flac", frame_length: Some(4), slices: [4, 8])"#;
    let patch = patch_with(entry);
    let (parts, warnings) = load(&patch);
    assert!(!warnings.iter().any(|w| matches!(w, LoadWarning::DataNotKept { .. })));
    let node = parts.controller.graph().node(kudelma_core::ModuleId(6)).unwrap();
    let index = data!(test_modules::DATA, "table").index();
    let file = node.data(index).unwrap().file().unwrap();
    assert_eq!(file.file, "Äänitys 2 (live).audio/a-6-table.1.flac");
    assert_eq!((file.frame_length, &file.slices[..]), (Some(4), &[4, 8][..]));
    let text = through_the_graph(&patch).to_ron().unwrap();
    assert!(text.contains(entry), "{text}");
}

/// A slot at its default is not written, and neither is a slot that is never
/// saved, nor audio that has no file yet.
#[test]
fn only_saved_data_with_a_file_is_written() {
    let (mut parts, _) = load(&patch_with(""));
    let audio = || SlotData::Buffer(Arc::new(Buffer::new(vec![vec![0.5; 4]], 48_000.0)));
    let id = kudelma_core::ModuleId(6);
    for index in 0..3 {
        parts.controller.set_data(id, index, audio()).unwrap();
    }
    let mut patch = Patch::from_graph("", parts.controller.graph());
    assert_eq!(patch.modules[0].data.len(), 3, "in memory every slot is there");
    assert!(!patch.to_ron().unwrap().contains(" data: {"));
    patch.each_data(|place, _, entry| {
        entry.set_file(&format!("Song.audio/{}", name::file_of(place, 1)));
    });
    let text = patch.to_ron().unwrap();
    assert!(text.contains("Song.audio/a-6-audio.1.flac"), "{text}");
    assert!(text.contains("Song.audio/a-6-table.1.flac"), "{text}");
    assert!(!text.contains("scratch"), "{text}");
    assert!(text.contains("frame_length: Some(4)"), "{text}");
}

/// Every scale goes through the file and the graph, and 1 is left out. Two
/// entries with different scales differ.
#[test]
fn every_scale_survives_the_graph() {
    let entry = |scale: &str| {
        patch_with(&format!(
            "\"audio\": Buffer(file: \"Song.audio/a-6-audio.1.flac\"{scale})"
        ))
    };
    let plain = entry("");
    for scale in Scale::all() {
        let patch = entry(&format!(", scale: {:?}", scale.value()));
        let (parts, warnings) = load(&patch);
        assert!(!warnings.iter().any(|w| matches!(w, LoadWarning::Data { .. })));
        let node = parts.controller.graph().node(kudelma_core::ModuleId(6)).unwrap();
        assert_eq!(node.data(0).unwrap().file().unwrap().scale, scale);
        assert_eq!(patch == plain, scale == Scale::ONE);
        let text = through_the_graph(&patch).to_ron().unwrap();
        assert_eq!(text.contains("scale"), scale != Scale::ONE, "{text}");
        assert_eq!(Patch::from_ron(&text).unwrap().modules[0].data, patch.modules[0].data);
    }
}

/// A scale that audio cannot have becomes 1, and the player is told once.
#[test]
fn a_bad_scale_becomes_one() {
    for scale in ["0.0", "-1.0", "0.3", "2048.0", "2.9e-8", "inf", "NaN", "1e39"] {
        let text = format!(
            "Patch(version: 1, modules: [(id: 6, kind: \"test.data@1\", \
             data: {{\"audio\": Buffer(file: \"Song.audio/a-6-audio.1.flac\", scale: {scale})}})])"
        );
        let mut patch = Patch::from_ron(&text).unwrap();
        let issues: Vec<String> = patch.fit_data(&registry()).iter().map(ToString::to_string).collect();
        let said = "Test Data \"audio\": the scale of its audio is not valid, so it plays at scale 1";
        assert_eq!(issues, [said], "{scale}");
        assert_eq!(patch.fit_data(&registry()), [], "said once");
        let text = through_the_graph(&patch).to_ron().unwrap();
        assert!(!text.contains("scale"), "{text}");
    }
}

/// Audio in memory goes from level to level with its patch, and two patches
/// are equal when they hold the same allocation.
#[test]
fn audio_in_memory_moves_with_the_patch() {
    let (mut parts, _) = load(&patch_with(""));
    let buffer = Arc::new(Buffer::new(vec![vec![0.5; 4]], 48_000.0));
    let id = kudelma_core::ModuleId(6);
    parts
        .controller
        .set_data(id, 0, SlotData::Buffer(Arc::clone(&buffer)))
        .unwrap();
    let patch = Patch::from_graph("", parts.controller.graph());
    let (again, _) = load(&patch);
    let held = again.controller.graph().node(id).unwrap().data(0).unwrap();
    assert!(Arc::ptr_eq(held.buffer().unwrap(), &buffer));
    assert_eq!(Patch::from_graph("", again.controller.graph()), patch);
    let other = SlotData::Buffer(Arc::new(Buffer::new(vec![vec![0.5; 4]], 48_000.0)));
    parts.controller.set_data(id, 0, other).unwrap();
    assert_ne!(Patch::from_graph("", parts.controller.graph()), patch);
}

/// A name that could reach another folder is dropped with one message, in a
/// module, a held part, a definition, and a module this build does not know,
/// even when the entry is of a later version. It is never written back.
#[test]
fn a_bad_name_is_dropped_everywhere() {
    let bad = "\"t\": Buffer(file: \"../../etc.audio/a.flac\")";
    let later = "\"t\": Buffer(gain: 2.0, file: \"/etc.audio/a.flac\")";
    let text = format!(
        "Patch(version: 1, subpatches: {{\"voice\": SubPatch(metadata: Metadata(name: \"Voice\"), modules: [(id: 1, kind: \"test.data@1\", data: {{{bad}}})])}}, \
         modules: [(id: 1, kind: \"test.data@1\", data: {{{bad}}}), (id: 2, kind: \"future.thing@1\", data: {{{later}}}), \
         (id: 3, kind: \"core.struct.slot@1\", slot: Some(Slot(role: \"core.role.filter@1\", held: {{Module(\"test.data@1\"): Held(data: {{{later}}})}})))])"
    );
    let patch = Patch::from_ron(&text).unwrap();
    let warnings = patch.refused_data();
    assert_eq!(warnings.len(), 4);
    assert_eq!(
        warnings[0].to_string(),
        "module 1: its data \"t\" is not kept, because its audio file name is not allowed. Saving the patch loses it."
    );
    assert!(warnings[3].to_string().starts_with("in sub-patch \"Voice\": module 1"));
    let (_, loaded) = load(&patch);
    let told = loaded.iter().filter(|w| w.level() == crate::LoadLevel::Warning);
    assert_eq!(told.count(), 5, "and the module this build does not know");
    let written = patch.to_ron().unwrap();
    assert!(!written.contains(".flac"), "{written}");
}

/// What this build does not know is written back exactly as it was, however
/// often the patch is saved, and wherever it is in the patch.
#[test]
fn unknown_data_is_written_back_unchanged() {
    let raw = "Curve(\n  points: [(0.0, 1.0), // a comment\n\n      (0.5,\t2)],\n  note: \"two\nlines, \\\"kudelma-raw-data-0-0\\\"\",\n)";
    let text = format!(
        "Patch(version: 1, subpatches: {{\"voice\": SubPatch(metadata: Metadata(name: \"Voice\"), modules: [(id: 1, kind: \"test.data@1\", data: {{\"audio\": {raw}, \"later\":    {raw}   }})])}}, \
         modules: [(id: 1, kind: \"future.thing@2\", data: {{\"x\": {raw}}}), (id: 4, kind: \"core.struct.subpatch@1\", subpatch: Some(\"voice\"), label: Some(\"kudelma-raw-data-0-1\"))])"
    );
    let first = Patch::from_ron(&text).unwrap().to_ron().unwrap();
    assert_eq!(first.matches(raw).count(), 3, "{first}");
    let second = Patch::from_ron(&first).unwrap().to_ron().unwrap();
    let third = Patch::from_ron(&second).unwrap().to_ron().unwrap();
    assert_eq!(second, first);
    assert_eq!(third, first);
    // Through the graph too: a module of this build keeps what it has no slot
    // for, and so does a module it does not know.
    let one = format!(
        "Patch(version: 1, modules: [(id: 1, kind: \"future.thing@2\", data: {{\"x\": {raw}}}), (id: 2, kind: \"test.data@1\", data: {{\"audio\": {raw}, \"later\": {raw}}})])"
    );
    let again = through_the_graph(&Patch::from_ron(&one).unwrap()).to_ron().unwrap();
    assert_eq!(again.matches(raw).count(), 3, "{again}");
}

/// A patch may turn on shorter syntax in its first line.
#[test]
fn an_extension_line_is_understood() {
    let patch = Patch::from_ron(
        "#![enable(implicit_some)]\nPatch(version: 1, modules: [(id: 6, kind: \"test.data@1\", data: {\"table\": Buffer(file: \"Song.audio/a.flac\", frame_length: 4), \"x\": Later(a: Some(1))})])",
    )
    .unwrap();
    let PatchData::Buffer(buffer) = &patch.modules[0].data["table"] else {
        panic!("{:?}", patch.modules[0].data)
    };
    assert_eq!(buffer.frame_length, Some(4));
    let text = patch.to_ron().unwrap();
    assert!(
        text.contains("frame_length: Some(4)") && text.contains("Later(a: Some(1))"),
        "{text}"
    );
    assert!(Patch::from_ron(&text).is_ok());
}

/// Text past the limit is refused with a message, and text nested deeper than
/// RON reads refuses the file, as it would anywhere in a patch. Neither
/// exhausts the stack.
#[test]
fn long_and_deep_text_is_safe() {
    let long = format!("\"x\": Later(\"{}\")", "x".repeat(MAX_RAW_DATA));
    let patch = patch_with(&long);
    assert_eq!(patch.modules[0].data["x"], PatchData::Refused(Refusal::TooLong));
    let fits = format!("\"x\": [{}]", "1,".repeat(MAX_RAW_DATA / 2 - 8));
    assert!(matches!(patch_with(&fits).modules[0].data["x"], PatchData::Raw(_)));
    let deep = format!(
        "Patch(version: 1, modules: [(id: 6, kind: \"test.data@1\", data: {{\"x\": {}1{}}})])",
        "(".repeat(100_000),
        ")".repeat(100_000)
    );
    assert!(Patch::from_ron(&deep).is_err());
}

/// A module this build does not know gets a buffer's text back as it was, with
/// its comments, and the file name in it can still be changed.
#[test]
fn a_buffer_of_an_unknown_module_is_written_as_it_was() {
    let raw = "Buffer(\n  // the good take\n  file: \"Old.audio/a.flac\",   slices: [ 4 ])";
    let patch = Patch::from_ron(&format!(
        "Patch(version: 1, modules: [(id: 1, kind: \"future.thing@2\", data: {{\"x\": {raw}}}), (id: 2, kind: \"test.data@1\", data: {{\"later\": {raw}}})])"
    ))
    .unwrap();
    let mut again = through_the_graph(&patch);
    assert_eq!(again.modules[0].data, patch.modules[0].data);
    for _ in 0..3 {
        let text = again.to_ron().unwrap();
        assert_eq!(text.matches(raw).count(), 2, "{text}");
        again = through_the_graph(&Patch::from_ron(&text).unwrap());
    }
    again.each_data(|_, _, entry| assert!(entry.set_file("New.audio/b.flac")));
    let text = again.to_ron().unwrap();
    assert_eq!(
        text.matches(&raw.replace("Old.audio/a", "New.audio/b")).count(),
        2,
        "{text}"
    );
    // A name that is there twice is changed all the same: the entry is known.
    let mut twice = PatchData::from_text("Buffer(file: \"Old.audio/a.flac\", /* was \"Old.audio/a.flac\" */)");
    assert!(twice.set_file("New.audio/b.flac"));
    assert_eq!(twice.file(), Some(("New.audio/b.flac".to_string(), None)));
    assert_eq!(twice.to_raw().unwrap().text, "Buffer(file:\"New.audio/b.flac\")");
}

/// A slot that is never saved takes no file, and the entry is written back: a
/// version that saves the slot still finds its audio. Audio put in the slot
/// meanwhile does not change that.
#[test]
fn a_file_for_a_slot_that_is_never_saved_is_kept() {
    let patch = patch_with("\"scratch\": Buffer(file: \"Song.audio/a-6-scratch.1.flac\")");
    let (mut parts, _) = load(&patch);
    let id = kudelma_core::ModuleId(6);
    let node = parts.controller.graph().node(id).unwrap();
    let index = data!(test_modules::DATA, "scratch").index();
    assert!(matches!(node.data(index), Some(SlotData::Empty)));
    let written = |controller: &kudelma_core::Controller| Patch::from_graph("", controller.graph()).to_ron().unwrap();
    assert!(written(&parts.controller).contains("Song.audio/a-6-scratch.1.flac"));
    let buffer = Arc::new(Buffer::new(vec![vec![0.5; 4]], 48_000.0));
    parts.controller.set_data(id, index, SlotData::Buffer(buffer)).unwrap();
    assert!(written(&parts.controller).contains("Song.audio/a-6-scratch.1.flac"));
}

/// The data of a patch that this build does not know has a limit: what is past
/// it is refused, with a message. Audio takes none of it.
#[test]
fn all_unknown_text_together_has_a_limit() {
    let long = format!("Later(\"{}\")", "x".repeat(MAX_RAW_DATA - 16));
    let audio = "Buffer(file: \"S.audio/a.flac\")";
    let fits = MAX_ALL_RAW_DATA / long.len();
    let entries: Vec<String> = (0..fits + 2).map(|i| format!("\"{i:03}\": {long}")).collect();
    let patch = patch_with(&format!("{}, \"audio\": {audio}", entries.join(", ")));
    let data = &patch.modules[0].data;
    let refused = data
        .values()
        .filter(|e| **e == PatchData::Refused(Refusal::TooMuch))
        .count();
    assert_eq!(refused, 2);
    assert_eq!(data["audio"], PatchData::from_text(audio));
    assert!(matches!(data["000"], PatchData::Raw(_)));
    assert!(patch.data_len() <= MAX_ALL_RAW_DATA);
    let (_, warnings) = load(&patch);
    let said = format!(
        "module 6: its data \"{fits:03}\" is not kept, because the patch holds more than 4 MB of data that this version does not know. Saving the patch loses it."
    );
    assert!(warnings.iter().any(|w| w.to_string() == said), "{warnings:?}");
}

/// Only what fits the limit is looked at: however long a patch is, its data
/// costs no more to read.
#[test]
fn data_past_the_limit_is_not_read() {
    let long = format!("Later(\"{}\")", "x".repeat(MAX_RAW_DATA - 16));
    let entries: Vec<String> = (0..200).map(|i| format!("\"{i}\": {long}")).collect();
    let text = format!(
        "Patch(version: 1, modules: [(id: 6, kind: \"test.data@1\", data: {{{}}})])",
        entries.join(", ")
    );
    let mut patch: Patch = ron::from_str(&text).unwrap();
    let read = std::cell::Cell::new(0);
    patch.read_data(|raw| {
        read.set(read.get() + raw.text.len());
        PatchData::from_raw(raw)
    });
    assert!(read.get() <= MAX_ALL_RAW_DATA, "{}", read.get());
    let kept = patch.modules[0]
        .data
        .values()
        .filter(|e| matches!(e, PatchData::Raw(_)));
    assert_eq!(kept.count(), MAX_ALL_RAW_DATA / long.len());
    // As a patch is read.
    assert_eq!(patch, Patch::from_ron(&text).unwrap());
}

/// Text that a new file name would make longer than a patch can hold is not
/// changed, so the next open still keeps it. A buffer this build knows loses
/// its text instead, and one with too much text to keep is read without it.
#[test]
fn a_rename_never_makes_text_too_long_to_open() {
    let filler = |head: &str| format!("{head}/*{}*/)", "x".repeat(MAX_RAW_DATA - head.len() - 5));
    let unknown = filler("Buffer(gain: 2, file: \"S.audio/a.flac\", ");
    assert_eq!(unknown.len(), MAX_RAW_DATA);
    let mut entry = PatchData::from_text(&unknown);
    let before = entry.clone();
    assert!(matches!(entry, PatchData::Raw(_)));
    assert!(!entry.set_file("Song.audio/a.flac"));
    assert_eq!(entry, before);
    assert!(entry.set_file("T.audio/b.flac"));
    assert_eq!(PatchData::from_text(&entry.to_raw().unwrap().text), entry);

    let mut known = PatchData::from_text(&filler("Buffer(file: \"S.audio/a.flac\", "));
    let text = |entry: &PatchData| match entry {
        PatchData::Buffer(buffer) => buffer.text.clone(),
        _ => panic!("{entry:?}"),
    };
    assert!(text(&known).is_some());
    assert!(known.set_file("Song.audio/a.flac"));
    assert_eq!(text(&known), None);
    assert_eq!(known.file(), Some(("Song.audio/a.flac".to_string(), None)));

    let comment = "x".repeat(300 * 1024);
    let long = PatchData::from_text(&format!("Buffer(file: \"S.audio/a.flac\", /*{comment}*/)"));
    assert_eq!(text(&long), None);
    assert_eq!(long.file(), Some(("S.audio/a.flac".to_string(), None)));
}

/// Writing many texts takes one pass, and any mark the patch itself holds is
/// passed over, however many there are.
#[test]
fn texts_go_back_in_one_pass() {
    let count = 20_000;
    let entries: Vec<String> = (0..count).map(|i| format!("\"{i}\": Later({i})")).collect();
    let text = patch_with(&entries.join(", ")).to_ron().unwrap();
    for i in [0, 1, 10, 11, count - 1] {
        assert!(text.contains(&format!("\"{i}\": Later({i})")), "{i}");
    }
    // As much work as 2000 marks take, one pass each, is far too slow.
    let labels: Vec<String> = (0..2_000)
        .map(|mark| {
            format!(
                "(id: {}, kind: \"test.data@1\", label: Some(\"kudelma-raw-data-{mark}-0\"))",
                mark + 1
            )
        })
        .collect();
    let patch = Patch::from_ron(&format!(
        "Patch(version: 1, modules: [(id: 9999, kind: \"future.thing@1\", data: {{\"x\": Later(1)}}), {}])",
        labels.join(", ")
    ))
    .unwrap();
    let text = patch.to_ron().unwrap();
    assert!(text.contains("\"x\": Later(1)") && text.contains("kudelma-raw-data-1999-0"));
}

/// Words are put back only where they are exactly the word.
#[test]
fn a_word_is_matched_exactly() {
    let taken = ["A".to_string(), "B".to_string()];
    let back = |text: &str| put_back(text, 0, &taken);
    assert_eq!(
        back(r#"("kudelma-raw-data-0-1","kudelma-raw-data-0-00","kudelma-raw-data-0-2","kudelma-raw-data-0-0")"#)
            .as_deref(),
        Some(r#"(B,"kudelma-raw-data-0-00","kudelma-raw-data-0-2",A)"#)
    );
    assert_eq!(back(r#""kudelma-raw-data-0-1""#), None, "one is missing");
    assert_eq!(
        back(r#""kudelma-raw-data-0-1" "kudelma-raw-data-0-0" "kudelma-raw-data-0-1""#),
        None,
        "one is there twice"
    );
    assert_eq!(
        free_mark(r#""kudelma-raw-data-0-1" "kudelma-raw-data-1-x" "kudelma-raw-data-3-0""#),
        2
    );
}

/// The name in text this build does not know can be changed, and nothing else
/// in it is.
#[test]
fn a_name_in_unknown_text_can_be_changed() {
    let mut entry = PatchData::from_text("Buffer(gain: 2, file: \"Old.audio/a.flac\", /* kept */ )");
    assert_eq!(entry.file(), Some(("Old.audio/a.flac".to_string(), None)));
    assert!(entry.set_file("New.audio/b.flac"));
    assert_eq!(
        entry,
        PatchData::from_text("Buffer(gain: 2, file: \"New.audio/b.flac\", /* kept */ )")
    );
    let mut twice = PatchData::from_text("Buffer(gain: 2, file: \"Old.audio/a.flac\", was: \"Old.audio/a.flac\")");
    assert!(!twice.set_file("New.audio/b.flac"));
    assert!(!PatchData::from_text("Curve()").set_file("New.audio/b.flac"));
}

/// Every entry of a patch is visited, with its place, and a library item's
/// names can be given the folder they are in.
#[test]
fn every_entry_is_visited() {
    let buffer = || {
        BTreeMap::from([(
            "table".to_string(),
            PatchData::from_text("Buffer(file: \"Song.audio/a.flac\")"),
        )])
    };
    let mut patch = Patch::new("Song");
    let mut module = PatchModule::new(6, "test.data@1");
    module.data = buffer();
    let mut slot = PatchModule::new(7, crate::SLOT_KIND);
    slot.slot = Some(Slot {
        role: "core.role.filter@1".into(),
        part: None,
        held: BTreeMap::from([(
            PartKey::Module(test_modules::DATA.kind()),
            Held {
                data: buffer(),
                ..Held::default()
            },
        )]),
        values: BTreeMap::new(),
    });
    patch.modules = vec![module.clone(), slot];
    let mut definition = SubPatch::new("Voice");
    definition.modules = vec![module];
    patch.subpatches.insert("voice".into(), definition);
    patch.set_data_base(Path::new("/library"));
    let mut names = Vec::new();
    patch.each_data(|place, _, entry| {
        let (_, base) = entry.file().unwrap();
        assert_eq!(base.as_deref(), Some(Path::new("/library")));
        names.push(name::file_of(place, 1));
    });
    assert_eq!(
        names,
        [
            "a-6-table.1.flac",
            "a-7.held.test%2Edata%401-table.1.flac",
            "a-voice.6-table.1.flac"
        ]
    );
}

/// The value of `test.wavetable`'s `wavetable` slot after `patch` loads.
fn wavetable_value(patch: &Patch) -> SlotData {
    let (parts, _) = load(patch);
    let node = parts.controller.graph().node(kudelma_core::ModuleId(6)).unwrap();
    let index = data!(test_modules::WAVETABLE, "wavetable").index();
    node.data(index).unwrap().clone()
}

/// A built-in table is written by its name and read back. Basic, the slot's
/// default, is not written at all (wavetables.md, In the patch file).
#[test]
fn a_builtin_table_survives_the_graph() {
    let entry = r#""wavetable": Buffer(builtin: "pulse_width")"#;
    let patch = table_with(entry);
    assert_eq!(wavetable_value(&patch), SlotData::Builtin(Builtin::PulseWidth));
    for _ in 0..2 {
        let text = through_the_graph(&patch).to_ron().unwrap();
        assert!(text.contains(entry), "{text}");
    }
    let basic = table_with(r#""wavetable": Buffer(builtin: "basic")"#);
    assert_eq!(wavetable_value(&basic), SlotData::Empty);
    assert!(!through_the_graph(&basic).to_ron().unwrap().contains(" data: {"));
}

/// An entry with both a file and a table, with neither, with a table this
/// build does not know, or a table with audio's fields, is kept as text, and
/// the slot plays its default. So is a table in a slot that holds no
/// wavetable.
#[test]
fn an_entry_this_build_cannot_read_is_kept() {
    for (slot, text) in [
        (
            "wavetable",
            r#"Buffer(file: "Song.audio/a.flac", builtin: "harmonics")"#,
        ),
        ("wavetable", "Buffer()"),
        ("wavetable", r#"Buffer(builtin: "saw")"#),
        ("wavetable", r#"Buffer(builtin: "harmonics", slices: [4])"#),
        ("wavetable", r#"Buffer(builtin: "harmonics", frame_length: Some(1024))"#),
        ("wavetable", r#"Buffer(builtin: "harmonics", slices: [])"#),
        ("wavetable", r#"Buffer(builtin: "harmonics", scale: 1.0)"#),
        ("wavetable", r#"Buffer(builtin: "harmonics", frame_length: None)"#),
        ("audio", r#"Buffer(builtin: "harmonics")"#),
    ] {
        let entry = format!("\"{slot}\": {text}");
        let patch = if slot == "wavetable" {
            table_with(&entry)
        } else {
            patch_with(&entry)
        };
        if slot == "wavetable" {
            assert!(matches!(PatchData::from_text(text), PatchData::Raw(_)), "{text}");
            assert_eq!(wavetable_value(&patch), SlotData::Empty, "{text}");
        }
        for _ in 0..2 {
            let written = through_the_graph(&patch).to_ron().unwrap();
            assert!(written.contains(&entry), "{written}");
        }
    }
}

/// A wavetable slot writes its audio's frame length, and leaves out 2,048,
/// which a file that states none reads as. Other slots in frames write the
/// slot's frame length, as before.
#[test]
fn a_wavetable_writes_its_frame_length() {
    let written = |frame_length: Option<u32>| {
        let (mut parts, _) = load(&table_with(""));
        let id = kudelma_core::ModuleId(6);
        let index = data!(test_modules::WAVETABLE, "wavetable").index();
        let audio = Buffer::new(vec![vec![0.5; 4_096]], 48_000.0).with_frame_length(frame_length);
        parts
            .controller
            .set_data(id, index, SlotData::Buffer(Arc::new(audio)))
            .unwrap();
        let mut patch = Patch::from_graph("", parts.controller.graph());
        patch.each_data(|place, _, entry| {
            entry.set_file(&format!("Song.audio/{}", name::file_of(place, 1)));
        });
        patch.to_ron().unwrap()
    };
    let text = written(Some(1_024));
    assert!(
        text.contains("a-6-wavetable.1.flac\", frame_length: Some(1024))"),
        "{text}"
    );
    for default in [Some(2_048), None] {
        let text = written(default);
        assert!(text.contains("a-6-wavetable.1.flac\")"), "{text}");
    }
    let file = |text: &str| match wavetable_value(&table_with(text)) {
        SlotData::File(file) => file.frame_length,
        other => panic!("{other:?}"),
    };
    assert_eq!(file(r#""wavetable": Buffer(file: "Song.audio/a.flac")"#), Some(2_048));
    assert_eq!(
        file(r#""wavetable": Buffer(file: "Song.audio/a.flac", frame_length: Some(600))"#),
        Some(600)
    );
}

/// Audio put back into a patch read from text, as a paste does, keeps its
/// frame length: the one its entry states, or its own when the text has no
/// entry, as audio with no file yet has none. 2,048 is left out.
#[test]
fn audio_put_back_keeps_its_frame_length() {
    for (frame_length, written) in [
        (Some(1_024), "a-6-wavetable.1.flac\", frame_length: Some(1024))"),
        (Some(2_048), "a-6-wavetable.1.flac\")"),
    ] {
        let (mut parts, _) = load(&table_with(""));
        let id = kudelma_core::ModuleId(6);
        let index = data!(test_modules::WAVETABLE, "wavetable").index();
        let audio = Buffer::new(vec![vec![0.5; 4_096]], 48_000.0).with_frame_length(frame_length);
        parts
            .controller
            .set_data(id, index, SlotData::Buffer(Arc::new(audio)))
            .unwrap();
        let mut patch = Patch::from_graph("", parts.controller.graph());
        let audio = patch.loaded_audio();
        let mut pasted = Patch::from_ron(&patch.to_ron().unwrap()).unwrap();
        assert!(pasted.put_loaded_audio(&audio));
        pasted.each_data(|place, _, entry| {
            entry.set_file(&format!("Song.audio/{}", name::file_of(place, 1)));
        });
        let text = pasted.to_ron().unwrap();
        assert!(text.contains(written), "{text}");
    }
}

/// Audio that states no frame length of its own, in a slot whose entry
/// states one, keeps the entry's through a paste: only the entry knows the
/// slot's, and a paste into a place with no entry must not read it as 2,048.
#[test]
fn audio_with_no_frame_length_keeps_the_entry_length_through_a_paste() {
    let (mut parts, _) = load(&table_with(""));
    let id = kudelma_core::ModuleId(6);
    let index = data!(test_modules::WAVETABLE, "wavetable").index();
    let audio = Buffer::new(vec![vec![0.5; 4_096]], 48_000.0).with_frame_length(None);
    parts
        .controller
        .set_data(id, index, SlotData::Buffer(Arc::new(audio)))
        .unwrap();
    let mut patch = Patch::from_graph("", parts.controller.graph());
    // As a slot of 256 samples writes audio that states none.
    patch.each_data(|_, _, entry| {
        if let PatchData::Buffer(buffer) = entry {
            buffer.frame_length = Some(256);
        }
    });
    let audio = patch.loaded_audio();
    assert_eq!(audio.len(), 1);
    assert_eq!(audio[0].audio.frame_length(), None);
    let mut pasted = Patch::from_ron(&patch.to_ron().unwrap()).unwrap();
    assert!(pasted.put_loaded_audio(&audio));
    pasted.each_data(|place, _, entry| {
        entry.set_file(&format!("Song.audio/{}", name::file_of(place, 1)));
    });
    let text = pasted.to_ron().unwrap();
    assert!(
        text.contains("a-6-wavetable.1.flac\", frame_length: Some(256))"),
        "{text}"
    );
}

/// A wavetable file whose audio is not loaded is written back as the patch
/// wrote it, on every save: one that states no frame length still states none,
/// as it reads as 2,048 (wavetables.md, In the patch file).
#[test]
fn a_wavetable_file_is_written_back_as_it_was() {
    for entry in [
        r#""wavetable": Buffer(file: "Song.audio/a.flac")"#,
        r#""wavetable": Buffer(file: "Song.audio/a.flac", frame_length: Some(1024))"#,
    ] {
        let once = through_the_graph(&table_with(entry));
        let twice = through_the_graph(&once);
        let text = twice.to_ron().unwrap();
        assert!(text.contains(entry), "{text}");
        assert_eq!(once.to_ron().unwrap(), text);
    }
}

/// A built-in table in a slot that does not take it is kept as the patch
/// wrote it, comments and spaces too (module-data.md).
#[test]
fn a_kept_builtin_table_keeps_its_text() {
    let entry = r#""audio": Buffer( builtin: "harmonics" /* x */ )"#;
    let once = through_the_graph(&patch_with(entry));
    let twice = through_the_graph(&once);
    let text = twice.to_ron().unwrap();
    assert!(text.contains(entry), "{text}");
    let read = |text: &str| match PatchData::from_text(text) {
        PatchData::Builtin { text, .. } => text,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        read(r#"Buffer( builtin: "harmonics" /* x */ )"#).as_deref(),
        Some(r#"Buffer( builtin: "harmonics" /* x */ )"#)
    );
    assert_eq!(
        PatchData::from_text(r#"Buffer( builtin: "harmonics" /* x */ )"#),
        PatchData::from_text(r#"Buffer(builtin: "harmonics")"#),
        "the text is not part of the data"
    );
}
