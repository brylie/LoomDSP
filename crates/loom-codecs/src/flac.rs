//! FLAC, as RFC 9639 states it: one or two channels of 4 to 32 bits are read,
//! and 16 or 24 bits are written.
//!
//! The rules are in `docs/design/audio-codecs.md`. `docs/learn/how-flac-works.md`
//! explains the ideas.

mod bit_reader;
mod bit_writer;
mod digest;
mod error;
mod frame_header;
mod lpc;
mod metadata;
mod reader;
mod rice;
mod subframe_reader;
mod subframe_writer;
mod writer;

pub use error::{Fault, ReadError, WriteError};
pub use metadata::{Header, Tags};
pub use reader::{Block, Reader};
pub use writer::{Format, Writer};

/// The four bytes that every FLAC stream starts with (RFC 9639, 6).
const SIGNATURE: [u8; 4] = *b"fLaC";

/// The most frames that a stream of so many bytes can hold.
///
/// The smallest frame of the most samples, 65,535 (9.1.6), has 12 bytes. Its
/// header has 8: 2 with the sync code and the blocking strategy (9.1), 2 of codes
/// (9.1.1 to 9.1.4), 1 of the coded number (9.1.5), 2 of the block size (9.1.6),
/// and 1 of checksum (9.1.8). Its one subframe has 8 bits of header (9.2.1) and
/// one sample of at least 4 bits (9.2.3), filled to 2 bytes, and its checksum has
/// 2 (9.3).
#[must_use]
pub const fn most_frames(bytes: u64) -> u64 {
    bytes.saturating_div(SMALLEST_FRAME).saturating_mul(MOST_SAMPLES)
}

/// The bytes of the smallest frame with [`MOST_SAMPLES`].
const SMALLEST_FRAME: u64 = 12;

/// The most samples of a channel in one frame (RFC 9639, 9.1.6).
const MOST_SAMPLES: u64 = 65_535;

/// The type numbers of the metadata blocks that are read (RFC 9639, 8.1).
mod block_type {
    /// Facts about the whole stream.
    pub(super) const STREAMINFO: u8 = 0;
    /// Text about the audio.
    pub(super) const VORBIS_COMMENT: u8 = 4;
    /// A number that no stream may use.
    pub(super) const FORBIDDEN: u8 = 127;
}
