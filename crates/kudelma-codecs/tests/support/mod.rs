//! What more than one test file needs.

pub mod build;
pub mod mutate;
pub mod signals;

use kudelma_codecs::flac::{Format, ReadError, Reader, Writer};

/// A stream that was read to its end.
#[derive(Debug, PartialEq)]
pub struct Whole {
    pub sample_rate: u32,
    pub bits: u8,
    /// One list of samples for each channel.
    pub channels: Vec<Vec<i32>>,
}

/// Reads a whole stream.
pub fn read(bytes: &[u8]) -> Result<Whole, ReadError> {
    let mut reader = Reader::new(bytes)?;
    let header = *reader.header();
    let mut channels = vec![Vec::new(); usize::from(header.channels)];
    while let Some(block) = reader.next_block()? {
        assert!(block.frames() > 0);
        assert_eq!(block.channels(), channels.len());
        for (number, samples) in channels.iter_mut().enumerate() {
            let channel = block.channel(number).unwrap();
            assert_eq!(channel.len(), block.frames());
            samples.extend_from_slice(channel);
        }
    }
    // It stays at its end.
    assert!(reader.next_block().unwrap().is_none());
    Ok(Whole {
        sample_rate: header.sample_rate,
        bits: header.bits,
        channels,
    })
}

/// Writes a whole stream.
pub fn write(sample_rate: u32, bits: u8, channels: &[Vec<i32>]) -> Vec<u8> {
    let format = Format {
        sample_rate,
        channels: u8::try_from(channels.len()).unwrap(),
        bits,
    };
    let mut writer = Writer::new(format).unwrap();
    let slices: Vec<&[i32]> = channels.iter().map(Vec::as_slice).collect();
    writer.write(&slices).unwrap();
    writer.finish().unwrap()
}
