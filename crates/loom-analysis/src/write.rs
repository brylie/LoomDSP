//! Writing WAV files: 32-bit float, any number of channels.

use crate::Audio;
use std::fs::File;
use std::io::{BufWriter, Seek, Write};
use std::path::Path;

/// Why a WAV file could not be written, as the encoder says it.
pub type WriteError = hound::Error;

/// A 32-bit float WAV file being written, for audio that is not all there yet:
/// a recording, or a render that keeps no copy. [`write_wav`] writes audio that
/// is.
pub struct WavFile<W: Write + Seek> {
    writer: hound::WavWriter<W>,
}

/// Refuses no channels and a rate of 0: the encoder divides by both.
fn check_format(sample_rate: u32, channels: u16) -> Result<(), WriteError> {
    if sample_rate == 0 || channels == 0 {
        return Err(WriteError::Unsupported);
    }
    Ok(())
}

impl WavFile<BufWriter<File>> {
    /// Creates the file at `path`, or empties the one there. A refused rate or
    /// channel count leaves the one there as it was.
    pub fn create(path: &Path, sample_rate: u32, channels: u16) -> Result<Self, WriteError> {
        check_format(sample_rate, channels)?;
        Self::new(BufWriter::new(File::create(path)?), sample_rate, channels)
    }
}

impl<W: Write + Seek> WavFile<W> {
    /// Starts a file in `out`, which must be at offset 0. A file with no channels
    /// or a rate of 0 is refused.
    pub fn new(out: W, sample_rate: u32, channels: u16) -> Result<Self, WriteError> {
        check_format(sample_rate, channels)?;
        let spec = hound::WavSpec {
            channels,
            sample_rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        Ok(Self {
            writer: hound::WavWriter::new(out, spec)?,
        })
    }

    /// Writes interleaved samples: one for each channel in turn. They need not
    /// end a frame, but [`WavFile::flush`] and [`WavFile::finalize`] refuse a
    /// file that ends inside one.
    pub fn write(&mut self, samples: impl IntoIterator<Item = f32>) -> Result<(), WriteError> {
        samples
            .into_iter()
            .try_for_each(|sample| self.writer.write_sample(sample))
    }

    /// Updates the header and writes out what is buffered, so the file can be
    /// read up to here even if the process is killed.
    pub fn flush(&mut self) -> Result<(), WriteError> {
        self.writer.flush()
    }

    /// Completes the file and closes it. Dropping the file does the same
    /// without the error.
    pub fn finalize(self) -> Result<(), WriteError> {
        self.writer.finalize()
    }
}

/// Writes `audio` to `path` as 32-bit float, so [`read_wav`] gives back the same
/// samples, bit for bit. Every channel must have the same length.
///
/// [`read_wav`]: crate::read_wav
pub fn write_wav(path: &Path, audio: &Audio) -> Result<(), WriteError> {
    let channels = u16::try_from(audio.channels.len()).map_err(|_| WriteError::Unsupported)?;
    let mut file = WavFile::create(path, audio.sample_rate, channels)?;
    for frame in 0..audio.frames() {
        file.write(audio.channels.iter().map(|channel| channel[frame]))?;
    }
    file.finalize()
}

#[cfg(test)]
mod tests;
