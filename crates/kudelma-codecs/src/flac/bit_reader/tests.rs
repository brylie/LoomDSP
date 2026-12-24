//! Numbers of every width, at every place in the buffer.

use super::{BitReader, SIZE};
use crate::crc::crc16;

/// Bytes that look random.
fn bytes(count: usize) -> Vec<u8> {
    (0..count).map(|n| (n * 167 + n / 256 * 31) as u8).collect()
}

/// The bits of the bytes from `at`, one by one.
fn expected(bytes: &[u8], at: usize, count: u32) -> u64 {
    (at..at + count as usize).fold(0, |number, bit| {
        number << 1 | u64::from(bytes[bit / 8] >> (7 - bit % 8) & 1)
    })
}

/// Every width from 0 to 57 bits, across many buffers.
#[test]
fn every_width() {
    let bytes = bytes(SIZE * 3 + 5);
    let mut bits = BitReader::new(bytes.as_slice());
    let mut at = 0;
    let mut count = 0;
    while at + 57 <= bytes.len() * 8 {
        assert_eq!(
            bits.unsigned(count).unwrap(),
            expected(&bytes, at, count),
            "{count} bits at {at}"
        );
        at += count as usize;
        count = (count + 13) % 58;
    }
    let rest = (bytes.len() * 8 - at) as u32;
    assert!(bits.unsigned(rest + 1).is_err());
    assert_eq!(bits.unsigned(rest).unwrap(), expected(&bytes, at, rest));
    assert!(bits.is_empty().unwrap());
    assert!(bits.unsigned(1).is_err());
    assert_eq!(bits.unsigned(0).unwrap(), 0);
}

/// Signed numbers, at the ends of their range.
#[test]
fn signed_numbers() {
    let mut bits = BitReader::new([0b1000_0111, 0b1111_0000].as_slice());
    assert_eq!(bits.signed(4).unwrap(), -8);
    assert_eq!(bits.signed(4).unwrap(), 7);
    assert_eq!(bits.signed(1).unwrap(), -1);
    assert_eq!(bits.signed(3).unwrap(), -1);
    assert_eq!(bits.signed(0).unwrap(), 0);
    assert_eq!(bits.signed(4).unwrap(), 0);
}

/// Unary numbers of every length, also across buffers, and their limit.
#[test]
fn unary_numbers() {
    for zeros in (0..130).chain([SIZE * 8 - 1, SIZE * 8, SIZE * 8 + 1, SIZE * 20]) {
        for before in [0, 1, 7] {
            let mut bytes = vec![0; (before + zeros) / 8 + 2];
            bytes[(before + zeros) / 8] = 0x80 >> ((before + zeros) % 8);
            let number = zeros as u64;
            let start = || {
                let mut bits = BitReader::new(bytes.as_slice());
                bits.unsigned(before as u32).unwrap();
                bits
            };
            assert_eq!(start().unary(number).unwrap(), Some(number));
            if let Some(less) = number.checked_sub(1) {
                assert_eq!(start().unary(less).unwrap(), None);
            }
        }
    }
    assert!(BitReader::new([0; 100].as_slice()).unary(u64::MAX).is_err());
}

/// The checksum covers exactly the bytes since it started, across buffers.
#[test]
fn checksums_across_buffers() {
    let bytes = bytes(SIZE * 2 + 100);
    for (from, to) in [(0, 10), (3, SIZE - 1), (5, SIZE + 1), (SIZE - 2, SIZE * 2 + 50)] {
        let mut bits = BitReader::new(bytes.as_slice());
        bits.skip(from as u64).unwrap();
        bits.start_checksum();
        for _ in from..to {
            bits.byte().unwrap();
        }
        assert_eq!(bits.checksum(), crc16(0, &bytes[from..to]), "{from} to {to}");
    }
}

/// Skipping passes bytes across buffers, and stops at the end.
#[test]
fn skipping() {
    let bytes = bytes(SIZE * 3);
    let mut bits = BitReader::new(bytes.as_slice());
    bits.skip(SIZE as u64 * 2 + 3).unwrap();
    assert_eq!(bits.byte().unwrap(), bytes[SIZE * 2 + 3]);
    assert!(bits.skip(SIZE as u64).is_err());
    assert_eq!(BitReader::new(bytes.as_slice()).bits_to_byte(), 0);
    let mut bits = BitReader::new(bytes.as_slice());
    bits.unsigned(3).unwrap();
    assert_eq!(bits.bits_to_byte(), 5);
}
