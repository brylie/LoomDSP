//! How much audio one patch holds (`docs/design/module-data.md`, Limits).
//!
//! Each limit is one constant here. The words and the tests use these constants,
//! so a limit changes in one place.

use std::fmt;

/// A megabyte of audio.
pub const MB: u64 = 1_000_000;
/// A gigabyte of audio.
pub const GB: u64 = 1_000 * MB;
/// Microseconds in a second.
pub const MICROS: u64 = 1_000_000;

/// The most bytes of audio files in one patch, as a save writes them. No one file
/// can be larger either.
pub const FILES: u64 = 64 * MB;
/// The most memory for audio as it was loaded.
pub const ORIGINALS: u64 = GB;
/// The most memory for audio converted to the engine's rate. Past it, audio is
/// silent at that rate.
pub const CONVERTED: u64 = GB;
/// The most audio, in microseconds.
pub const LENGTH: u64 = 30 * 60 * MICROS;
/// The most places with audio.
pub const PLACES: u64 = 4_096;
/// The highest common rate, in Hz, at which every patch within the limits plays
/// whole: its whole length, in stereo, fits each memory limit, for files and for the
/// engine at this rate. A test checks it against the limits above.
pub const WHOLE_RATE: u32 = 48_000;

/// How much audio one patch holds. A test makes it small.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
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
        files: FILES,
        originals: ORIGINALS,
        converted: CONVERTED,
        micros: LENGTH,
        places: PLACES,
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
    /// The words for a patch that is not opened. The app never makes such a patch,
    /// so the words say that it came from somewhere else.
    pub fn of_opened(self) -> String {
        let what = match self {
            Self::Files => format!("it holds more than {} of audio", size_text(FILES)),
            Self::Memory | Self::Rate(_) => {
                format!("its audio needs more than {} of memory", memory_text(ORIGINALS))
            }
            Self::Length => format!("it holds more than {} of audio", length_text(LENGTH)),
            Self::Places => format!("it has audio in more than {} places", count_text(PLACES)),
        };
        format!("{what}, which this app never makes")
    }
}

/// The words for audio that is not added.
impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Files => write!(f, "the patch would hold more than {} of audio", size_text(FILES)),
            Self::Memory => memory_words(f, ORIGINALS),
            Self::Length => write!(f, "the patch would hold more than {} of audio", length_text(LENGTH)),
            Self::Places => write!(
                f,
                "the patch would have audio in more than {} places",
                count_text(PLACES)
            ),
            Self::Rate(rate) => {
                memory_words(f, CONVERTED)?;
                let rate = rate_text(*rate as f32);
                write!(f, " at {rate}. Choose a lower sample rate in Preferences")
            }
        }
    }
}

/// `the patch's audio would need more than 1 GB of memory`.
fn memory_words(f: &mut fmt::Formatter<'_>, most: u64) -> fmt::Result {
    write!(
        f,
        "the patch's audio would need more than {} of memory",
        memory_text(most)
    )
}

/// The words for a file that the player loaded, and that is past the limit of files
/// once it is encoded: `as a patch file it is 70 MB, and the patch has room for 52 MB
/// more. A patch can hold 64 MB of audio`. The room is rounded down, as a limit is
/// counted, so the file never seems to fit. When encoding stopped as soon as the file
/// was past the room, its size is not known, and the words say `it is more than 52 MB`.
pub fn file_too_large(encoded: Option<u64>, room: u64) -> String {
    let size = match encoded {
        Some(encoded) => size_text(encoded),
        None => format!("more than {} MB", room / MB),
    };
    format!(
        "as a patch file it is {size}, and the patch has room for {} MB more. A patch can hold {} of audio",
        room / MB,
        size_text(FILES)
    )
}

/// A length in whole minutes, as `30 minutes`, or seconds below a minute.
pub fn length_text(micros: u64) -> String {
    let seconds = micros / MICROS;
    match seconds % 60 {
        0 if seconds == 60 => "1 minute".to_string(),
        0 if seconds > 0 => format!("{} minutes", seconds / 60),
        _ => format!("{seconds} seconds"),
    }
}

/// A count with a comma between thousands, as `4,096`.
pub fn count_text(count: u64) -> String {
    let digits = count.to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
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
}

#[cfg(test)]
mod tests;
