//! What a module that sees every voice reads out about them: which voices
//! there are, which are held, how often each has started, its pitch, and
//! which one the module follows (module-faces.md, The voice cells).
//!
//! The audio thread keeps a [`VoiceRows`] and writes it as words when it
//! changed. The control thread reads the words back as [`VoiceCells`].

use kudelma_core::{Followed, VoiceCell, VoiceCells, VoicesDraw};
use kudelma_dsp::voice::MAX_VOICES;

/// The words before the voices: how many there are, and which one the
/// module follows.
const HEAD: usize = 2;
/// The words of one voice: its pitch, then its count of starts, times two,
/// plus one while it is held.
const EACH: usize = 2;
/// How many words the read-out has.
pub(crate) const VOICE_WORDS: usize = HEAD + EACH * MAX_VOICES;
/// The words that say the module adds up every voice, or averages them. A
/// voice is its number, from 1, and 0 is none.
const SUM: u32 = MAX_VOICES as u32 + 1;
const AVERAGE: u32 = SUM + 1;

/// The voice cells of a module that keeps a [`VoiceRows`].
pub(crate) const VOICES: VoicesDraw = VoicesDraw {
    words: VOICE_WORDS,
    read,
};

/// The rows as the audio thread keeps them: a fixed size, so nothing here
/// allocates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VoiceRows {
    /// How many voices there are.
    count: usize,
    followed: Followed,
    held: [bool; MAX_VOICES],
    /// How many times each voice started. The screen reads some 30 times a
    /// second, so a short note can start and end between two reads: its
    /// count moves all the same.
    starts: [u32; MAX_VOICES],
    /// Each voice's pitch, or NaN for a voice that has none.
    pitches: [f32; MAX_VOICES],
    /// Moves on with every change, and never goes back.
    version: u32,
}

impl Default for VoiceRows {
    fn default() -> Self {
        Self {
            count: 0,
            followed: Followed::None,
            held: [false; MAX_VOICES],
            starts: [0; MAX_VOICES],
            pitches: [f32::NAN; MAX_VOICES],
            version: 0,
        }
    }
}

impl VoiceRows {
    /// Sets how many voices there are. A voice that goes loses its row.
    pub fn set_count(&mut self, count: usize) {
        let count = count.min(MAX_VOICES);
        if count == self.count {
            return;
        }
        for voice in count..MAX_VOICES {
            self.held[voice] = false;
            self.starts[voice] = 0;
            self.pitches[voice] = f32::NAN;
        }
        self.count = count;
        self.touch();
    }

    /// Sets which voices the module follows.
    pub fn set_followed(&mut self, followed: Followed) {
        if followed != self.followed {
            self.followed = followed;
            self.touch();
        }
    }

    /// Voice `voice` starts: at `pitch`, or with NaN for no pitch.
    pub fn start(&mut self, voice: usize, pitch: f32) {
        self.held[voice] = true;
        // Half the word's range, as it shares the word with `held`.
        self.starts[voice] = (self.starts[voice] + 1) & (u32::MAX >> 1);
        self.pitches[voice] = pitch;
        self.touch();
    }

    /// Voice `voice` is let go. It keeps its pitch.
    pub fn end(&mut self, voice: usize) {
        self.held[voice] = false;
        self.touch();
    }

    /// Forgets every voice. The version still moves on, so the screen reads
    /// the empty rows.
    pub fn clear(&mut self) {
        *self = Self {
            version: self.version,
            ..Self::default()
        };
        self.touch();
    }

    fn touch(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    /// What `Module::readout_version` gives.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Writes the rows into `words`, [`VOICE_WORDS`] of them.
    pub fn write(&self, words: &mut [u32]) {
        words[0] = self.count as u32;
        words[1] = match self.followed {
            Followed::None => 0,
            Followed::One(voice) => voice as u32 + 1,
            Followed::Sum => SUM,
            Followed::Average => AVERAGE,
        };
        for (voice, word) in words[HEAD..]
            .as_chunks_mut::<EACH>()
            .0
            .iter_mut()
            .take(MAX_VOICES)
            .enumerate()
        {
            word[0] = self.pitches[voice].to_bits();
            word[1] = self.starts[voice] << 1 | u32::from(self.held[voice]);
        }
    }
}

/// The voices in `words`, which [`VoiceRows::write`] wrote. Words that are
/// too few, or all 0 before the module has run, give no voices.
fn read(words: &[u32]) -> VoiceCells {
    let &[count, followed, ref rows @ ..] = words else {
        return VoiceCells::default();
    };
    let rows = rows.as_chunks::<EACH>().0;
    let mut read = VoiceCells {
        count: (count as usize).min(MAX_VOICES).min(rows.len()),
        ..VoiceCells::default()
    };
    for (cell, word) in read.cells.iter_mut().zip(rows).take(read.count) {
        *cell = VoiceCell {
            held: word[1] & 1 == 1,
            starts: word[1] >> 1,
            pitch: Some(f32::from_bits(word[0])).filter(|pitch| pitch.is_finite()),
        };
    }
    read.followed = match followed {
        SUM => Followed::Sum,
        AVERAGE => Followed::Average,
        voice @ 1.. if voice as usize <= read.count => Followed::One(voice as usize - 1),
        _ => Followed::None,
    };
    read
}

#[cfg(test)]
mod tests;
