use std::sync::Arc;

use loom_core::{Buffer, SlotData};

use super::{row_plays, with_left_channel};

/// A stereo recording in the Buffer Reader says its left channel plays, as
/// the reader is mono until stereo is built (buffer-reader.md, Status). Mono
/// audio, stereo audio in any other module, and a row that is loading or
/// silent keep the row as it is.
#[test]
fn a_stereo_recording_in_the_reader_says_its_left_channel_plays() {
    let reader = &loom_modules::sample::READER;
    let audio = |channels: usize| SlotData::Buffer(Arc::new(Buffer::new(vec![vec![0.0; 48]; channels], 48_000.0)));
    let row =
        |descriptor, channels| with_left_channel("1.00 s, stereo".to_string(), descriptor, &audio(channels), true);
    assert_eq!(row(reader, 2), "1.00 s, stereo, left channel plays");
    assert_eq!(row(reader, 1), "1.00 s, stereo");
    let other = loom_modules::test_modules::ALL
        .iter()
        .find(|d| d.id == "test.data")
        .unwrap();
    assert_eq!(row(other, 2), "1.00 s, stereo");
    let empty = with_left_channel("No audio".to_string(), reader, &SlotData::Empty, false);
    assert_eq!(empty, "No audio");
    for text in ["Loading drums.wav", "1.00 s, stereo, silent at 44.1 kHz"] {
        assert_eq!(with_left_channel(text.to_string(), reader, &audio(2), false), text);
    }
}

/// A row plays its audio only when it is not loading and the audio is at the
/// engine's rate: a 48 kHz recording in a 44.1 kHz engine is silent until it
/// is converted.
#[test]
fn a_row_plays_only_when_loaded_at_the_engine_rate() {
    let limits = loom_modules::sample::READER.data[0].buffer().unwrap();
    let audio = SlotData::Buffer(Arc::new(Buffer::new(vec![vec![0.0; 48]; 2], 48_000.0)));
    assert!(row_plays(false, &audio, limits, 48_000.0));
    assert!(!row_plays(true, &audio, limits, 48_000.0), "loading");
    assert!(!row_plays(false, &audio, limits, 44_100.0), "silent");
    assert!(!row_plays(false, &SlotData::Empty, limits, 48_000.0), "empty");
}
