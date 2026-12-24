//! Fuzzes the FLAC reader (`kudelma_codecs::flac::Reader`), which reads the
//! audio files that patches name. Any bytes must give an error or blocks
//! as the header states them, never a panic, a hang, or a large
//! allocation (the run sets `-rss_limit_mb` and `-malloc_limit_mb`).

#![no_main]

use libfuzzer_sys::fuzz_target;
use kudelma_codecs::flac::Reader;
use std::io::Cursor;

fuzz_target!(|data: &[u8]| {
    let Ok(mut reader) = Reader::new(Cursor::new(data)) else {
        return;
    };
    let channels = usize::from(reader.header().channels);
    while let Ok(Some(block)) = reader.next_block() {
        assert_eq!(block.channels(), channels, "every block has the stated channels");
        assert!(block.frames() > 0, "a block holds frames");
        for channel in 0..channels {
            let samples = block.channel(channel).expect("each stated channel");
            assert_eq!(samples.len(), block.frames(), "each channel holds every frame");
        }
    }
});
