//! The samples of an audio file, made safe to play. `loom-codecs` reads the
//! formats, and takes nothing that a file says on trust.

use super::LoadError;
use loom_codecs::wav::{Block, Channel, Fault, ReadError, Reader};
use loom_core::Cleaned;
use std::io::{Read, Seek};

/// The sample rates that are read, in Hz.
const RATES: std::ops::RangeInclusive<u32> = 8_000..=384_000;

impl From<ReadError> for LoadError {
    fn from(error: ReadError) -> Self {
        match error {
            ReadError::Source(error) => error.into(),
            ReadError::Truncated => Self::Incomplete,
            ReadError::Channels(channels) => Self::Channels(channels),
            ReadError::Invalid(Fault::NoAudio) => Self::Empty,
            ReadError::Invalid(Fault::SampleRate) => Self::Rate,
            ReadError::Invalid(_) => Self::NotWav,
            _ => Self::Failed,
        }
    }
}

/// Reads everything in front of the audio.
pub(super) fn open<R: Read + Seek>(source: R) -> Result<Reader<R>, LoadError> {
    let reader = Reader::new(source)?;
    if RATES.contains(&reader.header().sample_rate) {
        Ok(reader)
    } else {
        Err(LoadError::Rate)
    }
}

/// The first `frames` frames of the audio, made safe to play, with what that
/// changed. One vector for each of `kept` channels: two channels in the file
/// are averaged into one on the way, so a decode never takes more memory than
/// what it gives back.
pub(super) fn decode<R: Read + Seek>(
    reader: &mut Reader<R>,
    frames: usize,
    kept: usize,
    stop: &dyn Fn() -> bool,
) -> Result<(Vec<Vec<f32>>, Cleaned), LoadError> {
    let in_file = usize::from(reader.header().channels);
    let full_scale = 0.5_f64.powi(i32::from(reader.header().bits) - 1);
    let mut cleaned = Cleaned::default();
    let mut channels = Vec::new();
    for _ in 0..kept.min(in_file) {
        let mut channel: Vec<f32> = Vec::new();
        channel.try_reserve_exact(frames).map_err(|_| LoadError::Memory)?;
        channels.push(channel);
    }
    let mut sides = [Vec::new(), Vec::new()];
    let mut left = frames;
    while left > 0 {
        if stop() {
            return Err(LoadError::Stopped);
        }
        let block = reader.next_block()?.ok_or(LoadError::Incomplete)?;
        let now = left.min(block.frames());
        for (index, side) in sides.iter_mut().enumerate().take(in_file) {
            read_side(block, index, now, full_scale, side);
            cleaned.clean(side);
        }
        if channels.len() < in_file {
            let [left, right] = &mut sides;
            for (left, right) in left.iter_mut().zip(right) {
                *left = f32::midpoint(*left, *right);
            }
        }
        for (channel, side) in channels.iter_mut().zip(&sides) {
            channel.extend_from_slice(side);
        }
        left -= now;
    }
    Ok((channels, cleaned))
}

/// Puts the first `frames` samples of one channel of `block` into `side`, full
/// scale at 1.
fn read_side(block: Block<'_>, index: usize, frames: usize, full_scale: f64, side: &mut Vec<f32>) {
    side.clear();
    match block.channel(index) {
        Some(Channel::Whole(samples)) => side.extend(
            samples[..frames]
                .iter()
                .map(|&sample| (f64::from(sample) * full_scale) as f32),
        ),
        Some(Channel::Float(samples)) => side.extend_from_slice(&samples[..frames]),
        None => {}
    }
}

#[cfg(test)]
mod tests;
