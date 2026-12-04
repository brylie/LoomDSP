//! The one count of a patch's audio (`docs/design/module-data.md`, One count).
//!
//! It depends on the patch, on what is known of its files, and on the engine's
//! rate. It does not depend on what is loaded by now, so the same patch counts
//! the same when it opens, while it is open, and when it opens again. Only which
//! sounds have room for converted audio does: what plays keeps its room. It reads no
//! file.

use super::limits::{Amounts, Limits, MICROS};
use super::look::{FileFacts, Seen};
use super::{LoadError, frames_to_read};
use loom_core::{Buffer, BufferSpec};
use loom_patch::data::DataPlace;
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

/// Bytes of one sample in memory.
const SAMPLE: u64 = size_of::<f32>() as u64;

/// What audio at one place takes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlaceAudio {
    /// Bytes of its file.
    pub file: u64,
    /// Bytes of memory as it was loaded.
    pub original: u64,
    /// Bytes of memory that converting it would take.
    pub converted: u64,
    /// Microseconds, rounded down.
    pub micros: u64,
}

impl PlaceAudio {
    /// Of `frames` frames in `channels` channels at `rate` that a slot with these
    /// limits keeps of a file of `file` bytes, for an engine at `engine_rate`.
    pub(super) fn of_kept(
        file: u64,
        frames: usize,
        channels: usize,
        rate: f32,
        limits: &BufferSpec,
        engine_rate: f32,
    ) -> Self {
        let frame = channels as u64 * SAMPLE;
        let made = Buffer::converted_frames(frames, rate, limits, engine_rate).unwrap_or(0);
        Self {
            file,
            original: (frames as u64).saturating_mul(frame),
            converted: (made as u64).saturating_mul(frame),
            micros: micros(frames as u64, rate),
        }
    }

    /// What it adds to a patch.
    pub fn amounts(&self) -> Amounts {
        Amounts {
            files: self.file,
            originals: self.original,
            converted: self.converted,
            micros: self.micros,
            places: 1,
        }
    }

    /// Of audio in memory, in a slot with these limits, with a file of `file` bytes.
    pub fn of_buffer(buffer: &Buffer, file: u64, limits: &BufferSpec, engine_rate: f32) -> Self {
        let source = buffer.source();
        Self::of_kept(
            file,
            source.frames(),
            source.channels(),
            source.sample_rate(),
            limits,
            engine_rate,
        )
    }

    /// Of a file in a slot with these limits. A file that the slot cannot read
    /// counts its size, and nothing else. So does one that only an unknown slot
    /// names.
    pub fn of_file(seen: &Seen, limits: Option<&BufferSpec>, engine_rate: f32) -> Self {
        let bare = |file| Self {
            file,
            ..Self::default()
        };
        match (seen, limits) {
            (Seen::Audio(facts), Some(limits)) => match Keeps::of(facts, limits) {
                Ok(keeps) => Self::of_kept(
                    facts.size,
                    keeps.frames,
                    keeps.channels,
                    facts.rate as f32,
                    limits,
                    engine_rate,
                ),
                Err(_) => bare(facts.size),
            },
            (seen, _) => bare(seen.size()),
        }
    }
}

/// What a slot keeps of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Keeps {
    frames: usize,
    channels: usize,
}

impl Keeps {
    /// Of a file with these facts in a slot with these limits.
    fn of(facts: &FileFacts, limits: &BufferSpec) -> Result<Self, LoadError> {
        let (frames, _) = frames_to_read(&facts.as_facts(), facts.frames, limits)?;
        Ok(Self {
            frames,
            channels: usize::from(facts.channels).min(limits.channels),
        })
    }
}

/// The length of `frames` frames at `rate`, in whole microseconds, rounded down.
pub fn micros(frames: u64, rate: f32) -> u64 {
    // Every rate that is read is a whole number.
    let rate = (f64::from(rate).round() as u128).max(1);
    let micros = u128::from(frames) * u128::from(MICROS) / rate;
    u64::try_from(micros).unwrap_or(u64::MAX)
}

/// The most bytes that the file of audio in memory takes: what a place counts
/// whose audio no file has yet, and that is not encoded. The encoder never
/// makes a block longer than the plain samples, and the rest of a file is small.
pub fn most_encoded(buffer: &Buffer) -> u64 {
    let source = buffer.source();
    let samples = (source.frames() as u64).saturating_mul(source.channels() as u64);
    let plain = samples.saturating_mul(3);
    plain.saturating_add(plain / 200).saturating_add(1_000)
}

/// Which sound a place has, to count a sound that is silent in several places
/// once.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Sound {
    /// A file.
    File(PathBuf),
    /// Audio in memory, by its identity.
    Memory(usize),
}

/// A place with audio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Where it is.
    pub place: DataPlace,
    /// Its sound.
    pub sound: Sound,
    /// What it takes.
    pub audio: PlaceAudio,
    /// Whether it is in memory as the engine plays it.
    pub plays: bool,
}

/// The audio of a patch, counted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Count {
    /// How much there is. Converted audio without room is not in it.
    pub amounts: Amounts,
    /// The places whose converted audio has no room.
    pub silent: BTreeSet<DataPlace>,
    /// The bytes that converting those would take.
    pub silent_bytes: u64,
    /// How many sounds are silent in some place.
    pub silent_sounds: usize,
}

impl Count {
    /// Counts `places`. The room for converted audio goes to the places that play
    /// first, and then to the others. Each go in the order in which a patch lists them:
    /// the top level, then each sub-patch by its key, and there by the number of the
    /// module.
    pub fn of(mut places: Vec<Place>, limits: &Limits) -> Self {
        places.sort_by(|one, other| (!one.plays, &one.place).cmp(&(!other.plays, &other.place)));
        let mut count = Self::default();
        let mut sounds = HashSet::new();
        for Place {
            place, sound, audio, ..
        } in places
        {
            let has_room = count.amounts.converted.saturating_add(audio.converted) <= limits.converted;
            if !has_room {
                count.silent.insert(place);
                count.silent_bytes = count.silent_bytes.saturating_add(audio.converted);
                sounds.insert(sound);
            }
            count.amounts = count.amounts.plus(Amounts {
                converted: if has_room { audio.converted } else { 0 },
                ..audio.amounts()
            });
        }
        count.silent_sounds = sounds.len();
        count
    }
}

#[cfg(test)]
mod tests;
