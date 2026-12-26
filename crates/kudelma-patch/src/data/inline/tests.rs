use super::super::tests::{load, registry, through_the_graph};
use super::super::{MAX_ALL_RAW_DATA, MAX_RAW_DATA};
use super::*;
use crate::{Held, LoadWarning, PartKey, Patch, PatchData, PatchModule, Slot, SubPatch};
use kudelma_core::{Curve, CurvePoint, ModuleId, Note, Notes, Pattern, Step, data, data_index};
use kudelma_modules::{pitch, test_modules};
use std::collections::BTreeMap;

/// A patch with one `test.sequence` whose `data` map is `entries`.
fn sequence(entries: &str) -> Patch {
    Patch::from_ron(&format!(
        "Patch(version: 1, modules: [(id: 4, kind: \"test.sequence@1\", data: {{{entries}}})])"
    ))
    .unwrap()
}

/// The text of `entries` after the patch was loaded and written back.
fn written(entries: &str) -> String {
    through_the_graph(&sequence(entries)).to_ron().unwrap()
}

/// What was past the limits of its kind when `entry` was read.
fn cut_of(entry: &Inline) -> Cut {
    entry.value_and_cut().1
}

/// The entry that `text` is, which must be inline.
fn inline(text: &str) -> Inline {
    match PatchData::from_text(text) {
        PatchData::Inline(inline) => inline,
        other => panic!("{other:?}"),
    }
}

/// What the player reads when a patch with `entries` opens.
fn messages(entries: &str) -> Vec<String> {
    let (_, warnings) = load(&sequence(entries));
    let told = warnings
        .iter()
        .filter(|warning| warning.level() == crate::LoadLevel::Warning);
    told.map(ToString::to_string).collect()
}

/// What the player reads when `slot` of the module was cut, and how.
fn lost(slot: &str, cut: &str) -> String {
    format!("Test Sequence \"{slot}\": {cut}. Saving the patch loses what did not fit.")
}

/// The pattern in `test.sequence` that a patch with `entries` gives.
fn pattern(entries: &str) -> Pattern {
    let (parts, _) = load(&sequence(entries));
    let node = parts.controller.graph().node(ModuleId(4)).unwrap();
    let index = data!(test_modules::SEQUENCE, "pattern").index();
    match node.data(index).unwrap() {
        SlotData::Pattern(pattern) => Pattern::clone(pattern),
        SlotData::Empty => Pattern::empty(),
        other => panic!("{other:?}"),
    }
}

/// A clip comes back through a patch file as it was, one note on each line, and
/// in the stored order.
#[test]
fn notes_survive_the_file() {
    let clip = "Notes(notes: [
                Note(pitch: 0.04, start: 0.5, length: 2.0, velocity: 0.6, chance: 0.5),
                Note(pitch: -0.1, start: 0.0, length: 0.0, velocity: 0.0),
                Note(pitch: 0.1, start: 1000.0, length: 1e30, velocity: 1.0, chance: 0.0),
            ])";
    let text = written(&format!("\"clip\": {clip}"));
    assert!(text.contains(&format!("\"clip\": {clip}")), "{text}");
    let again = Patch::from_ron(&text).unwrap();
    assert_eq!(through_the_graph(&again).to_ron().unwrap(), text);
    assert_eq!(messages(&format!("\"clip\": {clip}")), [""; 0]);
}

/// Everything a curve and a pattern hold comes back through a patch file, and
/// reading the text again gives the same text.
#[test]
fn curves_and_patterns_survive_the_file() {
    let curve = "Curve(points: [(0.0, 0.0, 0.0), (0.5, 1.0, -0.3), (1.0, 0.25, 0.0)], markers: {\"hold\": 1})";
    let pattern = "Pattern(lanes: [
                Steps(on: [0, 4, 8, 12], values: [0.0, 0.25], chance: {6: 0.5}, repeat: {12: 2}, accent: [0, 8]),
                Steps(),
                Steps(values: [0.0, 0.25, 0.5, 0.1]),
                Chords(chords: {0: Chord(root: Name(\"Bb\"), shape: \"major\"), 7: Chord(root: Degree(5), shape: \"scale7\", inversion: 1, octave_spread: 0)}),
            ])";
    let text = written(&format!("\"curve\": {curve}, \"pattern\": {pattern}"));
    assert!(text.contains(&format!("\"curve\": {curve}")), "{text}");
    assert!(text.contains(&format!("\"pattern\": {pattern}")), "{text}");
    let again = Patch::from_ron(&text).unwrap();
    assert_eq!(through_the_graph(&again).to_ron().unwrap(), text);
    assert_eq!(again.to_ron().unwrap(), text);
}

/// A Rest comes back through a patch file as `Rest`, beside chords written as
/// they always were, and an empty step stays empty: the three are apart.
#[test]
fn a_rest_survives_the_file() {
    let lane = "Chords(chords: {0: Chord(root: Name(\"C\"), shape: \"major\"), 2: Rest, 5: Chord(root: Degree(4), shape: \"scale3\")})";
    let entries = format!("\"pattern\": Pattern(lanes: [Steps(), Steps(), Steps(), {lane}])");
    let text = written(&entries);
    assert!(text.contains(lane), "{text}");
    assert_eq!(
        through_the_graph(&Patch::from_ron(&text).unwrap()).to_ron().unwrap(),
        text
    );
    assert_eq!(messages(&entries), [""; 0]);
    let read = pattern(&entries);
    assert_eq!(read.chord(3, 2), Some(kudelma_core::ChordEntry::Rest));
    assert_eq!(read.chord(3, 1), None, "an empty step");
    assert!(matches!(read.chord(3, 0), Some(kudelma_core::ChordEntry::Chord(_))));
}

/// More than one unknown chord is counted in one message.
#[test]
fn unknown_chords_are_counted() {
    let chord = |step| format!("{step}: Chord(root: Name(\"H\"), shape: \"power\")");
    let entries = format!(
        "\"pattern\": Pattern(lanes: [Steps(), Steps(), Steps(), Chords(chords: {{{}, 4: Rest, {}}})])",
        chord(1),
        chord(3)
    );
    assert_eq!(
        messages(&entries),
        ["Test Sequence \"Steps\": 2 chords are not known to this version and are played as Continue steps"]
    );
}

/// A slot at its default is not written, whether the file says it or the player
/// draws it again, and neither are fields and steps at theirs.
#[test]
fn defaults_are_not_written() {
    for entries in [
        "\"curve\": Curve(points: [(0.0, 0.0, 0.0), (1.0, 1.0, 0.0)])",
        "\"shape\": Curve(points: [(0.0, 0.0, 0.0), (0.5, 1.0, 0.0), (1.0, 0.0, 0.0)])",
        "\"pattern\": Pattern()",
        "\"pattern\": Pattern(lanes: [Steps(values: [0.0]), Steps(chance: {3: 1.0}), Steps(), Chords()])",
        "\"scale\": Pattern(lanes: [Steps(on: [2, 1, 0])])",
        "\"clip\": Notes()",
        "\"clip\": Notes(notes: [])",
    ] {
        let text = written(entries);
        assert!(!text.contains(" data: {"), "{text}");
        assert_eq!(messages(entries), [""; 0], "{entries}");
    }
    // A curve with too few points becomes its slot's own default, and says so.
    for entries in [
        "\"shape\": Curve()",
        "\"shape\": Curve(points: [(0.5, 0.5, 0.0)], markers: {\"a\": 0})",
    ] {
        let text = written(entries);
        assert!(!text.contains(" data: {"), "{text}");
        let said = "the curve had fewer than 2 points, so the default is used";
        assert_eq!(messages(entries), [&*lost("Shape", said)]);
    }
    // Steps off are not the default of a slot whose default has some on.
    let text = written("\"scale\": Pattern()");
    assert!(text.contains("\"scale\": Pattern(lanes: ["), "{text}");
    assert_eq!(
        through_the_graph(&Patch::from_ron(&text).unwrap()).to_ron().unwrap(),
        text
    );
}

/// A clip that was emptied, in a slot that starts with notes, is written, and
/// comes back empty and not as the slot's own notes.
#[test]
fn an_emptied_clip_stays_empty() {
    use kudelma_core::{DataDefault, DataSlotSpec};
    static ONE: &[Note] = &[Note {
        pitch: 0.0,
        start: 0.0,
        length: 1.0,
        velocity: 1.0,
        chance: 1.0,
    }];
    let slot = test_modules::SEQUENCE.data.iter().find(|slot| slot.name == "clip");
    let slot = DataSlotSpec {
        default: DataDefault::Notes(ONE),
        ..*slot.unwrap()
    };
    let none = SlotData::Notes(Arc::new(Notes::empty()));
    let Some(PatchData::Inline(_)) = PatchData::from_slot(&none, &slot) else {
        panic!("an emptied clip is written");
    };
    let read = PatchData::Inline(inline(&write::text_of(&none)));
    assert_eq!(read.slot_value(&slot), Some(none));
}

/// Numbers come back as they were, to the last bit.
#[test]
fn numbers_are_exact() {
    let value = f32::from_bits(0x3dcc_cccb);
    let step = Step {
        value,
        // The smallest denormal number.
        chance: f32::from_bits(1),
        ..Step::DEFAULT
    };
    let pattern = Pattern::empty().with_step(0, 3, step).unwrap();
    let text = write::text_of(&SlotData::Pattern(Arc::new(pattern)));
    let SlotData::Pattern(read) = inline(&text).value() else {
        panic!("{text}")
    };
    assert_eq!(read.step(0, 3), step);
    let zero = CurvePoint {
        x: 0.0,
        y: -0.0,
        bend: -0.0,
        smooth: false,
    };
    let (curve, _) = Curve::new(vec![zero, CurvePoint { x: 1.0, ..zero }], []);
    let text = write::text_of(&SlotData::Curve(Arc::new(curve)));
    let SlotData::Curve(read) = inline(&text).value() else {
        panic!("{text}")
    };
    let point = read.points()[0];
    assert_eq!(
        [point.y.to_bits(), point.bend.to_bits()],
        [(-0.0_f32).to_bits(); 2],
        "{text}"
    );
}

/// A value takes many times the memory of its text, so a patch keeps the text
/// alone until a slot holds the value, and past the room for values after that
/// too. What it says and writes is the same.
#[test]
fn values_take_no_more_than_their_room() {
    let text = "Pattern(lanes: [Steps(on: [63])])";
    let read = inline(text);
    assert_eq!(read.text(), Some(text));
    let size = size_of_value(&read.value());
    assert!(size > 10 * text.len(), "{size}");
    let mut room = size + 1;
    let (mut first, mut second) = (read.clone(), read.clone());
    first.set(read.value(), &mut room);
    second.set(read.value(), &mut room);
    assert_eq!(room, 1);
    assert_eq!(first.text(), None);
    assert_eq!(second.text(), Some(&*first.written()));
    assert_eq!(first, second);
    assert_eq!(second.value(), read.value());
}

/// A lane of one step takes the memory of one step.
#[test]
fn a_short_lane_takes_little_memory() {
    let SlotData::Pattern(pattern) = inline("Pattern(lanes: [Steps(on: [0])])").value() else {
        panic!()
    };
    let Lane::Steps(steps) = &pattern.lanes()[0] else {
        panic!()
    };
    assert_eq!((steps.len(), steps.capacity()), (1, 1));
}

/// What a kind or a slot has no room for is left out, and one message says how
/// much of it.
#[test]
fn data_is_cut_to_its_slot_with_a_message() {
    let entries = "\"pattern\": Pattern(lanes: [Steps(on: [0, 15, 16, 17, 70], accent: [70])])";
    assert_eq!(messages(entries), [&*lost("Steps", "3 steps were left out")]);
    let text = written(entries);
    assert!(text.contains("Steps(on: [0, 15]),"), "{text}");
    for (entries, message) in [
        (
            "\"curve\": Curve(points: [(0.0, 0.0, 0.0), (0.5, 2.0, 0.0), (0.4, 0.0, -3.0), (1.0, 1.0, 0.0)])",
            &*lost("Curve", "3 values were limited"),
        ),
        (
            "\"curve\": Curve(points: [(0.0, NaN, 0.0), (1.0, inf, 0.0)], markers: {\"hold\": 2, \"lost\": 0})",
            &*lost("Curve", "2 markers were left out, 2 values were limited"),
        ),
        (
            "\"pattern\": Pattern(lanes: [Steps(values: [1.5], repeat: {0: 900, 1: -1}, chance: {-1: 0.5})])",
            &*lost("Steps", "1 step was left out, 3 values were limited"),
        ),
        (
            "\"pattern\": Pattern(lanes: [Steps(), Steps(), Steps(), Chords(chords: {0: Chord(root: Degree(0), shape: \"major\", inversion: 300)})])",
            &*lost("Steps", "2 values were limited"),
        ),
        (
            "\"scale\": Pattern(lanes: [Steps(on: [0], accent: [0]), Steps(on: [1]), Steps()])",
            &*lost("Scale notes", "1 lane was left out, 1 step was changed"),
        ),
    ] {
        assert_eq!(messages(entries), [message], "{entries}");
    }
    // A patch that was cut and saved opens with nothing to say.
    let again = through_the_graph(&sequence(entries));
    let (_, warnings) = load(&Patch::from_ron(&again.to_ron().unwrap()).unwrap());
    let cut = |warning: &&LoadWarning| matches!(warning, LoadWarning::Data { .. });
    assert_eq!(warnings.iter().filter(cut).count(), 0);
}

/// Of too many points, the first 63 and the last are kept, with the markers on
/// them.
#[test]
fn a_long_curve_keeps_its_ends() {
    let points: Vec<String> = (0..1000)
        .map(|i| format!("({:?}, 0.5, 0.0)", i as f32 / 999.0))
        .collect();
    let text = format!(
        "Curve(points: [{}], markers: {{\"a\": 62, \"b\": 63, \"c\": 999, \"d\": -1}})",
        points.join(", ")
    );
    let read = inline(&text);
    assert_eq!((cut_of(&read).points, cut_of(&read).markers), (936, 2));
    let SlotData::Curve(curve) = &read.value() else {
        panic!()
    };
    assert_eq!(curve.points().len(), Curve::MAX_POINTS);
    assert_eq!((curve.marker("a"), curve.marker("c")), (Some(62), Some(63)));
    assert_eq!(curve.points()[63].x, 1.0);
}

/// Text far past every limit is read in little memory, and counted.
#[test]
fn long_lists_are_cut_while_they_are_read() {
    let many = |item: &str| vec![item; 10_000].join(",");
    let read = inline(&format!("Pattern(lanes: [{}])", many("Steps(on: [0])")));
    assert_eq!(cut_of(&read).lanes, 10_000 - Pattern::MAX_LANES);
    let read = inline(&format!("Pattern(lanes: [Steps(on: [{}])])", many("5")));
    assert!(cut_of(&read).is_nothing());
    let values = inline(&format!(
        "Pattern(lanes: [Steps(values: [{}])])",
        many("0.5 /* a long way to write a half */")
    ));
    assert_eq!(cut_of(&values).steps, 4096, "more are not told apart");
    assert_eq!(values.text(), None, "too long to keep");
}

/// Notes past the limit are left out and numbers out of range are limited, with
/// a message, however many there are.
#[test]
fn notes_are_cut_with_a_message() {
    let note = "Note(pitch: 0.0, start: 0.0, length: 1.0, velocity: 1.0)";
    let wild = "Note(pitch: inf, start: -1.0, length: NaN, velocity: 1.5)";
    let entries = |count: usize| format!("\"clip\": Notes(notes: [{wild}{}])", format!(", {note}").repeat(count));
    assert_eq!(
        messages(&entries(1_030)),
        [&*lost("clip", "7 notes were left out, 4 values were limited")]
    );
    let text = written(&entries(1));
    assert!(
        text.contains("Note(pitch: 1000.0, start: 0.0, length: 0.0, velocity: 1.0),"),
        "{text}"
    );
    assert_eq!(
        cut_of(&inline(&entries(10_000)["\"clip\": ".len()..])).notes,
        10_001 - 1_024
    );
}

/// A patch with full clips is far past the 4 MB that unknown data has room for,
/// and it opens whole: what this build saves, it never loses.
#[test]
fn a_patch_full_of_clips_opens_whole() {
    let notes = (0..Notes::MAX_NOTES).map(|index| Note {
        pitch: (index as f32 * 0.7).sin(),
        start: index as f32 * 0.123_456_7,
        length: 0.123_456_7,
        velocity: 0.123_456_7,
        chance: 0.765_432_1,
    });
    let notes = Arc::new(Notes::new(notes.collect()).0);
    let clip = PatchData::Inline(Inline::new(SlotData::Notes(notes), true));
    let mut patch = Patch::new("Full");
    for id in 1..=36 {
        let mut module = PatchModule::new(id, "test.sequence@1");
        module.data.insert("clip".into(), clip.clone());
        patch.modules.push(module);
    }
    let text = patch.to_ron().unwrap();
    assert!(text.len() > MAX_ALL_RAW_DATA, "{}", text.len());
    let opened = Patch::from_ron(&text).unwrap();
    assert_eq!(opened.modules, patch.modules);
    let (_, warnings) = load(&opened);
    let lost = warnings.iter().filter(|w| w.level() == crate::LoadLevel::Warning);
    assert_eq!(lost.count(), 0, "{warnings:?}");
}

/// An entry with anything this build does not know is kept as it was: another
/// kind, another field, another lane, another kind of root, or a name that is
/// too long.
#[test]
fn unknown_shapes_are_kept_as_text() {
    let long = "x".repeat(MAX_NAME + 1);
    for text in [
        "Tuning(steps: [0.1])".to_string(),
        "Curve(points: [(0.0, 0.0)])".to_string(),
        "Curve(points: [(0.0, 0.0, 0.0, 0.0)])".to_string(),
        "Curve(gain: 2.0)".to_string(),
        "Notes(notes: [], bars: 4)".to_string(),
        "Notes(notes: [Note(pitch: 0.0, start: 0.0, length: 1.0)])".to_string(),
        "Notes(notes: [Note(pitch: 0.0, start: 0.0, length: 1.0, velocity: 1.0, bend: 0.5)])".to_string(),
        "Pattern(lanes: [Colours(list: [1])])".to_string(),
        "Pattern(lanes: [Steps(on: [0.5])])".to_string(),
        "Pattern(lanes: [Steps(on: [0], swing: 0.5)])".to_string(),
        "Pattern(lanes: [Steps(), Steps(), Steps(), Chords(chords: {0: Chord(root: Interval(3), shape: \"6\")})])"
            .to_string(),
        format!(
            "Pattern(lanes: [Steps(), Steps(), Steps(), Chords(chords: {{0: Chord(root: Degree(1), shape: \"{long}\")}})])"
        ),
        format!("Curve(markers: {{\"{long}\": 0}})"),
        // A chord with a field this build does not know, and entries of a
        // kind it does not know, keep the whole value as text.
        "Pattern(lanes: [Steps(), Steps(), Steps(), Chords(chords: {0: Chord(root: Degree(1), shape: \"6\", strum: 1)})])"
            .to_string(),
        "Pattern(lanes: [Steps(), Steps(), Steps(), Chords(chords: {0: Hold})])".to_string(),
        "Pattern(lanes: [Steps(), Steps(), Steps(), Chords(chords: {0: Rest(1)})])".to_string(),
    ] {
        assert!(matches!(PatchData::from_text(&text), PatchData::Raw(_)), "{text}");
        let entries = format!("\"pattern\": {text}");
        assert!(written(&entries).contains(&entries), "{text}");
        assert_eq!(pattern(&entries), Pattern::empty());
    }
}

/// A value whose lanes, or whose kind, are not the slot's is kept as it was,
/// and the slot starts at its default.
#[test]
fn data_of_another_kind_than_its_slot_is_kept() {
    for text in [
        "Pattern(lanes: [Chords(chords: {0: Chord(root: Degree(1), shape: \"6\")})])",
        "Pattern(lanes: [Steps(), Steps(), Steps(), /* kept */ Steps(on: [0])])",
        "Curve(points: [(0.0, 0.5, 0.0), (1.0, 0.5, 0.0)])",
        "Buffer(file: \"Song.audio/a.flac\")",
        "Notes(notes: [Note(pitch: 0.0, start: 0.0, length: 1.0, velocity: 1.0)])",
    ] {
        let entries = format!("\"pattern\": {text}");
        let mut patch = sequence(&entries);
        for _ in 0..3 {
            assert!(patch.to_ron().unwrap().contains(&entries), "{text}");
            assert_eq!(patch.data_len(), 0);
            patch = through_the_graph(&patch);
        }
        assert_eq!(patch.modules[0], sequence(&entries).modules[0]);
        assert_eq!(pattern(&entries), Pattern::empty());
        let told = "Test Sequence \"Steps\": this version cannot show it, and drawing here replaces it";
        assert_eq!(messages(&entries), [told]);
    }
    // Where there is no slot for it, nothing replaces it.
    assert_eq!(
        messages("\"later\": Curve(points: [(0.0, 0.5, 0.0), (1.0, 0.5, 0.0)])"),
        [""; 0]
    );
}

/// The player is told of data that only a later version can show, once for each
/// slot, and of audio that only a later version can read.
#[test]
fn data_that_cannot_be_shown_is_told() {
    let lane = "\"pattern\": Pattern(lanes: [Colours(list: [1])])";
    let told = "Test Sequence \"Steps\": this version cannot show it, and drawing here replaces it";
    assert_eq!(messages(lane), [told]);
    let mut patch = Patch::from_ron(
        "Patch(version: 1, modules: [(id: 4, kind: \"test.data@1\", data: {\"audio\": Buffer(file: \"a.audio/a.flac\", loops: 2)})])",
    )
    .unwrap();
    let issues = patch.fit_data(&registry());
    assert_eq!(
        issues[0].to_string(),
        "Test Data \"audio\": this version cannot read it, and loading audio here replaces it"
    );
}

/// A file named in a slot of built-in tables only is not read: the player is
/// told why, the slot plays its built-in table, and saving keeps the entry
/// (module-data.md, Built-in tables only).
#[test]
fn a_file_in_a_slot_of_built_in_tables_is_kept_and_told() {
    let entry = "\"table\": Buffer(file: \"a.audio/pad.flac\")";
    let text = format!("Patch(version: 1, modules: [(id: 4, kind: \"core.osc.wavetable@1\", data: {{{entry}}})])");
    let mut patch = Patch::from_ron(&text).unwrap();
    let issues = patch.fit_data(&registry());
    assert_eq!(
        issues[0].to_string(),
        "Wavetable \"Table\": this version loads no audio file here until audio files can state their rights. \
         It plays its built-in table, and saving keeps the file's name"
    );
    let kept = through_the_graph(&patch);
    assert!(kept.to_ron().unwrap().contains(entry), "{}", kept.to_ron().unwrap());
}

/// One message says the first three and how many more there are. What was cut
/// comes first. A module is called by the label it was given.
#[test]
fn many_issues_are_one_message() {
    let module = |id: u32, label: &str, entry: &str| {
        format!("(id: {id}, label: Some(\"{label}\"), kind: \"test.sequence@1\", data: {{\"pattern\": {entry}}})")
    };
    let mut modules = vec![module(1, "Odd", "Pattern(lanes: [Colours(list: [1])])")];
    modules.extend((2..6).map(|id| module(id, &format!("Bass {id}"), "Pattern(lanes: [Steps(on: [16])])")));
    let patch = Patch::from_ron(&format!("Patch(version: 1, modules: [{}])", modules.join(", "))).unwrap();
    let (_, warnings) = load(&patch);
    let told = warnings.iter().find(|w| matches!(w, LoadWarning::Data { .. })).unwrap();
    assert_eq!(
        told.to_string(),
        "Bass 2 \"Steps\": 1 step was left out; Bass 3 \"Steps\": 1 step was left out; \
         Bass 4 \"Steps\": 1 step was left out; and 2 more. Saving the patch loses what did not fit."
    );
}

/// A chord of a name or a shape that this build does not know is silent, and is
/// written as it was. The player is told.
#[test]
fn unknown_chords_stay() {
    let chord = "Chord(root: Name(\"H\"), shape: \"power\", inversion: 9)";
    let entries = format!("\"pattern\": Pattern(lanes: [Steps(), Steps(), Steps(), Chords(chords: {{3: {chord}}})])");
    assert!(written(&entries).contains(chord));
    assert_eq!(
        messages(&entries),
        ["Test Sequence \"Steps\": 1 chord is not known to this version and is played as a Continue step"]
    );
    // Also when the same pattern is cut.
    assert_eq!(
        messages(&entries.replacen("Steps()", "Steps(on: [16])", 1)),
        ["Test Sequence \"Steps\": 1 step was left out; \
          Test Sequence \"Steps\": 1 chord is not known to this version and is played as a Continue step. \
          Saving the patch loses what did not fit."]
    );
    let known = "Chord(root: Name(\"Cb\"), shape: \"scale7\")";
    assert_eq!(messages(&entries.replace(chord, known)), [""; 0]);
    let entry = pattern(&entries).chord(3, 3).unwrap();
    assert!(entry.is_unknown());
    assert_eq!(entry.chord().unwrap().shape.notes(), None);
}

/// A module this build does not have, and a slot it does not have, get their
/// text back uncut, with its comments.
#[test]
fn an_unknown_module_keeps_its_text() {
    let text = "Pattern( lanes: [ /* mine */ Steps(on: [0, 900]) ] )";
    let patch = Patch::from_ron(&format!(
        "Patch(version: 1, modules: [(id: 1, kind: \"future.thing@2\", data: {{\"x\": {text}}}), \
         (id: 4, kind: \"test.sequence@1\", data: {{\"later\": {text}}})])"
    ))
    .unwrap();
    let (_, warnings) = load(&patch);
    assert!(!warnings.iter().any(|w| matches!(w, LoadWarning::Data { .. })));
    let mut again = patch.clone();
    for _ in 0..3 {
        again = through_the_graph(&again);
        assert_eq!(again.modules[..2], patch.modules[..2]);
        let saved = again.to_ron().unwrap();
        assert_eq!(saved.matches(text).count(), 2, "{saved}");
        again = Patch::from_ron(&saved).unwrap();
    }
    assert_eq!(patch.data_len(), 0, "this build knows the kind");
    // Text that is too long to keep is written as what was read of it, and the
    // player is told.
    let long = format!("Pattern(lanes: [Steps(on: [0, 900 /*{}*/])])", "x".repeat(MAX_RAW_DATA));
    let patch = Patch::from_ron(&format!(
        "Patch(version: 1, modules: [(id: 1, kind: \"future.thing@2\", data: {{\"x\": {long}}})])"
    ))
    .unwrap();
    let (_, warnings) = load(&patch);
    let said = "future.thing@2 \"x\": 1 step was left out. Saving the patch loses what did not fit.";
    assert!(warnings.iter().any(|w| w.to_string() == said), "{warnings:?}");
    assert!(through_the_graph(&patch).to_ron().unwrap().contains("Steps(on: [0]),"));
}

/// A part that a slot holds, and a module in a sub-patch, are cut when the
/// patch opens, with a message, and the next save writes what was kept.
#[test]
fn held_parts_and_sub_patches_are_cut_too() {
    let data = || {
        let text = "Pattern(lanes: [Steps(on: [0, 16])])";
        BTreeMap::from([("pattern".to_string(), PatchData::from_text(text))])
    };
    let mut slot = PatchModule::new(7, crate::SLOT_KIND);
    slot.slot = Some(Slot {
        role: "core.role.source@1".into(),
        part: None,
        held: BTreeMap::from([(
            PartKey::Module(test_modules::SEQUENCE.kind()),
            Held {
                data: data(),
                ..Held::default()
            },
        )]),
        values: BTreeMap::new(),
    });
    let mut module = PatchModule::new(4, "test.sequence@1");
    module.data = data();
    let mut definition = SubPatch::new("Voice");
    definition.modules = vec![module];
    let mut tile = PatchModule::new(1, crate::SUBPATCH_KIND);
    tile.subpatch = Some("voice".into());
    let mut patch = Patch::new("Song");
    patch.modules = vec![tile, slot];
    patch.subpatches.insert("voice".into(), definition);

    let prepared = patch.prepare(registry(), kudelma_core::EngineConfig::default(), None);
    let prepared = prepared.unwrap();
    let said: Vec<String> = prepared.notes.iter().map(ToString::to_string).collect();
    let message = "Test Sequence \"Steps\": 1 step was left out; \
                   Test Sequence \"Steps\" in sub-patch \"Voice\": 1 step was left out. \
                   Saving the patch loses what did not fit.";
    assert!(said.iter().any(|note| note == message), "{said:?}");
    let layout = |_| Default::default();
    let saved = prepared.hierarchy.unflatten(prepared.parts.controller.graph(), layout);
    let saved = saved.to_ron().unwrap();
    assert_eq!(saved.matches("Steps(on: [0]),").count(), 2, "{saved}");
    assert!(!saved.contains("16"), "{saved}");
}

/// Copies of a module read one allocation, at every level.
#[test]
fn one_value_is_shared() {
    let curve = Curve::new(
        vec![
            kudelma_core::CurvePoint::new(0.0, 0.5),
            kudelma_core::CurvePoint::new(1.0, 0.5),
        ],
        [],
    )
    .0;
    let curve = Arc::new(curve);
    let mut patch = sequence("");
    let value = SlotData::Curve(Arc::clone(&curve));
    let index = data_index!(test_modules::SEQUENCE, "curve");
    let spec = &test_modules::SEQUENCE.data[index];
    let entry = PatchData::from_slot(&value, spec).unwrap();
    patch.modules[0].data.insert("curve".into(), entry);
    let (parts, _) = load(&through_the_graph(&patch));
    let node = parts.controller.graph().node(ModuleId(4)).unwrap();
    let Some(SlotData::Curve(held)) = node.data(index) else {
        panic!()
    };
    assert!(Arc::ptr_eq(held, &curve));
}

/// Data this build knows is never dropped for being too much, so a patch that
/// was saved opens whole: far more than 4 MB of it, beside unknown data that
/// fills those 4 MB.
#[test]
fn known_data_has_no_limit_of_its_own() {
    let comment = "x".repeat(MAX_RAW_DATA - 100);
    let data = format!("Pattern(lanes: [Steps(on: [1]) /*{comment}*/])");
    let modules: Vec<String> = (1..=40)
        .map(|id| format!("(id: {id}, kind: \"future.lanes@1\", data: {{\"p\": {data}}})"))
        .collect();
    let long = format!("Later(\"{}\")", "x".repeat(MAX_RAW_DATA - 16));
    let unknown: Vec<String> = (0..MAX_ALL_RAW_DATA / long.len())
        .map(|i| format!("\"{i}\": {long}"))
        .collect();
    let text = format!(
        "Patch(version: 1, modules: [(id: 5000, kind: \"future.thing@1\", data: {{{}}}), {}])",
        unknown.join(", "),
        modules.join(", ")
    );
    assert!(text.len() > 2 * MAX_ALL_RAW_DATA);
    let mut patch = Patch::from_ron(&text).unwrap();
    let mut kept = 0;
    patch.each_data(|_, _, entry| {
        assert!(!matches!(entry, PatchData::Refused(_)));
        kept += 1;
    });
    assert_eq!(kept, modules.len() + unknown.len());
    assert!(patch.data_len() <= MAX_ALL_RAW_DATA);
    let again = Patch::from_ron(&patch.to_ron().unwrap()).unwrap();
    assert_eq!(again.modules, {
        let mut modules = patch.modules.clone();
        modules.sort_by_key(|module| module.id);
        modules
    });
}

/// Each lane is a line of its own, at the top level and in a sub-patch.
#[test]
fn each_lane_is_a_line() {
    let text = written("\"pattern\": Pattern(lanes: [Steps(on: [1]), Steps(on: [2])])");
    assert!(text.lines().any(|line| line.trim() == "Steps(on: [1]),"), "{text}");
    assert!(text.lines().any(|line| line.trim() == "Steps(on: [2]),"), "{text}");
    // A sub-patch in the table too.
    let mut patch = through_the_graph(&sequence(
        "\"pattern\": Pattern(lanes: [Steps(on: [1]), Steps(on: [2])])",
    ));
    let mut definition = SubPatch::new("Voice");
    definition.modules = std::mem::take(&mut patch.modules);
    patch.subpatches.insert("voice".into(), definition);
    let mut instance = PatchModule::new(2, crate::SUBPATCH_KIND);
    instance.subpatch = Some("voice".into());
    patch.modules.push(instance);
    let text = patch.to_ron().unwrap();
    for lane in ["Steps(on: [1]),", "Steps(on: [2]),"] {
        assert!(text.lines().any(|line| line.trim() == lane), "{text}");
    }
}

/// A patch whose patterns need more than the room for values opens whole, plays
/// each pattern, and writes each one back.
#[test]
fn a_patch_past_the_room_for_values_opens_whole() {
    let text = "\"pattern\": Pattern(lanes: [Steps(on: [1]), Steps(on: [2])])";
    let mut patch = sequence(text);
    let mut whole = patch.clone();
    assert!(patch.fit_data_within(&registry(), 0).is_empty(), "nothing is said");
    whole.fit_data(&registry());
    let entry = |patch: &Patch| match &patch.modules[0].data["pattern"] {
        PatchData::Inline(inline) => inline.text().map(str::to_string),
        other => panic!("{other:?}"),
    };
    assert_eq!(entry(&whole), None);
    assert!(entry(&patch).is_some());
    assert_eq!(patch, whole);
    assert_eq!(patch.to_ron().unwrap(), whole.to_ron().unwrap());
    let (parts, _) = load(&patch);
    let (other, _) = load(&whole);
    let data = |parts: &kudelma_core::EngineParts| {
        let index = data_index!(test_modules::SEQUENCE, "pattern");
        parts.controller.graph().node(ModuleId(4)).unwrap().data(index).cloned()
    };
    assert_eq!(data(&parts), data(&other));
    assert!(matches!(data(&parts), Some(SlotData::Pattern(_))));
}

/// A patch with one Scale and Tuning module whose `data` map is `entries`.
fn scale_and_tuning(entries: &str) -> Patch {
    Patch::from_ron(&format!(
        "Patch(version: 1, modules: [(id: 3, kind: \"core.pitch.scale@1\", data: {{{entries}}})])"
    ))
    .unwrap()
}

/// What the player reads when a patch with a Scale and Tuning module holding
/// `entries` opens.
fn scale_messages(entries: &str) -> Vec<String> {
    let (_, warnings) = load(&scale_and_tuning(entries));
    let told = warnings
        .iter()
        .filter(|warning| warning.level() == crate::LoadLevel::Warning);
    told.map(ToString::to_string).collect()
}

/// The imported tuning the Scale and Tuning module holds after `entries` load.
fn imported_of(entries: &str) -> Option<Arc<kudelma_core::ImportedTuning>> {
    let (parts, _) = load(&scale_and_tuning(entries));
    let node = parts.controller.graph().node(ModuleId(3)).unwrap();
    let index = data!(pitch::SCALE, "tuning").index();
    node.data(index).unwrap().tuning().cloned()
}

/// The message of a tuning that could not be read.
const TUNING_REFUSED: &str = "Scale and Tuning \"Tuning file\": the imported tuning could not be read, so 12 equal plays. Saving the patch loses what did not fit.";

/// An imported tuning comes back through a patch file as it was, on one
/// line, with its pitches as the Scala file wrote them, and reading the text
/// again gives the same text.
#[test]
fn a_tuning_survives_the_file() {
    let tuning = r#"Tuning(name: "Just \"5\"", pitches: ["16/15", "9/8", "6/5", "5/4", "4/3", "45/32", "3/2", "8/5", "5/3", "9/5", "15/8", "2/1"])"#;
    let entries = format!("\"tuning\": {tuning}");
    let text = through_the_graph(&scale_and_tuning(&entries)).to_ron().unwrap();
    assert!(text.contains(&format!("\"tuning\": {tuning}")), "{text}");
    let again = Patch::from_ron(&text).unwrap();
    assert_eq!(through_the_graph(&again).to_ron().unwrap(), text);
    assert_eq!(again.to_ron().unwrap(), text);
    assert_eq!(scale_messages(&entries), [""; 0]);
    let imported = imported_of(&entries).expect("a tuning");
    assert_eq!(imported.name(), "Just \"5\"");
    assert_eq!(imported.tuning(), kudelma_core::scale::BuiltIn::Just5Limit.tuning());
}

/// A slot with no tuning is not written.
#[test]
fn no_tuning_is_not_written() {
    let text = through_the_graph(&scale_and_tuning("")).to_ron().unwrap();
    assert!(!text.contains("\"tuning\":"), "{text}");
}

/// A tuning that does not read loads empty, so 12 equal plays, and says it
/// could not be read: a tuning cannot be cut to fit, as a pattern is. Saving
/// leaves it out.
#[test]
fn a_bad_tuning_loads_empty_with_a_message() {
    let many = (1..=65).map(|k| format!("\"{k}.0\"")).collect::<Vec<_>>().join(", ");
    for tuning in [
        r#"Tuning(name: "x", pitches: ["5/4", "abc", "2/1"])"#.to_string(),
        r#"Tuning(name: "x", pitches: ["5/4", "9/8", "2/1"])"#.to_string(),
        r#"Tuning(name: "x", pitches: ["1/0"])"#.to_string(),
        r#"Tuning(name: "x", pitches: [])"#.to_string(),
        r#"Tuning(name: "x")"#.to_string(),
        r#"Tuning(name: "x", pitches: ["0.0000001"])"#.to_string(),
        format!("Tuning(name: \"x\", pitches: [{many}])"),
        // One character past the longest pitch, and far past it.
        format!("Tuning(name: \"x\", pitches: [\"{}2/1\"])", "0".repeat(62)),
        format!("Tuning(name: \"x\", pitches: [\"{}\"])", "1".repeat(100_000)),
    ] {
        let entries = format!("\"tuning\": {tuning}");
        assert_eq!(scale_messages(&entries), [TUNING_REFUSED], "{tuning}");
        assert_eq!(imported_of(&entries), None, "{tuning}");
        let text = through_the_graph(&scale_and_tuning(&entries)).to_ron().unwrap();
        assert!(!text.contains("\"tuning\":"), "{text}");
    }
}

/// A long name is cut to 80 characters as it is read, with no message, and
/// a name loses its hidden characters. A pitch of the longest length reads.
#[test]
fn a_long_tuning_name_is_cut() {
    let name = "n".repeat(100_000);
    let entries = format!("\"tuning\": Tuning(name: \"{name}\", pitches: [\"2/1\"])");
    let imported = imported_of(&entries).expect("a tuning");
    assert_eq!(imported.name(), "n".repeat(kudelma_core::ImportedTuning::MAX_NAME));
    assert_eq!(scale_messages(&entries), [""; 0]);

    let entries = "\"tuning\": Tuning(name: \"Werck\u{202e}meister\", pitches: [\"2/1\"])";
    assert_eq!(imported_of(entries).expect("a tuning").name(), "Werckmeister");

    let longest = format!("{}2/1", "0".repeat(61));
    assert_eq!(longest.len(), kudelma_core::ImportedTuning::MAX_PITCH_CHARS);
    let entries = format!("\"tuning\": Tuning(name: \"x\", pitches: [\"{longest}\"])");
    assert_eq!(imported_of(&entries).expect("a tuning").pitches(), [longest]);
}

/// Text comes back through its written form as it was, quotes, backslashes and
/// line breaks included.
#[test]
fn text_survives_its_written_form() {
    let typed = "drums \"left\" \\\n% 2 ü";
    let text = write::text_of(&SlotData::Text(Arc::from(typed)));
    assert!(text.starts_with("Text(\""), "{text}");
    let read = inline(&text);
    assert_eq!(read.value(), SlotData::Text(Arc::from(typed)), "{text}");
    assert!(cut_of(&read).is_nothing());
}

/// Text past what any text slot holds is cut while it is read, and what was
/// left out is counted in characters.
#[test]
fn long_text_is_cut_while_it_is_read() {
    let long = "é".repeat(kudelma_core::MAX_TEXT_CHARS + 10);
    let read = inline(&format!("Text(\"{long}\")"));
    assert_eq!(cut_of(&read).characters, 10);
    let SlotData::Text(kept) = read.value() else { panic!() };
    assert_eq!(kept.chars().count(), kudelma_core::MAX_TEXT_CHARS);
}

/// The smooth points of a curve survive the file, and a file without the word
/// has none. A number that names no point is told.
#[test]
fn smooth_points_survive_the_file() {
    let text = "Curve(points: [(0.0, 0.0, 0.0), (0.5, 1.0, -0.3), (1.0, 0.25, 0.0)], smooth: [1, 2])";
    let read = inline(text);
    let SlotData::Curve(curve) = read.value() else {
        panic!("a curve")
    };
    assert_eq!([0, 1, 2].map(|point| curve.points()[point].smooth), [false, true, true]);
    assert_eq!(write::text_of(&SlotData::Curve(curve.clone())), text);
    assert!(read.value_and_cut().1.is_nothing());
    let lost = inline("Curve(points: [(0.0, 0.0, 0.0), (1.0, 0.5, 0.0)], smooth: [-1, 2])");
    assert_eq!(lost.value_and_cut().1.limited, 2);
}

/// The file says so when a player unpinned the ends, and a file without the
/// word holds ends that a slot may pin.
#[test]
fn unpinned_ends_survive_the_file() {
    let text = "Curve(points: [(0.0, 0.0, 0.0), (0.5, 1.0, 0.0), (1.0, 0.0, 0.0)], pinned: false)";
    let SlotData::Curve(curve) = inline(text).value() else {
        panic!("a curve")
    };
    assert!(curve.is_unpinned());
    assert_eq!(write::text_of(&SlotData::Curve(curve.clone())), text);
    for plain in [text.replace(", pinned: false", ""), text.replace("false", "true")] {
        let SlotData::Curve(curve) = inline(&plain).value() else {
            panic!("a curve")
        };
        assert!(!curve.is_unpinned(), "{plain}");
    }
}
