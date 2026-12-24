//! The acoustic review: measurements that compare one sound with another,
//! and the private listening page that shows them
//! (`docs/dev/acoustic-review.md`).
//!
//! `kudelma review` and the instrument lab run the same code, so both measure in
//! one way. Every sound is brought to 48 kHz first, and the numbers are worked
//! in 64-bit floats. [`signals`] holds the measurements, [`read`] the file
//! readers, [`notebook`] the listening page, and [`sound_map`] the map of
//! settings.
//!
//! The methods are old and published:
//!
//! - **Spectra** are read through the symmetric Hann window, padded with
//!   zeros to place a peak (F. J. Harris, "On the Use of Windows for Harmonic
//!   Analysis with the Discrete Fourier Transform", *Proceedings of the IEEE*
//!   66(1), 1978).
//! - **A change of sample rate** is a windowed-sinc low-pass filter run in
//!   many phases (R. E. Crochiere and L. R. Rabiner, *Multirate Digital
//!   Signal Processing*, Prentice-Hall, 1983), with the Kaiser window
//!   (J. F. Kaiser, "Nonrecursive Digital Filter Design Using the I0-sinh
//!   Window Function", *Proc. IEEE ISCAS*, 1974).
//! - **A file's identity** is its SHA-256 hash (FIPS 180-2, 2002).

pub mod curves;
pub mod envelope;
pub mod intonation;
pub mod local;
pub mod notebook;
pub mod read;
pub mod references;
pub mod signals;
pub mod sound_map;
pub mod texture;

use std::fmt;

/// Why a review stopped, as text for the person who ran it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault(pub String);

impl Fault {
    /// A fault with this message.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Fault {}

impl From<std::io::Error> for Fault {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<serde_json::Error> for Fault {
    fn from(error: serde_json::Error) -> Self {
        Self(error.to_string())
    }
}
