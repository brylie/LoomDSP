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

/// The type numbers of the metadata blocks that are read (RFC 9639, 8.1).
mod block_type {
    /// Facts about the whole stream.
    pub(super) const STREAMINFO: u8 = 0;
    /// Text about the audio.
    pub(super) const VORBIS_COMMENT: u8 = 4;
    /// A number that no stream may use.
    pub(super) const FORBIDDEN: u8 = 127;
}
