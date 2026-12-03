//! Writes numbers of any width to bytes in memory.

/// Bits in memory, the highest bit of each byte first (RFC 9639, 5).
#[derive(Debug, Default)]
pub(super) struct BitWriter {
    bytes: Vec<u8>,
    /// Bits that do not fill a byte yet, at the low end. Fewer than 8 between
    /// calls.
    waiting: u64,
    /// How many of them there are.
    count: u32,
}

impl BitWriter {
    /// Writes the lowest `count` bits of a number. At most 56.
    #[inline]
    pub(super) fn unsigned(&mut self, number: u64, count: u32) {
        let mask = 1_u64.wrapping_shl(count).wrapping_sub(1);
        self.waiting = self.waiting.wrapping_shl(count) | (number & mask);
        self.count = self.count.wrapping_add(count);
        // The whole bytes, at the top of eight.
        let whole = self.count >> 3;
        let top = self.waiting.wrapping_shl(64_u32.wrapping_sub(self.count));
        let length = usize::try_from(whole).unwrap_or(0);
        self.bytes
            .extend_from_slice(top.to_be_bytes().get(..length).unwrap_or(&[]));
        self.count &= 7;
    }

    /// Writes a signed number in `count` bits. At most 56.
    #[inline]
    pub(super) fn signed(&mut self, number: i64, count: u32) {
        self.unsigned(number.cast_unsigned(), count);
    }

    /// Writes a number in unary: that many 0 bits, then a 1 (RFC 9639, 5).
    #[inline]
    pub(super) fn unary(&mut self, number: u64) {
        let mut left = number;
        while left >= 48 {
            self.unsigned(0, 48);
            left = left.wrapping_sub(48);
        }
        let count = u32::try_from(left).unwrap_or(0);
        self.unsigned(1, count.wrapping_add(1));
    }

    /// Fills the last byte with 0 bits (RFC 9639, 9.3).
    pub(super) fn fill_byte(&mut self) {
        let missing = self.count.wrapping_neg() & 7;
        self.unsigned(0, missing);
    }

    /// The whole bytes written so far.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Starts again with nothing, and keeps the memory.
    pub(super) fn clear(&mut self) {
        self.bytes.clear();
        self.waiting = 0;
        self.count = 0;
    }
}
