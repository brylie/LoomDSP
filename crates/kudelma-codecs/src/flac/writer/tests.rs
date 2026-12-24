//! What a test cannot reach from outside: numbers that take hours of audio.

use super::{BitWriter, Format, MOST_FRAMES, Writer, write_coded_number};
use crate::flac::WriteError;

/// The bytes of a coded number.
fn coded(number: u64) -> Vec<u8> {
    let mut bits = BitWriter::default();
    write_coded_number(number, &mut bits);
    bits.bytes().to_vec()
}

/// The code at the ends of each length (RFC 9639, Table 18), which the standard
/// takes from UTF-8 as far as that goes.
#[test]
fn a_number_of_every_length() {
    for number in [0, 0x7f, 0x80, 0x7ff, 0x800, 0xffff, 0x1_0000, 0x10_ffff] {
        let character = char::from_u32(number).unwrap().to_string();
        assert_eq!(coded(u64::from(number)), character.as_bytes(), "{number:#x}");
    }
    assert_eq!(coded(0x1f_ffff), [0xf7, 0xbf, 0xbf, 0xbf]);
    assert_eq!(coded(0x20_0000), [0xf8, 0x88, 0x80, 0x80, 0x80]);
    assert_eq!(coded(0x3ff_ffff), [0xfb, 0xbf, 0xbf, 0xbf, 0xbf]);
    assert_eq!(coded(0x400_0000), [0xfc, 0x84, 0x80, 0x80, 0x80, 0x80]);
    assert_eq!(coded(0x7fff_ffff), [0xfd, 0xbf, 0xbf, 0xbf, 0xbf, 0xbf]);
    assert_eq!(coded(0x8000_0000), [0xfe, 0x82, 0x80, 0x80, 0x80, 0x80, 0x80]);
    assert_eq!(coded(MOST_FRAMES), [0xfe, 0xbf, 0xbf, 0xbf, 0xbf, 0xbf, 0xbf]);
}

/// No more samples than a stream can count, and a refusal adds none.
/// What is written so far grows with each block, and the whole stream is longer.
#[test]
fn written_counts_the_blocks_so_far() {
    let format = Format {
        sample_rate: 48_000,
        channels: 1,
        bits: 16,
    };
    let mut writer = Writer::new(format).unwrap();
    assert_eq!(writer.written(), 0);
    let samples: Vec<i32> = (0..20_000).map(|i| (i * 7_919) % 30_000 - 15_000).collect();
    writer.write(&[&samples]).unwrap();
    let written = writer.written();
    assert!(written > 0);
    assert!(writer.finish().unwrap().len() > written);
}

#[test]
fn a_stream_has_an_end() {
    let format = Format {
        sample_rate: 48_000,
        channels: 1,
        bits: 16,
    };
    let mut writer = Writer::new(format).unwrap();
    writer.given = MOST_FRAMES - 1;
    assert_eq!(writer.write(&[&[1, 2]]), Err(WriteError::TooLong));
    assert_eq!(writer.given, MOST_FRAMES - 1);
    writer.write(&[&[1]]).unwrap();
    assert_eq!(writer.write(&[&[1]]), Err(WriteError::TooLong));
}
