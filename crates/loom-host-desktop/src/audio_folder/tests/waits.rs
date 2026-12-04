//! A save whose audio files are made before it (module-data.md, A save that
//! waits).

use super::*;
use std::cell::Cell;

/// What is still to be made, which there has to be.
fn work(store: &mut AudioStore, patch: &Patch, path: &Path, ready: Ready) -> Work {
    match store.plan(patch.clone(), path, ready) {
        Plan::Work(work) => work,
        Plan::Ready(ready) => panic!("nothing to make: {ready:?}"),
    }
}

/// Whether a save has nothing to make.
fn is_ready(store: &mut AudioStore, patch: &Patch, path: &Path) -> bool {
    matches!(store.plan(patch.clone(), path, Ready::default()), Plan::Ready(_))
}

/// Asks to stop at the `last`th question.
fn stop_at(last: usize) -> impl Fn() -> bool {
    let asked = Cell::new(0);
    move || {
        asked.set(asked.get() + 1);
        asked.get() >= last
    }
}

/// Two modules, with audio in each.
fn duet(six: &Arc<Buffer>, seven: &Arc<Buffer>) -> Patch {
    let modules = "modules: [(id: 6, kind: \"test.data@1\"), (id: 7, kind: \"test.data@1\")]";
    patch(modules, &[(6, six), (7, seven)])
}

/// A plan writes nothing, and work writes only files under temporary names. The
/// save gives them their real ones.
#[test]
fn files_get_their_names_with_the_patch() {
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    let mut store = AudioStore::default();
    let song = song(&audio(0.1));
    let work = work(&mut store, &song, &path, Ready::default());
    assert!(!folder.exists());
    let ready = work.run(&never).unwrap();
    assert!(names(&folder).iter().all(|name| is_temp(name)));
    assert_eq!(names(&folder).len(), 1);
    assert!(!path.exists());
    store.save_ready(song.clone(), &path, ready, write(&path)).unwrap();
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
    // A second one has all of it.
    assert!(is_ready(&mut store, &song, &path));
}

/// What was made goes when it is not used, and so does the folder that was made for
/// it. A folder that was there stays.
#[test]
fn files_that_are_not_used_go() {
    for was_there in [false, true] {
        let (dir, path) = home("Song.ron");
        let folder = dir.path().join("Song.audio");
        if was_there {
            fs::create_dir(&folder).unwrap();
        }
        let mut store = AudioStore::default();
        let ready = work(&mut store, &song(&audio(0.1)), &path, Ready::default()).run(&never);
        drop(ready);
        assert_eq!(folder.exists(), was_there);

        // The audio went while its file was made.
        let ready = work(&mut store, &song(&audio(0.1)), &path, Ready::default()).run(&never);
        let empty = patch("modules: []", &[]);
        store.save_ready(empty, &path, ready.unwrap(), write(&path)).unwrap();
        assert!(path.is_file());
        assert_eq!(folder.exists(), was_there);
        assert_eq!(names(&folder), [""; 0]);
    }
}

/// Work that is told to stop, between any two blocks, leaves no file and no folder:
/// with the bytes in memory, with a file to copy, with audio to encode, and with a
/// file that could not be read.
#[test]
fn work_stops_wherever_it_asks() {
    let long = Arc::new(Buffer::new(vec![vec![0.1; 40_000]], 48_000.0));
    let home_of = |case: usize, store: &mut AudioStore| {
        let (dir, path) = home("Song.ron");
        let (copy, folder) = (dir.path().join("Copy.ron"), dir.path().join("Copy.audio"));
        let mut song = song(&long);
        match case {
            0 => store
                .encoded
                .put(long.source(), Arc::new(encode(long.source(), &never).unwrap())),
            1 => drop(save(store, &song, &path)),
            2 => {}
            _ => {
                fs::create_dir(dir.path().join("S.audio")).unwrap();
                fs::write(dir.path().join("S.audio/a.flac"), vec![7; 200_000]).unwrap();
                let data = "data: {\"audio\": Buffer(file: \"S.audio/a.flac\")}";
                song = patch(&format!("modules: [(id: 6, kind: \"test.data@1\", {data})]"), &[]);
                song.set_data_base(dir.path());
            }
        }
        (dir, song, copy, folder)
    };
    for case in 0..4 {
        let mut stops = 0;
        loop {
            let mut store = AudioStore::default();
            let (_dir, song, path, folder) = home_of(case, &mut store);
            let result = work(&mut store, &song, &path, Ready::default()).run(&stop_at(stops + 1));
            match result {
                Err(WorkError::Stopped) => assert!(!folder.exists(), "case {case}, question {stops}"),
                Err(WorkError::Failed(error)) => panic!("case {case}: {error}"),
                Ok(_) => break,
            }
            stops += 1;
        }
        assert!(stops > 1, "case {case} asks only {stops} times");
    }
}

/// A full disk and missing memory each fail the work, and nothing of it is left. An
/// earlier sound of the same save goes too.
#[test]
fn work_that_fails_leaves_nothing() {
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    let first = audio(0.1);
    let mut store = AudioStore::default();
    let mut ready = work(&mut store, &song(&first), &path, Ready::default())
        .run(&never)
        .unwrap();
    assert_eq!(names(&folder).len(), 1);
    let both = duet(&first, &audio(0.2));
    for (fault, reason) in [
        (FULL, "the disk is full"),
        (AudioProblem::Memory, "there is not enough memory"),
    ] {
        store.fault = Some(fault);
        let ready = std::mem::take(&mut ready);
        let failed = work(&mut store, &both, &path, ready).run(&never).unwrap_err();
        let WorkError::Failed(error) = failed else {
            panic!("{failed:?}")
        };
        let expected = format!("could not save audio to Song.audio: {reason}");
        assert_eq!(error.to_string(), expected);
        assert!(!folder.exists());
    }
}

/// Audio that FLAC cannot hold fails the work with a reason of its own, and not
/// with one about the disk.
#[test]
fn audio_that_flac_cannot_hold_says_so() {
    let (_dir, path) = home("Song.ron");
    let none = Arc::new(Buffer::new(vec![Vec::new()], 48_000.0));
    let mut store = AudioStore::default();
    let failed = made(&mut store, &song(&none), &path).unwrap_err();
    let WorkError::Failed(failed) = failed else {
        panic!("{failed:?}")
    };
    let expected = "could not save audio to Song.audio: LoomDSP could not make the file";
    assert_eq!(failed.to_string(), expected);
}

/// A patch that cannot be written takes the audio back, and the folder.
#[test]
fn a_patch_that_is_not_written_takes_its_audio_back() {
    let (dir, path) = home("Song.ron");
    let mut store = AudioStore::default();
    let song = song(&audio(0.1));
    let ready = made(&mut store, &song, &path).unwrap();
    let full = PatchFileError::Audio {
        folder: String::new(),
        reason: FULL,
    };
    assert!(store.save_ready(song.clone(), &path, ready, |_| Err(full)).is_err());
    assert!(!dir.path().join("Song.audio").exists());
    assert!(!is_ready(&mut store, &song, &path));
}

/// Audio that came during the wait, and a new place of audio, are made in another
/// round. What was made before is kept.
#[test]
fn a_new_place_is_made_next() {
    let (dir, path) = home("Song.ron");
    let folder = dir.path().join("Song.audio");
    let one = audio(0.1);
    let mut store = AudioStore::default();
    let ready = work(&mut store, &song(&one), &path, Ready::default()).run(&never);
    let both = duet(&one, &one);
    let next = work(&mut store, &both, &path, ready.unwrap());
    assert_eq!(names(&folder).len(), 1);
    let ready = next.run(&never).unwrap();
    assert_eq!(names(&folder).len(), 2);
    store.save_ready(both, &path, ready, write(&path)).unwrap();
    assert_eq!(names(&folder), ["a-6-audio.1.flac", "a-7-audio.2.flac"]);
}

/// A file that only got another time is read by the work, and not by the save. One
/// that changes after that is not taken for the same.
#[test]
fn a_file_with_a_new_time_is_read_by_the_work() {
    let (_dir, path) = home("Song.ron");
    let mut store = AudioStore::default();
    let (opened, file, _) = opened_song(&mut store, &path, &[256, -512, 1024]);
    let hour = std::time::Duration::from_secs(3600);
    let old = std::time::SystemTime::now() - hour;
    let handle = File::options().write(true).open(&file).unwrap();
    handle.set_modified(old).unwrap();
    drop(handle);
    let ready = made(&mut store, &opened, &path).unwrap();
    assert_eq!(names(file.parent().unwrap()), ["a-6-audio.1.flac"]);
    change_file(&file, &[256, -512, 2048]);
    let again = work(&mut store, &opened, &path, ready).run(&never).unwrap();
    let saved = store.save_ready(opened, &path, again, write(&path)).unwrap();
    let both = ("a-6-audio.1.flac".to_string(), "a-6-audio.2.flac".to_string());
    assert_eq!(saved.changed, [both]);
}

/// A save says which of its own files were missing or changed. Not a Save As, not
/// for files of another place, and not for what a clean-up deleted.
#[test]
fn lost_files_are_said() {
    let (dir, path) = home("Song.ron");
    let file = |number: u32| dir.path().join(format!("Song.audio/a-6-audio.{number}.flac"));
    let first = audio(0.1);
    let mut store = AudioStore::default();
    let saved = save(&mut store, &song(&first), &path);
    assert!(saved.missing.is_empty() && saved.changed.is_empty());

    fs::remove_file(file(1)).unwrap();
    let copy = save(&mut store, &song(&first), &dir.path().join("Copy.ron"));
    assert!(copy.missing.is_empty() && copy.changed.is_empty());
    let saved = save(&mut store, &song(&first), &path);
    assert_eq!(saved.missing, ["a-6-audio.1.flac"]);
    assert!(saved.changed.is_empty());

    fs::write(file(1), "theirs").unwrap();
    let saved = save(&mut store, &song(&first), &path);
    assert!(saved.missing.is_empty());
    assert_eq!(saved.changed.len(), 1);
    assert_eq!(fs::read(file(1)).unwrap(), b"theirs");

    // The clean-up deletes the second file, and then that audio is back.
    save(&mut store, &song(&audio(0.2)), &path);
    assert!(!file(2).exists());
    let saved = save(&mut store, &song(&first), &path);
    assert!(saved.missing.is_empty() && saved.changed.is_empty());
}

/// A file that could not be read is copied by the work, under the same limits.
#[test]
fn unread_files_are_copied_by_the_work() {
    let (dir, path) = home("Song.ron");
    fs::create_dir(dir.path().join("S.audio")).unwrap();
    fs::write(dir.path().join("S.audio/a.flac"), "from a later version").unwrap();
    let large = File::create(dir.path().join("S.audio/b.flac")).unwrap();
    large.set_len(MAX_COPY + 1).unwrap();
    let module = |id: u32, file: &str| {
        format!("(id: {id}, kind: \"test.data@1\", data: {{\"audio\": Buffer(file: \"S.audio/{file}\")}})")
    };
    let modules = [(6, "a.flac"), (7, "b.flac"), (8, "gone.flac")].map(|(id, file)| module(id, file));
    let mut song = patch(&format!("modules: [{}]", modules.join(", ")), &[]);
    song.set_data_base(dir.path());
    // The large file still counts where it is, so the store has room for it.
    let mut store = AudioStore::default();
    store.limits.files = 2 * MAX_COPY;
    let saved = save(&mut store, &song, &path);
    assert_eq!(names(&dir.path().join("Song.audio")), ["a-6-audio.1.flac"]);
    assert_eq!(saved.left_behind.len(), 1);
    assert_eq!(saved.left_behind[0].reason, LeftReason::TooLarge);
}

/// A store that learns from another finds its files, and may delete none of them.
#[test]
fn a_store_learns_files_and_owns_none() {
    let (dir, path) = home("Song.ron");
    let one = audio(0.1);
    let mut store = AudioStore::default();
    save(&mut store, &song(&one), &path);
    let mut other = AudioStore::default();
    assert!(!is_ready(&mut other, &song(&one), &path));
    other.learn(&store);
    assert!(is_ready(&mut other, &song(&one), &path));
    save(&mut other, &song(&audio(0.2)), &path);
    assert_eq!(
        names(&dir.path().join("Song.audio")),
        ["a-6-audio.1.flac", "a-6-audio.2.flac"]
    );
}

/// Audio whose load ends during the work of a Save As is the copy that was made of
/// its file, when that has the same bytes. Nothing is written again.
#[test]
fn a_copy_is_used_once_its_audio_is_loaded() {
    let (dir, path) = home("Song.ron");
    let copy = dir.path().join("Copy.ron");
    let mut store = AudioStore::default();
    let (_, _, bytes) = opened_song(&mut store, &path, &[256, -512, 1024]);
    let ready = work(&mut store, &load(&path).unwrap(), &copy, Ready::default()).run(&never);
    let loaded = open_in(&mut store, &path);
    let Plan::Ready(ready) = store.plan(loaded.clone(), &copy, ready.unwrap()) else {
        panic!("made twice")
    };
    store.save_ready(loaded, &copy, ready, write(&copy)).unwrap();
    let folder = dir.path().join("Copy.audio");
    assert_eq!(names(&folder), ["a-6-audio.1.flac"]);
    assert_eq!(fs::read(folder.join("a-6-audio.1.flac")).unwrap(), bytes);
}

/// When the copy has other bytes, the audio is made, and that round does not count.
/// It is let off once for each file.
#[test]
fn a_round_for_a_named_file_does_not_count() {
    let (dir, path) = home("Song.ron");
    let copy = dir.path().join("Copy.ron");
    let mut store = AudioStore::default();
    let (_, file, _) = opened_song(&mut store, &path, &[256, -512, 1024]);
    let first = work(&mut store, &load(&path).unwrap(), &copy, Ready::default());
    assert!(first.counts());
    let ready = first.run(&never).unwrap();
    change_file(&file, &[256, -512, 2048]);
    let loaded = open_in(&mut store, &path);
    let next = work(&mut store, &loaded, &copy, ready);
    assert!(!next.counts());
    assert!(names(&dir.path().join("Copy.audio")).is_empty(), "the copy went");
    let ready = next.run(&never).unwrap();
    // Another load of the same file is a change.
    change_file(&file, &[256, -512, 4096]);
    let loaded = open_in(&mut store, &path);
    let next = work(&mut store, &loaded, &copy, ready);
    assert!(next.counts());
}

/// Work that panics in its first file leaves no folder.
#[test]
fn work_that_panics_leaves_no_folder() {
    let (dir, path) = home("Song.ron");
    let audio = audio(0.1);
    let bytes = Arc::new(encode(audio.source(), &never).unwrap());
    for (asks, made) in [(1, false), (3, true)] {
        let mut store = AudioStore::default();
        store.encoded.put(audio.source(), Arc::clone(&bytes));
        let work = work(&mut store, &song(&audio), &path, Ready::default());
        let asked = Cell::new(0);
        let seen = Cell::new(None);
        let folder = dir.path().join("Song.audio");
        let panics = || {
            asked.set(asked.get() + 1);
            if asked.get() == asks {
                seen.set(Some(folder.exists()));
                panic!("a bug")
            }
            false
        };
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work.run(&panics)));
        assert!(caught.is_err());
        assert_eq!(seen.get(), Some(made), "the folder as it stopped");
        assert!(!folder.exists());
    }
}

/// A folder that a stopped save made goes with the save that came after it, when that
/// is stopped too. One that was written keeps it.
#[test]
fn a_folder_goes_with_the_last_save_that_stops() {
    for written in [false, true] {
        let (dir, path) = home("Song.ron");
        let folder = dir.path().join("Song.audio");
        let mut store = AudioStore::default();
        let song = song(&audio(0.1));
        let first = work(&mut store, &song, &path, Ready::default()).run(&never).unwrap();
        let second = work(&mut store, &song, &path, Ready::default()).run(&never).unwrap();
        drop(first);
        assert!(folder.exists());
        if written {
            store.save_ready(song, &path, second, write(&path)).unwrap();
        } else {
            drop(second);
        }
        assert_eq!(folder.exists(), written);
        if written {
            // Of a save that was written: it is the player's now.
            fs::remove_file(folder.join("a-6-audio.1.flac")).unwrap();
            let next = self::song(&audio(0.2));
            drop(work(&mut store, &next, &path, Ready::default()).run(&never));
            assert!(folder.exists());
        }
    }
}

/// A folder that a stopped save deletes between the look at it and the first file is
/// made again.
#[test]
fn a_folder_that_goes_is_made_again() {
    let (dir, _) = home("Song.ron");
    let path = dir.path().join("Song.audio");
    let folder = Folder::new(path.clone(), false).vanishing();
    let temp = folder.temp(|file| file.write_all(b"audio")).unwrap();
    assert_eq!(fs::read(temp.path()).unwrap(), b"audio");
    drop(temp);
    drop(folder);
    assert!(!path.exists());
}
