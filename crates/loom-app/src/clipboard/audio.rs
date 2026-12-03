//! The audio of the tiles that were copied last (`docs/design/clipboard.md`,
//! Audio).
//!
//! The clipboard is text, so audio stays in the app's memory. The text ends in a
//! token that no other copy has, in this run of the app or in another, and a
//! paste of text with that token gets the audio back.

use loom_patch::{LoadedAudio, Patch};
use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicU64, Ordering};

/// Most audio that a copy keeps in memory, in bytes.
const MOST_COPIED: usize = 256 << 20;

/// A trailing RON comment names the audio that goes with the text.
pub(super) const COMMENT: &str = "// LoomDSP audio: ";

/// What the app keeps of the last copy, beside the clipboard's text. It outlives
/// the open patch.
#[derive(Debug)]
pub struct Copied {
    /// Its audio, when it had some.
    pub audio: Option<CopiedAudio>,
    /// Most audio that a copy keeps, in bytes.
    pub most: usize,
}

impl Default for Copied {
    fn default() -> Self {
        Self {
            audio: None,
            most: MOST_COPIED,
        }
    }
}

/// The audio of a copy, with the token its text ends in.
#[derive(Debug, Clone, PartialEq)]
pub struct CopiedAudio {
    /// The token.
    token: String,
    /// The audio, and where the copied patch has it.
    audio: Vec<LoadedAudio>,
}

impl CopiedAudio {
    /// The audio that `patch` has in memory, when it has some.
    pub(super) fn of(patch: &mut Patch) -> Option<Self> {
        let audio = patch.loaded_audio();
        (!audio.is_empty()).then(|| Self { token: token(), audio })
    }

    /// The bytes of memory it takes. Audio that two places share counts once.
    pub(super) fn bytes(&self) -> usize {
        let each = self.audio.iter().map(|LoadedAudio { audio, .. }| audio);
        let each: BTreeMap<usize, usize> = each.map(|audio| (audio.source_id(), audio.bytes())).collect();
        each.values().sum()
    }

    /// The last line of the copied text.
    pub(super) fn line(&self) -> String {
        format!("{COMMENT}{}\n", self.token)
    }

    /// Puts the audio back into `patch`, which was read from text with `token`.
    /// Returns whether all of it went in: the text may be of another copy, or
    /// edited by hand.
    pub(super) fn put_into(&self, patch: &mut Patch, token: &str) -> bool {
        token == self.token && patch.put_loaded_audio(&self.audio)
    }
}

/// A token no other copy has: the hash of a number never used before in this
/// run, with a key that is random in each run.
fn token() -> String {
    static NUMBER: AtomicU64 = AtomicU64::new(0);
    static KEY: std::sync::LazyLock<RandomState> = std::sync::LazyLock::new(RandomState::new);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    format!("{:016x}-{number}", KEY.hash_one(number))
}
