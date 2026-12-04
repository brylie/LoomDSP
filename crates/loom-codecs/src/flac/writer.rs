//! Writes a stream to memory.

use super::bit_writer::BitWriter;
use super::digest::SampleDigest;
use super::error::WriteError;
use super::frame_header::{COMMON_RATES, Layout};
use super::lpc::Window;
use super::subframe_writer::Subframe;
use super::{SIGNATURE, block_type};
use crate::crc::{crc8, crc16};

#[cfg(test)]
mod tests;

/// The samples of each block but the last. The streamable subset allows 4,608
/// up to 48 kHz (RFC 9639, 7), and this one has a code of its own.
const BLOCK: usize = 4096;

/// [`BLOCK`] as a number of the stream.
const BLOCK_SIZE: u16 = 4096;

/// What the stream says it was written with (RFC 9639, 8.6).
const VENDOR: &[u8] = b"LoomDSP";

/// The largest number of frames that streaminfo can state (RFC 9639, 8.2). They
/// are fewer than 2^25 blocks, so no block number passes the 31 bits that a
/// frame header has for it (9.1.5).
const MOST_FRAMES: u64 = (1 << 36) - 1;

/// What is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    /// Frames a second, 1 to 1,048,575.
    pub sample_rate: u32,
    /// 1 or 2.
    pub channels: u8,
    /// 16 or 24.
    pub bits: u8,
}

impl Format {
    /// Checks that it can be written.
    fn check(self) -> Result<(), WriteError> {
        if !(1..=0xf_ffff).contains(&self.sample_rate) {
            return Err(WriteError::SampleRate);
        }
        if !matches!(self.channels, 1 | 2) {
            return Err(WriteError::Channels);
        }
        if !matches!(self.bits, 16 | 24) {
            return Err(WriteError::Bits);
        }
        Ok(())
    }
}

/// A FLAC stream being written to memory. The same samples give the same bytes
/// on every system, however they are cut into pieces.
#[derive(Debug)]
pub struct Writer {
    format: Format,
    /// The frames so far.
    frames: Vec<u8>,
    /// Samples that do not fill a block yet.
    waiting: [Vec<i32>; 2],
    /// How many frames were given, each with a sample for each channel.
    given: u64,
    /// How many blocks were written.
    blocks: u64,
    /// The smallest and the largest block, in bytes.
    sizes: Option<(usize, usize)>,
    digest: SampleDigest,
    window: Window,
    bits: BitWriter,
}

impl Writer {
    /// Starts a stream.
    ///
    /// # Errors
    ///
    /// Gives an error when the format cannot be written.
    pub fn new(format: Format) -> Result<Self, WriteError> {
        format.check()?;
        Ok(Self {
            format,
            frames: Vec::new(),
            waiting: [Vec::new(), Vec::new()],
            given: 0,
            blocks: 0,
            sizes: None,
            digest: SampleDigest::new(format.bits),
            window: Window::default(),
            bits: BitWriter::default(),
        })
    }

    /// Adds samples, one slice for each channel. Nothing is added when there is
    /// an error.
    ///
    /// # Errors
    ///
    /// Gives an error when the channels are not those of the format, when their
    /// lengths differ, when a sample does not fit, and when the stream would be
    /// too long.
    pub fn write(&mut self, channels: &[&[i32]]) -> Result<(), WriteError> {
        let (first, second) = match (channels, self.format.channels) {
            ([first], 1) => (*first, None),
            ([first, second], 2) => (*first, Some(*second)),
            _ => return Err(WriteError::Channels),
        };
        if second.is_some_and(|second| second.len() != first.len()) {
            return Err(WriteError::Lengths);
        }
        let most = i32::MAX.wrapping_shr(32_u32.saturating_sub(u32::from(self.format.bits)));
        let range = !most..=most;
        let mut samples = channels.iter().copied().flatten();
        if !samples.all(|sample| range.contains(sample)) {
            return Err(WriteError::SampleRange);
        }
        let given = self
            .given
            .saturating_add(u64::try_from(first.len()).unwrap_or(u64::MAX));
        if given > MOST_FRAMES {
            return Err(WriteError::TooLong);
        }
        self.given = given;
        self.digest.update(first, second);
        let mut rest = first;
        let mut second_rest = second.unwrap_or(&[]);
        while !rest.is_empty() {
            let [left, right] = &mut self.waiting;
            let room = BLOCK.saturating_sub(left.len());
            rest = move_some(rest, room, left);
            second_rest = move_some(second_rest, room, right);
            if left.len() >= BLOCK {
                self.write_block();
            }
        }
        Ok(())
    }

    /// The bytes of the blocks written so far. The whole stream is longer: it has the
    /// metadata in front, and the samples that do not fill a block yet.
    pub fn written(&self) -> usize {
        self.frames.len()
    }

    /// Ends the stream, and gives all of it.
    ///
    /// # Errors
    ///
    /// Gives an error when there are no samples.
    pub fn finish(mut self) -> Result<Vec<u8>, WriteError> {
        if self.given == 0 {
            return Err(WriteError::Empty);
        }
        let [left, _] = &self.waiting;
        if !left.is_empty() {
            self.write_block();
        }
        let mut stream = self.metadata();
        stream.append(&mut self.frames);
        Ok(stream)
    }

    /// Everything in front of the audio (RFC 9639, 8).
    fn metadata(&self) -> Vec<u8> {
        let mut bits = BitWriter::default();
        for byte in SIGNATURE {
            bits.unsigned(u64::from(byte), 8);
        }
        bits.unsigned(u64::from(block_type::STREAMINFO), 8);
        bits.unsigned(34, 24);
        bits.unsigned(u64::from(BLOCK_SIZE), 16);
        bits.unsigned(u64::from(BLOCK_SIZE), 16);
        let (smallest, largest) = self.sizes.unwrap_or((0, 0));
        bits.unsigned(u64::try_from(smallest).unwrap_or(0), 24);
        bits.unsigned(u64::try_from(largest).unwrap_or(0), 24);
        bits.unsigned(u64::from(self.format.sample_rate), 20);
        bits.unsigned(u64::from(self.format.channels.saturating_sub(1)), 3);
        bits.unsigned(u64::from(self.format.bits.saturating_sub(1)), 5);
        bits.unsigned(self.given, 36);
        for byte in self.digest.clone().finish() {
            bits.unsigned(u64::from(byte), 8);
        }
        // The last block: the vendor and no comments (RFC 9639, 8.6).
        bits.unsigned(u64::from(0x80 | block_type::VORBIS_COMMENT), 8);
        let vendor = u32::try_from(VENDOR.len()).unwrap_or(0);
        bits.unsigned(u64::from(vendor.saturating_add(8)), 24);
        bits.unsigned(u64::from(vendor.swap_bytes()), 32);
        for byte in VENDOR {
            bits.unsigned(u64::from(*byte), 8);
        }
        bits.unsigned(0, 32);
        bits.bytes().to_vec()
    }

    /// Writes the waiting samples as a frame (RFC 9639, 9).
    fn write_block(&mut self) {
        let [left, right] = &mut self.waiting;
        let (left, right) = (std::mem::take(left), std::mem::take(right));
        let size = left.len();
        let depth = u32::from(self.format.bits);
        let (layout, subframes) = if self.format.channels == 1 {
            (Layout::Mono, vec![Subframe::plan(left, depth, &mut self.window)])
        } else {
            plan_stereo(left, right, depth, &mut self.window)
        };
        self.bits.clear();
        self.write_header(size, layout);
        let crc = crc8(0, self.bits.bytes());
        self.bits.unsigned(u64::from(crc), 8);
        for subframe in &subframes {
            subframe.write(&mut self.bits);
        }
        self.bits.fill_byte();
        let crc = crc16(0, self.bits.bytes());
        self.bits.unsigned(u64::from(crc), 16);
        let frame = self.bits.bytes();
        let length = frame.len();
        let (smallest, largest) = self.sizes.unwrap_or((length, length));
        self.sizes = Some((smallest.min(length), largest.max(length)));
        self.frames.extend_from_slice(frame);
        self.blocks = self.blocks.saturating_add(1);
    }

    /// Writes a frame header up to its checksum (RFC 9639, 9.1).
    fn write_header(&mut self, size: usize, layout: Layout) {
        let size_code = if size == BLOCK { 0b1100 } else { 0b0111 };
        let (rate_code, rate, rate_bits) = rate_code(self.format.sample_rate);
        let depth_code = if self.format.bits == 16 { 0b100 } else { 0b110 };
        let bits = &mut self.bits;
        // The sync code, and 0 for blocks of one size.
        bits.unsigned(0xfff8, 16);
        bits.unsigned(size_code, 4);
        bits.unsigned(u64::from(rate_code), 4);
        bits.unsigned(u64::from(layout.code()), 4);
        bits.unsigned(depth_code, 3);
        bits.unsigned(0, 1);
        write_coded_number(self.blocks, bits);
        if size != BLOCK {
            bits.unsigned(u64::try_from(size.saturating_sub(1)).unwrap_or(0), 16);
        }
        bits.unsigned(u64::from(rate), rate_bits);
    }
}

/// Moves up to `room` samples, and gives the rest.
fn move_some<'a>(samples: &'a [i32], room: usize, to: &mut Vec<i32>) -> &'a [i32] {
    let (some, rest) = samples.split_at_checked(room).unwrap_or((samples, &[]));
    to.extend_from_slice(some);
    rest
}

/// The code of a rate, and the number that follows it with its bits (RFC 9639,
/// 9.1.2 and 9.1.7). A rate that has no place in a frame header is read from
/// streaminfo.
fn rate_code(rate: u32) -> (u8, u32, u32) {
    if let Some((code, _)) = COMMON_RATES.iter().find(|(_, own)| *own == rate) {
        return (*code, 0, 0);
    }
    let thousands = rate.checked_div(1000).unwrap_or(0);
    let tens = rate.checked_div(10).unwrap_or(0);
    if rate.is_multiple_of(1000) && thousands <= 0xff {
        (0b1100, thousands, 8)
    } else if rate <= 0xffff {
        (0b1101, rate, 16)
    } else if rate.is_multiple_of(10) && tens <= 0xffff {
        (0b1110, tens, 16)
    } else {
        (0b0000, 0, 0)
    }
}

/// Writes a frame number (RFC 9639, 9.1.5).
fn write_coded_number(number: u64, bits: &mut BitWriter) {
    if number < 0x80 {
        bits.unsigned(number, 8);
        return;
    }
    // With `more` bytes after the first one, it holds 6 bits for each, and
    // 6 - `more` in the first.
    let mut more = 1_u32;
    while more < 6 && number >= 1_u64.wrapping_shl(more.wrapping_mul(5).wrapping_add(6)) {
        more = more.wrapping_add(1);
    }
    // As many 1 bits as there are bytes, then a 0 (RFC 9639, Table 18).
    let ones = 0xfe_u64.wrapping_shl(6_u32.wrapping_sub(more)) & 0xff;
    let first = ones | number.wrapping_shr(more.wrapping_mul(6));
    bits.unsigned(first, 8);
    for left in (0..more).rev() {
        let six = number.wrapping_shr(left.wrapping_mul(6)) & 0x3f;
        bits.unsigned(0x80 | six, 8);
    }
}

/// Finds the shortest of the four ways to store two channels (RFC 9639, 4.2).
fn plan_stereo(left: Vec<i32>, right: Vec<i32>, depth: u32, window: &mut Window) -> (Layout, Vec<Subframe>) {
    let pairs = || left.iter().zip(&right);
    // Samples have 24 bits at most, so nothing here can pass 32.
    let mid = pairs().map(|(left, right)| left.wrapping_add(*right) >> 1).collect();
    let side = pairs().map(|(left, right)| left.wrapping_sub(*right)).collect();
    let mid = Subframe::plan(mid, depth, window);
    let side = Subframe::plan(side, depth.saturating_add(1), window);
    let left = Subframe::plan(left, depth, window);
    let right = Subframe::plan(right, depth, window);
    let total = |first: &Subframe, second: &Subframe| first.bits.saturating_add(second.bits);
    let ways = [
        (total(&left, &right), Layout::LeftRight),
        (total(&left, &side), Layout::LeftSide),
        (total(&side, &right), Layout::SideRight),
        (total(&mid, &side), Layout::MidSide),
    ];
    let shortest = ways.into_iter().min_by_key(|(bits, _)| *bits);
    let layout = shortest.map_or(Layout::LeftRight, |(_, layout)| layout);
    let subframes = match layout {
        Layout::Mono | Layout::LeftRight => vec![left, right],
        Layout::LeftSide => vec![left, side],
        Layout::SideRight => vec![side, right],
        Layout::MidSide => vec![mid, side],
    };
    (layout, subframes)
}
