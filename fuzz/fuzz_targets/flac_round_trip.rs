//! Fuzzes the FLAC writer and reader together: any samples, written in
//! any pieces, read back the same, bit for bit.

#![no_main]

use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use kudelma_codecs::flac::{Format, Reader, Writer};
use std::io::Cursor;

/// What is written.
#[derive(Arbitrary, Debug)]
struct Input {
    /// Stereo when true.
    stereo: bool,
    /// 24 bits when true, else 16.
    wide: bool,
    /// The sample rate, wrapped into 1 to 1,048,575.
    rate: u32,
    /// The samples, interleaved when stereo, cut to the bits.
    samples: Vec<i32>,
    /// Where the writes are cut, in frames.
    cuts: Vec<u16>,
}

fuzz_target!(|input: Input| {
    let channels = if input.stereo { 2 } else { 1 };
    let bits = if input.wide { 24 } else { 16 };
    let format = Format {
        sample_rate: input.rate % 0xf_ffff + 1,
        channels,
        bits,
    };
    let shift = 32 - u32::from(bits);
    let sides: Vec<Vec<i32>> = (0..usize::from(channels))
        .map(|c| {
            input
                .samples
                .iter()
                .skip(c)
                .step_by(usize::from(channels))
                .take(input.samples.len() / usize::from(channels))
                .map(|s| (s << shift) >> shift)
                .collect()
        })
        .collect();
    let frames = sides[0].len();
    let mut writer = Writer::new(format).expect("a format it writes");
    // The cuts the input gives, then all that is left.
    let mut at = 0usize;
    let ends = input.cuts.iter().map(|cut| usize::from(*cut)).chain(std::iter::once(usize::MAX));
    for length in ends {
        let end = at.saturating_add(length).min(frames);
        let piece: Vec<&[i32]> = sides.iter().map(|side| &side[at..end]).collect();
        writer.write(&piece).expect("samples within the bits");
        at = end;
        if at == frames {
            break;
        }
    }
    let Ok(bytes) = writer.finish() else {
        // Nothing written: a stream needs a frame.
        assert_eq!(frames, 0, "only no frames fails to finish");
        return;
    };
    let mut reader = Reader::new(Cursor::new(&bytes)).expect("its own stream reads");
    let mut read: Vec<Vec<i32>> = vec![Vec::new(); usize::from(channels)];
    while let Some(block) = reader.next_block().expect("its own stream reads") {
        for (c, side) in read.iter_mut().enumerate() {
            side.extend_from_slice(block.channel(c).expect("each channel"));
        }
    }
    assert_eq!(read, sides, "the same samples");
});
