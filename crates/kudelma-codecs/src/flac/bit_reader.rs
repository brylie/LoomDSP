//! Reads numbers of any width from a source of bytes.

use super::error::{ReadError, Result};
use crate::crc::crc16;
use std::io::{ErrorKind, Read};

#[cfg(test)]
mod tests;

/// How many bytes are asked of the source at once.
const SIZE: usize = 8192;

/// Zero bytes after the last byte, so a window of 8 bytes always fits.
const PADDING: usize = 8;

/// How often in a row a source may say "interrupted".
const INTERRUPTIONS: usize = 100;

/// Bits from a source, the highest bit of each byte first (RFC 9639, 5).
#[derive(Debug)]
pub(super) struct BitReader<R> {
    source: R,
    /// `SIZE` bytes and the padding.
    buffer: Vec<u8>,
    /// How many bytes of the buffer came from the source.
    length: usize,
    /// The next bit, counted from the start of the buffer.
    bit: usize,
    /// The source has no more bytes.
    at_end: bool,
    /// The first byte that the frame's checksum does not hold yet.
    unchecked: usize,
    /// The frame's checksum so far.
    crc: u16,
    /// How many operations ran, for the test that work is bounded.
    #[cfg(test)]
    pub(super) steps: u64,
}

impl<R: Read> BitReader<R> {
    /// Reads nothing yet.
    pub(super) fn new(source: R) -> Self {
        Self {
            source,
            buffer: vec![0; SIZE.saturating_add(PADDING)],
            length: 0,
            bit: 0,
            at_end: false,
            unchecked: 0,
            crc: 0,
            #[cfg(test)]
            steps: 0,
        }
    }

    /// Counts one operation.
    #[inline]
    pub(super) fn step(&mut self) {
        #[cfg(test)]
        {
            self.steps += 1;
        }
    }

    /// How many bits of the buffer are left.
    #[inline]
    fn left(&self) -> usize {
        self.length.wrapping_mul(8).wrapping_sub(self.bit)
    }

    /// Adds every byte that was read to the checksum.
    fn check_bytes(&mut self) {
        let read = self.bit >> 3;
        if let Some(bytes) = self.buffer.get(self.unchecked..read) {
            self.crc = crc16(self.crc, bytes);
        }
        self.unchecked = read;
    }

    /// Makes room and reads until a window is whole, or the source ends.
    #[cold]
    fn refill(&mut self) -> Result<()> {
        self.check_bytes();
        let read = self.unchecked;
        if read <= self.length {
            self.buffer.copy_within(read..self.length, 0);
            self.length = self.length.wrapping_sub(read);
            self.bit &= 7;
            self.unchecked = 0;
        }
        let mut interruptions = 0_usize;
        while self.length < PADDING.wrapping_mul(2) && !self.at_end {
            let room = self.buffer.get_mut(self.length..SIZE).unwrap_or(&mut []);
            let most = room.len();
            match self.source.read(room) {
                Ok(0) => self.at_end = true,
                Ok(count) => {
                    self.length = self.length.saturating_add(count.min(most));
                    interruptions = 0;
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {
                    interruptions = interruptions.saturating_add(1);
                    if interruptions >= INTERRUPTIONS {
                        return Err(ReadError::Stalled);
                    }
                }
                Err(error) => return Err(ReadError::Source(error)),
            }
        }
        let end = self.length.saturating_add(PADDING);
        if let Some(padding) = self.buffer.get_mut(self.length..end) {
            padding.fill(0);
        }
        Ok(())
    }

    /// The next 57 bits or more, at the top of the number. Bits past the end of
    /// the source are 0.
    #[inline]
    fn window(&mut self) -> Result<u64> {
        self.step();
        if self.left() < 64 && !self.at_end {
            self.refill()?;
        }
        let bytes = self.buffer.get(self.bit >> 3..).and_then(<[u8]>::first_chunk);
        Ok(u64::from_be_bytes(*bytes.unwrap_or(&[0; 8])) << (self.bit & 7))
    }

    /// True when the source has no more bytes.
    pub(super) fn is_empty(&mut self) -> Result<bool> {
        if self.left() == 0 && !self.at_end {
            self.refill()?;
        }
        Ok(self.left() == 0)
    }

    /// The next `count` bits as a number. At most 57.
    #[inline]
    pub(super) fn unsigned(&mut self, count: u32) -> Result<u64> {
        if count == 0 {
            return Ok(0);
        }
        let window = self.window()?;
        let wide = usize::try_from(count).unwrap_or(usize::MAX);
        if wide > self.left() {
            return Err(ReadError::Truncated);
        }
        self.bit = self.bit.wrapping_add(wide);
        Ok(window.wrapping_shr(64_u32.wrapping_sub(count)))
    }

    /// The next `count` bits as a signed number. At most 57.
    #[inline]
    pub(super) fn signed(&mut self, count: u32) -> Result<i64> {
        let number = self.unsigned(count)?;
        let shift = 64_u32.saturating_sub(count).min(63);
        Ok(number.wrapping_shl(shift).cast_signed().wrapping_shr(shift))
    }

    /// The next 8 bits.
    pub(super) fn byte(&mut self) -> Result<u8> {
        Ok(u8::try_from(self.unsigned(8)?).unwrap_or(0))
    }

    /// A number in unary: that many 0 bits, then a 1 (RFC 9639, 5). `None` when
    /// it is larger than `most`. It stops counting there.
    #[inline]
    pub(super) fn unary(&mut self, most: u64) -> Result<Option<u64>> {
        let mut count = 0_u64;
        loop {
            let window = self.window()?;
            let usable = 64_usize.wrapping_sub(self.bit & 7).min(self.left());
            let zeros = usize::try_from(window.leading_zeros()).unwrap_or(64);
            let taken = zeros.min(usable);
            count = count.wrapping_add(u64::try_from(taken).unwrap_or(0));
            if count > most {
                return Ok(None);
            }
            self.bit = self.bit.wrapping_add(taken);
            if taken < usable {
                self.bit = self.bit.wrapping_add(1);
                return Ok(Some(count));
            }
            if usable == 0 {
                return Err(ReadError::Truncated);
            }
        }
    }

    /// Passes `count` bytes, and keeps none.
    pub(super) fn skip(&mut self, count: u64) -> Result<()> {
        let mut left = count;
        while left > 0 {
            if self.left() == 0 {
                self.refill()?;
            }
            let here = u64::try_from(self.left() >> 3).unwrap_or(0).min(left);
            if here == 0 {
                return Err(ReadError::Truncated);
            }
            self.step();
            let bits = usize::try_from(here).unwrap_or(0).wrapping_mul(8);
            self.bit = self.bit.wrapping_add(bits);
            left = left.wrapping_sub(here);
        }
        Ok(())
    }

    /// Starts a frame's checksum at the next byte.
    pub(super) fn start_checksum(&mut self) {
        self.unchecked = self.bit >> 3;
        self.crc = 0;
    }

    /// The checksum of the bytes since it started.
    pub(super) fn checksum(&mut self) -> u16 {
        self.check_bytes();
        self.crc
    }

    /// How many bits are left of the byte that was begun.
    pub(super) fn bits_to_byte(&self) -> u32 {
        u32::try_from(self.bit.wrapping_neg() & 7).unwrap_or(0)
    }
}
