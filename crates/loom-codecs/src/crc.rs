//! The two checksums of a FLAC frame (RFC 9639, 9.1.8 and 9.3).

#[cfg(test)]
mod tests;

/// The low byte of x^8 + x^2 + x + 1 (RFC 9639, 9.1.8).
const POLYNOMIAL_8: u8 = 0x07;

/// The low bits of x^16 + x^15 + x^2 + 1 (RFC 9639, 9.3).
const POLYNOMIAL_16: u16 = 0x8005;

/// The CRC-8 of each byte on its own.
const TABLE_8: [u8; 256] = table_8();

/// The CRC-16 of each byte on its own.
const TABLE_16: [u16; 256] = table_16();

/// Builds [`TABLE_8`].
#[expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "runs while the crate is built, where a panic is a build error"
)]
const fn table_8() -> [u8; 256] {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut crc = byte as u8;
        let mut bit = 0;
        while bit < 8 {
            let carry = crc & 0x80 != 0;
            crc <<= 1;
            if carry {
                crc ^= POLYNOMIAL_8;
            }
            bit += 1;
        }
        table[byte] = crc;
        byte += 1;
    }
    table
}

/// Builds [`TABLE_16`].
#[expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "runs while the crate is built, where a panic is a build error"
)]
const fn table_16() -> [u16; 256] {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut crc = (byte as u16) << 8;
        let mut bit = 0;
        while bit < 8 {
            let carry = crc & 0x8000 != 0;
            crc <<= 1;
            if carry {
                crc ^= POLYNOMIAL_16;
            }
            bit += 1;
        }
        table[byte] = crc;
        byte += 1;
    }
    table
}

/// Goes on from `crc` with `bytes` (RFC 9639, 9.1.8). Starts at 0.
pub(crate) fn crc8(crc: u8, bytes: &[u8]) -> u8 {
    bytes.iter().fold(crc, |crc, byte| {
        TABLE_8.get(usize::from(crc ^ byte)).copied().unwrap_or(0)
    })
}

/// Goes on from `crc` with `bytes` (RFC 9639, 9.3). Starts at 0.
pub(crate) fn crc16(crc: u16, bytes: &[u8]) -> u16 {
    bytes.iter().fold(crc, |crc, byte| {
        let [high, _] = crc.to_be_bytes();
        (crc << 8) ^ TABLE_16.get(usize::from(high ^ byte)).copied().unwrap_or(0)
    })
}
