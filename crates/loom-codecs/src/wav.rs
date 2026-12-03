//! WAV, as Microsoft and IBM ("Multimedia Programming Interface and Data
//! Specifications 1.0", 1991) and Microsoft's documents on `WAVEFORMATEX` and
//! `WAVEFORMATEXTENSIBLE` state it: one or two channels of whole numbers of 8,
//! 16, 24, or 32 bits, or of floats of 32 bits, are read.
//!
//! The rules are in `docs/design/audio-codecs.md`.

mod error;
mod reader;

pub use error::{Fault, ReadError};
pub use reader::{Block, Channel, Header, Reader};
