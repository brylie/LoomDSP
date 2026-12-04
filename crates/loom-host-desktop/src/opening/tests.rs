use super::*;
use crate::audio_file::FileFacts;
use crate::patch_file::FolderLibrary;
use loom_codecs::flac::{Format, Writer};
use loom_core::{ModuleId, SlotData};
use loom_test::TempDir;
use std::fs;

/// The engine's rate, which is also that of the files.
const RATE: f32 = 8_000.0;
/// Frames of a whole `test.data` slot.
const FULL: usize = 16_000;

/// The built-in modules and the test ones.
fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    loom_modules::register_all(&mut registry).unwrap();
    loom_modules::test_modules::register(&mut registry).unwrap();
    Arc::new(registry)
}

/// A FLAC file of 16 bits with this many mono frames of a ramp.
fn flac(frames: usize) -> Vec<u8> {
    let format = Format {
        sample_rate: RATE as u32,
        channels: 1,
        bits: 16,
    };
    let mut writer = Writer::new(format).unwrap();
    let ramp: Vec<i32> = (0..frames as i32).map(|frame| frame % 30_000).collect();
    writer.write(&[&ramp]).unwrap();
    writer.finish().unwrap()
}

/// Modules `test.data`, numbered from 1, that name these files.
fn modules(files: &[&str]) -> String {
    let module = |(index, file): (usize, &&str)| {
        let id = index + 1;
        format!("(id: {id}, kind: \"test.data@1\", data: {{\"audio\": Buffer(file: \"{file}\")}})")
    };
    let modules: Vec<String> = files.iter().enumerate().map(module).collect();
    format!("modules: [{}]", modules.join(", "))
}

/// A folder with patches and a library.
struct Home(TempDir);

impl Home {
    fn new() -> Self {
        let dir = TempDir::new("opening");
        fs::create_dir(dir.path().join("lib")).unwrap();
        Self(dir)
    }

    /// Where `file` is.
    fn path(&self, file: &str) -> PathBuf {
        self.0.path().join(file)
    }

    /// Writes an audio file with this many frames.
    fn audio(&self, file: &str, frames: usize) -> u64 {
        let path = self.path(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let bytes = flac(frames);
        fs::write(path, &bytes).unwrap();
        bytes.len() as u64
    }

    /// Writes a patch file.
    fn patch(&self, file: &str, text: &str) {
        fs::write(self.path(file), format!("Patch(version: 1, {text})")).unwrap();
    }

    /// Writes a patch that names these files.
    fn song(&self, files: &[&str]) {
        self.patch("Song.ron", &modules(files));
    }

    /// Writes a library item with one file of this many frames. Its stored copy in a
    /// patch has a file of `stored` frames.
    fn item(&self, name: &str, frames: usize, stored: usize) -> String {
        let file = format!("{name}.audio/a.flac");
        self.audio(&format!("lib/{file}"), frames);
        self.audio(&format!("Song.audio/{name}.flac"), stored);
        self.patch(
            &format!("lib/{name}.ron"),
            &format!("metadata: Metadata(name: \"{name}\"), {}", modules(&[&file])),
        );
        let copy = modules(&[&format!("Song.audio/{name}.flac")]);
        format!("\"{name}\": SubPatch(metadata: Metadata(name: \"{name}\"), library: Some(\"{name}.ron\"), {copy})")
    }

    /// Writes a patch with these stored copies.
    fn linked(&self, copies: &[(&str, String)]) {
        let tiles: Vec<String> = copies
            .iter()
            .enumerate()
            .map(|(index, (name, _))| {
                let id = index + 1;
                format!("(id: {id}, kind: \"loom.struct.subpatch@1\", subpatch: Some(\"{name}\"))")
            })
            .collect();
        let copies: Vec<&str> = copies.iter().map(|(_, copy)| &**copy).collect();
        let text = format!("subpatches: {{{}}}, modules: [{}]", copies.join(", "), tiles.join(", "));
        self.patch("Song.ron", &text);
    }

    /// Reads the patch.
    fn read(&self) -> ReadPatch {
        let library = FolderLibrary { root: self.path("lib") };
        ReadPatch::file(&self.path("Song.ron"), Some(&library)).unwrap()
    }

    /// Reads the patch, with these limits.
    fn limited(&self, limits: Limits) -> ReadPatch {
        ReadPatch { limits, ..self.read() }
    }
}

/// The limits of every patch, but for the length.
fn longest(frames: usize) -> Limits {
    Limits {
        micros: frames as u64 * 125,
        ..Limits::PATCH
    }
}

/// Opens it, with a yes to what is asked.
fn unasked(decided: Decision) -> Box<Opening> {
    match decided {
        Decision::Open(opening) => opening,
        Decision::Ask(asked) => Box::new(asked.yes()),
    }
}

/// What is asked about a patch, or nothing.
fn asked(decided: Result<Decision, Limit>) -> Option<Needs> {
    match decided.unwrap() {
        Decision::Open(_) => None,
        Decision::Ask(asked) => Some(*asked.needs()),
    }
}

/// What opening it said, but for the Transport that each of them lacks.
fn notes(opened: &PreparedPatch) -> Vec<LoadWarning> {
    let mut notes = opened.notes.clone();
    notes.retain(|note| !matches!(note, LoadWarning::TransportAdded { .. }));
    notes
}

/// The frames that each module plays, once the patch is open, and what was said.
fn played(opening: Box<Opening>, rate: f32) -> (Vec<usize>, Vec<String>) {
    let config = EngineConfig::with_sample_rate(rate);
    let (mut opened, store) = opening.prepare(registry(), config).unwrap();
    let mut texts: Vec<String> = notes(&opened).iter().map(ToString::to_string).collect();
    let controller = &mut opened.parts.controller;
    texts.extend(store.load_all(controller, &opened.hierarchy));
    let nodes = controller.graph().nodes();
    let frames = nodes.filter_map(|(_, node)| Some(node.data(0)?.buffer().map_or(0, |buffer| buffer.frames())));
    (frames.collect(), texts)
}

/// A patch with little audio opens with no question. At an asking point there is
/// none either, and past it there is.
#[test]
fn large_audio_is_asked_about() {
    let home = Home::new();
    let size = home.audio("Song.audio/a.flac", FULL);
    home.song(&["Song.audio/a.flac", "Song.audio/a.flac"]);
    let ask = |ask_files: u64, ask_memory: u64| {
        let limits = Limits {
            ask_files,
            ask_memory,
            ..Limits::PATCH
        };
        asked(home.limited(limits).look_now().decide(&registry(), RATE, None))
    };
    let memory = 2 * FULL as u64 * 4;
    assert_eq!(ask(2 * size, memory), None);
    let needs = ask(2 * size - 1, memory).unwrap();
    let of_memory = ask(2 * size, memory - 1).unwrap();
    assert_eq!((needs.amounts, needs.silent), (of_memory.amounts, of_memory.silent));
    assert_eq!((needs.amounts.files, needs.amounts.originals), (2 * size, memory));
    assert_eq!((needs.amounts.places, needs.silent), (2, 0));
    assert_eq!(asked(home.read().look_now().decide(&registry(), RATE, None)), None);
}

/// A patch past a hard limit does not open, whatever the player would say. A tiny
/// file that states hours is past the length.
#[test]
fn a_hard_limit_has_no_question() {
    let home = Home::new();
    home.audio("Song.audio/a.flac", FULL);
    home.song(&["Song.audio/a.flac"]);
    let decide = |limits: Limits| {
        let decided = home.limited(limits).look_now().decide(&registry(), RATE, None);
        decided.map(drop)
    };
    assert_eq!(decide(longest(FULL)), Ok(()));
    assert_eq!(decide(longest(FULL - 1)), Err(Limit::Length));
    let of = |files, originals, places| Limits {
        files,
        originals,
        places,
        ..Limits::PATCH
    };
    let most = Limits::PATCH;
    assert_eq!(decide(of(1, most.originals, most.places)), Err(Limit::Files));
    assert_eq!(decide(of(most.files, 63_999, most.places)), Err(Limit::Memory));
    assert_eq!(decide(of(most.files, most.originals, 0)), Err(Limit::Places));
}

/// Audio that has no room at this rate is asked about and stays silent, in the order
/// of the places. The rest plays, and a lower rate brings all of it.
#[test]
fn audio_without_room_is_silent() {
    let home = Home::new();
    home.audio("Song.audio/a.flac", FULL);
    home.audio("Song.audio/b.flac", 8_000);
    home.song(&["Song.audio/b.flac", "Song.audio/a.flac", "Song.audio/b.flac"]);
    let limits = Limits {
        // Two seconds at 16 kHz.
        converted: 32_000 * 4,
        ..Limits::PATCH
    };
    let decide = |rate| home.limited(limits).look_now().decide(&registry(), rate, None);
    assert_eq!(asked(decide(RATE)), None);
    let needs = asked(decide(16_000.0)).unwrap();
    assert_eq!((needs.silent, needs.rate), (1, 16_000.0));
    let (frames, texts) = played(unasked(decide(16_000.0).unwrap()), 16_000.0);
    assert_eq!(frames, [16_000, 0, 16_000]);
    assert_eq!(texts.len(), 1);
    assert!(
        texts[0].starts_with("Could not convert the audio of \"Test Data\" for 16 kHz"),
        "{texts:?}"
    );
    let (frames, texts) = played(unasked(decide(RATE).unwrap()), RATE);
    assert_eq!((frames, texts), (vec![8_000, FULL, 8_000], vec![]));
}

/// Another rate counts again without a file. A yes holds for as much, and the player
/// is asked again only when more is silent.
#[test]
fn a_yes_is_for_what_was_asked() {
    let home = Home::new();
    home.audio("Song.audio/a.flac", FULL);
    home.audio("Song.audio/b.flac", FULL);
    home.song(&["Song.audio/a.flac", "Song.audio/b.flac"]);
    let limits = Limits {
        converted: 32_000 * 4,
        ..Limits::PATCH
    };
    let looked = home.limited(limits).look_now();
    fs::remove_dir_all(home.path("Song.audio")).unwrap();
    let Decision::Ask(asks) = looked.decide(&registry(), 16_000.0, None).unwrap() else {
        panic!("one of them is silent");
    };
    let opening = asks.yes();
    assert_eq!(opening.rate(), 16_000.0);
    // As much again, and less.
    let Decision::Open(opening) = opening.again(&registry(), 16_000.0, None).unwrap() else {
        panic!("asked twice");
    };
    let Decision::Open(opening) = opening.again(&registry(), RATE, None).unwrap() else {
        panic!("nothing is silent");
    };
    let more = opening.again(&registry(), 32_000.0, None);
    assert_eq!(asked(more).unwrap().silent, 2);
}

/// Nothing is read again after the look: not the patch, not the items it links, and
/// no audio that came up since.
#[test]
fn what_was_read_is_what_opens() {
    let home = Home::new();
    let copy = home.item("Choir", 8_000, 4_000);
    home.linked(&[("Choir", copy)]);
    let opening = home
        .read()
        .look_now()
        .open_now(&registry(), RATE, Consent::LargeAudio)
        .unwrap();
    home.patch("Song.ron", &modules(&["Song.audio/Choir.flac"; 3]));
    home.patch("lib/Choir.ron", &modules(&["Choir.audio/a.flac"; 5]));
    assert_eq!(opening.file(), Some(&*home.path("Song.ron")));
    assert_eq!(played(opening, RATE).0, [8_000]);

    // Missing at the look, and there at the load.
    home.song(&["Song.audio/late.flac"]);
    let opening = home
        .read()
        .look_now()
        .open_now(&registry(), RATE, Consent::LargeAudio)
        .unwrap();
    home.audio("Song.audio/late.flac", 100);
    let (frames, texts) = played(opening, RATE);
    assert_eq!(frames, [0]);
    assert!(texts[0].starts_with("Missing audio"), "{texts:?}");

    // There at the look, and another one at the load.
    let opening = home
        .read()
        .look_now()
        .open_now(&registry(), RATE, Consent::LargeAudio)
        .unwrap();
    home.audio("Song.audio/late.flac", 99);
    let (frames, texts) = played(opening, RATE);
    assert_eq!(frames, [0]);
    assert_eq!(texts.len(), 1);
}

/// A linked item counts as the larger of its own and its stored copy, for each amount.
#[test]
fn a_linked_item_counts_as_the_larger() {
    for (own, stored) in [(8_000, 4_000), (4_000, 8_000)] {
        let home = Home::new();
        let copy = home.item("Choir", own, stored);
        home.linked(&[("Choir", copy)]);
        let limits = Limits {
            ask_files: 0,
            ..Limits::PATCH
        };
        let needs = asked(home.limited(limits).look_now().decide(&registry(), RATE, None)).unwrap();
        assert_eq!(needs.amounts.micros, 1_000_000);
        assert_eq!(needs.amounts.originals, 32_000);
        assert_eq!(needs.amounts.files, flac(8_000).len() as u64);
        assert_eq!(needs.amounts.places, 1);
    }
}

/// An item that grew past a hard limit is not taken, and the patch opens with its
/// stored copy. Of two of which one fits, the first in the patch is taken.
#[test]
fn an_item_that_grew_keeps_the_stored_copy() {
    let home = Home::new();
    let alto = home.item("Alto", 10_000, 4_000);
    let bass = home.item("Bass", 10_000, 4_000);
    home.linked(&[("Alto", alto), ("Bass", bass)]);
    let open = |limits: Limits| {
        let opening = home
            .limited(limits)
            .look_now()
            .open_now(&registry(), RATE, Consent::LargeAudio);
        let (frames, texts) = played(opening.unwrap(), RATE);
        (
            frames,
            texts.iter().filter(|text| text.contains("too much audio")).count(),
        )
    };
    let told = LoadWarning::LibraryTooMuchAudio { name: "Bass".into() };
    assert_eq!(
        told.to_string(),
        "\"Bass\" in the library now has too much audio for this patch, so the patch keeps its own copy."
    );
    assert_eq!(open(longest(20_000)), (vec![10_000, 10_000], 0));
    assert_eq!(open(longest(19_999)), (vec![10_000, 4_000], 1));
    assert_eq!(open(longest(8_000)), (vec![4_000, 4_000], 2));
    // The stored copies alone are past it.
    let decided = home.limited(longest(7_999)).look_now().decide(&registry(), RATE, None);
    assert_eq!(decided.map(drop), Err(Limit::Length));
}

/// An item whose audio is not whole is not taken. The check runs once, on what was
/// read, and a patch that links none needs none.
#[test]
fn items_are_checked_before_they_are_taken() {
    let home = Home::new();
    let copy = home.item("Choir", 8_000, 4_000);
    home.linked(&[("Choir", copy)]);
    let file = home.path("lib/Choir.audio/a.flac");
    let mut bytes = fs::read(&file).unwrap();
    let end = bytes.len() - 1;
    bytes[end] ^= 1;
    fs::write(&file, bytes).unwrap();
    let looked = home.read().look_now();
    let opening = unasked(looked.clone().decide(&registry(), RATE, None).unwrap());
    assert!(opening.needs_check());
    let found = WholeAudio::default();
    opening
        .check()
        .run(AudioCheck::filling(found.clone(), || false), &registry());
    assert_eq!(found.get(&home.path("lib"), "Choir.audio/a.flac"), Some(false));
    let opening = unasked(opening.again(&registry(), RATE, Some(found)).unwrap());
    assert!(!opening.needs_check());
    let (frames, texts) = played(opening, RATE);
    assert_eq!(frames, [4_000]);
    assert!(texts[0].contains("is missing or damaged"), "{texts:?}");
    // What was not checked in time is not taken.
    let opening = looked
        .open(&registry(), RATE, Consent::Refuse, |_| WholeAudio::default())
        .unwrap();
    assert_eq!(played(opening, RATE).0, [4_000]);

    home.song(&["Song.audio/Choir.flac"]);
    let opening = unasked(home.read().look_now().decide(&registry(), RATE, None).unwrap());
    assert!(!opening.needs_check());
}

/// A patch in which one item is taken and one is not can need more than the one with
/// every item and the one with every stored copy. Then the player is asked again, after
/// the check that shows it.
#[test]
fn a_mix_that_needs_more_is_asked_about() {
    let home = Home::new();
    let alto = home.item("Alto", 10_000, 4_000);
    let bass = home.item("Bass", 4_000, 10_000);
    home.linked(&[("Alto", alto), ("Bass", bass)]);
    // At this rate, each frame takes 8 bytes. Both long ones have no room together.
    let limits = Limits {
        ask_files: 0,
        converted: 14_000 * 8,
        ..Limits::PATCH
    };
    let decided = home.limited(limits).look_now().decide(&registry(), 16_000.0, None);
    let Decision::Ask(asks) = decided.unwrap() else {
        panic!("large");
    };
    let needs = *asks.needs();
    assert_eq!((needs.silent, needs.amounts.converted), (0, 14_000 * 8));
    assert_eq!(needs.amounts.micros, 20_000 * 125);
    let opening = asks.yes();
    let after = |damaged: &str, opening: Box<Opening>| {
        let found = WholeAudio::default();
        fs::rename(home.path(damaged), home.path("away.flac")).unwrap();
        let check = AudioCheck::filling(found.clone(), || false);
        opening.check().run(check, &registry());
        fs::rename(home.path("away.flac"), home.path(damaged)).unwrap();
        asked(opening.again(&registry(), 16_000.0, Some(found)))
    };
    // Alto is taken, and Bass stays as it was stored.
    let again = after("lib/Bass.audio/a.flac", Box::new(opening)).unwrap();
    assert_eq!(again.silent, 1);
    // The other way round, both are short, and there is nothing more to ask.
    let decided = home.limited(limits).look_now().decide(&registry(), 16_000.0, None);
    let Decision::Ask(asks) = decided.unwrap() else {
        panic!("large");
    };
    assert_eq!(after("lib/Alto.audio/a.flac", Box::new(asks.yes())), None);
}

/// A nested sub-patch that two stored copies use, in a patch written by hand, counts
/// once, and stays counted when the items that replace them bring their own. So the
/// count is never too little.
#[test]
fn a_nested_copy_that_two_use_counts_never_too_little() {
    let home = Home::new();
    home.audio("Song.audio/shared.flac", 6_000);
    let copy = |name: &str| {
        // The item has in one file what the copy has nested.
        let file = format!("{name}.audio/a.flac");
        home.audio(&format!("lib/{file}"), 6_000);
        home.patch(
            &format!("lib/{name}.ron"),
            &format!("metadata: Metadata(name: \"{name}\"), {}", modules(&[&file])),
        );
        let tile = "modules: [(id: 1, kind: \"loom.struct.subpatch@1\", subpatch: Some(\"shared\"))]";
        format!("\"{name}\": SubPatch(metadata: Metadata(name: \"{name}\"), library: Some(\"{name}.ron\"), {tile})")
    };
    let shared = format!(
        "\"shared\": SubPatch(metadata: Metadata(name: \"Shared\"), {})",
        modules(&["Song.audio/shared.flac"])
    );
    let text = format!(
        "subpatches: {{{}, {}, {shared}}}, modules: [\
         (id: 1, kind: \"loom.struct.subpatch@1\", subpatch: Some(\"Alto\")), \
         (id: 2, kind: \"loom.struct.subpatch@1\", subpatch: Some(\"Bass\"))]",
        copy("Alto"),
        copy("Bass")
    );
    home.patch("Song.ron", &text);
    let limits = Limits {
        ask_files: 0,
        ..Limits::PATCH
    };
    let needs = asked(home.limited(limits).look_now().decide(&registry(), RATE, None)).unwrap();
    assert_eq!((needs.amounts.micros, needs.amounts.places), (18_000 * 125, 3));
    let opening = home
        .read()
        .look_now()
        .open_now(&registry(), RATE, Consent::LargeAudio)
        .unwrap();
    assert_eq!(played(opening, RATE).0, [6_000, 6_000]);

    // One is taken. The other keeps the stored copy, with what is nested in it.
    let opening = home
        .limited(longest(12_000))
        .look_now()
        .open_now(&registry(), RATE, Consent::LargeAudio);
    let (frames, texts) = played(opening.unwrap(), RATE);
    assert_eq!(frames, [6_000, 6_000]);
    assert!(texts.iter().any(|text| text.contains("too much audio")), "{texts:?}");
    // With none of them it is as it was written, with one sub-patch in two tiles.
    let opening = home
        .limited(longest(6_000))
        .look_now()
        .open_now(&registry(), RATE, Consent::LargeAudio);
    let config = EngineConfig::with_sample_rate(RATE);
    let refused = opening.unwrap().prepare(registry(), config).map(drop);
    assert!(refused.unwrap_err().to_string().contains("shared"));
}

/// After a check, the player is asked again only when an amount is larger.
#[test]
fn a_check_asks_again_only_for_more() {
    let home = Home::new();
    let alto = home.item("Alto", 10_000, 4_000);
    let bass = home.item("Bass", 12_000, 4_000);
    home.linked(&[("Alto", alto), ("Bass", bass)]);
    let limits = Limits {
        ask_files: 0,
        ..longest(17_000)
    };
    let after = |damaged: &str| {
        let Decision::Ask(asks) = home.limited(limits).look_now().decide(&registry(), RATE, None).unwrap() else {
            panic!("large");
        };
        assert_eq!(asks.needs().amounts.micros, 14_000 * 125);
        let opening = asks.yes();
        let found = WholeAudio::default();
        fs::rename(home.path(damaged), home.path("away.flac")).unwrap();
        opening
            .check()
            .run(AudioCheck::filling(found.clone(), || false), &registry());
        fs::rename(home.path("away.flac"), home.path(damaged)).unwrap();
        asked(opening.again(&registry(), RATE, Some(found)))
    };
    // Without the first item there is room for the second, which is larger.
    assert_eq!(after("lib/Alto.audio/a.flac").unwrap().amounts.micros, 16_000 * 125);
    assert_eq!(after("lib/Bass.audio/a.flac"), None);
}

/// What is added counts with the patch it goes into. All that it would convert counts,
/// as nothing that is added is silent.
#[test]
fn what_is_added_counts_whole() {
    let home = Home::new();
    let copy = home.item("Choir", 8_000, 4_000);
    home.linked(&[("Choir", copy)]);
    let limits = Limits {
        converted: 1,
        ..longest(12_000)
    };
    let looked = home.limited(limits).look_now();
    let empty = Amounts::default();
    let added = looked.added(&registry(), 16_000.0, empty, None);
    assert!(added.needs_check && added.notes.is_empty());
    assert_eq!(added.amounts.micros, 1_000_000);
    assert_eq!(added.amounts.converted, 16_000 * 4);
    assert!(!added.looks.is_empty());
    // Beside a patch that has little room left, the stored copy comes.
    let beside = Amounts {
        micros: 6_000 * 125,
        ..empty
    };
    let added = looked.added(&registry(), 16_000.0, beside, None);
    assert_eq!(added.amounts.micros, 500_000);
    assert_eq!(added.notes.len(), 1);
    // So it does when the check found nothing whole.
    let added = looked.added(&registry(), 16_000.0, empty, Some(&WholeAudio::default()));
    assert_eq!((added.amounts.micros, added.needs_check), (500_000, false));
    assert_eq!(added.patch.subpatches.len(), 1);
}

/// A look for a time gives what a look gives. One of nothing waits for nothing.
#[test]
fn a_look_has_a_time() {
    let home = Home::new();
    home.audio("Song.audio/a.flac", FULL);
    home.song(&["Song.audio/a.flac"]);
    let looked = home.read().look_within(Duration::from_secs(60)).unwrap();
    assert!(matches!(
        looked.looks.get(home.0.path(), "Song.audio/a.flac"),
        crate::audio_file::Seen::Audio(FileFacts { frames: 16_000, .. })
    ));
    home.song(&[]);
    assert!(home.read().look_within(Duration::ZERO).is_ok());
    assert!(home.read().look_now().looks.is_empty());
}

/// A patch that follows no library keeps what it has, and reads no item.
#[test]
fn a_patch_of_no_file_follows_no_library() {
    let home = Home::new();
    let copy = home.item("Choir", 8_000, 4_000);
    home.linked(&[("Choir", copy)]);
    let patch = patch_file::load(home.path("Song.ron")).unwrap();
    let opening = ReadPatch::patch(patch)
        .look_now()
        .open_now(&registry(), RATE, Consent::LargeAudio)
        .unwrap();
    assert_eq!((opening.file(), opening.needs_check()), (None, false));
    let config = EngineConfig::with_sample_rate(RATE);
    let (mut opened, store) = opening.prepare(registry(), config).unwrap();
    let texts = store.load_all(&mut opened.parts.controller, &opened.hierarchy);
    assert!(texts.is_empty() && notes(&opened).is_empty(), "{texts:?}");
    let graph = opened.parts.controller.graph();
    let inside = graph
        .nodes()
        .find_map(|(id, node)| (node.data(0).is_some()).then_some(id));
    let value = graph.node(inside.unwrap_or(ModuleId(1))).unwrap().data(0);
    assert!(matches!(value, Some(SlotData::Buffer(buffer)) if buffer.frames() == 4_000));
}

/// A patch that names more files than it can have places is refused, and no file is
/// opened for that.
#[test]
fn more_files_than_places_are_not_looked_at() {
    let home = Home::new();
    home.song(&["Song.audio/a.flac", "Song.audio/b.flac", "Song.audio/b.flac"]);
    let limits = |places| Limits {
        places,
        ..Limits::PATCH
    };
    assert_eq!(home.limited(limits(2)).named().len(), 2);
    let read = home.limited(limits(1));
    assert!(read.named().is_empty());
    let looked = read.look_within(Duration::ZERO).unwrap();
    assert_eq!(looked.decide(&registry(), RATE, None).err(), Some(Limit::Places));
}

/// The items that a patch links are read up to a number, an amount of text, and a number
/// of audio files: the patch's own first, and then those that they link. The others
/// keep their stored copies, and one message says so.
#[test]
fn items_past_the_room_keep_their_stored_copies() {
    let home = Home::new();
    let copies = ["A", "B"].map(|name| (name, home.item(name, 8_000, 4_000)));
    home.linked(&copies);
    home.item("C", 8_000, 4_000);
    let inner = "subpatches: {\"c\": SubPatch(metadata: Metadata(name: \"C\"), library: Some(\"C.ron\"))}, \
                 modules: [(id: 1, kind: \"loom.struct.subpatch@1\", subpatch: Some(\"c\"))]";
    home.patch("lib/A.ron", &format!("metadata: Metadata(name: \"A\"), {inner}"));
    let library = FolderLibrary { root: home.path("lib") };
    let patch = patch_file::load(home.path("Song.ron")).unwrap();
    let read = |room| {
        let items = Items::of(&patch, &library, room);
        let read = items.0.iter().filter(|(_, item)| item.is_ok());
        read.map(|(path, _)| path.as_str()).collect::<Vec<_>>().join(" ")
    };
    let all = ItemRoom::PATCH;
    assert_eq!(read(all), "A.ron B.ron C.ron");
    assert_eq!(read(ItemRoom { items: 2, ..all }), "A.ron B.ron");
    assert_eq!(read(ItemRoom { items: 0, ..all }), "");
    let size = |file: &str| fs::metadata(home.path(file)).unwrap().len();
    let text = size("lib/A.ron") + size("lib/B.ron") + size("lib/C.ron");
    assert_eq!(read(ItemRoom { text, ..all }), "A.ron B.ron C.ron");
    assert_eq!(read(ItemRoom { text: text - 1, ..all }), "A.ron B.ron");
    assert_eq!(read(ItemRoom { files: 1, ..all }), "A.ron B.ron");
    // One without room hides none that has some.
    home.item("A", 8_000, 4_000);
    assert_eq!(read(ItemRoom { files: 0, ..all }), "");
    let many: Vec<String> = (0..3)
        .map(|id| {
            format!("(id: {id}, kind: \"test.data@1\", data: {{\"audio\": Buffer(file: \"A.audio/{id}.flac\")}})")
        })
        .collect();
    let many = format!("metadata: Metadata(name: \"A\"), modules: [{}]", many.join(", "));
    home.patch("lib/A.ron", &many);
    assert_eq!(read(ItemRoom { files: 3, ..all }), "A.ron");
    assert_eq!(read(ItemRoom { files: 2, ..all }), "B.ron");
    let text = size("lib/B.ron");
    assert_eq!(read(ItemRoom { text, ..all }), "B.ron");
    let large = fs::OpenOptions::new().write(true).open(home.path("lib/A.ron")).unwrap();
    large.set_len(patch_file::MAX_PATCH_BYTES + 1).unwrap();
    assert_eq!(read(ItemRoom { text, ..all }), "B.ron");
    let items = Items::of(&patch, &library, all);
    let Err(LibraryError::Unreadable(reason)) = items.read("A.ron") else {
        panic!("it is too large");
    };
    assert!(reason.ends_with("A.ron: the file is larger than 64 MB"), "{reason}");
    home.patch("lib/A.ron", &format!("metadata: Metadata(name: \"A\"), {inner}"));

    let items = Items::of(&patch, &library, ItemRoom { items: 1, ..all });
    let read = ReadPatch {
        items: Some(items),
        ..ReadPatch::patch(patch.clone())
    };
    let opening = read
        .look_now()
        .open_now(&registry(), RATE, Consent::LargeAudio)
        .unwrap();
    let (opened, _) = opening
        .prepare(registry(), EngineConfig::with_sample_rate(RATE))
        .unwrap();
    let said: Vec<String> = notes(&opened).iter().map(ToString::to_string).collect();
    let not_read = "Not read: \"C\" and 1 more library item. The patch links too many library items, or they are too large. \
                    Their stored copies are used.";
    assert_eq!(said.iter().filter(|said| *said == not_read).count(), 1, "{said:?}");
    assert!(!said.iter().any(|said| said.contains("missing")), "{said:?}");
}

mod large;
