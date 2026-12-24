//! The example files of RFC 9639, Appendix D, read bit for bit. The bytes are
//! the RFC's.

use crate::support::read;
use kudelma_codecs::flac::{Header, Reader};

/// Bytes from hexadecimal text with spaces.
fn bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<u32> = hex.chars().filter_map(|digit| digit.to_digit(16)).collect();
    digits.chunks(2).map(|pair| (pair[0] * 16 + pair[1]) as u8).collect()
}

/// D.1.1.
const FIRST: &str = "
    664c 6143 8000 0022 1000 1000
    0000 0f00 000f 0ac4 42f0 0000
    0001 3e84 b418 07dc 6903 0758
    6a3d ad1a 2e0f fff8 6918 0000
    bf03 58fd 0312 8baa 9a";

/// D.2.1.
const SECOND: &str = "
    664c 6143 0000 0022 0010 0010
    0000 1700 0044 0ac4 42f0 0000
    0013 d5b0 5649 75e9 8b8d 8b93
    0422 757b 8103 0300 0012 0000
    0000 0000 0000 0000 0000 0000
    0000 0010 0400 003a 2000 0000
    7265 6665 7265 6e63 6520 6c69
    6246 4c41 4320 312e 332e 3320
    3230 3139 3038 3034 0100 0000
    0e00 0000 5449 544c 453d d7a9
    d79c d795 d79d 8100 0006 0000
    0000 0000 fff8 6998 000f 9912
    0867 0162 3d14 4299 8f5d f70d
    6fe0 0c17 caeb 2100 0ee7 a77a
    24a1 590c 1217 b603 097b 784f
    aa9a 33d2 85e0 70ad 5b1b 4851
    b401 0d99 d2cd 1a68 f1e6 b810
    fff8 6918 0102 a402 c382 c40b
    c14a 03ee 48dd 03b6 7c13 30";

/// D.3.1.
const THIRD: &str = "
    664c 6143 8000 0022 1000 1000
    0000 1f00 001f 07d0 0070 0000
    0018 f8f9 e396 f5cb cfc6 dc80
    7f99 7790 6b32 fff8 6802 0017
    e944 004f 6f31 3d10 47d2 27cb
    6d09 0831 452b dc28 2222 8057
    a3";

/// The samples of D.2.9, as the bytes of the MD5's message: frame by frame, the
/// left channel first, the lowest byte first.
const SECOND_SAMPLES: &str = "
    8428 B617 7946 3129 5E3A 2722 D445 D128 0B3D B723 EB45 DF28
    723f 1E25 9D46 4929 B841 7026 5747 B829 8F43 8127 AEC7 14DF
    9FC4 41DD 54C7 E4DE A5C4 40DD 1EC6 33DE 82C3 90DC 0BC4 02DD
    4AC1 3EDB";

/// D.1: two channels with one sample each, stored as they are.
#[test]
fn the_first_example() {
    let whole = read(&bytes(FIRST)).unwrap();
    assert_eq!((whole.sample_rate, whole.bits), (44_100, 16));
    assert_eq!(whole.channels, [[25_588], [10_416]]);
}

/// D.2: side-right stereo, fixed predictors, and comments. The MD5 in the
/// stream is right, or reading it would fail.
#[test]
fn the_second_example() {
    let stream = bytes(SECOND);
    let whole = read(&stream).unwrap();
    let samples: Vec<i32> = bytes(SECOND_SAMPLES)
        .chunks(2)
        .map(|pair| i32::from(i16::from_le_bytes([pair[0], pair[1]])))
        .collect();
    let expected: Vec<Vec<i32>> = (0..2)
        .map(|channel| samples.iter().skip(channel).step_by(2).copied().collect())
        .collect();
    assert_eq!(whole.channels, expected);
    let reader = Reader::new(stream.as_slice()).unwrap();
    assert_eq!(reader.tags().get("title"), Some("שלום"));
    assert_eq!(reader.tags().get("artist"), None);
}

/// D.3: one channel of 8 bits with a linear predictor and four partitions.
#[test]
fn the_third_example() {
    let whole = read(&bytes(THIRD)).unwrap();
    assert_eq!((whole.sample_rate, whole.bits), (32_000, 8));
    assert_eq!(
        whole.channels,
        [[
            0,
            79,
            111,
            78,
            8,
            -61,
            -90,
            -68,
            -13,
            42,
            67,
            53,
            13,
            -27,
            -46,
            -38,
            -12,
            14,
            24,
            19,
            6,
            -4,
            -5,
            0
        ]]
    );
}

/// The header comes from the first 42 bytes, and needs no more of them.
#[test]
fn the_header_alone() {
    let header = Header::read(&bytes(SECOND)[..42]).unwrap();
    assert_eq!((header.sample_rate, header.channels, header.bits), (44_100, 2, 16));
    assert_eq!(header.frames, Some(19));
    assert_eq!(header.md5.map(|md5| md5[0]), Some(0xd5));
    assert!(Header::read(&bytes(SECOND)[..41]).is_err());
}
