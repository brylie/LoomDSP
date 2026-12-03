//! Reads a stream, one block at a time.

use super::bit_reader::BitReader;
use super::digest::SampleDigest;
use super::error::{Fault, ReadError, Result};
use super::frame_header::{FrameHeader, Layout};
use super::metadata::{Header, Tags, read_metadata};
use super::subframe_reader::read_subframe;
use std::io::Read;

#[cfg(test)]
mod tests;

/// A FLAC stream being read.
///
/// It holds at most 2 MB, whatever the stream claims. The samples are good only
/// after [`Reader::next_block`] has given `Ok(None)`: the checksum over all of
/// them comes last.
#[derive(Debug)]
pub struct Reader<R> {
    bits: BitReader<R>,
    header: Header,
    tags: Tags,
    /// How many frames were given, each with a sample for each channel.
    given: u64,
    /// How many blocks were given.
    blocks: u64,
    /// How large the first block was.
    first_size: u32,
    /// How large the last block was.
    last_size: u32,
    /// If blocks have their own sizes. Known after the first frame.
    is_variable: Option<bool>,
    /// The checksum over the samples so far, when the stream states one.
    digest: Option<SampleDigest>,
    /// The subframes of the frame being read.
    subframes: [Vec<i64>; 2],
    /// The channels of the last block.
    channels: [Vec<i32>; 2],
    /// The stream is over, or gave an error.
    end: Option<End>,
}

/// How a stream ended.
#[derive(Clone, Copy, Debug)]
enum End {
    /// Every sample was given and checked.
    Whole,
    /// With an error.
    Failed,
}

/// The samples of one block.
#[derive(Clone, Copy, Debug)]
pub struct Block<'a> {
    channels: &'a [Vec<i32>],
}

impl<'a> Block<'a> {
    /// The samples of one channel. The left one, or the only one, is 0.
    #[must_use]
    pub fn channel(self, channel: usize) -> Option<&'a [i32]> {
        self.channels.get(channel).map(Vec::as_slice)
    }

    /// How many channels there are.
    #[must_use]
    pub fn channels(self) -> usize {
        self.channels.len()
    }

    /// How many samples each channel has. Never 0.
    #[must_use]
    pub fn frames(self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }
}

impl<R: Read> Reader<R> {
    /// Reads everything in front of the audio.
    ///
    /// # Errors
    ///
    /// Gives an error when the source does, or when the stream breaks a rule.
    pub fn new(source: R) -> Result<Self> {
        let mut bits = BitReader::new(source);
        let (header, tags) = read_metadata(&mut bits)?;
        Ok(Self {
            bits,
            header,
            tags,
            given: 0,
            blocks: 0,
            first_size: 0,
            last_size: 0,
            is_variable: None,
            digest: header.md5.map(|_| SampleDigest::new(header.bits)),
            subframes: [Vec::new(), Vec::new()],
            channels: [Vec::new(), Vec::new()],
            end: None,
        })
    }

    /// What the stream says about itself.
    #[must_use]
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The text that the stream carries.
    #[must_use]
    pub fn tags(&self) -> &Tags {
        &self.tags
    }

    /// The next block, or `None` after the last. After an error nothing more is
    /// read.
    ///
    /// # Errors
    ///
    /// Gives an error when the source does, or when the stream breaks a rule.
    pub fn next_block(&mut self) -> Result<Option<Block<'_>>> {
        match self.end {
            Some(End::Whole) => return Ok(None),
            Some(End::Failed) => return Err(ReadError::Ended),
            None => {}
        }
        // Set first, so an early return leaves it.
        self.end = Some(End::Failed);
        if !self.read_block()? {
            self.end = Some(End::Whole);
            return Ok(None);
        }
        self.end = None;
        let count = usize::from(self.header.channels);
        let channels = self.channels.get(..count).unwrap_or(&[]);
        Ok(Some(Block { channels }))
    }

    /// Reads a block into `channels`. False at the end of the stream.
    fn read_block(&mut self) -> Result<bool> {
        if self.bits.is_empty()? {
            self.check_whole()?;
            return Ok(false);
        }
        self.bits.start_checksum();
        let frame = FrameHeader::read(&mut self.bits, &self.header)?;
        self.check_order(&frame)?;
        let size = usize::try_from(frame.block_size).map_err(|_| Fault::BlockTooLarge)?;
        for channel in 0..usize::from(self.header.channels) {
            let side = u32::from(frame.layout.is_side(channel));
            let depth = u32::from(self.header.bits).saturating_add(side);
            if let Some(samples) = self.subframes.get_mut(channel) {
                read_subframe(&mut self.bits, depth, size, samples)?;
            }
        }
        // The last byte is filled with 0 bits (RFC 9639, 9.3).
        if self.bits.unsigned(self.bits.bits_to_byte())? != 0 {
            return Err(Fault::Filling.into());
        }
        let crc = self.bits.checksum();
        if self.bits.unsigned(16)? != u64::from(crc) {
            return Err(Fault::FrameChecksum.into());
        }
        self.join_channels(frame.layout)?;
        self.add_to_digest();
        self.given = self.given.saturating_add(u64::from(frame.block_size));
        self.blocks = self.blocks.saturating_add(1);
        if self.first_size == 0 {
            self.first_size = frame.block_size;
        }
        self.last_size = frame.block_size;
        Ok(true)
    }

    /// Checks that a frame may come now.
    fn check_order(&mut self, frame: &FrameHeader) -> Result<()> {
        let is_variable = *self.is_variable.get_or_insert(frame.is_variable);
        if is_variable != frame.is_variable {
            return Err(Fault::StrategyChanged.into());
        }
        // So the last block was not the last of the stream (RFC 9639, 8.2 and
        // 9.1.6). `smallest_block` is never below 16.
        if self.blocks > 0 && self.last_size < self.header.smallest_block {
            return Err(Fault::BlockTooSmall.into());
        }
        // Blocks of one size are all as large as the first, and the last one may
        // be smaller (RFC 9639, 4.1).
        let is_uneven = self.last_size != self.first_size || frame.block_size > self.first_size;
        if !is_variable && self.blocks > 0 && is_uneven {
            return Err(Fault::UnevenBlocks.into());
        }
        let expected = if is_variable { self.given } else { self.blocks };
        if frame.number != expected {
            return Err(Fault::WrongNumber.into());
        }
        let end = self.given.saturating_add(u64::from(frame.block_size));
        if self.header.frames.is_some_and(|frames| end > frames) {
            return Err(Fault::ManySamples.into());
        }
        Ok(())
    }

    /// Makes the left and right channel from the subframes (RFC 9639, 4.2). The
    /// subframes fit 33 bits, so nothing here can pass 64.
    fn join_channels(&mut self, layout: Layout) -> Result<()> {
        let [first, second] = &mut self.subframes;
        let pairs = first.iter_mut().zip(second.iter_mut());
        match layout {
            Layout::Mono | Layout::LeftRight => {}
            Layout::LeftSide => pairs.for_each(|(left, side)| *side = left.wrapping_sub(*side)),
            Layout::SideRight => pairs.for_each(|(side, right)| *side = side.wrapping_add(*right)),
            Layout::MidSide => pairs.for_each(|(mid, side)| {
                // Halving lost the lowest bit of the sum, which is the same as
                // the lowest bit of the difference.
                let sum = (*mid << 1) | (*side & 1);
                *mid = sum.wrapping_add(*side) >> 1;
                *side = sum.wrapping_sub(*side) >> 1;
            }),
        }
        let unused = 32_u32.saturating_sub(u32::from(self.header.bits));
        let most = i32::MAX.wrapping_shr(unused);
        let range = !most..=most;
        for (channel, samples) in self.channels.iter_mut().zip(&self.subframes) {
            channel.clear();
            for sample in samples {
                let fits = i32::try_from(*sample).ok().filter(|sample| range.contains(sample));
                channel.push(fits.ok_or(Fault::SampleRange)?);
            }
        }
        Ok(())
    }

    /// Adds the block to the checksum over the samples.
    fn add_to_digest(&mut self) {
        if let Some(digest) = &mut self.digest {
            let [first, second] = &self.channels;
            let second = (self.header.channels == 2).then_some(second.as_slice());
            digest.update(first, second);
        }
    }

    /// Checks a stream that has ended (RFC 9639, 8.2).
    fn check_whole(&mut self) -> Result<()> {
        if self.header.frames.is_some_and(|frames| frames != self.given) {
            return Err(Fault::FewSamples.into());
        }
        let digest = self.digest.take().map(SampleDigest::finish);
        if digest != self.header.md5 {
            return Err(Fault::SampleChecksum.into());
        }
        Ok(())
    }
}
