//! The work that a stream costs is in line with its bytes and its samples.

use super::{BitReader, Reader, read_metadata};
use crate::build::{Frame, Stream, comments, constant, subframe};
use crate::flac::{Format, Writer};
use crate::mutate;

/// How often bits were taken from a stream, and how many samples it gave.
fn work(bytes: &[u8]) -> (u64, u64) {
    let Ok(mut reader) = Reader::new(bytes) else {
        let mut bits = BitReader::new(bytes);
        assert!(read_metadata(&mut bits).is_err());
        return (bits.steps, 0);
    };
    let mut samples = 0;
    while let Ok(Some(block)) = reader.next_block() {
        samples += block.frames() as u64;
    }
    (reader.bits.steps, samples)
}

/// Bits are taken at most once for each bit of the stream and each sample,
/// whatever it claims.
#[test]
fn work_is_bounded() {
    let mut streams = Vec::new();
    // The most samples from the fewest bytes: a constant, and escaped
    // partitions of no bits.
    for body in [
        constant(0, 16),
        subframe(8).put(0, 2).put(0, 4).put(0b1111, 4).put(0, 5),
    ] {
        let mut frame = Frame::mono(1, body);
        frame.size_code = 0b0111;
        frame.uncommon = vec![0xff, 0xfe];
        let mut stream = Stream::mono(vec![frame; 1]);
        stream.largest = 65_535;
        streams.push(stream.bytes());
    }
    // A unary number of 2 MB.
    let frame = Frame::mono(16, subframe(8).put(0, 2).put(0, 4).put(0, 4).put(0, 16_000_000));
    streams.push(Stream::mono(vec![frame]).bytes());
    // As many metadata blocks as there may be, each empty.
    let mut stream = Stream::mono(vec![Frame::mono(16, constant(0, 16))]);
    stream.blocks = vec![(1, vec![]); 1023];
    streams.push(stream.bytes());
    // Comments that claim to be 4 billion.
    let mut data = comments(&[b"A=b"]);
    data[8..12].copy_from_slice(&[0xff; 4]);
    stream.blocks = vec![(4, data)];
    streams.push(stream.bytes());
    for (number, bytes) in streams.iter().enumerate() {
        check_work(bytes, &format!("stream {number}"));
    }
}

/// Checks that a stream takes work in line with its size.
fn check_work(bytes: &[u8], name: &str) {
    let (steps, samples) = work(bytes);
    let bits = bytes.len() as u64 * 8;
    assert!(steps > 0 || bytes.is_empty(), "{name}: nothing was counted");
    // The last one may find the end.
    assert!(
        steps <= bits + samples + 1,
        "{name}: {steps} steps for {bits} bits and {samples} samples"
    );
}

/// The same for streams that are changed at random. A loop that gets nowhere
/// would fail here, or never end.
#[test]
fn changed_streams_take_bounded_work() {
    let good = mutate::good(|sample_rate, bits, channels| {
        let channels: Vec<&[i32]> = channels.iter().map(Vec::as_slice).collect();
        let mut writer = Writer::new(Format {
            sample_rate,
            channels: channels.len() as u8,
            bits,
        })
        .unwrap();
        writer.write(&channels).unwrap();
        writer.finish().unwrap()
    });
    for seed in 1..=20_000 {
        check_work(&mutate::mutate(&good, seed), &format!("seed {seed}"));
    }
}

/// The constant stream really is one that makes many samples from few bits.
#[test]
fn a_constant_makes_many_samples() {
    let mut frame = Frame::mono(1, constant(0, 16));
    frame.size_code = 0b0111;
    frame.uncommon = vec![0xff, 0xfe];
    let mut stream = Stream::mono(vec![frame]);
    stream.largest = 65_535;
    let bytes = stream.bytes();
    let (steps, samples) = work(&bytes);
    assert_eq!(samples, 65_535);
    assert!(steps < 100, "{steps} steps");
}
