//! The io set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::io;
/// The io set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] = &[(output!(io::AUDIO_IN, "out"), "no audio device in a test")];
