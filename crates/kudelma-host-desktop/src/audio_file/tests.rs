use super::*;
use kudelma_core::Samples;
use kudelma_test::TempDir;
use std::fs;

/// A slot with these limits.
fn slot(channels: usize, seconds: f32, frame_length: Option<u32>) -> BufferSpec {
    BufferSpec {
        channels,
        max_seconds: seconds,
        frame_length,
        wavetable: false,
        files: true,
    }
}

/// A load into `limits`, for an engine at `sample_rate`.
fn load_for(limits: BufferSpec, sample_rate: f32) -> Load<'static> {
    Load {
        limits,
        sample_rate,
        room: Amounts::ALL,
        slices: Vec::new(),
        stop: &|| false,
    }
}

/// Writes a 32-bit float file.
fn write(path: &Path, rate: u32, channels: &[Vec<f32>]) {
    let audio = kudelma_analysis::Audio {
        sample_rate: rate,
        channels: channels.to_vec(),
    };
    kudelma_analysis::write_wav(path, &audio).unwrap();
}

/// Writes a mono FLAC file of 16 bits, as a patch's own file is.
fn write_flac(path: &Path, rate: u32, samples: &[i32]) {
    let format = kudelma_codecs::flac::Format {
        sample_rate: rate,
        channels: 1,
        bits: 16,
    };
    let mut writer = kudelma_codecs::flac::Writer::new(format).unwrap();
    writer.write(&[samples]).unwrap();
    fs::write(path, writer.finish().unwrap()).unwrap();
}

/// These samples as 24 bits hold them.
fn in_24_bits(samples: &[f32]) -> Vec<f32> {
    samples
        .iter()
        .map(|&s| (s * 8_388_608.0).round() / 8_388_608.0)
        .collect()
}

/// A folder with one file `k.wav` in it.
fn file(rate: u32, channels: &[Vec<f32>]) -> (TempDir, PathBuf) {
    let dir = TempDir::new("audio-file");
    let path = dir.path().join("k.wav");
    write(&path, rate, channels);
    (dir, path)
}

/// A file at the engine's rate arrives as 24 bits hold it, in one allocation.
#[test]
fn a_file_at_the_engine_rate_is_exact() {
    let audio = [vec![0.1, -0.7, 0.33], vec![0.2, 0.4, -0.9]];
    let (_dir, path) = file(48_000, &audio);
    let mut load = load_for(slot(2, 1.0, None), 48_000.0);
    load.slices = vec![2, 1];
    let loaded = load_chosen(&path, &load).unwrap();
    assert_eq!(loaded.buffer.channel(0), in_24_bits(&audio[0]));
    assert_eq!(loaded.buffer.channel(1), in_24_bits(&audio[1]));
    assert_eq!(loaded.buffer.bytes(), 24);
    assert_eq!(loaded.buffer.source_slices(), [1, 2]);
    let rounded = Changes {
        to_24_bits: true,
        ..Changes::default()
    };
    assert_eq!(loaded.changes, rounded);
    assert_eq!(loaded.changes.texts(), Vec::<String>::new());
    assert_eq!(loaded.stamp, Stamp::at(&path));
}

/// A 48 kHz file in a 44.1 kHz engine has the right length and pitch, and the
/// audio as it was loaded is kept.
#[test]
fn a_file_at_another_rate_is_resampled() {
    let tone = |rate: f64, n: usize| 0.9 * (std::f64::consts::TAU * 440.0 * n as f64 / rate).sin() as f32;
    let audio: Vec<f32> = (0..48_000).map(|n| tone(48_000.0, n)).collect();
    let (_dir, path) = file(48_000, std::slice::from_ref(&audio));
    let loaded = load_chosen(&path, &load_for(slot(1, 2.0, None), 44_100.0)).unwrap();
    assert_eq!(loaded.buffer.frames(), 44_100);
    assert_eq!(loaded.buffer.sample_rate(), 44_100.0);
    assert_eq!(loaded.buffer.source().channel(0), in_24_bits(&audio));
    for n in 1_000..43_000 {
        let error = loaded.buffer.channel(0)[n] - tone(44_100.0, n);
        assert!(error.abs() < 1e-4, "frame {n}: {error}");
    }
}

/// A table's frames are shapes, so they are the same at any engine rate, and
/// only whole frames are kept.
#[test]
fn a_table_is_never_resampled() {
    let audio: Vec<f32> = (0..10).map(|n| n as f32 / 10.0).collect();
    let (_dir, path) = file(48_000, std::slice::from_ref(&audio));
    let loaded = load_chosen(&path, &load_for(slot(1, 2.0, Some(4)), 44_100.0)).unwrap();
    assert_eq!(loaded.buffer.channel(0), in_24_bits(&audio[..8]));
    assert_eq!(loaded.changes.kept, None, "two of two whole frames");
    let refused = load_chosen(&path, &load_for(slot(1, 2.0, Some(2048)), 44_100.0)).unwrap_err();
    assert_eq!(refused.to_string(), "it is shorter than one frame of 2048 samples");
    let (_dir, path) = file(48_000, &[vec![0.5; 300]]);
    let loaded = load_chosen(&path, &load_for(slot(1, 2.0, Some(1)), 44_100.0)).unwrap();
    assert_eq!(loaded.changes.texts(), ["kept the first 256 frames of 300"]);
}

/// A file longer than the slot keeps its start, and says so.
#[test]
fn a_long_file_keeps_its_start() {
    let audio: Vec<f32> = (0..24_000).map(|n| n as f32 / 32_768.0).collect();
    let (_dir, path) = file(8_000, std::slice::from_ref(&audio));
    let loaded = load_chosen(&path, &load_for(slot(1, 1.0, None), 8_000.0)).unwrap();
    assert_eq!(loaded.buffer.channel(0), &audio[..8_000]);
    assert_eq!(loaded.changes.texts(), ["kept the first 1.0 s of 3.0 s"]);
    let loaded = load_chosen(&path, &load_for(slot(1, 1.0, None), 48_000.0)).unwrap();
    assert_eq!(loaded.buffer.frames(), 48_000);
}

/// Slice points the audio has no place for are left out, with a message: past
/// its end, and past the most a buffer has.
#[test]
fn slice_points_that_are_left_out_are_said() {
    let (_dir, path) = file(48_000, &[vec![0.5; 100]]);
    let texts = |slices: Vec<usize>| {
        let mut load = load_for(slot(1, 1.0, None), 48_000.0);
        load.slices = slices;
        load_chosen(&path, &load).unwrap().changes.texts()
    };
    // Neither the order nor a point that is there twice is a loss.
    assert_eq!(texts(vec![50, 10, 10]), Vec::<String>::new());
    assert_eq!(texts(vec![50, 100]), ["1 slice point was left out"]);
    assert_eq!(texts((0..66).collect()), ["2 slice points were left out"]);
}

/// Stereo is averaged into a mono slot, and says so. Mono in a stereo slot
/// stays one channel that plays on both sides.
#[test]
fn channels_fit_the_slot() {
    let (_dir, path) = file(48_000, &[vec![1.0, 0.0], vec![0.0, 0.5]]);
    let loaded = load_chosen(&path, &load_for(slot(1, 1.0, None), 48_000.0)).unwrap();
    assert_eq!(loaded.buffer.channel(0), [0.5, 0.25]);
    assert_eq!(loaded.changes.texts(), ["mixed to mono"]);
    let (_dir, path) = file(48_000, &[vec![0.75, 0.5]]);
    let loaded = load_chosen(&path, &load_for(slot(2, 1.0, None), 48_000.0)).unwrap();
    assert_eq!(loaded.buffer.channels(), 1);
    assert_eq!(loaded.buffer.channel(1), [0.75, 0.5]);
}

/// Samples that are no number or infinite become silent and huge ones are held
/// to the limit, whatever happens to them after: one NaN can silence a filter
/// for good.
#[test]
fn no_sample_is_unsafe() {
    let bad = vec![f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -1e30, 1e-40, 0.5];
    let (_dir, path) = file(48_000, &[bad.clone(), vec![0.5; 7]]);
    let loaded = load_chosen(&path, &load_for(slot(2, 1.0, None), 48_000.0)).unwrap();
    assert_eq!(loaded.buffer.channel(0), [0.0, 0.0, 0.0, 1000.0, -1000.0, 0.0, 0.5]);
    assert_eq!(
        loaded.changes.texts(),
        ["3 bad samples were silenced", "2 too loud samples were limited"]
    );
    // Averaged: the other side is kept where one was silenced.
    let loaded = load_chosen(&path, &load_for(slot(1, 1.0, None), 48_000.0)).unwrap();
    assert_eq!(&loaded.buffer.channel(0)[..3], [0.25; 3]);
    // Resampled, where the filter could ring past the limit.
    for rate in [44_100.0, 96_000.0] {
        let loaded = load_chosen(&path, &load_for(slot(1, 1.0, None), rate)).unwrap();
        let played = loaded.buffer.channel(0);
        assert!(
            played.iter().all(|s| s.is_finite() && s.abs() <= Samples::LIMIT),
            "{played:?}"
        );
    }
}

/// A file that the player loads takes no more than the room that is left. Audio that
/// makes it exactly full fits.
#[test]
fn a_full_patch_refuses_audio() {
    let (_dir, path) = file(8_000, &[vec![0.5; 8_000]]);
    let limits = slot(1, 60.0, None);
    let with = |room: Amounts, sample_rate: f32| {
        let load = Load {
            room,
            ..load_for(limits, sample_rate)
        };
        load_chosen(&path, &load).map(|_| ())
    };
    let no_room = |limit| Err(LoadError::NoRoom(limit));
    let full = Amounts {
        originals: 32_000,
        ..Amounts::ALL
    };
    assert_eq!(with(full, 8_000.0), Ok(()));
    let one_less = Amounts {
        originals: 31_999,
        ..full
    };
    assert_eq!(with(one_less, 8_000.0), no_room(Limit::Memory));
    // Audio at another rate also takes the room of what the engine plays.
    let converted = Amounts {
        converted: 192_000,
        ..full
    };
    assert_eq!(with(converted, 48_000.0), Ok(()));
    let less = Amounts {
        converted: 191_999,
        ..full
    };
    assert_eq!(with(less, 48_000.0), no_room(Limit::Rate(48_000)));
    assert_eq!(with(less, 8_000.0), Ok(()));
}

/// A bug in the work on a file is an error, not a crash.
#[test]
fn a_panic_is_an_error() {
    assert_eq!(guarded::<()>("a.wav", || panic!("a bug")), Err(LoadError::Failed));
}

/// A name in the folder `base`.
fn named(base: &Path, file: &str) -> AudioFile {
    AudioFile {
        file: file.to_string(),
        frame_length: None,
        slices: Vec::new(),
        scale: kudelma_core::Scale::ONE,
        base: Some(base.into()),
    }
}

/// What a look finds of the file `reference` names in `base`.
fn look(base: &Path, reference: &str) -> Seen {
    let text = r#"Patch(version: 1, modules: [
        (id: 1, kind: "test.data@1", data: {"audio": Buffer(file: "S.audio/a.flac")}),
    ])"#;
    let mut patch = kudelma_patch::Patch::from_ron(text).unwrap();
    patch.each_data(|_, _, entry| {
        if let kudelma_patch::data::PatchData::Buffer(buffer) = entry {
            buffer.file = reference.to_string();
            buffer.base = Some(base.into());
        }
    });
    let mut names = Named::default();
    names.add(&patch);
    names.look(&Reading::of(&names), &|| false).get(base, reference)
}

/// A patch's file is read from its folder only: never from outside it, never
/// through a link, and never from something that is no file.
#[test]
fn a_named_file_stays_in_its_folder() {
    let dir = TempDir::new("audio-file");
    let base = dir.path();
    fs::create_dir(base.join("Song.audio")).unwrap();
    write_flac(&base.join("Song.audio/a.flac"), 48_000, &[16_384; 4]);
    write_flac(&base.join("outside.flac"), 48_000, &[16_384; 4]);
    let load = load_for(slot(1, 1.0, None), 48_000.0);
    let good = look(base, "Song.audio/a.flac");
    // The look and the load each have these rules, so the load is told that all is
    // well.
    let read = |file: &str| {
        let loaded = load_named(&named(base, file), &good, &load).map(|_| ());
        let seen = match look(base, file) {
            Seen::Audio(_) => Ok(()),
            Seen::Not { why, .. } => Err(why),
        };
        assert_eq!(seen, loaded, "{file}");
        loaded
    };
    assert_eq!(read("Song.audio/a.flac"), Ok(()));
    for bad in [
        "../outside.flac",
        "Song.audio/../outside.flac",
        "/etc/passwd",
        "outside.flac",
        "Song.audio/a/b.flac",
    ] {
        assert_eq!(read(bad), Err(LoadError::NotAllowed), "{bad}");
    }
    assert!(read("Song.audio/b.flac").unwrap_err().is_missing());
    assert!(read("Other.audio/a.flac").unwrap_err().is_missing());
    fs::create_dir(base.join("Song.audio/dir.flac")).unwrap();
    assert!(read("Song.audio/dir.flac").is_err());
    let none = AudioFile {
        base: None,
        ..named(base, "Song.audio/a.flac")
    };
    assert_eq!(load_named(&none, &good, &load).unwrap_err(), LoadError::NotAllowed);

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(base.join("outside.flac"), base.join("Song.audio/link.flac")).unwrap();
        assert_eq!(read("Song.audio/link.flac"), Err(LoadError::NotAllowed));
        symlink(base.join("Song.audio"), base.join("Link.audio")).unwrap();
        assert_eq!(read("Link.audio/a.flac"), Err(LoadError::NotAllowed));
        // A pipe nothing writes to must not hold up the app.
        let pipe = base.join("Song.audio/pipe.flac");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        if made.is_ok_and(|status| status.success()) {
            assert_eq!(read("Song.audio/pipe.flac"), Err(LoadError::NotAllowed));
        }
    }
}

/// A junction, the link to a folder that any Windows user can make, is no folder.
#[cfg(windows)]
#[test]
fn a_junction_is_no_folder() {
    let dir = TempDir::new("audio-junction");
    let real = dir.path().join("real");
    fs::create_dir(&real).unwrap();
    let junction = dir.path().join("Song.audio");
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&junction)
        .arg(&real)
        .output()
        .unwrap();
    assert!(made.status.success());
    assert_eq!(check_folder(&real), Ok(()));
    assert_eq!(check_folder(&junction), Err(LoadError::NotAllowed));
}

/// A player may choose a file through a link.
#[cfg(unix)]
#[test]
fn a_chosen_file_may_be_a_link() {
    let (dir, path) = file(48_000, &[vec![0.5; 4]]);
    let link = dir.path().join("link.wav");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    assert!(load_chosen(&link, &load_for(slot(1, 1.0, None), 48_000.0)).is_ok());
}

/// A FLAC file that does not say how long it is can be chosen. It is counted no
/// further than the slot's end. What any FLAC file holds past that is not said.
#[test]
fn a_file_that_does_not_say_its_length_is_counted() {
    let dir = TempDir::new("audio-file");
    let path = dir.path().join("a.flac");
    write_flac(&path, 8_000, &[16_384; 8_000]);
    let mut bytes = fs::read(&path).unwrap();
    // The 36 bits of the count.
    bytes[21] &= 0xf0;
    bytes[22..26].fill(0);
    fs::write(&path, bytes).unwrap();
    let take = |seconds, frame_length| {
        let loaded = load_chosen(&path, &load_for(slot(1, seconds, frame_length), 8_000.0)).unwrap();
        (loaded.buffer.frames(), loaded.changes.texts())
    };
    assert_eq!(take(2.0, None), (8_000, vec![]));
    assert_eq!(take(1.0, None), (8_000, vec![]));
    assert_eq!(take(0.5, None), (4_000, vec!["kept the first 0.5 s".into()]));
    // A stated length is not checked when only the start is read.
    write_flac(&path, 8_000, &[16_384; 8_000]);
    assert_eq!(take(0.5, None), (4_000, vec!["kept the first 0.5 s".into()]));
    assert_eq!(take(2.0, Some(16)), (4_096, vec!["kept the first 256 frames".into()]));
    assert_eq!(take(2.0, Some(2_048)), (6_144, vec![]));
    assert_eq!(take(2.0, Some(16)), (4_096, vec!["kept the first 256 frames".into()]));
}

/// A chosen file counts as the FLAC file a save writes for it, not by its size on disk.
/// A sine in a WAV file larger than the limit of files encodes to much less, and fits.
#[test]
fn a_chosen_file_counts_as_its_flac() {
    // A WAV file of 32-bit samples takes 4 bytes a sample, so this is just over the limit.
    let frames = (FILES / 4 + 48_000) as usize;
    let sine = (0..frames).map(|frame| (frame as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.5);
    let (_dir, path) = file(48_000, &[sine.collect()]);
    assert!(fs::metadata(&path).unwrap().len() > FILES);
    let load = Load {
        room: Amounts {
            files: FILES,
            ..Amounts::ALL
        },
        ..load_for(slot(1, 60.0, None), 48_000.0)
    };
    let loaded = load_chosen(&path, &load).unwrap();
    assert_eq!(loaded.buffer.frames(), frames);
    let flac = loaded.encoded.unwrap().len() as u64;
    assert!(flac > FILES / 10 && flac < FILES, "{flac} bytes");
}

/// A file that does not say how long it is is counted no further than the room that
/// is left in the patch. One that just fits is not refused.
#[test]
fn a_file_that_does_not_say_its_length_is_counted_up_to_the_room() {
    let dir = TempDir::new("audio-file");
    let path = dir.path().join("a.flac");
    write_flac(&path, 8_000, &[16_384; 8_000]);
    let mut bytes = fs::read(&path).unwrap();
    bytes[21] &= 0xf0;
    bytes[22..26].fill(0);
    fs::write(&path, bytes).unwrap();
    let take = |originals: u64| {
        let mut load = load_for(slot(1, 2.0, None), 8_000.0);
        load.room = Amounts {
            originals,
            ..Amounts::ALL
        };
        load_chosen(&path, &load).map(|loaded| loaded.buffer.frames())
    };
    assert_eq!(take(u64::MAX), Ok(8_000));
    assert_eq!(take(32_000), Ok(8_000));
    assert_eq!(take(31_999), Err(LoadError::NoRoom(Limit::Memory)));

    // A slot of frames counts a whole frame past the room, so a file it would keep
    // more of is refused, not cut to the room. One that fits is kept.
    let take = |path: &Path, originals: u64| {
        let mut load = load_for(slot(1, 2.0, Some(64)), 8_000.0);
        load.room = Amounts {
            originals,
            ..Amounts::ALL
        };
        load_chosen(path, &load).map(|loaded| loaded.buffer.frames())
    };
    assert_eq!(take(&path, 400), Err(LoadError::NoRoom(Limit::Memory)));
    let short = dir.path().join("b.flac");
    write_flac(&short, 8_000, &[16_384; 102]);
    let mut bytes = fs::read(&short).unwrap();
    bytes[21] &= 0xf0;
    bytes[22..26].fill(0);
    fs::write(&short, bytes).unwrap();
    assert_eq!(take(&short, 400), Ok(64));
}

/// A file with more than two channels is refused, and so is one whose checksum
/// over all samples is wrong, but only when the slot keeps all of it: then the
/// load reads to the end.
#[test]
fn a_flac_file_is_whole_or_its_start_is() {
    let dir = TempDir::new("audio-file");
    let path = dir.path().join("a.flac");
    write_flac(&path, 8_000, &[16_384; 8_000]);
    let good = fs::read(&path).unwrap();
    let load =
        |seconds| load_chosen(&path, &load_for(slot(1, seconds, None), 8_000.0)).map(|loaded| loaded.buffer.frames());
    let mut surround = good.clone();
    surround[20] |= 0b1010;
    fs::write(&path, surround).unwrap();
    let refused = load(1.0).unwrap_err();
    assert_eq!(refused.to_string(), "it has more than 2 channels; use mono or stereo");
    let mut wrong = good;
    wrong[30] ^= 1;
    fs::write(&path, wrong).unwrap();
    assert_eq!(
        load(1.0).unwrap_err().to_string(),
        "the file is damaged, or is not plain FLAC"
    );
    assert_eq!(load(0.5), Ok(4_000), "each frame has a checksum of its own");
}

/// A FLAC file that states more audio than its bytes can hold is refused before
/// memory is taken for it.
#[test]
fn a_claim_past_what_a_file_can_hold_is_refused() {
    let dir = TempDir::new("audio-file");
    let path = dir.path().join("a.flac");
    write_flac(&path, 48_000, &[16_384; 8_000]);
    let mut bytes = fs::read(&path).unwrap();
    bytes[21] |= 0x0f;
    bytes[22..26].fill(0xff);
    fs::write(&path, bytes).unwrap();
    let load = load_for(slot(1, 1_800.0, None), 48_000.0);
    assert_eq!(load_chosen(&path, &load).unwrap_err(), LoadError::Incomplete);
}

/// Every reason is a sentence for a player, with no path and no text of the
/// system's.
#[test]
fn reasons_are_plain() {
    assert_eq!(
        LoadError::System(io::ErrorKind::NotFound).to_string(),
        "the file is missing"
    );
    assert_eq!(
        LoadError::Channels(6).to_string(),
        "it has 6 channels; use mono or stereo"
    );
    let file = named(Path::new("/x"), "Song.audio/a-6-table.1.flac");
    assert_eq!(
        missing_text(
            "Wave\u{202e}table",
            &file,
            LoadError::System(io::ErrorKind::NotFound),
            true
        ),
        "Missing audio for \"Wavetable\": \"Song.audio/a-6-table.1.flac\""
    );
    assert_eq!(
        missing_text("Wavetable", &file, LoadError::Incomplete, true),
        "Missing audio for \"Wavetable\": \"Song.audio/a-6-table.1.flac\" (the file is incomplete)"
    );
    let changed = |is_opening| missing_text("Wavetable", &file, LoadError::Changed, is_opening);
    assert_eq!(
        changed(true),
        "\"a-6-table.1.flac\" changed while the patch was opening"
    );
    assert_eq!(
        changed(false),
        "\"a-6-table.1.flac\" changed on the disk, so its audio was not loaded"
    );
    assert_eq!(
        silent_text("A\" for 1 Hz", 96_000.0).split(": ").next().unwrap(),
        "Could not convert the audio of \"A' for 1 Hz\" for 96 kHz"
    );
}

/// A file the player chose comes with the bytes of its file in a patch, and
/// they hold the same audio. A file a patch names comes with none.
#[test]
fn a_chosen_file_is_encoded_at_once() {
    let (dir, path) = file(48_000, &[vec![0.1, -0.7, 0.33, 0.0]]);
    let load = load_for(slot(1, 1.0, None), 48_000.0);
    let loaded = load_chosen(&path, &load).unwrap();
    let folder = dir.path().join("Song.audio");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("a-6-audio.1.flac"), &**loaded.encoded.unwrap()).unwrap();
    let mut file = named(dir.path(), "Song.audio/a-6-audio.1.flac");
    file.scale = loaded.buffer.source().scale();
    let seen = look(dir.path(), &file.file);
    let again = load_named(&file, &seen, &load).unwrap();
    assert_eq!(again.buffer.channel(0), loaded.buffer.channel(0));
    assert!(again.encoded.is_none());
}

/// A load gives up wherever it asks: also while it is converted, while a chosen file is
/// encoded, and before the digest of a named one is ready. It asks for each block.
#[test]
fn a_load_stops_wherever_it_asks() {
    let samples: Vec<f32> = (0..50_000).map(|frame| (frame as f32 * 0.01).sin()).collect();
    let (dir, path) = file(48_000, &[samples]);
    let chosen = load_chosen(&path, &load_for(slot(1, 2.0, None), 48_000.0)).unwrap();
    let bytes = chosen.encoded.as_deref().unwrap();
    std::fs::create_dir(dir.path().join("Song.audio")).unwrap();
    std::fs::write(dir.path().join("Song.audio/a-6-audio.1.flac"), &**bytes).unwrap();
    let mut file = named(dir.path(), "Song.audio/a-6-audio.1.flac");
    file.scale = chosen.buffer.source().scale();

    let seen = look(dir.path(), &file.file);
    for by_name in [false, true] {
        let load = |most: usize| {
            let asked = std::cell::Cell::new(0);
            let stop = || asked.replace(asked.get() + 1) >= most;
            let load = Load {
                stop: &stop,
                ..load_for(slot(1, 2.0, None), 44_100.0)
            };
            let result = if by_name {
                load_named(&file, &seen, &load)
            } else {
                load_chosen(&path, &load)
            };
            (result.map(|loaded| loaded.digest.is_some()), asked.get())
        };
        let (result, asks) = load(usize::MAX);
        assert_eq!(result, Ok(by_name));
        // Each of its 12 blocks is read and converted, and a chosen one encoded.
        let steps = if by_name { 2 } else { 3 };
        assert!(asks >= 12 * steps, "{asks}");
        for most in 0..asks {
            assert_eq!(load(most).0, Err(LoadError::Stopped), "at {most} of {asks}");
        }
    }
}

/// A file has a digest only when the slot keeps all of it, also when what it leaves out
/// is less than a frame and is not said.
#[test]
fn only_a_file_kept_whole_has_a_digest() {
    let dir = TempDir::new("audio-file");
    fs::create_dir(dir.path().join("Song.audio")).unwrap();
    let path = dir.path().join("Song.audio/a-6-audio.1.flac");
    let digest = |frames: usize, frame_length| {
        write_flac(&path, 48_000, &vec![256; frames]);
        let file = named(dir.path(), "Song.audio/a-6-audio.1.flac");
        let seen = look(dir.path(), &file.file);
        let loaded = load_named(&file, &seen, &load_for(slot(1, 2.0, frame_length), 48_000.0)).unwrap();
        assert!(loaded.changes.texts().is_empty());
        loaded.digest.is_some()
    };
    assert!(digest(2_048, Some(2_048)));
    assert!(!digest(2_050, Some(2_048)));
    assert!(digest(2_050, None));
}

mod wavetable;
