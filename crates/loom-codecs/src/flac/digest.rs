//! The checksum over the samples of a stream (RFC 9639, 8.2).

use crate::md5::Md5;

/// How many bytes are gathered before they are digested.
const GATHERED: usize = 4096;

/// An MD5 over samples: channel by channel for each frame, the lowest byte
/// first, each in whole bytes.
#[derive(Clone, Debug)]
pub(super) struct SampleDigest {
    md5: Md5,
    /// Bytes that are not digested yet.
    gathered: Vec<u8>,
    /// How many bytes a sample takes.
    width: usize,
}

impl SampleDigest {
    /// A digest of samples with this many bits, and none yet.
    pub(super) fn new(bits: u8) -> Self {
        Self {
            md5: Md5::new(),
            gathered: Vec::with_capacity(GATHERED.saturating_add(8)),
            width: usize::from(bits.div_ceil(8)),
        }
    }

    /// Adds the samples of one channel, or of two that are equally long.
    pub(super) fn update(&mut self, first: &[i32], second: Option<&[i32]>) {
        match second {
            None => first.iter().for_each(|sample| self.add([*sample])),
            Some(second) => first
                .iter()
                .zip(second)
                .for_each(|(left, right)| self.add([*left, *right])),
        }
    }

    /// Adds one frame.
    #[inline]
    fn add<const N: usize>(&mut self, frame: [i32; N]) {
        for sample in frame {
            let bytes = sample.to_le_bytes();
            self.gathered.extend_from_slice(bytes.get(..self.width).unwrap_or(&[]));
        }
        if self.gathered.len() >= GATHERED {
            self.md5.update(&self.gathered);
            self.gathered.clear();
        }
    }

    /// The digest of every sample given.
    pub(super) fn finish(mut self) -> [u8; 16] {
        self.md5.update(&self.gathered);
        self.md5.finish()
    }
}
