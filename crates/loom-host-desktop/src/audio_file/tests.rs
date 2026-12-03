use super::*;
use std::fs;

/// A slot with these limits.
fn slot(channels: usize, seconds: f32, frame_length: Option<u32>) -> BufferSpec {
    BufferSpec {
        channels,
        max_seconds: seconds,
        frame_length,
    }
}

/// A load into `limits`, for an engine at `sample_rate`.
fn load_for(limits: BufferSpec, sample_rate: f32) -> Load<'static> {
    Load {
        limits,
        sample_rate,
        room: Room::ALL,
        slots: 1,
        slices: Vec::new(),
        stop: &|| false,
    }
}

/// Writes a 32-bit float file.
fn write(path: &Path, rate: u32, channels: &[Vec<f32>]) {
    let spec = hound::WavSpec {
        channels: channels.len() as u16,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(path, spec).unwrap();
    for frame in 0..channels[0].len() {
        for channel in channels {
            wav.write_sample(channel[frame]).unwrap();
        }
    }
    wav.finalize().unwrap();
}

/// A folder with one file `k.wav` in it.
fn file(rate: u32, channels: &[Vec<f32>]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("k.wav");
    write(&path, rate, channels);
    (dir, path)
}

/// A file at the engine's rate arrives bit for bit, in one allocation.
#[test]
fn a_file_at_the_engine_rate_is_exact() {
    let audio = [vec![0.1, -0.7, 0.33], vec![0.2, 0.4, -0.9]];
    let (_dir, path) = file(48_000, &audio);
    let mut load = load_for(slot(2, 1.0, None), 48_000.0);
    load.slices = vec![2, 1];
    let loaded = load_chosen(&path, &load).unwrap();
    assert_eq!(loaded.buffer.channel(0), audio[0]);
    assert_eq!(loaded.buffer.channel(1), audio[1]);
    assert_eq!(loaded.buffer.bytes(), 24);
    assert_eq!(loaded.buffer.source_slices(), [1, 2]);
    assert_eq!(loaded.changes, Changes::default());
    assert_eq!(loaded.stamp, Stamp::at(&path));
}

/// A 48 kHz file in a 44.1 kHz engine has the right length and pitch, and the
/// audio as it was loaded is kept.
#[test]
fn a_file_at_another_rate_is_resampled() {
    let tone = |rate: f64, n: usize| (std::f64::consts::TAU * 440.0 * n as f64 / rate).sin() as f32;
    let audio: Vec<f32> = (0..48_000).map(|n| tone(48_000.0, n)).collect();
    let (_dir, path) = file(48_000, std::slice::from_ref(&audio));
    let loaded = load_chosen(&path, &load_for(slot(1, 2.0, None), 44_100.0)).unwrap();
    assert_eq!(loaded.buffer.frames(), 44_100);
    assert_eq!(loaded.buffer.sample_rate(), 44_100.0);
    assert_eq!(loaded.buffer.source().channel(0), audio);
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
    assert_eq!(loaded.buffer.channel(0), &audio[..8]);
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
    let audio: Vec<f32> = (0..24_000).map(|n| n as f32 / 24_000.0).collect();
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
    let (_dir, path) = file(48_000, &[vec![1.0, 0.5]]);
    let loaded = load_chosen(&path, &load_for(slot(2, 1.0, None), 48_000.0)).unwrap();
    assert_eq!(loaded.buffer.channels(), 1);
    assert_eq!(loaded.buffer.channel(1), [1.0, 0.5]);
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

/// A patch holds 30 minutes and 1 GB, counted before anything is decoded. A
/// clip that makes it exactly full fits.
#[test]
fn a_full_patch_refuses_audio() {
    let (_dir, path) = file(8_000, &[vec![0.5; 8_000]]);
    let limits = slot(1, 60.0, None);
    let with = |room: Room, slots: usize| {
        let load = Load {
            room,
            slots,
            ..load_for(limits, 8_000.0)
        };
        load_chosen(&path, &load).map(|_| ())
    };
    let mut room = Room::ALL;
    assert_eq!(with(room, 1), Ok(()));
    room.seconds = 1.0;
    assert_eq!(with(room, 1), Ok(()));
    assert_eq!(with(room, 2), Err(LoadError::PatchFull));
    room.seconds = 0.99;
    assert_eq!(with(room, 1), Err(LoadError::PatchFull));
    assert_eq!(
        LoadError::PatchFull.to_string(),
        "the patch would hold more than 30 minutes of audio"
    );
    room = Room {
        bytes: 31_999,
        ..Room::ALL
    };
    assert_eq!(with(room, 1), Err(LoadError::MemoryFull));
    // Audio at another rate also takes the room of what the engine plays.
    room.bytes = 32_000;
    assert_eq!(with(room, 1), Ok(()));
    let load = Load {
        room,
        ..load_for(limits, 48_000.0)
    };
    assert_eq!(load_chosen(&path, &load).unwrap_err(), LoadError::MemoryFull);
    let buffer = load_chosen(&path, &load_for(limits, 8_000.0)).unwrap().buffer;
    let mut room = Room::ALL;
    room.take(&buffer, 2);
    assert_eq!(room.seconds, MAX_SECONDS - 2.0);
    assert_eq!(room.bytes, MAX_BYTES - 32_000);
}

/// A file counts once for each place that names it, as the app counts it. A
/// file that nothing names still counts once, for what asks for it.
#[test]
fn places_that_share_a_file_each_count() {
    let buffer = r#"data: {"audio": Buffer(file: "Song.audio/a.wav")}"#;
    let text = format!(
        "Patch(version: 1, modules: [
            PatchModule(id: 1, kind: \"test.data@1\", {buffer}),
            PatchModule(id: 2, kind: \"test.data@1\", {buffer}),
        ])"
    );
    let places = Places::of(Patch::from_ron(&text).unwrap());
    let mut file = named(Path::new("/x"), "Song.audio/a.wav");
    file.base = None;
    assert_eq!(places.naming(&file), 2);
    file.file = "Song.audio/b.wav".to_string();
    assert_eq!(places.naming(&file), 1);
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
        base: Some(base.into()),
    }
}

/// A patch's file is read from its folder only: never from outside it, never
/// through a link, and never from something that is no file.
#[test]
fn a_named_file_stays_in_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path();
    fs::create_dir(base.join("Song.audio")).unwrap();
    write(&base.join("Song.audio/a.wav"), 48_000, &[vec![0.5; 4]]);
    write(&base.join("outside.wav"), 48_000, &[vec![0.5; 4]]);
    let load = load_for(slot(1, 1.0, None), 48_000.0);
    let read = |file: &str| load_named(&named(base, file), &load).map(|_| ());
    assert_eq!(read("Song.audio/a.wav"), Ok(()));
    for bad in [
        "../outside.wav",
        "Song.audio/../outside.wav",
        "/etc/passwd",
        "outside.wav",
        "Song.audio/a/b.wav",
    ] {
        assert_eq!(read(bad), Err(LoadError::NotAllowed), "{bad}");
    }
    assert!(read("Song.audio/b.wav").unwrap_err().is_missing());
    assert!(read("Other.audio/a.wav").unwrap_err().is_missing());
    fs::create_dir(base.join("Song.audio/dir.wav")).unwrap();
    assert!(read("Song.audio/dir.wav").is_err());
    let none = AudioFile {
        base: None,
        ..named(base, "Song.audio/a.wav")
    };
    assert_eq!(load_named(&none, &load).unwrap_err(), LoadError::NotAllowed);

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(base.join("outside.wav"), base.join("Song.audio/link.wav")).unwrap();
        assert_eq!(read("Song.audio/link.wav"), Err(LoadError::NotAllowed));
        symlink(base.join("Song.audio"), base.join("Link.audio")).unwrap();
        assert_eq!(read("Link.audio/a.wav"), Err(LoadError::NotAllowed));
        // A pipe nothing writes to must not hold up the app.
        let pipe = base.join("Song.audio/pipe.wav");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        if made.is_ok_and(|status| status.success()) {
            assert_eq!(read("Song.audio/pipe.wav"), Err(LoadError::NotAllowed));
        }
    }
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
    let file = named(Path::new("/x"), "Song.audio/a-6-table.1.wav");
    assert_eq!(
        missing_text("Wave\u{202e}table", &file, LoadError::System(io::ErrorKind::NotFound)),
        "Missing audio for \"Wavetable\": Song.audio/a-6-table.1.wav"
    );
    assert_eq!(
        missing_text("Wavetable", &file, LoadError::Incomplete),
        "Missing audio for \"Wavetable\": Song.audio/a-6-table.1.wav (the file is incomplete)"
    );
}
