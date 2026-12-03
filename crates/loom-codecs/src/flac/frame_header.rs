//! The header of a frame (RFC 9639, 9.1).

use super::bit_reader::BitReader;
use super::error::{Fault, Result};
use super::metadata::Header;
use crate::crc::crc8;
use std::io::Read;

/// How the channels of a frame are stored (RFC 9639, 9.1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layout {
    /// One channel.
    Mono,
    /// The left and the right channel.
    LeftRight,
    /// The left channel, and left minus right.
    LeftSide,
    /// Left minus right, and the right channel.
    SideRight,
    /// Half the sum, and left minus right.
    MidSide,
}

impl Layout {
    /// How many channels it has.
    pub(super) fn channels(self) -> u8 {
        if self == Self::Mono { 1 } else { 2 }
    }

    /// True when the channel with this number is a side channel, which has one
    /// bit more (RFC 9639, 9.2.3).
    pub(super) fn is_side(self, channel: usize) -> bool {
        match self {
            Self::Mono | Self::LeftRight => false,
            Self::LeftSide | Self::MidSide => channel == 1,
            Self::SideRight => channel == 0,
        }
    }

    /// The four bits that stand for it.
    pub(super) fn code(self) -> u8 {
        match self {
            Self::Mono => 0b0000,
            Self::LeftRight => 0b0001,
            Self::LeftSide => 0b1000,
            Self::SideRight => 0b1001,
            Self::MidSide => 0b1010,
        }
    }

    /// The layout that four bits stand for. Three to eight channels are valid
    /// in FLAC, and differ from a header of one or two.
    fn from_code(code: u8) -> Result<Self> {
        match code {
            0b0000 => Ok(Self::Mono),
            0b0001 => Ok(Self::LeftRight),
            0b0010..=0b0111 => Err(Fault::FormatChanged.into()),
            0b1000 => Ok(Self::LeftSide),
            0b1001 => Ok(Self::SideRight),
            0b1010 => Ok(Self::MidSide),
            _ => Err(Fault::ReservedChannels.into()),
        }
    }
}

/// What a frame says about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FrameHeader {
    /// True when each block has its own size.
    pub(super) is_variable: bool,
    /// The number of the frame, or of its first sample.
    pub(super) number: u64,
    /// How many samples each channel has.
    pub(super) block_size: u32,
    /// How the channels are stored.
    pub(super) layout: Layout,
}

/// The bytes of a frame header, and their checksum.
struct Bytes<'a, R> {
    bits: &'a mut BitReader<R>,
    crc: u8,
}

impl<R: Read> Bytes<'_, R> {
    /// The next byte.
    fn byte(&mut self) -> Result<u8> {
        let byte = self.bits.byte()?;
        self.crc = crc8(self.crc, &[byte]);
        Ok(byte)
    }

    /// A number of `count` bytes, 1 or 2.
    fn number(&mut self, count: u8) -> Result<u32> {
        let mut number = 0;
        for _ in 0..count {
            number = (number << 8) | u32::from(self.byte()?);
        }
        Ok(number)
    }
}

impl FrameHeader {
    /// Reads a frame header, and checks it against the stream's. Its checksum
    /// is checked before a field is used.
    pub(super) fn read<R: Read>(bits: &mut BitReader<R>, stream: &Header) -> Result<Self> {
        let mut bytes = Bytes { bits, crc: 0 };
        let sync = bytes.byte()?;
        let strategy = bytes.byte()?;
        // 15 bits of sync code (RFC 9639, 9.1).
        if sync != 0xff || strategy & 0xfe != 0xf8 {
            return Err(Fault::Sync.into());
        }
        let sizes = bytes.byte()?;
        let format = bytes.byte()?;
        let (size_code, rate_code) = (sizes >> 4, sizes & 0x0f);
        let number = read_coded_number(&mut bytes)?;
        let uncommon_size = match size_code {
            0b0110 => bytes.number(1)?,
            0b0111 => bytes.number(2)?,
            _ => 0,
        };
        let uncommon_rate = match rate_code {
            0b1100 => bytes.number(1)?,
            0b1101 | 0b1110 => bytes.number(2)?,
            _ => 0,
        };
        let crc = bytes.crc;
        if bytes.byte()? != crc {
            return Err(Fault::HeaderChecksum.into());
        }
        if format & 1 != 0 {
            return Err(Fault::ReservedBit.into());
        }
        let is_variable = strategy & 1 != 0;
        // A frame number has at most 31 bits (RFC 9639, 9.1.5).
        if !is_variable && number > 0x7fff_ffff {
            return Err(Fault::CodedNumber.into());
        }
        let block_size = block_size(size_code, uncommon_size)?;
        let layout = Layout::from_code(format >> 4)?;
        let rate = sample_rate(rate_code, uncommon_rate)?;
        let depth = bit_depth((format >> 1) & 0b111)?;
        // A decoder may stop when these change (RFC 9639, 9).
        let same_rate = rate.is_none_or(|rate| rate == stream.sample_rate);
        let same_depth = depth.is_none_or(|depth| depth == stream.bits);
        if !same_rate || !same_depth || layout.channels() != stream.channels {
            return Err(Fault::FormatChanged.into());
        }
        if block_size > stream.largest_block {
            return Err(Fault::BlockTooLarge.into());
        }
        Ok(Self {
            is_variable,
            number,
            block_size,
            layout,
        })
    }
}

/// The smallest number that needs each length of code, from 2 bytes to 7
/// (RFC 9639, Table 18).
const SMALLEST: [u64; 6] = [0x80, 0x800, 0x1_0000, 0x20_0000, 0x400_0000, 0x8000_0000];

/// Reads a frame or sample number (RFC 9639, 9.1.5).
fn read_coded_number<R: Read>(bytes: &mut Bytes<'_, R>) -> Result<u64> {
    let first = bytes.byte()?;
    let length = first.leading_ones();
    if length == 0 {
        return Ok(u64::from(first));
    }
    let Some(index) = length.checked_sub(2) else {
        return Err(Fault::CodedNumber.into());
    };
    let smallest = usize::try_from(index).ok().and_then(|index| SMALLEST.get(index));
    let Some(smallest) = smallest else {
        return Err(Fault::CodedNumber.into());
    };
    let mut number = u64::from(first & 0x7f_u8.wrapping_shr(length));
    for _ in 1..length {
        let byte = bytes.byte()?;
        if byte & 0xc0 != 0x80 {
            return Err(Fault::CodedNumber.into());
        }
        number = (number << 6) | u64::from(byte & 0x3f);
    }
    // RFC 3629, 3: a decoder must not take a code that is longer than needed.
    if number < *smallest {
        return Err(Fault::CodedNumber.into());
    }
    Ok(number)
}

/// The block size (RFC 9639, 9.1.1 and 9.1.6).
fn block_size(code: u8, uncommon: u32) -> Result<u32> {
    match code {
        0b0000 => Err(Fault::ReservedBlockSize.into()),
        0b0001 => Ok(192),
        0b0010..=0b0101 => Ok(144_u32.wrapping_shl(u32::from(code))),
        0b0110 | 0b0111 if uncommon == 65_535 => Err(Fault::BlockTooLarge.into()),
        0b0110 | 0b0111 => Ok(uncommon.wrapping_add(1)),
        _ => Ok(1_u32.wrapping_shl(u32::from(code))),
    }
}

/// The sample rate, or `None` when only streaminfo states it (RFC 9639, 9.1.2
/// and 9.1.7).
fn sample_rate(code: u8, uncommon: u32) -> Result<Option<u32>> {
    Ok(Some(match code {
        0b0000 => return Ok(None),
        0b1100 => uncommon.wrapping_mul(1000),
        0b1101 => uncommon,
        0b1110 => uncommon.wrapping_mul(10),
        0b1111 => return Err(Fault::ForbiddenSampleRate.into()),
        _ => common_rate(code),
    }))
}

/// The sample rates that have a code of their own (RFC 9639, Table 15).
pub(super) const COMMON_RATES: [(u8, u32); 11] = [
    (0b0001, 88_200),
    (0b0010, 176_400),
    (0b0011, 192_000),
    (0b0100, 8_000),
    (0b0101, 16_000),
    (0b0110, 22_050),
    (0b0111, 24_000),
    (0b1000, 32_000),
    (0b1001, 44_100),
    (0b1010, 48_000),
    (0b1011, 96_000),
];

/// The rate that a code stands for.
fn common_rate(code: u8) -> u32 {
    let found = COMMON_RATES.iter().find(|(own, _)| *own == code);
    found.map_or(0, |(_, rate)| *rate)
}

/// The bit depth, or `None` when only streaminfo states it (RFC 9639, 9.1.4).
fn bit_depth(code: u8) -> Result<Option<u8>> {
    match code {
        0b000 => Ok(None),
        0b001 => Ok(Some(8)),
        0b010 => Ok(Some(12)),
        0b100 => Ok(Some(16)),
        0b101 => Ok(Some(20)),
        0b110 => Ok(Some(24)),
        0b111 => Ok(Some(32)),
        _ => Err(Fault::ReservedBitDepth.into()),
    }
}
