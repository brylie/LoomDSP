//! What can be wrong with a stream.

use std::fmt;

/// Why a stream was not read.
#[derive(Debug)]
#[non_exhaustive]
pub enum ReadError {
    /// The source gave an error.
    Source(std::io::Error),
    /// The source said "interrupted" again and again, and gave no bytes.
    Stalled,
    /// The stream ends in the middle of something.
    Truncated,
    /// The stream breaks a rule.
    Invalid(Fault),
    /// An earlier call gave an error, so nothing more is read.
    Ended,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(_) => f.write_str("the source gave an error"),
            Self::Stalled => f.write_str("the source gives no bytes"),
            Self::Truncated => f.write_str("the stream ends too early"),
            Self::Invalid(fault) => fault.fmt(f),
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

/// Writes the enum, its words, and its sections from one list, so no rule can
/// be without either.
macro_rules! faults {
    ($($(#[doc = $doc:literal])* $name:ident: $section:literal, $words:literal;)*) => {
        /// The rule that a stream breaks.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[non_exhaustive]
        pub enum Fault {
            $($(#[doc = $doc])* $name,)*
        }

        impl Fault {
            /// Every rule.
            pub const ALL: &'static [Self] = &[$(Self::$name),*];

            /// The section of RFC 9639 that states the rule, or "ours" for one
            /// that is stricter than the standard.
            #[must_use]
            pub const fn section(self) -> &'static str {
                match self {
                    $(Self::$name => $section,)*
                }
            }

            /// Whether the rule is a limit of this reader, and not one of the
            /// standard: such a stream is not damaged.
            #[must_use]
            pub fn is_own_limit(self) -> bool {
                self.section() == "ours"
            }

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
    /// The stream does not start with `fLaC`.
    Signature: "6", "the stream is not FLAC";
    /// The first metadata block is not streaminfo.
    NoStreaminfo: "8", "the stream does not start with its own description";
    /// There is a second streaminfo block.
    SecondStreaminfo: "8.2", "the stream describes itself twice";
    /// Streaminfo does not have its 34 bytes.
    StreaminfoSize: "8.2", "the stream's description has the wrong size";
    /// Streaminfo's block sizes are below 16, or the smallest is the larger.
    BlockSizeRange: "8.2", "the stream's block sizes are not possible";
    /// The sample rate is 0, which means that the stream is no audio.
    NotAudio: "8.2", "the stream has no sample rate";
    /// There are more than two channels.
    Channels: "ours", "the stream has more than two channels";
    /// There are fewer than 4 bits.
    BitDepth: "8.2", "the stream has fewer than 4 bits";
    /// A metadata block has type 127.
    ForbiddenMetadata: "8.1", "a metadata block has a forbidden type";
    /// There are more than 1,024 metadata blocks.
    ManyMetadata: "ours", "the stream has too many metadata blocks";
    /// There is a second comment block.
    SecondComments: "8.6", "the stream has two blocks of comments";
    /// A length in a comment block passes the end of the block.
    CommentLength: "8.6", "a comment is longer than its block";
    /// A frame does not start with the sync code. Also: bytes after the last
    /// frame.
    Sync: "9.1", "a frame does not start where it should";
    /// The blocking strategy changes.
    StrategyChanged: "9.1", "the blocking strategy changes";
    /// The blocks of a stream with blocks of one size differ, the last one left
    /// out.
    UnevenBlocks: "4.1", "the blocks do not have one size";
    /// The block size bits are reserved.
    ReservedBlockSize: "9.1.1", "a frame has a reserved block size";
    /// The sample rate bits are forbidden.
    ForbiddenSampleRate: "9.1.2", "a frame has a forbidden sample rate";
    /// The channels bits are reserved.
    ReservedChannels: "9.1.3", "a frame has a reserved channel layout";
    /// The bit depth bits are reserved.
    ReservedBitDepth: "9.1.4", "a frame has a reserved bit depth";
    /// The reserved bit of a frame header is not 0.
    ReservedBit: "9.1.4", "a frame uses a reserved bit";
    /// The coded number is not a whole code, or is longer than it has to be.
    CodedNumber: "9.1.5", "a frame's number cannot be read";
    /// The coded number is not the one that comes next.
    WrongNumber: "9.1.5", "a frame's number is out of order";
    /// The frame header does not match its checksum.
    HeaderChecksum: "9.1.8", "a frame header is damaged";
    /// A block is larger than the largest that streaminfo states, or 65,536.
    BlockTooLarge: "9.1.6", "a block is too large";
    /// A block that is not the last is smaller than 16, or than the smallest
    /// that streaminfo states.
    BlockTooSmall: "9.1.6", "a block in the middle is too small";
    /// A frame differs from streaminfo in rate, channels, or bits.
    FormatChanged: "9", "the rate, channels, or bits change";
    /// The first bit of a subframe is not 0.
    SubframeBit: "9.2.1", "a subframe does not start with a 0 bit";
    /// The subframe type is reserved.
    ReservedSubframe: "9.2.1", "a subframe has a reserved type";
    /// The wasted bits leave no bit.
    WastedBits: "9.2.2", "a subframe leaves no bits";
    /// The precision bits are forbidden.
    Precision: "9.2.6", "a predictor has a forbidden precision";
    /// The shift is negative.
    NegativeShift: "9.2.6", "a predictor has a negative shift";
    /// The residual coding method is reserved.
    ReservedResidual: "9.2.7", "a residual has a reserved coding";
    /// The partitions do not fit the block and the predictor.
    Partitions: "9.2.7", "the partitions do not fit the block";
    /// A residual does not fit 32 bits without the lowest value.
    ResidualRange: "9.2.7.3", "a residual is too large";
    /// A sample does not fit its bits.
    SampleRange: "5", "a sample is too large";
    /// The bits that fill the last byte of a frame are not 0.
    Filling: "9.3", "a frame does not end with 0 bits";
    /// The frame does not match its checksum.
    FrameChecksum: "9.3", "a frame is damaged";
    /// There are more samples in a channel than streaminfo states.
    ManySamples: "8.2", "the stream is longer than it states";
    /// There are fewer samples in a channel than streaminfo states.
    FewSamples: "8.2", "the stream is shorter than it states";
    /// The samples do not match the checksum in streaminfo.
    SampleChecksum: "8.2", "the samples do not match their checksum";
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.words())
    }
}

/// Why a stream was not written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WriteError {
    /// The sample rate is 0, or too large for a stream to state.
    SampleRate,
    /// There are not one or two channels, or not as many as the format says.
    Channels,
    /// The bits are not 16 or 24.
    Bits,
    /// The channels do not have equal lengths.
    Lengths,
    /// A sample does not fit the bits.
    SampleRange,
    /// There are no samples.
    Empty,
    /// There are more samples than a stream can count.
    TooLong,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::SampleRate => "the sample rate cannot be written",
            Self::Channels => "the number of channels cannot be written",
            Self::Bits => "only 16 and 24 bits can be written",
            Self::Lengths => "the channels do not have equal lengths",
            Self::SampleRange => "a sample does not fit the bits",
            Self::Empty => "there are no samples",
            Self::TooLong => "there are too many samples",
        })
    }
}

impl std::error::Error for WriteError {}
