use super::*;
use crate::audio_file::{Amounts, Limit, Limits, Load, Named, Reading, load_named, pending};
use crate::opening::ReadPatch;
use crate::patch_file::load;
use kudelma_core::{EngineConfig, EngineParts, ModuleId, OutputSafety, Registry, Scale, SlotData, data};
use kudelma_modules::test_modules;
use kudelma_patch::data::Refusal;
use kudelma_test::TempDir;
use std::fs;
use std::io::Write;

mod waits;

/// A full disk.
const FULL: AudioProblem = AudioProblem::System(io::ErrorKind::StorageFull);

/// The built-in modules and the test ones.
fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    Arc::new(registry)
}

/// A folder to save in, and the patch file in it.
fn home(name: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new("audio-folder");
    let path = dir.path().join(name);
    (dir, path)
}

/// Some audio, different for each `seed`. Its samples are rounded to 24 bits, as
/// any audio is.
fn audio(seed: f32) -> Arc<Buffer> {
    Arc::new(Buffer::new(vec![vec![seed, -seed, seed / 3.0, 0.1]], 48_000.0))
}

/// A patch with these modules as `text`, with `buffers` put in by module ID, in
/// the slot `audio`, at the top level and in every definition.
fn patch(text: &str, buffers: &[(u32, &Arc<Buffer>)]) -> Patch {
    let mut patch = Patch::from_ron(&format!("Patch(version: 1, {text})")).unwrap();
    let put = |modules: &mut Vec<PatchModule>| {
        for module in modules {
            if let Some((_, buffer)) = buffers.iter().find(|(id, _)| *id == module.id) {
                let held = kudelma_patch::data::PatchBuffer {
                    audio: Some(Arc::clone(buffer)),
                    saved: true,
                    ..Default::default()
                };
                module.data.insert("audio".into(), PatchData::Buffer(held));
            }
        }
    };
    put(&mut patch.modules);
    for definition in patch.subpatches.values_mut() {
        put(&mut definition.modules);
    }
    patch
}

/// One `test.data` with `buffer`.
fn song(buffer: &Arc<Buffer>) -> Patch {
    patch("modules: [(id: 6, kind: \"test.data@1\")]", &[(6, buffer)])
}

/// Writes a patch file, as the app does.
fn write(path: &Path) -> impl FnOnce(&Patch) -> Result<(), PatchFileError> + '_ {
    move |patch| {
        fs::write(path, patch.to_ron()?).unwrap();
        Ok(())
    }
}

/// Saves, with the store of the open patch, as the app does: the audio files are
/// made first.
fn save(store: &mut AudioStore, patch: &Patch, path: &Path) -> Saved {
    let ready = made(store, patch, path).unwrap();
    let saved = store.save_ready(patch.clone(), path, ready, write(path)).unwrap();
    let left = || names(&folder_of(path).join(folder_name(path))).into_iter();
    assert!(left().all(|name| !is_temp(&name)), "{:?}", left().collect::<Vec<_>>());
    saved
}

/// Makes the audio files of a save, and checks that nothing more is to be made.
fn made(store: &mut AudioStore, patch: &Patch, path: &Path) -> Result<Ready, WorkError> {
    let ready = match store.plan(patch.clone(), path, Ready::default()) {
        Plan::Ready(ready) => return Ok(ready),
        Plan::Work(work) => work.run(&never)?,
    };
    match store.plan(patch.clone(), path, ready) {
        Plan::Ready(ready) => Ok(ready),
        Plan::Work(work) => panic!("still to make: {work:?}"),
    }
}

/// The names in a folder, sorted.
fn names(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// The patch at `path` in an engine, with its audio, and what was said.
fn open(path: &Path) -> (EngineParts, Vec<String>) {
    open_with(path, EngineConfig::default())
}

/// [`open`], with an engine of `config`.
fn open_with(path: &Path, config: EngineConfig) -> (EngineParts, Vec<String>) {
    let looked = ReadPatch::file(path, None).unwrap().look_now();
    let opening = looked.open_now(&registry(), config.sample_rate).unwrap();
    let (mut opened, store) = opening.prepare(registry(), config).unwrap();
    let texts = store.load_all(&mut opened.parts.controller, &opened.hierarchy);
    (opened.parts, texts)
}

/// The samples in the first slot of module `id`, or nothing.
fn samples(parts: &EngineParts, id: u32) -> Vec<f32> {
    let node = parts.controller.graph().node(ModuleId(id)).unwrap();
    let buffer = node.data(0).unwrap().buffer();
    buffer.map(|buffer| buffer.channel(0).to_vec()).unwrap_or_default()
}

/// Puts every audio file that can be read into `patch`, and notes in `store`
/// where it came from, as the app does after it opened a patch.
fn open_in(store: &mut AudioStore, path: &Path) -> Patch {
    let mut patch = load(path).unwrap();
    store.opened(&patch, path);
    let mut names = Named::default();
    names.add(&patch);
    store.looks.add(&names.look(&Reading::of(&names), &|| false));
    patch.each_data(|_, _, entry| {
        let PatchData::Buffer(buffer) = entry else { return };
        let file = kudelma_core::AudioFile {
            file: buffer.file.clone(),
            frame_length: None,
            slices: Vec::new(),
            scale: buffer.scale,
            base: buffer.base.clone(),
        };
        let load = Load {
            limits: kudelma_core::BufferSpec {
                channels: 2,
                max_seconds: 2.0,
                frame_length: None,
                wavetable: false,
                files: true,
            },
            sample_rate: 48_000.0,
            room: Amounts::ALL,
            slices: Vec::new(),
            stop: &|| false,
        };
        if let Ok(loaded) = load_named(&file, &store.looks.of(&file), &load) {
            store.loaded(&loaded.buffer, &loaded.path, loaded.stamp, loaded.digest);
            buffer.audio = Some(loaded.buffer);
        }
    });
    patch
}

/// A module with a buffer saves to the folder and reloads with the same samples,
/// at any engine rate, under a name in any language. A patch without audio has
/// no folder.
#[test]
fn audio_comes_back_bit_for_bit() {
    let (dir, path) = home("Äänitys 2 (live).ron");
    let buffer = audio(0.7);
    let mut store = AudioStore::default();
    save(&mut store, &song(&buffer), &path);
    assert_eq!(names(&dir.path().join("Äänitys 2 (live).audio")), ["a-6-audio.1.flac"]);
    let (parts, texts) = open(&path);
    assert_eq!(samples(&parts, 6), buffer.channel(0));
    assert!(texts.is_empty(), "{texts:?}");
    // Saving what was opened writes nothing new, and again nothing.
    let mut store = AudioStore::default();
    let opened = open_in(&mut store, &path);
    let text = fs::read_to_string(&path).unwrap();
    save(&mut store, &opened, &path);
    save(&mut store, &opened, &path);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(names(&dir.path().join("Äänitys 2 (live).audio")), ["a-6-audio.1.flac"]);

    let plain = dir.path().join("Plain.ron");
    save(
        &mut store,
        &patch("modules: [(id: 6, kind: \"test.data@1\")]", &[]),
        &plain,
    );
    assert!(!dir.path().join("Plain.audio").exists());
}

/// A patch with exactly the most audio saves and opens whole. With one frame more it
/// does not open.
#[test]
fn a_full_patch_comes_back_whole() {
    let (_dir, path) = home("Full.ron");
    let length = 16_000;
    let buffer = Arc::new(Buffer::new(vec![vec![0.25; length]], 8_000.0));
    let text =
        "modules: [(id: 1, kind: \"test.data@1\"), (id: 2, kind: \"test.data@1\"), (id: 3, kind: \"test.data@1\")]";
    let saved = patch(text, &[(1, &buffer), (2, &buffer), (3, &buffer)]);
    save(&mut AudioStore::default(), &saved, &path);
    // Bytes of memory for originals: 4 bytes a frame.
    let decide = |originals: u64| {
        let mut read = ReadPatch::file(&path, None).unwrap();
        read.limits.originals = originals;
        read.look_now().open_now(&registry(), 8_000.0)
    };
    assert_eq!(
        decide(191_999).map(drop),
        Err(crate::opening::Refused::Limit(Limit::Memory))
    );
    let config = EngineConfig::with_sample_rate(8_000.0);
    let (mut opened, store) = decide(192_000).unwrap().prepare(registry(), config).unwrap();
    let texts = store.load_all(&mut opened.parts.controller, &opened.hierarchy);
    assert!(texts.is_empty(), "{texts:?}");
    for id in 1..=3 {
        assert_eq!(samples(&opened.parts, id).len(), length);
    }
    let more = Arc::new(Buffer::new(vec![vec![0.25; length - 1]], 8_000.0));
    let saved = patch(text, &[(1, &buffer), (2, &buffer), (3, &more)]);
    save(&mut AudioStore::default(), &saved, &path);
    assert_eq!(decide(191_996).map(drop), Ok(()));
    assert_eq!(
        decide(191_995).map(drop),
        Err(crate::opening::Refused::Limit(Limit::Memory))
    );
}

/// Audio is written at the rate it was loaded at, not the engine's, so a save
/// loses nothing.
#[test]
fn audio_is_saved_at_its_own_rate() {
    let (dir, path) = home("Song.ron");
    let (source, _) = Samples::new(vec![vec![0.25; 441]; 2], 44_100.0);
    let limits = kudelma_core::BufferSpec {
        channels: 2,
        max_seconds: 2.0,
        frame_length: None,
        wavetable: false,
        files: true,
    };
    let buffer = Buffer::convert(Arc::new(source), &limits, 48_000.0, &|| false).unwrap();
    save(&mut AudioStore::default(), &song(&Arc::new(buffer)), &path);
    let file = File::open(dir.path().join("Song.audio/a-6-audio.1.flac")).unwrap();
    let header = kudelma_codecs::flac::Header::read(file).unwrap();
    assert_eq!(
        (header.sample_rate, header.channels, header.frames),
        (44_100, 2, Some(441))
    );
}

/// Two copies of a sub-patch, each with a buffer in a module with the same ID,
/// save to two files and come back with their own audio. So does a part a slot
/// holds.
#[test]
fn each_place_has_its_own_file() {
    let (dir, path) = home("Song.ron");
    let voice = |name: &str| {
        format!("\"{name}\": SubPatch(metadata: Metadata(name: \"{name}\"), modules: [(id: 3, kind: \"test.data@1\")])")
    };
    let text = format!(
        "subpatches: {{{}, {}}}, modules: [(id: 1, kind: \"core.struct.subpatch@1\", subpatch: Some(\"v 1\")), \
         (id: 2, kind: \"core.struct.subpatch@1\", subpatch: Some(\"V 1\")), \
         (id: 9, kind: \"core.struct.slot@1\", slot: Some(Slot(role: \"core.role.source@1\", held: {{Module(\"test.data@1\"): Held()}})))]",
        voice("v 1"),
        voice("V 1")
    );
    let mut song = patch(&text, &[]);
    let (one, two, three) = (audio(0.1), audio(0.2), audio(0.3));
    let held = |buffer: &Arc<Buffer>| {
        PatchData::Buffer(kudelma_patch::data::PatchBuffer {
            audio: Some(Arc::clone(buffer)),
            saved: true,
            ..Default::default()
        })
    };
    for (key, buffer) in [("v 1", &one), ("V 1", &two)] {
        let modules = &mut song.subpatches.get_mut(key).unwrap().modules;
        modules[0].data.insert("audio".into(), held(buffer));
    }
    let slot = song.modules[2].slot.as_mut().unwrap();
    let part = slot.held.values_mut().next().unwrap();
    part.data.insert("audio".into(), held(&three));
    let mut store = AudioStore::default();
    save(&mut store, &song, &path);
    // The numbers differ, so two names that differ only in case never meet.
    assert_eq!(
        names(&dir.path().join("Song.audio")),
        [
            "a-9.held.test%2Edata%401-audio.1.flac",
            "a-V%201.3-audio.2.flac",
            "a-v%201.3-audio.3.flac"
        ]
    );
    let mut again = open_in(&mut AudioStore::default(), &path);
    let mut found = Vec::new();
    again.each_data(|_, _, entry| {
        let PatchData::Buffer(buffer) = entry else { panic!() };
        found.push(buffer.audio.as_ref().unwrap().channel(0)[0]);
    });
    assert_eq!(found, [&three, &two, &one].map(|buffer| buffer.channel(0)[0]));
}

/// Changed audio gets a new name, and the old file goes once the patch is
/// written. Files of the player's own stay, whatever they are named, and so
/// does one this app wrote that was changed since.
#[test]
fn save_deletes_only_what_it_wrote() {
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    let mut store = AudioStore::default();
    let first = patch(
        "modules: [(id: 6, kind: \"test.data@1\"), (id: 7, kind: \"test.data@1\")]",
        &[(6, &audio(0.1)), (7, &audio(0.2))],
    );
    save(&mut store, &first, &path);
    fs::write(folder.join("12-kick.flac"), "mine").unwrap();
    fs::write(folder.join("a-6-table.9.flac"), "mine too").unwrap();
    fs::write(folder.join("A-7-AUDIO.12.FLAC"), "and mine").unwrap();
    fs::write(folder.join("a-7-audio.2.flac"), "edited by the player").unwrap();
    fs::create_dir(folder.join("a-1-x.3.flac")).unwrap();
    save(&mut store, &song(&audio(0.5)), &path);
    assert_eq!(
        names(&folder),
        [
            "12-kick.flac",
            "A-7-AUDIO.12.FLAC",
            "a-1-x.3.flac",
            "a-6-audio.13.flac",
            "a-6-table.9.flac",
            "a-7-audio.2.flac"
        ]
    );
    // A patch that was opened may have its own files deleted too.
    let mut store = AudioStore::default();
    open_in(&mut store, &path);
    save(&mut store, &patch("modules: []", &[]), &path);
    assert!(!names(&folder).contains(&"a-6-audio.13.flac".to_string()));
    assert!(names(&folder).contains(&"a-6-table.9.flac".to_string()));
}

/// A numbered file that another program replaced after the look, as while the
/// question about unsaved changes was open, is not the patch's own. So a later save
/// that no longer names it leaves it. One that is as the look found it is deleted.
#[test]
fn a_file_replaced_after_the_look_is_never_deleted() {
    for replaced in [false, true] {
        let (dir, path) = home("Song.ron");
        save(&mut AudioStore::default(), &song(&audio(0.1)), &path);
        let file = dir.path().join("Song.audio/a-6-audio.1.flac");
        let config = EngineConfig::default();
        let looked = ReadPatch::file(&path, None).unwrap().look_now();
        let opening = looked.open_now(&registry(), config.sample_rate).unwrap();
        if replaced {
            fs::write(&file, "another program's").unwrap();
        }
        let (_, mut store) = opening.prepare(registry(), config).unwrap();
        save(&mut store, &patch("modules: []", &[]), &path);
        assert_eq!(file.exists(), replaced, "replaced: {replaced}");
    }
}

/// What knows of the audio files that `patch` has at `path`, as they are now.
fn before(patch: &Patch, path: &Path) -> AudioStore {
    let mut store = AudioStore::default();
    store.opened(patch, path);
    store
}

/// After a restore nothing is deleted until its check ends, and then only files
/// that were there at the restore, when the copy was whole.
#[test]
fn a_restored_patch_cleans_up_after_its_check() {
    for whole in [true, false] {
        let (dir, path) = home("Song.ron");
        let file = dir.path().join("Song.audio/a-6-audio.1.flac");
        let saved = song(&audio(0.1));
        save(&mut AudioStore::default(), &saved, &path);
        let mut store = AudioStore::default();
        store.opened_unchecked(before(&load(&path).unwrap(), &path));
        save(&mut store, &patch("modules: []", &[]), &path);
        assert!(file.exists(), "before the check");
        store.checked(whole);
        save(&mut store, &patch("modules: []", &[]), &path);
        assert_eq!(file.exists(), !whole);
    }
}

/// The folder goes with its last file.
#[test]
fn an_empty_folder_goes() {
    let (dir, path) = home("Song.ron");
    let mut store = AudioStore::default();
    save(&mut store, &song(&audio(0.1)), &path);
    save(&mut store, &patch("modules: []", &[]), &path);
    assert!(!dir.path().join("Song.audio").exists());
}

/// Delete, save, undo, save writes the file again.
#[test]
fn audio_that_comes_back_is_written_again() {
    let (_dir, path) = home("Song.ron");
    let buffer = audio(0.4);
    let mut store = AudioStore::default();
    save(&mut store, &song(&buffer), &path);
    save(
        &mut store,
        &patch("modules: [(id: 6, kind: \"test.data@1\")]", &[]),
        &path,
    );
    assert_eq!(store.file_of(&buffer), None);
    save(&mut store, &song(&buffer), &path);
    assert_eq!(samples(&open(&path).0, 6), buffer.channel(0));
    let (base, file) = store.file_of(&buffer).unwrap();
    assert_eq!(
        (&*base, file.as_str()),
        (path.parent().unwrap(), "Song.audio/a-6-audio.1.flac")
    );
}

/// When the patch cannot be written, the folder is as it was, and the earlier
/// patch still has its audio.
#[test]
fn a_failed_save_changes_nothing() {
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    let first = audio(0.1);
    let mut store = AudioStore::default();
    let fail = |_: &Patch| {
        Err(PatchFileError::Io {
            path: "Song.ron".into(),
            source: io::ErrorKind::StorageFull.into(),
        })
    };
    assert!(store.save(song(&first), &path, Purpose::Save, fail).is_err());
    assert!(!folder.exists());
    save(&mut store, &song(&first), &path);
    let changed = audio(0.9);
    assert!(store.save(song(&changed), &path, Purpose::Save, fail).is_err());
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
    assert_eq!(samples(&open(&path).0, 6), first.channel(0));
    // And the next save that works has everything.
    save(&mut store, &song(&changed), &path);
    assert_eq!(samples(&open(&path).0, 6), changed.channel(0));
    assert_eq!(names(&folder), ["a-6-audio.2.flac"]);
}

/// A save whose new files would be larger than those of one patch fails, and
/// leaves every file as it was. The next save that fits works.
#[test]
fn a_save_past_the_limit_changes_nothing() {
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    let mut store = AudioStore::default();
    store.limits.files = 1;
    let refused = store.save(song(&audio(0.1)), &path, Purpose::Save, write(&path));
    assert!(matches!(refused, Err(PatchFileError::AudioTooLarge)));
    assert!(!path.exists() && !folder.exists());

    store.limits = Limits::default();
    let first = audio(0.1);
    save(&mut store, &song(&first), &path);
    let saved = fs::read_to_string(&path).unwrap();
    store.limits.files = 1;
    let refused = store.save(song(&audio(0.9)), &path, Purpose::Save, write(&path));
    assert!(matches!(refused, Err(PatchFileError::AudioTooLarge)));
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
    assert_eq!(samples(&open(&path).0, 6), first.channel(0));

    store.limits = Limits::default();
    let changed = audio(0.9);
    save(&mut store, &song(&changed), &path);
    assert_eq!(samples(&open(&path).0, 6), changed.channel(0));
}

/// Files of the patch's own folder that the store does not own count with their true
/// size, as after a restore whose check has not ended.
#[test]
fn a_save_counts_files_that_it_does_not_own() {
    let (dir, path) = home("Song.ron");
    let modules = r#"modules: [(id: 6, kind: "test.data@1"), (id: 7, kind: "test.data@1")]"#;
    let (first, changed) = (audio(0.1), audio(0.9));
    save(
        &mut AudioStore::default(),
        &patch(modules, &[(6, &first), (7, &first)]),
        &path,
    );
    let file = dir.path().join("Song.audio/a-6-audio.1.flac");
    let size = fs::metadata(&file).unwrap().len();
    let audio_of = |known: bool| {
        let mut store = AudioStore::default();
        if known {
            store.loaded(&first, &file, Stamp::at(&file), None);
        }
        store.opened_unchecked(before(&patch(modules, &[]), &path));
        let mut song = patch(modules, &[(6, &first), (7, &changed)]);
        if !known {
            let PatchData::Buffer(buffer) = song.modules[0].data.get_mut("audio").unwrap() else {
                panic!("it has audio");
            };
            buffer.audio = None;
            buffer.file = "Song.audio/a-6-audio.1.flac".into();
        }
        (store, song)
    };
    for known in [true, false] {
        let (mut store, song) = audio_of(known);
        store.limits.files = 2 * size - 1;
        let refused = store.save(song, &path, Purpose::Save, write(&path));
        assert!(
            matches!(refused, Err(PatchFileError::AudioTooLarge)),
            "{known}: {refused:?}"
        );
        let (mut store, song) = audio_of(known);
        store.limits.files = 2 * size;
        store.save(song, &path, Purpose::Save, write(&path)).unwrap();
    }
}

/// A renamed patch still finds its audio, and its first save gives it a folder
/// of its own. The old folder is left as it was. Save As does the same.
#[test]
fn a_renamed_patch_gets_its_own_folder() {
    let (dir, path) = home("Song.ron");
    let buffer = audio(0.3);
    save(&mut AudioStore::default(), &song(&buffer), &path);
    let renamed = dir.path().join("Better song.ron");
    fs::rename(&path, &renamed).unwrap();
    assert_eq!(samples(&open(&renamed).0, 6), buffer.channel(0));
    let mut store = AudioStore::default();
    let opened = open_in(&mut store, &renamed);
    save(&mut store, &opened, &renamed);
    assert_eq!(names(&dir.path().join("Better song.audio")), ["a-6-audio.1.flac"]);
    assert_eq!(names(&dir.path().join("Song.audio")), ["a-6-audio.1.flac"]);
    fs::remove_dir_all(dir.path().join("Song.audio")).unwrap();
    assert_eq!(samples(&open(&renamed).0, 6), buffer.channel(0));

    let sub = dir.path().join("set");
    fs::create_dir(&sub).unwrap();
    let third = sub.join("Third");
    save(&mut store, &opened, &third);
    assert_eq!(names(&dir.path().join("Better song.audio")), ["a-6-audio.1.flac"]);
    assert_eq!(names(&sub), ["Third", folder_name(Path::new("Third")).as_str()]);
    assert_eq!(samples(&open(&third).0, 6), buffer.channel(0));
}

/// A patch and its folder can move together.
#[test]
fn a_moved_folder_still_plays() {
    let (dir, path) = home("Song.ron");
    let buffer = audio(0.3);
    save(&mut AudioStore::default(), &song(&buffer), &path);
    let other = TempDir::new("audio-folder");
    fs::rename(&path, other.path().join("Song.ron")).unwrap();
    fs::rename(dir.path().join("Song.audio"), other.path().join("Song.audio")).unwrap();
    assert_eq!(samples(&open(&other.path().join("Song.ron")).0, 6), buffer.channel(0));
}

/// Two patches in one folder have their own audio, and a save of one leaves the
/// other's alone.
#[test]
fn two_patches_in_one_folder() {
    let (dir, one) = home("One.ron");
    let two = dir.path().join("Two.ron");
    let (first, second) = (audio(0.1), audio(0.2));
    let mut store = AudioStore::default();
    save(&mut store, &song(&first), &one);
    save(&mut AudioStore::default(), &song(&second), &two);
    save(&mut store, &patch("modules: []", &[]), &one);
    assert!(!dir.path().join("One.audio").exists());
    assert_eq!(samples(&open(&two).0, 6), second.channel(0));
}

/// Two long names that begin alike have two folders. So a save of the copy,
/// with other audio in it, leaves the first patch's file.
#[test]
fn a_long_name_shares_no_folder() {
    let long = "長い名前".repeat(8);
    let (dir, one) = home(&format!("{long}1.ron"));
    let two = dir.path().join(format!("{long}2.ron"));
    let (first, second) = (audio(0.1), audio(0.2));
    let mut store = AudioStore::default();
    save(&mut store, &song(&first), &one);
    save(&mut store, &song(&first), &two);
    save(&mut store, &song(&second), &two);
    assert_eq!(samples(&open(&one).0, 6), first.channel(0));
    assert_eq!(samples(&open(&two).0, 6), second.channel(0));
}

/// A missing file opens the patch with a silent buffer and a message, and a
/// save writes its name back.
#[test]
fn missing_audio_keeps_its_name() {
    let (dir, path) = home("Song.ron");
    save(&mut AudioStore::default(), &song(&audio(0.1)), &path);
    fs::rename(dir.path().join("Song.audio"), dir.path().join("away")).unwrap();
    let (parts, texts) = open(&path);
    assert_eq!(samples(&parts, 6), Vec::<f32>::new());
    assert_eq!(
        texts,
        ["Missing audio for \"Test Data\": \"Song.audio/a-6-audio.1.flac\""]
    );
    let mut store = AudioStore::default();
    let opened = open_in(&mut store, &path);
    let text = fs::read_to_string(&path).unwrap();
    let saved = save(&mut store, &opened, &path);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(saved.left_behind, []);
    assert!(!dir.path().join("Song.audio").exists());
    // Back in its place, it plays again.
    fs::rename(dir.path().join("away"), dir.path().join("Song.audio")).unwrap();
    assert_eq!(samples(&open(&path).0, 6).len(), 4);
}

/// A file that is there but cannot be read is copied byte for byte when the
/// patch is saved elsewhere, once, also for modules and held parts this build
/// does not know. In its own place it is left alone.
#[test]
fn unreadable_audio_is_copied() {
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    fs::create_dir(&folder).unwrap();
    for file in ["a.flac", "b.flac", "c.flac"] {
        fs::write(folder.join(file), format!("not audio: {file}")).unwrap();
    }
    fs::write(
        &path,
        "Patch(version: 1, modules: [(id: 6, kind: \"test.data@1\", data: {\"audio\": Buffer(file: \"Song.audio/a.flac\")}), \
         (id: 7, kind: \"future.thing@1\", data: {\"x\": Buffer(gain: 2, file: \"Song.audio/b.flac\")}), \
         (id: 9, kind: \"core.struct.slot@1\", slot: Some(Slot(role: \"core.role.source@1\", held: \
         {Module(\"future.part@1\"): Held(data: {\"x\": Buffer(file: \"Song.audio/c.flac\")})})))])",
    )
    .unwrap();
    let mut store = AudioStore::default();
    let opened = open_in(&mut store, &path);
    save(&mut store, &opened, &path);
    assert_eq!(names(&folder), ["a.flac", "b.flac", "c.flac"]);
    let copy = dir.path().join("Copy.ron");
    for _ in 0..2 {
        assert_eq!(save(&mut store, &opened, &copy).left_behind, []);
        let there = dir.path().join("Copy.audio");
        assert_eq!(
            names(&there),
            [
                "a-6-audio.1.flac",
                "a-7-x.2.flac",
                "a-9.held.future%2Epart%401-x.3.flac"
            ]
        );
        assert_eq!(fs::read(there.join("a-7-x.2.flac")).unwrap(), b"not audio: b.flac");
    }
    let text = fs::read_to_string(&copy).unwrap();
    assert!(
        text.contains("Buffer(gain: 2, file: \"Copy.audio/a-7-x.2.flac\")"),
        "{text}"
    );
    assert_eq!(names(&folder), ["a.flac", "b.flac", "c.flac"]);
}

/// A file that cannot be copied keeps its name, and the save says so.
#[test]
fn audio_too_large_to_copy_is_left_behind() {
    let (dir, path) = home("Song.ron");
    fs::create_dir(dir.path().join("Song.audio")).unwrap();
    let big = dir.path().join("Song.audio/a.flac");
    File::create(&big).unwrap().set_len(MAX_COPY + 1).unwrap();
    fs::write(
        &path,
        "Patch(version: 1, modules: [(id: 6, kind: \"test.data@1\", data: {\"audio\": Buffer(file: \"Song.audio/a.flac\")})])",
    )
    .unwrap();
    let mut store = AudioStore::default();
    let opened = open_in(&mut store, &path);
    let copy = dir.path().join("Copy.ron");
    let saved = save(&mut store, &opened, &copy);
    assert_eq!(saved.left_behind.len(), 1);
    assert_eq!(saved.left_behind[0].path, std::path::absolute(&big).unwrap());
    assert_eq!(saved.left_behind[0].reason, LeftReason::TooLarge);
    assert!(fs::read_to_string(&copy).unwrap().contains("Song.audio/a.flac"));
}

/// A file that cannot be brought along says the real reason.
#[test]
fn each_reason_is_the_real_one() {
    assert_eq!(LeftReason::of_size(MAX_COPY, MAX_COPIES - MAX_COPY), None);
    assert_eq!(LeftReason::of_size(MAX_COPY + 1, 0), Some(LeftReason::TooLarge));
    assert_eq!(LeftReason::of_size(2, MAX_COPIES - 1), Some(LeftReason::TooMuch));
    let full = LeftReason::Unwritten(AudioProblem::System(io::ErrorKind::StorageFull));
    let (copy, copies) = (audio_file::size_text(MAX_COPY), audio_file::size_text(MAX_COPIES));
    for (reason, text) in [
        (LeftReason::TooLarge, format!("it is larger than {copy}")),
        (LeftReason::TooMuch, format!("this save would copy more than {copies}")),
        (LeftReason::Unnamed, "this version cannot rename it".to_string()),
        (full, "the disk is full".to_string()),
        (
            LeftReason::Unreadable(LoadError::NotAllowed),
            "it is not a plain file".to_string(),
        ),
    ] {
        assert_eq!(reason.to_string(), text);
    }

    // The name is in this text twice, so it cannot be changed there.
    let (dir, path) = home("Song.ron");
    fs::create_dir(dir.path().join("Song.audio")).unwrap();
    fs::write(dir.path().join("Song.audio/a.flac"), "odd").unwrap();
    fs::write(
        &path,
        "Patch(version: 1, modules: [(id: 7, kind: \"future.thing@1\", data: \
         {\"x\": Buffer(was: \"Song.audio/a.flac\", file: \"Song.audio/a.flac\")})])",
    )
    .unwrap();
    let mut store = AudioStore::default();
    let opened = open_in(&mut store, &path);
    let saved = save(&mut store, &opened, &dir.path().join("Copy.ron"));
    let reasons: Vec<LeftReason> = saved.left_behind.iter().map(|left| left.reason).collect();
    assert_eq!(reasons, [LeftReason::Unnamed]);

    // A folder that cannot be made is not a file that cannot be read.
    let text = "Patch(version: 1, modules: [(id: 6, kind: \"test.data@1\", data: {\"audio\": \
         Buffer(file: \"Song.audio/a.flac\")})])";
    fs::write(&path, text).unwrap();
    let opened = open_in(&mut store, &path);
    fs::write(dir.path().join("Other.audio"), "in the way").unwrap();
    let saved = save(&mut store, &opened, &dir.path().join("Other.ron"));
    assert_eq!(
        saved.left_behind[0].reason.to_string(),
        "something that is not a folder has its name"
    );
}

/// A save counts a file in another folder that it still names, also when its store never
/// looked at that file, as for a save to the library. Such a file is measured on disk.
#[test]
fn a_save_counts_a_file_it_never_looked_at() {
    let (dir, path) = home("Song.ron");
    fs::create_dir(dir.path().join("Song.audio")).unwrap();
    fs::write(dir.path().join("Song.audio/a.flac"), [0_u8; 1_000]).unwrap();
    // The name is in this text twice, so it cannot be changed, and the copy keeps it.
    fs::write(
        &path,
        "Patch(version: 1, modules: [(id: 6, kind: \"test.data@1\"), (id: 7, kind: \"future.thing@1\", \
         data: {\"x\": Buffer(was: \"Song.audio/a.flac\", file: \"Song.audio/a.flac\")})])",
    )
    .unwrap();
    let mut opened = open_in(&mut AudioStore::default(), &path);
    let new = song(&audio(0.1)).modules[0].data.remove("audio").unwrap();
    opened.modules[0].data.insert("audio".into(), new);
    let copy = dir.path().join("Copy.ron");
    // A store with no looks, and room for the file it does not own, but no more.
    let mut store = AudioStore::default();
    store.limits.files = 1_000;
    let ready = made(&mut store, &opened, &copy).unwrap();
    let refused = store.save_ready(opened.clone(), &copy, ready, write(&copy));
    assert!(matches!(refused, Err(PatchFileError::AudioTooLarge)), "{refused:?}");
    assert!(!copy.exists());
    store.limits.files = 100_000;
    let saved = save(&mut store, &opened, &copy);
    assert_eq!(saved.left_behind.len(), 1);
}

/// Something other than a folder in the folder's place refuses the save before
/// anything is written: a file, or a link to another folder.
#[test]
fn a_link_in_the_folders_place_is_refused() {
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    let save_fails = || {
        let error = AudioStore::default()
            .save(song(&audio(0.1)), &path, Purpose::Save, write(&path))
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "could not save audio to Song.audio: something that is not a folder has its name"
        );
        assert!(!path.exists());
    };
    fs::write(&folder, "a file").unwrap();
    save_fails();
    #[cfg(unix)]
    {
        fs::remove_file(&folder).unwrap();
        let elsewhere = dir.path().join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &folder).unwrap();
        save_fails();
        assert_eq!(names(&elsewhere), [] as [String; 0]);
    }
}

/// Clean-up never follows a link that took a file's or the folder's place.
#[cfg(unix)]
#[test]
fn clean_up_follows_no_link() {
    use std::os::unix::fs::symlink;
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    let mut store = AudioStore::default();
    save(&mut store, &song(&audio(0.1)), &path);
    let moved = dir.path().join("moved");
    fs::rename(&folder, &moved).unwrap();
    symlink(&moved, &folder).unwrap();
    save(&mut store, &patch("modules: []", &[]), &path);
    assert_eq!(names(&moved), ["a-6-audio.1.flac"]);
}

/// A file with a number as high as one can be, as a stranger may put in a shared
/// folder, does not stop a save. Neither does one with the highest number of ours.
#[test]
fn a_planted_number_stops_no_save() {
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    fs::create_dir(&folder).unwrap();
    for number in [u64::from(u32::MAX), u64::from(u32::MAX) + 1, u64::from(MAX_NUMBER) + 1] {
        fs::write(folder.join(format!("a-1-x.{number}.flac")), "").unwrap();
    }
    let mut store = AudioStore::default();
    save(&mut store, &song(&audio(0.1)), &path);
    assert!(folder.join("a-6-audio.1.flac").exists());
    // Round again from 1, past the names that are taken in any letter case.
    fs::write(folder.join(format!("a-1-x.{MAX_NUMBER}.flac")), "").unwrap();
    fs::write(folder.join("A-6-AUDIO.2.FLAC"), "the player's").unwrap();
    save(&mut store, &song(&audio(0.2)), &path);
    assert!(folder.join("a-6-audio.3.flac").exists());
    assert_eq!(fs::read(folder.join("A-6-AUDIO.2.FLAC")).unwrap(), b"the player's");
    assert!(!folder.join("a-6-audio.1.flac").exists());
}

/// The numbers are gone only when every one is taken.
#[test]
fn numbers_can_run_out() {
    let place = DataPlace {
        definition: None,
        module: 6,
        held: None,
        slot: "audio".into(),
    };
    let mut there = There {
        most: 9,
        last: 9,
        names: (1..=9)
            .filter(|number| *number != 7)
            .map(|number| name::file_of(&place, number))
            .collect(),
    };
    assert_eq!(there.next(&place), Some((7, "a-6-audio.7.flac".into())));
    there.names.insert("a-6-audio.7.flac".into());
    assert_eq!(there.next(&place), None);
}

/// A name that another program takes while a save runs is left to it, and the
/// next one is used. A rename that fails leaves no empty file.
#[test]
fn a_name_taken_meanwhile_is_left() {
    let dir = TempDir::new("audio-folder");
    let path = |name: &str| dir.path().join(name);
    fs::write(path("a"), "theirs").unwrap();
    let folder = Folder::new(dir.path().to_path_buf(), false);
    let temp = folder.temp(|file| file.write_all(b"ours")).unwrap();
    let mut told = Vec::new();
    let given = give_name(temp.path(), |taken| {
        told.extend(taken);
        Ok((path(["a", "b"][told.len()]), ()))
    });
    assert_eq!(given.unwrap().0, path("b"));
    assert_eq!(told, ["a"]);
    assert_eq!(fs::read(path("a")).unwrap(), b"theirs");
    assert_eq!(fs::read(path("b")).unwrap(), b"ours");
    assert_eq!(
        give_name(&path("gone"), |_| Ok((path("c"), ()))),
        Err(AudioProblem::System(io::ErrorKind::NotFound))
    );
    assert_eq!(names(dir.path()), ["a", "b"]);
    // It does not go on for ever either.
    assert_eq!(
        give_name(&path("gone"), |_| Ok((path("a"), ()))),
        Err(AudioProblem::Numbers)
    );
}

/// A failed write leaves nothing behind, and gives the system's reason.
#[test]
fn a_failed_write_leaves_nothing() {
    let dir = TempDir::new("audio-folder");
    let folder = Folder::new(dir.path().to_path_buf(), false);
    let full = folder.temp(|_| Err(io::ErrorKind::StorageFull.into()));
    assert_eq!(full.unwrap_err(), FULL);
    assert_eq!(names(dir.path()), [] as [String; 0]);
}

/// A patch that only changed its letter case keeps its folder, on a disk that
/// finds it either way: the folder keeps its name, the patch names it as it is
/// spelled there, so another system finds it too, and the audio is written once.
#[test]
fn letter_case_makes_no_second_copy() {
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    save(&mut AudioStore::default(), &song(&audio(0.1)), &path);
    if !dir.path().join("song.audio").exists() {
        return;
    }
    let renamed = dir.path().join("song.ron");
    fs::rename(&path, &renamed).unwrap();
    let text = fs::read_to_string(&renamed).unwrap();
    fs::write(&renamed, text.replace("Song.audio", "song.audio")).unwrap();
    let mut store = AudioStore::default();
    let opened = open_in(&mut store, &renamed);
    save(&mut store, &opened, &renamed);
    assert!(
        fs::read_to_string(&renamed)
            .unwrap()
            .contains("Song.audio/a-6-audio.1.flac")
    );
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
    let loaded = open(&renamed).0;
    let node = loaded.controller.graph().node(ModuleId(6)).unwrap();
    let held = node
        .data(data!(test_modules::DATA, "audio").index())
        .unwrap()
        .buffer()
        .unwrap()
        .clone();
    // The same audio, from memory, is already there too.
    let odd = dir.path().join("song.audio/a-6-audio.1.flac");
    let mut store = AudioStore::default();
    store.loaded(&held, &odd, Stamp::at(&odd), None);
    store.opened(
        &Patch::from_ron(&fs::read_to_string(&renamed).unwrap()).unwrap(),
        &renamed,
    );
    store.keep(BTreeSet::from([odd]));
    save(&mut store, &song(&held), &renamed);
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
    // What the history needs stays, whichever way it is spelled.
    save(&mut store, &song(&audio(0.5)), &renamed);
    assert_eq!(names(&folder), ["a-6-audio.1.flac", "a-6-audio.2.flac"]);
    // And then it goes: it is the patch's own.
    store.keep(BTreeSet::new());
    save(&mut store, &song(&audio(0.6)), &renamed);
    assert_eq!(names(&folder), ["a-6-audio.3.flac"]);
    assert_eq!(names(dir.path()), ["Song.audio", "song.ron"]);
}

/// The bits and the samples of a FLAC file.
fn flac(path: &Path) -> (u8, Vec<Vec<i32>>) {
    let mut reader = kudelma_codecs::flac::Reader::new(File::open(path).unwrap()).unwrap();
    let header = *reader.header();
    assert!(header.frames.is_some() && header.md5.is_some(), "the file states both");
    let mut channels = vec![Vec::new(); header.channels.into()];
    while let Some(block) = reader.next_block().unwrap() {
        for (index, channel) in channels.iter_mut().enumerate() {
            channel.extend_from_slice(block.channel(index).unwrap());
        }
    }
    (header.bits, channels)
}

/// A file has 16 bits when they hold every sample, and 24 when not, and its
/// samples are the steps of the audio's scale. (That other programs read what
/// is written is tested in `kudelma-codecs`.)
#[test]
fn a_file_has_the_bits_it_needs() {
    let dir = TempDir::new("audio-folder");
    let path = dir.path().join("a.flac");
    // More than a block, and no whole number of them.
    let frames = encoded::CHUNK_FRAMES + 5;
    let steps: Vec<i32> = (0..frames as i32).map(|n| (n * 7919) % 32_768).collect();
    for scale in Scale::all() {
        // No sample is past the limit, which the largest scale could hold.
        let most = |n: i32| n.min(scale.to_steps(Samples::LIMIT) & !0xFF);
        let channel = |shift: i32, sign: i32| -> Vec<f32> {
            let side = steps.iter().map(|&n| scale.from_steps(sign * most(n << shift)));
            side.collect()
        };
        for (shift, bits) in [(8, 16), (7, 24)] {
            for sides in [vec![channel(shift, 1)], vec![channel(shift, 1), channel(8, -1)]] {
                let (source, _) = Samples::with_scale(sides.clone(), 44_100.0, scale);
                fs::write(&path, &*encode(&source, &|| false).unwrap()).unwrap();
                let (written, samples) = flac(&path);
                assert_eq!((written, samples.len()), (bits, sides.len()));
                for (side, samples) in samples.iter().enumerate() {
                    let back: Vec<f32> = samples.iter().map(|&n| scale.from_steps(n << (24 - bits))).collect();
                    assert_eq!(source.channel(side), back);
                }
            }
        }
    }
}

/// Audio of every scale comes back bit for bit, its lowest and highest values
/// too, and a second save writes the same bytes. The patch states the scale, but
/// for 1.
#[test]
fn every_scale_comes_back() {
    for scale in Scale::all() {
        let (dir, path) = home("Song.ron");
        let audio: Vec<f32> = [i32::MIN >> 8, -1, 0, 1, 3, i32::MAX >> 8]
            .map(|n| scale.from_steps(n))
            .into();
        let (source, _) = Samples::with_scale(vec![audio], 48_000.0, scale);
        let limits = kudelma_core::BufferSpec {
            channels: 1,
            max_seconds: 1.0,
            frame_length: None,
            wavetable: false,
            files: true,
        };
        let buffer = Arc::new(Buffer::convert(Arc::new(source), &limits, 48_000.0, &|| false).unwrap());
        save(&mut AudioStore::default(), &song(&buffer), &path);
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.contains("scale:"), scale != Scale::ONE, "{text}");

        let first = fs::read(dir.path().join("Song.audio/a-6-audio.1.flac")).unwrap();
        let opened = open_in(&mut AudioStore::default(), &path);
        assert_eq!(opened.clone().loaded_audio()[0].audio.channel(0), buffer.channel(0));
        assert_eq!(opened.clone().loaded_audio()[0].audio.source().scale(), scale);
        let copy = dir.path().join("Copy.ron");
        save(&mut AudioStore::default(), &opened, &copy);
        assert_eq!(fs::read(dir.path().join("Copy.audio/a-6-audio.1.flac")).unwrap(), first);
        let copied = fs::read_to_string(&copy).unwrap();
        assert_eq!(copied, text.replace("Song.audio", "Copy.audio"));
    }
}

/// Save As of a patch whose audio is a link to another file copies nothing of
/// that file, and says so.
#[cfg(unix)]
#[test]
fn save_as_copies_nothing_through_a_link() {
    let (dir, path) = home("Song.ron");
    let secret = dir.path().join("secret.flac");
    fs::write(&secret, &*encode(audio(0.5).source(), &|| false).unwrap()).unwrap();
    fs::create_dir(dir.path().join("Song.audio")).unwrap();
    std::os::unix::fs::symlink(&secret, dir.path().join("Song.audio/x.flac")).unwrap();
    let data = "data: {\"audio\": Buffer(file: \"Song.audio/x.flac\")}";
    fs::write(
        &path,
        format!("Patch(version: 1, modules: [(id: 6, kind: \"test.data@1\", {data})])"),
    )
    .unwrap();
    let mut store = AudioStore::default();
    let opened = load(&path).unwrap();
    let copy = dir.path().join("Copy.ron");
    let saved = store.save(opened, &copy, Purpose::Save, write(&copy)).unwrap();
    let reason = LeftReason::Unreadable(LoadError::NotAllowed);
    assert_eq!(saved.left_behind.len(), 1);
    assert_eq!(saved.left_behind[0].reason, reason);
    assert!(!dir.path().join("Copy.audio").exists());
}

/// A file whose new name would make text too long to keep is left where it
/// is and said, not copied under a name that nothing uses.
#[test]
fn a_file_that_text_has_no_room_to_name_is_left_behind() {
    let (dir, path) = home("A much longer name.ron");
    let from = TempDir::new("audio-folder");
    fs::create_dir(from.path().join("S.audio")).unwrap();
    let file = from.path().join("S.audio/a.flac");
    fs::write(&file, "from a later version").unwrap();
    let head = "Buffer(gain: 2, file: \"S.audio/a.flac\", ";
    let text = format!(
        "{head}/*{}*/)",
        "x".repeat(kudelma_patch::MAX_RAW_DATA - head.len() - 5)
    );
    let modules = format!("modules: [(id: 6, kind: \"test.data@1\", data: {{\"x\": {text}}})]");
    for purpose in [Purpose::Save, Purpose::Recovery] {
        let mut patch = patch(&modules, &[]);
        patch.set_data_base(from.path());
        let mut store = AudioStore::default();
        let saved = store.save(patch, &path, purpose, write(&path)).unwrap();
        let reasons: Vec<LeftReason> = saved.left_behind.iter().map(|left| left.reason).collect();
        assert_eq!(reasons, [LeftReason::Unnamed]);
        assert!(fs::read_to_string(&path).unwrap().contains("S.audio/a.flac"));
        assert!(file.is_file());
        assert_eq!(names(&dir.path().join("A much longer name.audio")), [""; 0]);
    }
}

/// A recovery copy that cannot write audio names the file it already has for
/// it, at another place: audio from memory, and a file it copied as it was.
#[test]
fn a_full_recovery_folder_names_the_file_it_has() {
    let (dir, path) = home("patch.ron");
    let folder = dir.path().join("patch.audio");
    let buffer = audio(0.1);
    let mut store = AudioStore::default();
    let copy = |store: &mut AudioStore, patch: Patch| {
        let saved = store.save(patch, &path, Purpose::Recovery, write(&path)).unwrap();
        (saved, fs::read_to_string(&path).unwrap())
    };
    copy(&mut store, song(&buffer));
    store.fault = Some(FULL);
    let moved = patch("modules: [(id: 7, kind: \"test.data@1\")]", &[(7, &buffer)]);
    let (saved, text) = copy(&mut store, moved);
    assert!(saved.unwritten.is_empty() && saved.left_behind.is_empty());
    assert!(text.contains("patch.audio/a-6-audio.1.flac"), "{text}");
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);

    // The same for a file that is not audio this version reads: even one that
    // is gone from its own folder.
    let from = TempDir::new("audio-folder");
    fs::create_dir(from.path().join("S.audio")).unwrap();
    let file = from.path().join("S.audio/a.flac");
    fs::write(&file, "from a later version").unwrap();
    let named = |id: u32| {
        let data = "data: {\"audio\": Buffer(file: \"S.audio/a.flac\")}";
        let mut patch = patch(&format!("modules: [(id: {id}, kind: \"test.data@1\", {data})]"), &[]);
        patch.set_data_base(from.path());
        patch
    };
    let mut store = AudioStore::default();
    copy(&mut store, named(8));
    let first = names(&folder)
        .into_iter()
        .find(|name| name.starts_with("a-8-"))
        .unwrap();
    store.fault = Some(FULL);
    for gone in [false, true] {
        if gone {
            fs::remove_file(&file).unwrap();
        }
        let (saved, text) = copy(&mut store, named(9));
        assert!(saved.left_behind.is_empty());
        assert!(text.contains(&format!("patch.audio/{first}")), "{text}");
        assert!(folder.join(&first).is_file());
    }
}

/// Audio that a recovery copy could not write keeps no older audio on the disk:
/// that may be what it needs room for.
#[test]
fn a_full_recovery_folder_makes_room() {
    let (dir, path) = home("patch.ron");
    let folder = dir.path().join("patch.audio");
    let mut store = AudioStore::default();
    let copy = |store: &mut AudioStore, buffer: &Arc<Buffer>| {
        let patch = song(buffer);
        store.save(patch, &path, Purpose::Recovery, write(&path)).unwrap()
    };
    copy(&mut store, &audio(0.1));
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
    let new = audio(0.2);
    store.fault = Some(FULL);
    assert_eq!(copy(&mut store, &new).unwritten.len(), 1);
    assert_eq!(names(&folder), [""; 0]);
    store.fault = None;
    assert!(copy(&mut store, &new).unwritten.is_empty());
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
}

/// A song named as the recovery copy is has an audio folder of the same name. A
/// song's file that the copy lacks never gets the name of a file the copy has,
/// so a restore plays no other audio in its place.
#[test]
fn a_song_s_file_is_never_taken_for_the_copy_s() {
    let (dir, path) = home("patch.ron");
    let song_dir = TempDir::new("audio-folder");
    let named = |folder: &str| {
        let data = format!("data: {{\"audio\": Buffer(file: \"{folder}.audio/a-6-audio.1.flac\")}}");
        let mut patch = patch(&format!("modules: [(id: 6, kind: \"test.data@1\", {data})]"), &[]);
        patch.set_data_base(song_dir.path());
        patch
    };
    let mut store = AudioStore::default();
    let mut copy = |patch: Patch| {
        store.save(patch, &path, Purpose::Recovery, write(&path)).unwrap();
        fs::read_to_string(&path).unwrap()
    };
    // The song's file is missing. No file here has its name yet.
    assert!(copy(named("patch")).contains("patch.audio/a-6-audio.1.flac"));
    copy(song(&audio(0.1)));
    assert_eq!(names(&dir.path().join("patch.audio")), ["a-6-audio.1.flac"]);
    fs::write(dir.path().join("patch.audio/a-6-audio.1.flac"), "changed, so it stays").unwrap();
    assert!(copy(named("patch")).contains("patch.audio/a-6-audio.0.flac"));
    assert!(copy(named("Song")).contains("Song.audio/a-6-audio.1.flac"));
}

/// A recovery copy with no room for its audio still has the patch, and says
/// what it lacks. Deleting a recovery copy takes only names this app makes.
#[test]
fn a_recovery_copy_does_without() {
    let (dir, path) = home("patch.ron");
    let folder = dir.path().join("patch.audio");
    fs::write(&folder, "in the way").unwrap();
    let mut store = AudioStore::default();
    let saved = store
        .save(song(&audio(0.1)), &path, Purpose::Recovery, write(&path))
        .unwrap();
    assert_eq!(saved.unwritten, ["patch.audio/a-6-audio.0.flac"]);
    assert!(path.exists());
    fs::remove_file(&folder).unwrap();
    save(&mut store, &song(&audio(0.1)), &path);
    fs::write(folder.join("notes.txt"), "").unwrap();
    fs::write(folder.join(".0123456789abcdef.tmp"), "").unwrap();
    delete_all(&path).unwrap();
    assert_eq!(names(&folder), ["notes.txt"]);
    fs::remove_file(folder.join("notes.txt")).unwrap();
    save(&mut AudioStore::default(), &song(&audio(0.1)), &path);
    delete_all(&path).unwrap();
    assert!(!folder.exists());
    delete_all(&path).unwrap();
}

/// A recovery copy never fails for its audio: it does without what would go past
/// the limit of one patch, and has the rest.
#[test]
fn a_recovery_copy_does_without_what_goes_past_the_limit() {
    let (dir, path) = home("patch.ron");
    let folder = dir.path().join("patch.audio");
    let first = audio(0.1);
    let mut store = AudioStore::default();
    let both = |store: &mut AudioStore| {
        let modules = r#"modules: [(id: 6, kind: "test.data@1"), (id: 7, kind: "test.data@1")]"#;
        let two = patch(modules, &[(6, &first), (7, &audio(0.9))]);
        store.save(two, &path, Purpose::Recovery, write(&path)).unwrap()
    };
    assert_eq!(both(&mut store).unwritten, Vec::<String>::new());
    let size = fs::metadata(folder.join("a-6-audio.1.flac")).unwrap().len();
    delete_all(&path).unwrap();

    let mut store = AudioStore::default();
    store.limits.files = size;
    assert_eq!(both(&mut store).unwritten, ["patch.audio/a-7-audio.0.flac"]);
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
    assert!(path.exists());
}

/// The files that a recovery copy takes along unread count too, wherever they are in the
/// patch, so a restore finds no more than a patch may have. Audio that gets no file names
/// the song's only when that has room.
#[test]
fn a_recovery_copy_counts_what_it_copies_unread() {
    let (dir, path) = home("Song.ron");
    let two = r#"modules: [(id: 6, kind: "test.data@1"), (id: 7, kind: "test.data@1")]"#;
    let first = audio(0.1);
    save(
        &mut AudioStore::default(),
        &patch(two, &[(6, &first), (7, &audio(0.9))]),
        &path,
    );
    let song_folder = dir.path().join("Song.audio");
    let size = fs::metadata(song_folder.join(&names(&song_folder)[1])).unwrap().len();
    let mut song = load(&path).unwrap();
    let held = patch(two, &[(6, &first)]).modules[0].data.remove("audio").unwrap();
    song.modules[0].data.insert("audio".into(), held);
    let copy = dir.path().join("recovery/patch.ron");
    let folder = dir.path().join("recovery/patch.audio");
    fs::create_dir(dir.path().join("recovery")).unwrap();
    let copied = |limit: u64, song: &Patch| {
        let mut store = AudioStore::default();
        store.limits.files = limit;
        let saved = store
            .save(song.clone(), &copy, Purpose::Recovery, write(&copy))
            .unwrap();
        assert_eq!(saved.left_behind, []);
        let sizes = names(&folder)
            .into_iter()
            .map(|name| fs::metadata(folder.join(name)).unwrap().len());
        let result = (saved.unwritten, sizes.sum::<u64>());
        delete_all(&copy).unwrap();
        result
    };
    assert_eq!(copied(2 * size, &song), (Vec::new(), 2 * size));
    // The unread file goes along in any case, and the audio before it does without.
    let none = "patch.audio/a-6-audio.0.flac".to_string();
    assert_eq!(copied(2 * size - 1, &song), (vec![none.clone()], size));
    let PatchData::Buffer(buffer) = song.modules[0].data.get_mut("audio").unwrap() else {
        panic!("it has audio");
    };
    buffer.file = format!("Song.audio/{}", names(&song_folder)[0]);
    assert_eq!(copied(2 * size - 1, &song), (vec![none], size));
}

/// A recovery copy that names a copy it made before counts the size of that copy, as
/// it counts every file it writes. So it never holds more than a patch may.
#[test]
fn a_recovery_copy_counts_a_copy_it_made_before() {
    let (dir, path) = home("Song.ron");
    let three =
        r#"modules: [(id: 6, kind: "test.data@1"), (id: 7, kind: "test.data@1"), (id: 8, kind: "test.data@1")]"#;
    let first = audio(0.1);
    save(
        &mut AudioStore::default(),
        &patch(three, &[(6, &first), (7, &audio(0.5))]),
        &path,
    );
    let mut song = load(&path).unwrap();
    let copy = dir.path().join("recovery/patch.ron");
    let folder = dir.path().join("recovery/patch.audio");
    fs::create_dir(dir.path().join("recovery")).unwrap();
    let mut store = AudioStore::default();
    let saved = store
        .save(song.clone(), &copy, Purpose::Recovery, write(&copy))
        .unwrap();
    assert_eq!(saved.unwritten, Vec::<String>::new());
    let sizes: Vec<u64> = names(&folder)
        .iter()
        .map(|name| fs::metadata(folder.join(name)).unwrap().len())
        .collect();
    assert_eq!(sizes.len(), 2);
    // Module 6 has its audio in memory now, and module 8 has new audio.
    let PatchData::Buffer(buffer) = song.modules[0].data.get_mut("audio").unwrap() else {
        panic!("it has audio");
    };
    buffer.audio = Some(Arc::clone(&first));
    let new = patch(three, &[(8, &audio(0.9))]).modules[2]
        .data
        .remove("audio")
        .unwrap();
    song.modules[2].data.insert("audio".into(), new);
    store.limits.files = sizes.iter().sum();
    let saved = store.save(song, &copy, Purpose::Recovery, write(&copy)).unwrap();
    assert_eq!(saved.unwritten, ["patch.audio/a-8-audio.0.flac"]);
}

/// A slot that is never saved has no file, and a name that is not allowed is
/// never written.
#[test]
fn what_is_never_saved_has_no_file() {
    let (dir, path) = home("Song.ron");
    let mut song = song(&audio(0.1));
    if let Some(PatchData::Buffer(buffer)) = song.modules[0].data.get_mut("audio") {
        buffer.saved = false;
    }
    song.modules[0]
        .data
        .insert("table".into(), PatchData::Refused(Refusal::FileName));
    save(&mut AudioStore::default(), &song, &path);
    assert_eq!(names(dir.path()), ["Song.ron"]);
    assert!(!fs::read_to_string(&path).unwrap().contains(" data: {"));
}

/// The stem is the file's name without `.ron`, in any case.
#[test]
fn every_patch_name_gives_a_folder() {
    let of = |name: &str| folder_name(Path::new(name));
    assert_eq!(of("/x/Song.ron"), "Song.audio");
    assert_eq!(of("Song.v2.ron"), "Song.v2.audio");
    assert_eq!(of("ä.ron"), "ä.audio");
    assert_ne!(of("Song.RON"), "Song.audio");
    assert_ne!(of("Song"), "Song.audio");
    assert_ne!(of("_con.ron"), of("con.ron"));
}

/// What the engine plays is what was saved, before and after a reopen.
#[test]
fn the_engine_plays_what_was_saved() {
    let (_dir, path) = home("Song.ron");
    let buffer = audio(0.7);
    let song = patch(
        "modules: [(id: 3, kind: \"core.io.audio-out@1\"), (id: 6, kind: \"test.data@1\")], \
         cables: [(from: (6, \"out\"), to: (3, \"in\"))]",
        &[(6, &buffer)],
    );
    save(&mut AudioStore::default(), &song, &path);
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::default()
    };
    let opened = load(&path).unwrap().prepare(registry(), config, None).unwrap();
    assert_eq!(pending(opened.parts.controller.graph()).len(), 1);
    let (mut parts, texts) = open_with(&path, config);
    assert!(texts.is_empty());
    assert!(pending(parts.controller.graph()).is_empty());
    let (mut left, mut right) = ([0.0; 2_048], [0.0; 2_048]);
    for _ in 0..2 {
        parts.engine.process(&mut left, &mut right);
    }
    // At position 0 the test module plays the first sample.
    assert_eq!(left[2_047], buffer.channel(0)[0]);
    let value = parts.controller.graph().node(ModuleId(6)).unwrap().data(0);
    assert!(matches!(value, Some(SlotData::Buffer(_))));
}

/// A save writes the bytes that are held and encodes nothing, and the recovery
/// copy gets the same bytes, from another store. Only a save of the patch
/// itself lets them go: one to the library does not.
#[test]
fn a_save_writes_the_bytes_that_are_held() {
    let (dir, path) = home("Song.ron");
    let loaded = audio(0.5);
    // Not what an encoder would give, so it shows who wrote the file.
    let bytes = b"from the load".to_vec();
    let encoded = EncodedAudio::default();
    encoded.put(loaded.source(), Arc::new(bytes.clone().into()));
    let mut store = AudioStore::default().with_encoded(encoded.clone());
    let mut recovery = AudioStore::default().with_encoded(encoded.clone());
    let song = song(&loaded);
    let item = dir.path().join("Item.ron");
    let copy = dir.path().join("Copy.ron");

    save(&mut store, &song, &item);
    save(&mut store, &song, &path);
    recovery
        .save(song.clone(), &copy, Purpose::Recovery, write(&copy))
        .unwrap();
    for folder in ["Item.audio", "Song.audio", "Copy.audio"] {
        let file = dir.path().join(folder).join("a-6-audio.1.flac");
        assert_eq!(fs::read(file).unwrap(), bytes, "{folder}");
    }

    assert_eq!(encoded.size_of(&loaded), bytes.len());
    store.patch_saved(&song);
    assert_eq!(encoded.size_of(&loaded), 0);
}

/// A FLAC file that holds `steps` as 24 bits, which the app would write as 16, so
/// a copy of it can be told from audio that was encoded.
fn odd_file(path: &Path, steps: &[i32]) -> Vec<u8> {
    let format = kudelma_codecs::flac::Format {
        sample_rate: 48_000,
        channels: 1,
        bits: 24,
    };
    let mut writer = kudelma_codecs::flac::Writer::new(format).unwrap();
    writer.write(&[steps]).unwrap();
    let bytes = writer.finish().unwrap();
    fs::write(path, &bytes).unwrap();
    bytes
}

/// [`odd_file`] in place of the file at `path`, as by another program. Its time is an
/// hour before that of the old file: two writes in one tick of the system's clock can
/// have the same time.
fn change_file(path: &Path, steps: &[i32]) -> Vec<u8> {
    let time = fs::metadata(path).unwrap().modified().unwrap();
    let bytes = odd_file(path, steps);
    let handle = File::options().write(true).open(path).unwrap();
    handle
        .set_modified(time - std::time::Duration::from_secs(3600))
        .unwrap();
    bytes
}

/// A saved song with one audio file that only a copy would have the bytes of.
/// The store has loaded it.
fn opened_song(store: &mut AudioStore, path: &Path, steps: &[i32]) -> (Patch, PathBuf, Vec<u8>) {
    save(&mut AudioStore::default(), &song(&audio(0.5)), path);
    let file = path.parent().unwrap().join("Song.audio/a-6-audio.1.flac");
    let bytes = odd_file(&file, steps);
    (open_in(store, path), file, bytes)
}

/// Save As and a recovery copy copy the file that holds the audio, also from
/// another store, and leave no other file behind.
#[test]
fn a_file_that_holds_the_audio_is_copied() {
    let (dir, path) = home("Song.ron");
    let mut store = AudioStore::default();
    let (opened, _, bytes) = opened_song(&mut store, &path, &[256, -512, 1024]);
    let mut recovery = AudioStore::default().with_encoded(store.encoded().clone());
    let copy = dir.path().join("Copy.ron");
    save(&mut store, &opened, &copy);
    let rescued = dir.path().join("Rescued.ron");
    recovery
        .save(opened, &rescued, Purpose::Recovery, write(&rescued))
        .unwrap();
    for folder in ["Copy.audio", "Rescued.audio"] {
        let folder = dir.path().join(folder);
        assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
        assert_eq!(fs::read(folder.join("a-6-audio.1.flac")).unwrap(), bytes);
    }
}

/// A file whose size and time are as they were, but not its samples, is not
/// copied: the new file goes, and the audio is encoded. One of another size is
/// not either, and one that is gone.
#[test]
fn a_file_that_changed_is_not_copied() {
    let changes: [fn(&Path); 3] = [
        |file| {
            let time = fs::metadata(file).unwrap().modified().unwrap();
            let mut bytes = fs::read(file).unwrap();
            let last = bytes.len() - 3;
            bytes[last] ^= 1;
            fs::write(file, bytes).unwrap();
            File::options()
                .write(true)
                .open(file)
                .unwrap()
                .set_modified(time)
                .unwrap();
        },
        |file| fs::write(file, "shorter").unwrap(),
        |file| fs::remove_file(file).unwrap(),
    ];
    for change in changes {
        let (dir, path) = home("Song.ron");
        let mut store = AudioStore::default();
        let (opened, file, bytes) = opened_song(&mut store, &path, &[256, -512, 1024]);
        change(&file);
        let copy = dir.path().join("Copy.ron");
        save(&mut store, &opened, &copy);
        let folder = dir.path().join("Copy.audio");
        assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
        assert_ne!(fs::read(folder.join("a-6-audio.1.flac")).unwrap(), bytes);
        let (bits, steps) = flac(&folder.join("a-6-audio.1.flac"));
        assert_eq!((bits, steps), (16, vec![vec![1, -2, 4]]));
    }
}

/// Audio that was counted by a file which is gone is encoded again. When the new file
/// is larger than what the patch may have, the save fails, and nothing is left.
#[test]
fn a_lost_file_that_comes_out_too_large_fails_the_save() {
    let (dir, path) = home("Song.ron");
    let mut store = AudioStore::default();
    let (opened, file, _) = opened_song(&mut store, &path, &[256, -512, 1024]);
    fs::remove_file(&file).unwrap();
    let copy = dir.path().join("Copy.ron");
    save(&mut store, &opened, &copy);
    let size = fs::metadata(dir.path().join("Copy.audio/a-6-audio.1.flac"))
        .unwrap()
        .len();

    store.limits.files = size - 1;
    let refused = store.save(opened.clone(), &path, Purpose::Save, write(&path));
    assert!(matches!(refused, Err(PatchFileError::AudioTooLarge)), "{refused:?}");
    assert!(!file.exists());
    let other = dir.path().join("Other.ron");
    let refused = store.save(opened, &other, Purpose::Save, write(&other));
    assert!(matches!(refused, Err(PatchFileError::AudioTooLarge)), "{refused:?}");
    assert!(!other.exists() && !dir.path().join("Other.audio").exists());
}

/// A file of which the slot keeps a part is encoded by Save As. A save to the
/// same file leaves it whole.
#[test]
fn a_file_kept_in_part_is_not_copied() {
    let (dir, path) = home("Song.ron");
    let mut store = AudioStore::default();
    // The slot of `open_in` takes 2 s.
    let steps: Vec<i32> = (0..100_000).map(|i| (i % 100) * 256).collect();
    let (opened, file, bytes) = opened_song(&mut store, &path, &steps);
    let copy = dir.path().join("Copy.ron");
    save(&mut store, &opened, &copy);
    let (bits, kept) = flac(&dir.path().join("Copy.audio/a-6-audio.1.flac"));
    assert_eq!((bits, kept[0].len()), (16, 96_000));
    save(&mut store, &opened, &path);
    assert_eq!(fs::read(file).unwrap(), bytes);
}

/// A save to the same file reads no audio file: one with other samples, but the
/// size and time it had, is not noticed.
#[test]
fn a_save_in_place_reads_no_audio() {
    let (_dir, path) = home("Song.ron");
    let mut store = AudioStore::default();
    let (opened, file, bytes) = opened_song(&mut store, &path, &[256, -512, 1024]);
    let time = fs::metadata(&file).unwrap().modified().unwrap();
    let other = vec![0; bytes.len()];
    fs::write(&file, &other).unwrap();
    let handle = File::options().write(true).open(&file).unwrap();
    handle.set_modified(time).unwrap();
    drop(handle);
    save(&mut store, &opened, &path);
    assert_eq!(names(file.parent().unwrap()), ["a-6-audio.1.flac"]);
    assert_eq!(fs::read(&file).unwrap(), other);
}

/// A file in the patch's own folder that only got another time is the same. It is
/// known by that time from then on, and a later save may delete it.
#[test]
fn a_file_with_a_new_time_is_the_same() {
    let (_dir, path) = home("Song.ron");
    let mut store = AudioStore::default();
    let (opened, file, bytes) = opened_song(&mut store, &path, &[256, -512, 1024]);
    let folder = file.parent().unwrap().to_path_buf();
    let hour = std::time::Duration::from_secs(3600);
    let open = || File::options().write(true).open(&file).unwrap();
    open().set_modified(std::time::SystemTime::now() - hour).unwrap();
    let stamp = Stamp::at(&file);
    save(&mut store, &opened, &path);
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
    assert_eq!(fs::read(&file).unwrap(), bytes);
    assert_eq!(store.owned.get(&file).copied(), stamp);
    assert!(
        store
            .files
            .values()
            .any(|(_, files)| files.iter().all(OnDisk::is_there))
    );
    save(&mut store, &song(&audio(0.1)), &path);
    assert_eq!(names(&folder), ["a-6-audio.2.flac"]);
}

/// A file in the patch's own folder that another program changed stays, and the
/// audio gets a new one.
#[test]
fn a_changed_file_in_the_folder_stays() {
    let (_dir, path) = home("Song.ron");
    let mut store = AudioStore::default();
    let (opened, file, _) = opened_song(&mut store, &path, &[256, -512, 1024]);
    let changed = change_file(&file, &[256, -512, 2048]);
    save(&mut store, &opened, &path);
    assert_eq!(names(file.parent().unwrap()), ["a-6-audio.1.flac", "a-6-audio.2.flac"]);
    assert_eq!(fs::read(&file).unwrap(), changed);
    assert_eq!(flac(&file.with_file_name("a-6-audio.2.flac")).1, [[1, -2, 4]]);
}

/// Nothing is copied through a link, put where the file was, or its folder.
#[cfg(unix)]
#[test]
fn a_held_file_is_not_copied_through_a_link() {
    for folder_too in [false, true] {
        let (dir, path) = home("Song.ron");
        let mut store = AudioStore::default();
        let (opened, file, bytes) = opened_song(&mut store, &path, &[256, -512, 1024]);
        let (link, real) = if folder_too {
            (file.parent().unwrap().to_path_buf(), dir.path().join("elsewhere"))
        } else {
            (file.clone(), dir.path().join("elsewhere.flac"))
        };
        fs::rename(&link, &real).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let copy = dir.path().join("Copy.ron");
        save(&mut store, &opened, &copy);
        let written = fs::read(dir.path().join("Copy.audio/a-6-audio.1.flac")).unwrap();
        assert_ne!(written, bytes);
    }
}

/// A patch that opens counts each built-in table it plays once: Basic for any
/// wavetable slot, and Harmonics once for two places, and no file and no
/// place. A patch with no wavetable slot counts none (`docs/design/wavetables.md`,
/// rule 27).
#[test]
fn an_opened_patch_counts_its_builtin_tables_once() {
    let store = AudioStore::default();
    let count = |modules: &str| {
        let patch = Patch::from_ron(&format!("Patch(version: 1, modules: [{modules}])")).unwrap();
        Count::of(store.places(patch, &registry(), 48_000.0), &Limits::PATCH).amounts
    };
    let harmonics = r#"data: {"wavetable": Buffer(builtin: "harmonics")}"#;
    let two = count(&format!(
        r#"(id: 1, kind: "test.wavetable@1", {harmonics}), (id: 2, kind: "test.wavetable@1", {harmonics}), (id: 3, kind: "test.wavetable@1")"#
    ));
    let mb = |bytes: u64| bytes as f64 / 1e6;
    assert!((mb(two.originals) - (6.3 + 0.4)).abs() < 0.05, "{}", mb(two.originals));
    assert_eq!((two.files, two.places), (0, 0));
    let basic = count(r#"(id: 1, kind: "test.wavetable@1")"#);
    assert!((mb(basic.originals) - 0.4).abs() < 0.05, "{}", mb(basic.originals));
    assert_eq!(count(r#"(id: 1, kind: "test.data@1")"#).originals, 0);
}
