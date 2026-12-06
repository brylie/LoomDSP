use std::sync::Arc;

use loom_core::{Buffer, SlotData};

use super::with_left_channel;

/// A stereo recording in the Buffer Reader says its left channel plays, as
/// the reader is mono until stereo is built (buffer-reader.md, Status). Mono
/// audio, and stereo audio in any other module, keep the row as it is.
#[test]
fn a_stereo_recording_in_the_reader_says_its_left_channel_plays() {
    let reader = &loom_modules::sample::READER;
    let audio = |channels: usize| SlotData::Buffer(Arc::new(Buffer::new(vec![vec![0.0; 48]; channels], 48_000.0)));
    let row = |descriptor, channels| with_left_channel("1.00 s, stereo".to_string(), descriptor, &audio(channels));
    assert_eq!(row(reader, 2), "1.00 s, stereo, left channel plays");
    assert_eq!(row(reader, 1), "1.00 s, stereo");
    let other = loom_modules::test_modules::ALL
        .iter()
        .find(|d| d.id == "test.data")
        .unwrap();
    assert_eq!(row(other, 2), "1.00 s, stereo");
    let empty = with_left_channel("No audio".to_string(), reader, &SlotData::Empty);
    assert_eq!(empty, "No audio");
}
