//! Reading WAV files (Microsoft and IBM, "Multimedia Programming Interface and
//! Data Specifications 1.0", 1991, and Microsoft's `WAVEFORMATEX` and
//! `WAVEFORMATEXTENSIBLE` documents).
//!
//! A patch, and so its audio, can come from anyone. The reader takes nothing in
//! the header on trust: each length is checked against the file before it is
//! used, and memory is asked for only once the number of frames is known to be
//! in the file.

use super::LoadError;
use loom_core::Cleaned;
use std::io::{Read, Seek, SeekFrom};

/// Chunks read before giving up on a file.
const MOST_CHUNKS: usize = 1024;
/// Frames decoded between two looks at whether to stop.
const CHUNK_FRAMES: usize = 16_384;
/// The end of the sub-format GUID of a `WAVEFORMATEXTENSIBLE`; its first two
/// bytes are the format tag.
const SUBFORMAT_END: [u8; 14] = [0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71];

/// How a sample is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    U8,
    I16,
    I24,
    I32,
    F32,
}

impl Format {
    /// The format of a tag and a number of bits.
    fn of(tag: u16, bits: u16) -> Option<Self> {
        Some(match (tag, bits) {
            (1, 8) => Self::U8,
            (1, 16) => Self::I16,
            (1, 24) => Self::I24,
            (1, 32) => Self::I32,
            (3, 32) => Self::F32,
            _ => return None,
        })
    }

    /// Bytes in one sample.
    fn bytes(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::I16 => 2,
            Self::I24 => 3,
            Self::I32 | Self::F32 => 4,
        }
    }

    /// One sample, full scale at 1.
    fn sample(self, b: &[u8]) -> f32 {
        match self {
            Self::U8 => (f32::from(b[0]) - 128.0) / 128.0,
            Self::I16 => f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0,
            // The three bytes are the high ones of 32, so the sign is in place.
            Self::I24 => (i32::from_le_bytes([0, b[0], b[1], b[2]]) as f64 / 2_147_483_648.0) as f32,
            Self::I32 => (f64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])) / 2_147_483_648.0) as f32,
            Self::F32 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        }
    }
}

/// What a WAV file says it holds, checked.
#[derive(Debug)]
pub(super) struct Header {
    /// 1 or 2.
    pub channels: usize,
    /// The sample rate in Hz.
    pub sample_rate: u32,
    /// Frames in the file. Above 0.
    pub frames: u64,
    format: Format,
    data_at: u64,
}

/// Fills `buffer`, or says why not.
fn read(file: &mut impl Read, buffer: &mut [u8]) -> Result<(), LoadError> {
    file.read_exact(buffer).map_err(|e| match e.kind() {
        std::io::ErrorKind::UnexpectedEof => LoadError::Incomplete,
        kind => LoadError::System(kind),
    })
}

/// Reads the header of a file `length` bytes long.
pub(super) fn header(file: &mut (impl Read + Seek), length: u64) -> Result<Header, LoadError> {
    let mut riff = [0; 12];
    if length < 12 {
        return Err(LoadError::NotWav);
    }
    read(file, &mut riff)?;
    if &riff[..4] != b"RIFF" || &riff[8..] != b"WAVE" {
        return Err(LoadError::NotWav);
    }
    let mut at = 12;
    let mut format = None;
    for _ in 0..MOST_CHUNKS {
        if at + 8 > length {
            // The end, with no audio before it.
            return Err(if format.is_some() {
                LoadError::Incomplete
            } else {
                LoadError::NotWav
            });
        }
        let mut chunk = [0; 8];
        seek(file, at)?;
        read(file, &mut chunk)?;
        let size = u64::from(u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]));
        let body = at + 8;
        if body + size > length {
            return Err(LoadError::Incomplete);
        }
        match &chunk[..4] {
            b"fmt " => format = Some(read_format(file, size)?),
            b"data" => {
                let (format, channels, sample_rate) = format.ok_or(LoadError::NotWav)?;
                let frames = size / (format.bytes() * channels) as u64;
                if frames == 0 {
                    return Err(LoadError::Empty);
                }
                return Ok(Header {
                    channels,
                    sample_rate,
                    frames,
                    format,
                    data_at: body,
                });
            }
            _ => {}
        }
        // A chunk of an odd length has one more byte after it.
        at = body + size + size % 2;
    }
    Err(LoadError::NotWav)
}

/// Goes to byte `at`.
fn seek(file: &mut impl Seek, at: u64) -> Result<(), LoadError> {
    file.seek(SeekFrom::Start(at))
        .map(|_| ())
        .map_err(|e| LoadError::System(e.kind()))
}

/// Reads the `fmt ` chunk: the format, the channels, and the rate.
fn read_format(file: &mut impl Read, size: u64) -> Result<(Format, usize, u32), LoadError> {
    let mut body = [0; 40];
    let held = size.min(40) as usize;
    if held < 16 {
        return Err(LoadError::NotWav);
    }
    read(file, &mut body[..held])?;
    let word = |at: usize| u16::from_le_bytes([body[at], body[at + 1]]);
    let (mut tag, channels, bits) = (word(0), word(2), word(14));
    if tag == 0xfffe {
        if held < 40 || body[26..] != SUBFORMAT_END {
            return Err(LoadError::NotWav);
        }
        tag = word(24);
    }
    let format = Format::of(tag, bits).ok_or(LoadError::NotWav)?;
    if !(1..=2).contains(&channels) {
        return Err(LoadError::Channels(channels));
    }
    let channels = usize::from(channels);
    if usize::from(word(12)) != channels * format.bytes() {
        return Err(LoadError::NotWav);
    }
    let sample_rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
    if !(8_000..=384_000).contains(&sample_rate) {
        return Err(LoadError::Rate);
    }
    Ok((format, channels, sample_rate))
}

/// The first `frames` frames of the audio, made safe to play, with what that
/// changed. One vector for each of `kept` channels: two channels in the file
/// are averaged into one on the way, so a decode never takes more memory than
/// what it gives back.
pub(super) fn decode(
    file: &mut (impl Read + Seek),
    header: &Header,
    frames: usize,
    kept: usize,
    stop: &dyn Fn() -> bool,
) -> Result<(Vec<Vec<f32>>, Cleaned), LoadError> {
    let mut cleaned = Cleaned::default();
    let mut channels = Vec::new();
    for _ in 0..kept.min(header.channels) {
        let mut channel: Vec<f32> = Vec::new();
        channel.try_reserve_exact(frames).map_err(|_| LoadError::Memory)?;
        channels.push(channel);
    }
    seek(file, header.data_at)?;
    let width = header.format.bytes();
    let mut bytes = vec![0; CHUNK_FRAMES * header.channels * width];
    let mut left = frames;
    while left > 0 {
        if stop() {
            return Err(LoadError::Stopped);
        }
        let now = left.min(CHUNK_FRAMES);
        let bytes = &mut bytes[..now * header.channels * width];
        read(file, bytes)?;
        for frame in bytes.chunks_exact(width * header.channels) {
            let mut samples = [0.0; 2];
            for (sample, bytes) in samples.iter_mut().zip(frame.chunks_exact(width)) {
                *sample = header.format.sample(bytes);
            }
            cleaned.clean(&mut samples);
            if channels.len() < header.channels {
                samples[0] = f32::midpoint(samples[0], samples[1]);
            }
            for (channel, sample) in channels.iter_mut().zip(samples) {
                channel.push(sample);
            }
        }
        left -= now;
    }
    Ok((channels, cleaned))
}

#[cfg(test)]
mod tests;
