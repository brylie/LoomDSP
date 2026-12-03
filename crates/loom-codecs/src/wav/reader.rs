//! Reads a file, one block at a time.

use super::error::{Fault, ReadError, Result};
use std::io::{ErrorKind, Read, Seek, SeekFrom};

#[cfg(test)]
mod tests;

/// Chunks read before giving up on a file.
const MOST_CHUNKS: u32 = 1024;

/// The most frames in a block.
const BLOCK: usize = 4096;

/// How often in a row a source may say "interrupted".
const INTERRUPTIONS: usize = 100;

/// Whole numbers, floats, and "the kind is further on", as a file says them.
const WHOLE: u16 = 1;
const FLOAT: u16 = 3;
const EXTENSIBLE: u16 = 0xfffe;

/// The end of the GUID that names the kind of audio in a
/// `WAVEFORMATEXTENSIBLE`. Its first two bytes are the kind.
const KIND_END: [u8; 14] = [0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71];

/// What a file says about itself, checked against its length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Header {
    /// Frames a second. Never 0.
    pub sample_rate: u32,
    /// 1 or 2.
    pub channels: u8,
    /// 8, 16, 24, or 32.
    pub bits: u8,
    /// The samples are floats of 32 bits, not whole numbers.
    pub is_float: bool,
    /// How many whole frames are in the file. Never 0.
    pub frames: u64,
}

impl Header {
    /// The bytes of one sample.
    fn sample_bytes(&self) -> usize {
        usize::from(self.bits >> 3)
    }

    /// The bytes of one frame.
    fn frame_bytes(&self) -> usize {
        self.sample_bytes().saturating_mul(usize::from(self.channels))
    }
}

/// A WAV file being read. It holds at most 100 KB, whatever the file
/// claims.
#[derive(Debug)]
pub struct Reader<R> {
    source: R,
    header: Header,
    /// Frames still to read.
    left: u64,
    /// An earlier call gave an error.
    failed: bool,
    /// The bytes of a block.
    bytes: Vec<u8>,
    /// The channels of the last block, in the kind that the file has.
    whole: [Vec<i32>; 2],
    float: [Vec<f32>; 2],
}

/// The samples of one channel of a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Channel<'a> {
    /// Whole numbers, in the range of the file's bits.
    Whole(&'a [i32]),
    /// Floats, as they stand in the file. They may be anything: no number, or
    /// far too large.
    Float(&'a [f32]),
}

/// The samples of one block.
#[derive(Clone, Copy, Debug)]
pub struct Block<'a> {
    whole: &'a [Vec<i32>],
    float: &'a [Vec<f32>],
    frames: usize,
}

impl<'a> Block<'a> {
    /// The samples of one channel. The left one, or the only one, is 0.
    #[must_use]
    pub fn channel(self, channel: usize) -> Option<Channel<'a>> {
        let whole = self.whole.get(channel).map(|samples| Channel::Whole(samples));
        whole.or_else(|| self.float.get(channel).map(|samples| Channel::Float(samples)))
    }

    /// How many samples each channel has. Never 0.
    #[must_use]
    pub fn frames(self) -> usize {
        self.frames
    }
}

impl<R: Read + Seek> Reader<R> {
    /// Reads everything in front of the audio.
    ///
    /// # Errors
    ///
    /// Gives an error when the source does, when the file breaks a rule, or
    /// when it ends before its audio does.
    pub fn new(mut source: R) -> Result<Self> {
        let header = read_header(&mut source)?;
        Ok(Self {
            source,
            header,
            left: header.frames,
            failed: false,
            bytes: Vec::new(),
            whole: [Vec::new(), Vec::new()],
            float: [Vec::new(), Vec::new()],
        })
    }

    /// What the file says about itself.
    #[must_use]
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The next block, or `None` after the last. After an error nothing more is
    /// read.
    ///
    /// # Errors
    ///
    /// Gives an error when the source does, or ends early.
    pub fn next_block(&mut self) -> Result<Option<Block<'_>>> {
        if self.failed {
            return Err(ReadError::Ended);
        }
        let frames = usize::try_from(self.left).unwrap_or(BLOCK).min(BLOCK);
        if frames == 0 {
            return Ok(None);
        }
        // Set first, so an early return leaves it.
        self.failed = true;
        self.bytes.resize(frames.saturating_mul(self.header.frame_bytes()), 0);
        read(&mut self.source, &mut self.bytes)?;
        self.split();
        self.left = self.left.saturating_sub(u64::try_from(frames).unwrap_or(u64::MAX));
        self.failed = false;
        let count = usize::from(self.header.channels);
        let (whole, float) = if self.header.is_float { (0, count) } else { (count, 0) };
        Ok(Some(Block {
            whole: self.whole.get(..whole).unwrap_or(&[]),
            float: self.float.get(..float).unwrap_or(&[]),
            frames,
        }))
    }

    /// Puts the samples of `bytes` into their channels.
    fn split(&mut self) {
        let (size, channels) = (self.header.sample_bytes(), usize::from(self.header.channels));
        let samples = |channel: usize| self.bytes.chunks_exact(size).skip(channel).step_by(channels);
        if self.header.is_float {
            for (channel, out) in self.float.iter_mut().enumerate().take(channels) {
                out.clear();
                out.extend(samples(channel).map(float));
            }
        } else {
            for (channel, out) in self.whole.iter_mut().enumerate().take(channels) {
                out.clear();
                out.extend(samples(channel).map(whole));
            }
        }
    }
}

/// A float from its 4 bytes.
fn float(bytes: &[u8]) -> f32 {
    bytes.first_chunk().map_or(0.0, |bytes| f32::from_le_bytes(*bytes))
}

/// A whole number from its 1 to 4 bytes. Samples of 8 bits are stored without a
/// sign, 128 being silence; the others have one.
fn whole(bytes: &[u8]) -> i32 {
    match *bytes {
        [a] => i32::from(a).wrapping_sub(128),
        [a, b] => i32::from(i16::from_le_bytes([a, b])),
        // Read as the high bytes of 32 bits, so the sign is in place.
        [a, b, c] => i32::from_le_bytes([0, a, b, c]) >> 8,
        [a, b, c, d] => i32::from_le_bytes([a, b, c, d]),
        _ => 0,
    }
}

/// Fills `buffer`, or says why not.
fn read(source: &mut impl Read, buffer: &mut [u8]) -> Result<()> {
    let mut filled = 0_usize;
    let mut interruptions = 0_usize;
    while let Some(rest) = buffer.get_mut(filled..)
        && !rest.is_empty()
    {
        let most = rest.len();
        match source.read(rest) {
            Ok(0) => return Err(ReadError::Truncated),
            Ok(count) => {
                filled = filled.saturating_add(count.min(most));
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
    Ok(())
}

/// Reads `N` bytes.
fn read_bytes<const N: usize>(source: &mut impl Read) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    read(source, &mut bytes)?;
    Ok(bytes)
}

/// Goes to a place in the source. Gives where that is.
fn seek(source: &mut impl Seek, to: SeekFrom) -> Result<u64> {
    source.seek(to).map_err(ReadError::Source)
}

/// Reads everything up to the first frame. Each length is checked against the
/// file's own before it is used.
fn read_header(source: &mut (impl Read + Seek)) -> Result<Header> {
    let length = seek(source, SeekFrom::End(0))?;
    seek(source, SeekFrom::Start(0))?;
    if length < 12 {
        return Err(Fault::Signature.into());
    }
    let [r, i, f, g, _, _, _, _, kind @ ..] = read_bytes::<12>(source)?;
    if [r, i, f, g] != *b"RIFF" || kind != *b"WAVE" {
        return Err(Fault::Signature.into());
    }
    let mut at = 12_u64;
    let mut format = None;
    for _ in 0..MOST_CHUNKS {
        let body = at.saturating_add(8);
        if body > length {
            // The end, with no audio before it.
            return Err(format.map_or(Fault::NoFormat.into(), |_| ReadError::Truncated));
        }
        seek(source, SeekFrom::Start(at))?;
        let [a, b, c, d, size @ ..] = read_bytes::<8>(source)?;
        let size = u64::from(u32::from_le_bytes(size));
        let end = body.saturating_add(size);
        if end > length {
            return Err(ReadError::Truncated);
        }
        match &[a, b, c, d] {
            b"fmt " => format = Some(read_format(source, size)?),
            b"data" => {
                let format = format.ok_or(Fault::NoFormat)?;
                let frame = u64::try_from(format.frame_bytes()).unwrap_or(u64::MAX);
                let frames = size.checked_div(frame).unwrap_or(0);
                if frames == 0 {
                    return Err(Fault::NoAudio.into());
                }
                return Ok(Header { frames, ..format });
            }
            _ => {}
        }
        // A chunk of an odd length has one more byte after it.
        at = end.saturating_add(size & 1);
    }
    Err(Fault::ManyChunks.into())
}

/// Reads the chunk that describes the audio, all but the number of frames.
fn read_format(source: &mut impl Read, size: u64) -> Result<Header> {
    if size < 16 {
        return Err(Fault::FormatSize.into());
    }
    let [k0, k1, c0, c1, r0, r1, r2, r3, _, _, _, _, f0, f1, b0, b1] = read_bytes::<16>(source)?;
    let mut kind = u16::from_le_bytes([k0, k1]);
    if kind == EXTENSIBLE {
        if size < 40 {
            return Err(Fault::FormatSize.into());
        }
        let [_, _, _, _, _, _, _, _, k0, k1, rest @ ..] = read_bytes::<24>(source)?;
        if rest != KIND_END {
            return Err(Fault::Format.into());
        }
        kind = u16::from_le_bytes([k0, k1]);
    }
    let bits = match (kind, u16::from_le_bytes([b0, b1])) {
        (WHOLE, 8) => 8,
        (WHOLE, 16) => 16,
        (WHOLE, 24) => 24,
        (WHOLE | FLOAT, 32) => 32,
        _ => return Err(Fault::Format.into()),
    };
    let channels = match u16::from_le_bytes([c0, c1]) {
        1 => 1,
        2 => 2,
        channels => return Err(ReadError::Channels(channels)),
    };
    let header = Header {
        sample_rate: u32::from_le_bytes([r0, r1, r2, r3]),
        channels,
        bits,
        is_float: kind == FLOAT,
        frames: 0,
    };
    if usize::from(u16::from_le_bytes([f0, f1])) != header.frame_bytes() {
        return Err(Fault::FrameSize.into());
    }
    if header.sample_rate == 0 {
        return Err(Fault::SampleRate.into());
    }
    Ok(header)
}
