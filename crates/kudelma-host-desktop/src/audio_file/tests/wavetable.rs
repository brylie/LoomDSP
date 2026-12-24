//! Loading a wavetable: the original kept whole, the default frame length, and
//! the lengths a patch states (`docs/design/wavetables.md`, Frame length and
//! In the patch file).

use super::*;
use kudelma_core::MAX_WAVETABLE_SAMPLES;

/// A wavetable slot, whose own frame length is 2,048.
fn table_slot() -> BufferSpec {
    BufferSpec {
        channels: 1,
        max_seconds: 1.0,
        frame_length: Some(2_048),
        wavetable: true,
        files: true,
    }
}

/// A ramp of `samples` samples, as 16-bit values.
fn ramp(samples: usize) -> Vec<i32> {
    (0..samples).map(|n| (n % 1_000) as i32 * 30 - 15_000).collect()
}

/// Loads a chosen file of `samples` samples into a wavetable slot, and gives
/// its samples and frame length.
fn chosen(samples: usize) -> (usize, Option<u32>) {
    let dir = TempDir::new("wavetable");
    let path = dir.path().join("t.flac");
    write_flac(&path, 48_000, &ramp(samples));
    let loaded = load_chosen(&path, &load_for(table_slot(), 48_000.0)).unwrap();
    (loaded.buffer.source().frames(), loaded.buffer.frame_length())
}

/// Loads a file of `samples` samples that a patch names with `frame_length`.
fn named_with(samples: usize, frame_length: Option<u32>) -> Result<Option<u32>, LoadError> {
    let dir = TempDir::new("wavetable");
    let base = dir.path();
    fs::create_dir(base.join("Song.audio")).unwrap();
    write_flac(&base.join("Song.audio/t.flac"), 48_000, &ramp(samples));
    let seen = look(base, "Song.audio/t.flac");
    let file = AudioFile {
        frame_length,
        ..named(base, "Song.audio/t.flac")
    };
    let loaded = load_named(&file, &seen, &load_for(table_slot(), 48_000.0))?;
    assert_eq!(loaded.buffer.source().frames(), samples, "kept whole");
    Ok(loaded.buffer.frame_length())
}

/// A chosen file is kept whole and takes the default length: One cycle for
/// 3,000 and 1,500 samples, and 2,048 for 64 frames of 1,024.
#[test]
fn a_chosen_file_is_kept_whole_at_the_default_length() {
    assert_eq!(chosen(3_000), (3_000, Some(3_000)));
    assert_eq!(chosen(1_500), (1_500, Some(1_500)));
    assert_eq!(chosen(64 * 1_024), (64 * 1_024, Some(2_048)));
    assert_eq!(chosen(2_048), (2_048, Some(2_048)), "One cycle, as the list shows it");
}

/// A file longer than 1,048,576 samples keeps that many, whatever its frame
/// length, and says the cut in the table's own frames: 512 frames of 2,048 of
/// the 515 the file holds, the last not whole (`docs/design/wavetables.md`,
/// Frame length and Words).
#[test]
fn a_long_file_keeps_1048576_samples_and_says_so_in_its_frames() {
    let dir = TempDir::new("wavetable");
    let path = dir.path().join("t.flac");
    write_flac(&path, 48_000, &ramp(MAX_WAVETABLE_SAMPLES + 5_000));
    let loaded = load_chosen(&path, &load_for(table_slot(), 48_000.0)).unwrap();
    assert_eq!(loaded.buffer.source().frames(), MAX_WAVETABLE_SAMPLES);
    assert_eq!(loaded.buffer.frame_length(), Some(2_048));
    // What a FLAC file states is only checked when all of it is read, so the
    // frames in the file are not said.
    assert_eq!(loaded.changes.texts()[0], "kept the first 512 frames");
    // A WAV file's length is known.
    let wav = dir.path().join("t.wav");
    write(&wav, 48_000, &[vec![0.25; MAX_WAVETABLE_SAMPLES + 5_000]]);
    let loaded = load_chosen(&wav, &load_for(table_slot(), 48_000.0)).unwrap();
    assert_eq!(loaded.changes.texts()[0], "kept the first 512 frames of 515");
    for (length, text) in [
        (4_096, "kept the first 256 frames of 258"),
        (256, "kept the first 4096 frames of 4116"),
    ] {
        let kept = Kept::Frames(MAX_WAVETABLE_SAMPLES as u64, Some(MAX_WAVETABLE_SAMPLES as u64 + 5_000));
        let changes = Changes {
            kept: Some(kept.in_frames_of(length)),
            ..Changes::default()
        };
        assert_eq!(changes.texts()[0], text, "{length}");
    }
}

/// A file of 1 sample is shorter than one frame of 2, the shortest One cycle.
#[test]
fn a_file_of_one_sample_is_shorter_than_a_frame() {
    let dir = TempDir::new("wavetable");
    let path = dir.path().join("t.flac");
    write_flac(&path, 48_000, &ramp(1));
    let error = load_chosen(&path, &load_for(table_slot(), 48_000.0)).unwrap_err();
    assert_eq!(error, LoadError::ShorterThanFrame(2));
}

/// A stated length is read when it holds, and the file cannot be read when it
/// does not: for 3,000 samples, 300 and 8,192 are not lengths this version
/// reads, and 4,096 is longer than the file. 3,000 is One cycle.
#[test]
fn a_stated_length_is_checked_against_the_file() {
    assert_eq!(named_with(3_000, Some(3_000)), Ok(Some(3_000)));
    assert_eq!(named_with(3_000, Some(256)), Ok(Some(256)));
    assert_eq!(named_with(3_000, None), Ok(Some(2_048)), "None is the slot's 2,048");
    let refused = |length, longer| Err(LoadError::FrameLength { length, longer });
    assert_eq!(named_with(3_000, Some(300)), refused(300, false));
    assert_eq!(named_with(3_000, Some(8_192)), refused(8_192, true));
    assert_eq!(named_with(3_000, Some(4_096)), refused(4_096, true));
    assert_eq!(named_with(1_000, None), refused(2_048, true));
    assert_eq!(
        LoadError::FrameLength {
            length: 1_024,
            longer: true
        }
        .to_string(),
        "its frame length, 1,024, is longer than the file"
    );
}

/// The levels count with the original: 256 frames of 2,048 take 2.1 MB and
/// 23.2 MB, and 256 frames of 1,024 take 1.05 MB and 25.3 MB
/// (`docs/design/wavetables.md`, rule 26).
#[test]
fn the_levels_count_with_the_original() {
    let mb = |bytes: u64| bytes as f64 / 1e6;
    let count = |samples: usize, length| {
        PlaceAudio::of_kept(0, samples, 1, 48_000.0, Some(length), &table_slot(), 48_000.0).original
    };
    let full = mb(count(256 * 2_048, 2_048));
    assert!((full - (2.1 + 23.2)).abs() < 0.05, "{full}");
    let narrow = mb(count(256 * 1_024, 1_024));
    assert!((narrow - (1.05 + 25.3)).abs() < 0.05, "{narrow}");
    let plain = PlaceAudio::of_kept(0, 1_000, 1, 48_000.0, None, &slot(1, 1.0, None), 48_000.0);
    assert_eq!(plain.original, 4_000, "no levels outside a wavetable");
}

/// A file a patch names counts the levels of the length it states, and one
/// whose stated length cannot be read counts its size alone.
#[test]
fn a_named_file_counts_the_levels_of_its_stated_length() {
    let dir = TempDir::new("wavetable");
    let base = dir.path();
    fs::create_dir(base.join("Song.audio")).unwrap();
    write_flac(&base.join("Song.audio/t.flac"), 48_000, &ramp(3_000));
    let seen = look(base, "Song.audio/t.flac");
    let slot = table_slot();
    let of = |length| PlaceAudio::of_file(&seen, length, Some(&slot), 48_000.0);
    let levels = |length| kudelma_core::wavetable_level_samples(3_000, length) as u64 * 4;
    assert_eq!(of(Some(3_000)).original, 12_000 + levels(3_000));
    assert_eq!(of(None).original, 12_000 + levels(2_048));
    assert_eq!(of(Some(300)).original, 0, "it cannot be read");
}

/// A chosen file saves its frame length as the patch writes it: none at the
/// default of 2,048, which the reader reads back as 2,048, and the whole length
/// for One cycle (`docs/design/wavetables.md`, In the patch file).
#[test]
fn a_chosen_file_saves_its_frame_length() {
    let index = kudelma_core::data_index!(kudelma_modules::test_modules::WAVETABLE, "wavetable");
    let spec = &kudelma_modules::test_modules::WAVETABLE.data[index];
    let written = |samples: usize| {
        let dir = TempDir::new("wavetable");
        let path = dir.path().join("t.flac");
        write_flac(&path, 48_000, &ramp(samples));
        let loaded = load_chosen(&path, &load_for(table_slot(), 48_000.0)).unwrap();
        match kudelma_patch::data::PatchData::from_slot(&SlotData::Buffer(loaded.buffer), spec) {
            Some(kudelma_patch::data::PatchData::Buffer(buffer)) => buffer.frame_length,
            other => panic!("not a buffer: {other:?}"),
        }
    };
    assert_eq!(written(64 * 1_024), None);
    assert_eq!(written(3_000), Some(3_000));
    assert_eq!(
        named_with(64 * 1_024, None),
        Ok(Some(2_048)),
        "read back as it was loaded"
    );
}
