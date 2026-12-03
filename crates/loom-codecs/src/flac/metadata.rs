//! The blocks in front of the audio (RFC 9639, 8).

use super::bit_reader::BitReader;
use super::error::{Fault, Result};
use super::{SIGNATURE, block_type};
use std::io::Read;

/// The bytes of a streaminfo block (RFC 9639, 8.2).
const STREAMINFO_SIZE: u32 = 34;

/// How many metadata blocks are read.
const MOST_BLOCKS: u32 = 1024;

/// How many comments are kept.
const MOST_TAGS: usize = 256;

/// How many bytes of comments are kept.
const MOST_TAG_BYTES: u32 = 65_536;

/// What a stream says about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Header {
    /// Frames a second. Never 0.
    pub sample_rate: u32,
    /// 1 or 2.
    pub channels: u8,
    /// 4 to 32.
    pub bits: u8,
    /// How many frames the stream holds, or `None` when it does not say. The
    /// reader gives exactly this many, or an error. It is a claim until then,
    /// so never ask for memory by it.
    pub frames: Option<u64>,
    /// The MD5 of the samples, or `None` when the stream does not say.
    pub md5: Option<[u8; 16]>,
    /// The smallest block, the last one left out.
    pub(super) smallest_block: u32,
    /// The largest block.
    pub(super) largest_block: u32,
}

impl Header {
    /// Reads the first 42 bytes of a stream, and nothing after them.
    ///
    /// # Errors
    ///
    /// Gives an error when they are not the start of a stream that the reader
    /// takes.
    pub fn read(source: impl Read) -> Result<Self> {
        Ok(read_start(&mut BitReader::new(source.take(42)))?.0)
    }
}

/// The text that a stream carries (RFC 9639, 8.6). At most 256 comments and
/// 65,536 bytes of them are kept. A comment that is not text, or that has no
/// name, is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tags {
    /// Each comment's name, as it stands in the stream, and its text. The same
    /// name may come more than once.
    pub comments: Vec<(String, String)>,
}

impl Tags {
    /// The first comment with this name. Capitals do not count (RFC 9639, 8.6).
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        let found = self.comments.iter().find(|(own, _)| own.eq_ignore_ascii_case(name));
        found.map(|(_, text)| text.as_str())
    }
}

/// Reads the signature and streaminfo. Also says if audio comes right after.
fn read_start<R: Read>(bits: &mut BitReader<R>) -> Result<(Header, bool)> {
    for byte in SIGNATURE {
        if bits.byte()? != byte {
            return Err(Fault::Signature.into());
        }
    }
    let block = read_block_header(bits)?;
    if block.kind != block_type::STREAMINFO {
        return Err(Fault::NoStreaminfo.into());
    }
    if block.size != STREAMINFO_SIZE {
        return Err(Fault::StreaminfoSize.into());
    }
    Ok((read_streaminfo(bits)?, block.is_last))
}

/// Reads every metadata block, up to the first frame.
pub(super) fn read_metadata<R: Read>(bits: &mut BitReader<R>) -> Result<(Header, Tags)> {
    let (header, mut is_last) = read_start(bits)?;
    let mut tags = None;
    let mut count = 1_u32;
    while !is_last {
        if count >= MOST_BLOCKS {
            return Err(Fault::ManyMetadata.into());
        }
        count = count.wrapping_add(1);
        let block = read_block_header(bits)?;
        is_last = block.is_last;
        match block.kind {
            block_type::STREAMINFO => return Err(Fault::SecondStreaminfo.into()),
            block_type::FORBIDDEN => return Err(Fault::ForbiddenMetadata.into()),
            block_type::VORBIS_COMMENT if tags.is_some() => {
                return Err(Fault::SecondComments.into());
            }
            block_type::VORBIS_COMMENT => tags = Some(read_comments(bits, block.size)?),
            _ => bits.skip(u64::from(block.size))?,
        }
    }
    Ok((header, tags.unwrap_or_default()))
}

/// The header of a metadata block (RFC 9639, 8.1).
struct BlockHeader {
    is_last: bool,
    kind: u8,
    size: u32,
}

/// Reads the header of a metadata block.
fn read_block_header<R: Read>(bits: &mut BitReader<R>) -> Result<BlockHeader> {
    let first = bits.byte()?;
    let size = u32::try_from(bits.unsigned(24)?).unwrap_or(0);
    Ok(BlockHeader {
        is_last: first & 0x80 != 0,
        kind: first & 0x7f,
        size,
    })
}

/// Reads a streaminfo block (RFC 9639, 8.2).
fn read_streaminfo<R: Read>(bits: &mut BitReader<R>) -> Result<Header> {
    let smallest_block = u32::try_from(bits.unsigned(16)?).unwrap_or(0);
    let largest_block = u32::try_from(bits.unsigned(16)?).unwrap_or(0);
    // The sizes of frames in bytes. They help a player that seeks, and nothing
    // here depends on them.
    bits.skip(6)?;
    let sample_rate = u32::try_from(bits.unsigned(20)?).unwrap_or(0);
    let channels = u8::try_from(bits.unsigned(3)?.wrapping_add(1)).unwrap_or(0);
    let depth = u8::try_from(bits.unsigned(5)?.wrapping_add(1)).unwrap_or(0);
    let frames = bits.unsigned(36)?;
    let mut md5 = [0; 16];
    for byte in &mut md5 {
        *byte = bits.byte()?;
    }
    if smallest_block < 16 || largest_block < smallest_block {
        return Err(Fault::BlockSizeRange.into());
    }
    if sample_rate == 0 {
        return Err(Fault::NotAudio.into());
    }
    if channels > 2 {
        return Err(Fault::Channels.into());
    }
    if depth < 4 {
        return Err(Fault::BitDepth.into());
    }
    Ok(Header {
        sample_rate,
        channels,
        bits: depth,
        frames: (frames != 0).then_some(frames),
        md5: (md5 != [0; 16]).then_some(md5),
        smallest_block,
        largest_block,
    })
}

/// Reads a comment block of `size` bytes (RFC 9639, 8.6). Every length is
/// checked against what is left of the block before it is used.
fn read_comments<R: Read>(bits: &mut BitReader<R>, size: u32) -> Result<Tags> {
    let mut left = size;
    let mut kept = 0_u32;
    let mut tags = Tags::default();
    let vendor = read_length(bits, &mut left)?;
    take(&mut left, vendor)?;
    bits.skip(u64::from(vendor))?;
    let count = read_length(bits, &mut left)?;
    // Each turn takes 4 bytes of the block or ends with an error, so a large
    // count costs nothing.
    for _ in 0..count {
        let length = read_length(bits, &mut left)?;
        take(&mut left, length)?;
        let total = kept.saturating_add(length);
        if tags.comments.len() >= MOST_TAGS || total > MOST_TAG_BYTES {
            bits.skip(u64::from(length))?;
            continue;
        }
        kept = total;
        let mut bytes = Vec::new();
        for _ in 0..length {
            bytes.push(bits.byte()?);
        }
        tags.comments.extend(parse_comment(bytes));
    }
    bits.skip(u64::from(left))?;
    Ok(tags)
}

/// Takes `count` bytes from what is left of a block.
fn take(left: &mut u32, count: u32) -> Result<()> {
    *left = left.checked_sub(count).ok_or(Fault::CommentLength)?;
    Ok(())
}

/// Reads a length of 4 bytes, the lowest byte first (RFC 9639, 8.6).
fn read_length<R: Read>(bits: &mut BitReader<R>, left: &mut u32) -> Result<u32> {
    take(left, 4)?;
    Ok(u32::try_from(bits.unsigned(32)?).unwrap_or(0).swap_bytes())
}

/// The name and the text of a comment, if it is one.
fn parse_comment(bytes: Vec<u8>) -> Option<(String, String)> {
    let comment = String::from_utf8(bytes).ok()?;
    let (name, text) = comment.split_once('=')?;
    let is_name = !name.is_empty() && name.bytes().all(|byte| matches!(byte, 0x20..=0x7e));
    is_name.then(|| (name.to_owned(), text.to_owned()))
}
