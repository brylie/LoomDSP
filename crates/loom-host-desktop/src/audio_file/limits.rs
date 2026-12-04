//! How much audio one patch holds (`docs/design/module-data.md`, Limits).

use std::fmt;

/// A megabyte of audio.
pub const MB: u64 = 1_000_000;
/// A gigabyte of audio.
pub const GB: u64 = 1_000 * MB;
/// Microseconds in a second.
pub const MICROS: u64 = 1_000_000;
/// The largest audio file of a patch, and the most audio files of one patch.
pub const MOST_FILES: u64 = 512 * MB;

/// How much audio one patch holds. A test makes it small.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Bytes of files that go without a question.
    pub ask_files: u64,
    /// Bytes of memory that go without a question.
    pub ask_memory: u64,
    /// Bytes of files.
    pub files: u64,
    /// Bytes of memory for audio as it was loaded.
    pub originals: u64,
    /// Bytes of memory for audio converted to the engine's rate.
    pub converted: u64,
    /// Microseconds of audio.
    pub micros: u64,
    /// Places with audio.
    pub places: u64,
}

impl Limits {
    /// Those of every patch.
    pub const PATCH: Self = Self {
        ask_files: 64 * MB,
        ask_memory: 512 * MB,
        files: MOST_FILES,
        originals: GB,
        converted: GB,
        micros: 30 * 60 * MICROS,
        places: 4_096,
    };

    /// The room of a patch with no audio.
    pub fn room(&self) -> Amounts {
        self.room_beside(&Amounts::default())
    }

    /// The room that is left beside `now`.
    pub fn room_beside(&self, now: &Amounts) -> Amounts {
        let most = Amounts {
            files: self.files,
            originals: self.originals,
            converted: self.converted,
            micros: self.micros,
            places: self.places,
        };
        most.beyond(*now)
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::PATCH
    }
}

/// A hard limit that audio goes past.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// The bytes of files.
    Files,
    /// The memory for originals.
    Memory,
    /// The length.
    Length,
    /// The places.
    Places,
    /// The memory for audio converted to this rate, in Hz.
    Rate(u32),
}

impl Limit {
    /// The words for a patch that is not opened.
    pub fn of_opened(self) -> &'static str {
        match self {
            Self::Files => "it holds more than 512 MB of audio",
            Self::Memory | Self::Rate(_) => "its audio needs more than 1 GB of memory",
            Self::Length => "it holds more than 30 minutes of audio",
            Self::Places => "it has audio in more than 4,096 places",
        }
    }
}

/// The words for audio that is not added.
impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Files => f.write_str("the patch would hold more than 512 MB of audio"),
            Self::Memory => f.write_str("the patch's audio would need more than 1 GB of memory"),
            Self::Length => f.write_str("the patch would hold more than 30 minutes of audio"),
            Self::Places => f.write_str("the patch would have audio in more than 4,096 places"),
            Self::Rate(rate) => write!(
                f,
                "{} at {}. Choose a lower sample rate in Preferences",
                Self::Memory,
                rate_text(*rate as f32)
            ),
        }
    }
}

/// `44.1 kHz`.
pub fn rate_text(rate: f32) -> String {
    let khz = (rate / 100.0).round() / 10.0;
    format!("{khz} kHz")
}

/// The size of audio files, as `71 MB`. Rounded up, so audio past a limit never reads as
/// the limit.
pub fn size_text(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(MB))
}

/// Memory as `about` says it: `690 MB`, and `1.5 GB`. Rounded up.
pub fn memory_text(bytes: u64) -> String {
    let tens = bytes.div_ceil(10 * MB);
    if tens < 100 {
        return format!("{} MB", tens * 10);
    }
    let tenths = bytes.div_ceil(100 * MB);
    match tenths % 10 {
        0 => format!("{} GB", tenths / 10),
        tenth => format!("{}.{tenth} GB", tenths / 10),
    }
}

/// How much audio there is. Amounts that are too large for the numbers stay at
/// the largest number, so they are past every limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Amounts {
    /// Bytes of files.
    pub files: u64,
    /// Bytes of memory for audio as it was loaded.
    pub originals: u64,
    /// Bytes of memory for audio converted to the engine's rate.
    pub converted: u64,
    /// Microseconds of audio.
    pub micros: u64,
    /// Places with audio.
    pub places: u64,
}

impl Amounts {
    /// More than any audio takes.
    pub const ALL: Self = Self {
        files: u64::MAX,
        originals: u64::MAX,
        converted: u64::MAX,
        micros: u64::MAX,
        places: u64::MAX,
    };

    /// Both together.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        self.with(other, u64::saturating_add)
    }

    /// The larger of both, for each amount.
    #[must_use]
    pub fn larger(self, other: Self) -> Self {
        self.with(other, u64::max)
    }

    /// What this has more than `other`, for each amount.
    #[must_use]
    pub fn beyond(self, other: Self) -> Self {
        self.with(other, u64::saturating_sub)
    }

    /// What `join` makes of each amount here and in `other`.
    fn with(self, other: Self, join: impl Fn(u64, u64) -> u64) -> Self {
        Self {
            files: join(self.files, other.files),
            originals: join(self.originals, other.originals),
            converted: join(self.converted, other.converted),
            micros: join(self.micros, other.micros),
            places: join(self.places, other.places),
        }
    }

    /// The memory of originals and of converted audio.
    pub fn memory(&self) -> u64 {
        self.originals.saturating_add(self.converted)
    }

    /// The first hard limit that this goes past. Converted audio goes past none:
    /// what has no room is silent.
    pub fn past(&self, limits: &Limits) -> Option<Limit> {
        self.past_more(&Self::default(), limits)
    }

    /// The first hard limit that this goes past, and further than `now`.
    pub fn past_more(&self, now: &Self, limits: &Limits) -> Option<Limit> {
        let past = [
            (self.files, now.files, limits.files, Limit::Files),
            (self.originals, now.originals, limits.originals, Limit::Memory),
            (self.micros, now.micros, limits.micros, Limit::Length),
            (self.places, now.places, limits.places, Limit::Places),
        ];
        let first = past.into_iter().find(|&(this, now, most, _)| this > most && this > now);
        first.map(|(.., limit)| limit)
    }

    /// Whether opening this is asked about.
    pub fn asks(&self, limits: &Limits) -> bool {
        self.files > limits.ask_files || self.memory() > limits.ask_memory
    }
}

#[cfg(test)]
mod tests;
