//! What can be wrong with a file.

use std::fmt;

/// Why a file was not read.
#[derive(Debug)]
#[non_exhaustive]
pub enum ReadError {
    /// The source gave an error.
    Source(std::io::Error),
    /// The source said "interrupted" again and again, and gave no bytes.
    Stalled,
    /// The file ends before something it says it holds.
    Truncated,
    /// The file breaks a rule.
    Invalid(Fault),
    /// The file has so many channels, and not one or two.
    Channels(u16),
    /// An earlier call gave an error, so nothing more is read.
    Ended,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(_) => f.write_str("the source gave an error"),
            Self::Stalled => f.write_str("the source gives no bytes"),
            Self::Truncated => f.write_str("the file ends too early"),
            Self::Invalid(fault) => fault.fmt(f),
            Self::Channels(channels) => write!(f, "the file has {channels} channels, and not one or two"),
            Self::Ended => f.write_str("reading ended with an earlier error"),
        }
    }
}

impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Source(error) => Some(error),
            _ => None,
        }
    }
}

impl From<Fault> for ReadError {
    fn from(fault: Fault) -> Self {
        Self::Invalid(fault)
    }
}

/// The result of reading.
pub(super) type Result<T> = std::result::Result<T, ReadError>;

/// Writes the enum and its words from one list, so no rule can be without
/// either.
macro_rules! faults {
    ($($(#[doc = $doc:literal])* $name:ident: $words:literal;)*) => {
        /// The rule that a file breaks.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[non_exhaustive]
        pub enum Fault {
            $($(#[doc = $doc])* $name,)*
        }

        impl Fault {
            /// Every rule.
            pub const ALL: &'static [Self] = &[$(Self::$name),*];

            /// What is wrong, in words.
            const fn words(self) -> &'static str {
                match self {
                    $(Self::$name => $words,)*
                }
            }
        }
    };
}

faults! {
    /// The file does not start with `RIFF`, a length, and `WAVE`.
    Signature: "the file is not WAV";
    /// The audio comes before the chunk that describes it, or there is neither.
    NoFormat: "the file does not describe its audio";
    /// The chunk that describes the audio is shorter than its fields.
    FormatSize: "the description of the audio is too short";
    /// The audio is of a kind that is not read, such as compressed audio.
    Format: "the audio is of a kind that is not read";
    /// The bytes of a frame are not those of its samples.
    FrameSize: "a frame does not have the size of its samples";
    /// The sample rate is 0.
    SampleRate: "the file has no sample rate";
    /// There are more than 1,024 chunks.
    ManyChunks: "the file has too many chunks";
    /// The audio has no whole frame.
    NoAudio: "the file holds no audio";
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.words())
    }
}
