//! The checksums against values that the RFC states.

use super::{crc8, crc16};

/// The frame header of RFC 9639, D.1.4, and its CRC-8.
#[test]
fn the_crc8_of_an_example_header() {
    assert_eq!(crc8(0, &[0xff, 0xf8, 0x69, 0x18, 0x00, 0x00]), 0xbf);
}

/// The frame of RFC 9639, D.1.4, and its CRC-16, in one piece and in two.
#[test]
fn the_crc16_of_an_example_frame() {
    let frame = [
        0xff,
        0xf8,
        0x69,
        0x18,
        0x00,
        0x00,
        0xbf,
        0x03,
        0x58,
        0xfd,
        0x03,
        0x12,
        0x8b,
    ];
    assert_eq!(crc16(0, &frame), 0xaa9a);
    let (start, end) = frame.split_at(5);
    assert_eq!(crc16(crc16(0, start), end), 0xaa9a);
}
