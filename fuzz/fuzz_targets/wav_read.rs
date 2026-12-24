//! Fuzzes the WAV reader (`kudelma_codecs::wav::Reader`), which reads the
//! audio files a player chooses and that patches name. Any bytes must give
//! an error or blocks as the header states them, never a panic, a hang,
//! or a large allocation.

#![no_main]

use libfuzzer_sys::fuzz_target;
use kudelma_codecs::wav::{Channel, Reader};
use std::io::Cursor;

fuzz_target!(|data: &[u8]| {
    let Ok(mut reader) = Reader::new(Cursor::new(data)) else {
        return;
    };
    let header = *reader.header();
    let mut frames = 0u64;
    while let Ok(Some(block)) = reader.next_block() {
        for channel in 0..usize::from(header.channels) {
            let len = match block.channel(channel).expect("each stated channel") {
                Channel::Whole(samples) => samples.len(),
                Channel::Float(samples) => samples.len(),
            };
            assert_eq!(len, block.frames(), "each channel holds every frame");
        }
        frames += block.frames() as u64;
    }
    assert!(frames <= header.frames, "no more frames than the header states");
});
