//! The samples of an audio file, made safe to play and rounded to 24 bits.
//! `kudelma-codecs` reads the formats, and takes nothing that a file says on trust.

use super::LoadError;
use kudelma_codecs::{flac, wav};
use kudelma_core::{Cleaned, Samples, Scale};
use std::io::{self, Read, Seek, SeekFrom};
use wav::Channel;

/// The sample rates that are read, in Hz.
const RATES: std::ops::RangeInclusive<u32> = 8_000..=384_000;
/// The most bits of a whole number that 24 bits hold as it is.
const EXACT_BITS: u8 = 24;

/// Whether audio at `rate` Hz is read.
pub(super) fn is_rate(rate: u32) -> bool {
    RATES.contains(&rate)
}

impl From<wav::ReadError> for LoadError {
    fn from(error: wav::ReadError) -> Self {
        use wav::{Fault, ReadError};
        match error {
            ReadError::Source(error) => error.into(),
            ReadError::Truncated => Self::Incomplete,
            ReadError::Channels(channels) => Self::Channels(channels),
            ReadError::Invalid(Fault::NoAudio) => Self::Empty,
            ReadError::Invalid(Fault::SampleRate) => Self::Rate,
            ReadError::Invalid(_) => Self::NotAudio,
            _ => Self::Failed,
        }
    }
}

impl From<flac::ReadError> for LoadError {
    fn from(error: flac::ReadError) -> Self {
        use flac::{Fault, ReadError};
        match error {
            ReadError::Source(error) => error.into(),
            ReadError::Truncated => Self::Incomplete,
            ReadError::Invalid(Fault::Signature) => Self::NotAudio,
            ReadError::Invalid(Fault::Channels) => Self::ManyChannels,
            ReadError::Invalid(Fault::NotAudio) => Self::Rate,
            // A limit of our own is no damage.
            ReadError::Invalid(fault) if fault.is_own_limit() => Self::NotAudio,
            ReadError::Invalid(_) => Self::Damaged,
            _ => Self::Failed,
        }
    }
}

/// A source that gives an error once the caller asks to stop, so even passing
/// over what is in front of the audio can end.
pub(super) struct Stoppable<'a, R> {
    /// Where the bytes come from.
    pub source: R,
    /// Asked before each read.
    pub stop: &'a dyn Fn() -> bool,
}

impl<R: Read> Read for Stoppable<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if (self.stop)() {
            return Err(io::Error::other(LoadError::Stopped));
        }
        self.source.read(buffer)
    }
}

impl<R: Seek> Seek for Stoppable<'_, R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.source.seek(to)
    }
}

/// What a file says about itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Facts {
    /// 1 or 2.
    pub channels: usize,
    /// Within [`RATES`].
    pub sample_rate: u32,
    /// Bits of a sample.
    pub bits: u8,
    /// The samples are floats.
    pub is_float: bool,
    /// Frames, or `None` when the file does not say.
    pub frames: Option<u64>,
    /// The frames are a claim until all of the file was read: FLAC. The size of
    /// a WAV file was checked.
    pub is_claim: bool,
}

impl Facts {
    /// Whether the file has more than the 24 bits that are kept.
    pub fn is_wide(&self) -> bool {
        self.is_float || self.bits > EXACT_BITS
    }
}

/// An audio file being read.
#[derive(Debug)]
pub(super) enum Reader<R> {
    /// WAV.
    Wav(wav::Reader<R>),
    /// FLAC.
    Flac(Box<flac::Reader<R>>),
}

/// Which files are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Formats {
    /// WAV and FLAC: a file the player picked.
    All,
    /// FLAC that says how long it is: a file a patch names.
    InPatch,
}

/// A part of the audio.
struct Block<'a> {
    /// How many samples each channel has. Never 0.
    frames: usize,
    /// The one or two channels.
    sides: [Option<Channel<'a>>; 2],
}

impl<R: Read + Seek> Reader<R> {
    /// Reads everything in front of the audio. The file's first bytes say what
    /// it is, and not its name.
    pub(super) fn open(mut source: R, formats: Formats) -> Result<Self, LoadError> {
        let mut start = [0; 4];
        source.rewind()?;
        match source.read_exact(&mut start) {
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Err(LoadError::NotAudio),
            result => result?,
        }
        source.rewind()?;
        let reader = if start == *b"RIFF" && formats == Formats::All {
            Self::Wav(wav::Reader::new(source)?)
        } else {
            Self::Flac(Box::new(flac::Reader::new(source)?))
        };
        let facts = reader.facts();
        if !is_rate(facts.sample_rate) {
            return Err(LoadError::Rate);
        }
        if facts.frames.is_none() && formats == Formats::InPatch {
            return Err(LoadError::NoLength);
        }
        Ok(reader)
    }

    /// What the file says about itself.
    pub(super) fn facts(&self) -> Facts {
        match self {
            Self::Wav(reader) => {
                let header = reader.header();
                Facts {
                    channels: header.channels.into(),
                    sample_rate: header.sample_rate,
                    bits: header.bits,
                    is_float: header.is_float,
                    frames: Some(header.frames),
                    is_claim: false,
                }
            }
            Self::Flac(reader) => {
                let header = reader.header();
                Facts {
                    channels: header.channels.into(),
                    sample_rate: header.sample_rate,
                    bits: header.bits,
                    is_float: false,
                    frames: header.frames,
                    is_claim: true,
                }
            }
        }
    }

    /// The next block, or `None` after the last.
    fn next_block(&mut self) -> Result<Option<Block<'_>>, LoadError> {
        Ok(match self {
            Self::Wav(reader) => reader.next_block()?.map(|block| Block {
                frames: block.frames(),
                sides: [0, 1].map(|index| block.channel(index)),
            }),
            Self::Flac(reader) => reader.next_block()?.map(|block| Block {
                frames: block.frames(),
                sides: [0, 1].map(|index| block.channel(index).map(Channel::Whole)),
            }),
        })
    }

    /// How many frames the file holds, counted up to `most`.
    pub(super) fn count(&mut self, most: u64, stop: &dyn Fn() -> bool) -> Result<u64, LoadError> {
        let mut frames = 0;
        while frames < most {
            if stop() {
                return Err(LoadError::Stopped);
            }
            let Some(block) = self.next_block()? else { break };
            frames += block.frames as u64;
        }
        Ok(frames.min(most))
    }

    /// Reads to the end, where a FLAC file's checksum over all samples is. Every
    /// frame of audio that is kept was read before.
    pub(super) fn finish(&mut self) -> Result<(), LoadError> {
        match self.next_block()? {
            Some(_) => Err(LoadError::Damaged),
            None => Ok(()),
        }
    }
}

/// How samples are kept as they are read.
enum Kept {
    /// Safe to play, at the file's scale.
    Float(Vec<Vec<f32>>),
    /// Whole numbers, full scale at 32 bits.
    Wide(Vec<Vec<i32>>),
}

/// Room for `frames` frames in each of `channels` channels.
fn room<T>(channels: usize, frames: usize) -> Result<Vec<Vec<T>>, LoadError> {
    let mut all = Vec::new();
    for _ in 0..channels {
        let mut channel = Vec::new();
        channel.try_reserve_exact(frames).map_err(|_| LoadError::Memory)?;
        all.push(channel);
    }
    Ok(all)
}

/// The first `frames` frames of the audio, made safe to play and rounded to 24
/// bits, with what making it safe changed. Two channels in the file are averaged
/// into one for `kept` 1, on the way, so a decode never takes more memory than
/// what it gives back.
///
/// A file that a patch names has the `scale` the patch states. Any other is
/// rounded at scale 1 when it has up to 24 bits, and at its own peak when it has
/// more.
pub(super) fn decode<R: Read + Seek>(
    reader: &mut Reader<R>,
    frames: usize,
    kept: usize,
    scale: Option<Scale>,
    stop: &dyn Fn() -> bool,
) -> Result<(Samples, Cleaned), LoadError> {
    let facts = reader.facts();
    let mix = kept < facts.channels;
    let channels = kept.min(facts.channels);
    let mut out = if facts.is_wide() && !facts.is_float {
        Kept::Wide(room(channels, frames)?)
    } else {
        Kept::Float(room(channels, frames)?)
    };
    let full_scale = 0.5_f64.powi(i32::from(facts.bits) - 1) * f64::from(scale.unwrap_or_default().value());
    let mut cleaned = Cleaned::default();
    let mut float = [Vec::new(), Vec::new()];
    let mut whole = [Vec::new(), Vec::new()];
    let mut left = frames;
    while left > 0 {
        if stop() {
            return Err(LoadError::Stopped);
        }
        let Block { frames, sides } = reader.next_block()?.ok_or(LoadError::Incomplete)?;
        let now = left.min(frames);
        match &mut out {
            Kept::Float(channels) => {
                for (side, float) in sides.into_iter().flatten().zip(&mut float) {
                    read_float(side, now, full_scale, float);
                    cleaned.clean(float);
                }
                put(&mut float, channels, mix, f32::midpoint);
            }
            Kept::Wide(channels) => {
                for (side, whole) in sides.into_iter().flatten().zip(&mut whole) {
                    read_wide(side, now, facts.bits, whole);
                }
                put(&mut whole, channels, mix, i32::midpoint);
            }
        }
        left -= now;
    }
    let rate = facts.sample_rate as f32;
    Ok(match (out, scale) {
        (Kept::Wide(channels), scale) => Samples::from_32_bits(channels, rate, scale),
        (Kept::Float(channels), None) if facts.is_float => (Samples::new(channels, rate).0, cleaned),
        (Kept::Float(channels), scale) => {
            let (samples, _) = Samples::with_scale(channels, rate, scale.unwrap_or_default());
            (samples, cleaned)
        }
    })
}

/// Adds a block to the channels. With `mix`, both sides go into one channel.
fn put<T: Copy>(sides: &mut [Vec<T>; 2], channels: &mut [Vec<T>], mix: bool, midpoint: fn(T, T) -> T) {
    if mix {
        let [left, right] = &mut *sides;
        for (left, right) in left.iter_mut().zip(right) {
            *left = midpoint(*left, *right);
        }
    }
    for (channel, side) in channels.iter_mut().zip(sides) {
        channel.extend_from_slice(side);
    }
}

/// Puts the first `frames` samples of a channel into `out`. `full_scale` is
/// what one step of a whole number stands for.
fn read_float(channel: Channel<'_>, frames: usize, full_scale: f64, out: &mut Vec<f32>) {
    out.clear();
    match channel {
        Channel::Whole(samples) => out.extend(
            samples[..frames]
                .iter()
                .map(|&sample| (f64::from(sample) * full_scale) as f32),
        ),
        Channel::Float(samples) => out.extend_from_slice(&samples[..frames]),
    }
}

/// Puts the first `frames` samples of a channel of whole numbers into `out`, as
/// 32 bits.
fn read_wide(channel: Channel<'_>, frames: usize, bits: u8, out: &mut Vec<i32>) {
    out.clear();
    if let Channel::Whole(samples) = channel {
        out.extend(samples[..frames].iter().map(|sample| sample << (32 - bits)));
    }
}

#[cfg(test)]
mod tests;
