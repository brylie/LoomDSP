//! What a module that sees every voice reads out about them: which voices
//! there are, which are held, how often each has started, its pitch, and
//! which one the module follows (polyphony.md, Every voice on one tile).
//!
//! The audio thread keeps a [`VoiceRows`] and writes it as words when it
//! changed. The control thread reads the words back as [`VoiceCells`].

use kudelma_dsp::voice::MAX_VOICES;

/// The words before the voices: how many there are, and which one the
/// module follows.
const HEAD: usize = 2;
/// The words of one voice: its pitch, then its count of starts, times two,
/// plus one while it is held.
const EACH: usize = 2;
/// How many words the read-out has.
pub const VOICE_WORDS: usize = HEAD + EACH * MAX_VOICES;
/// The word that says the module follows every voice. A voice is its number,
/// from 1, and 0 is none.
const EVERY: u32 = MAX_VOICES as u32 + 1;

/// Which voices go to a module's output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Followed {
    /// None, or a module that follows none.
    #[default]
    None,
    /// The voice of this index, from 0.
    One(usize),
    /// All of them.
    Every,
}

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
            Followed::Every => EVERY,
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

/// One voice, as the control thread reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceCell {
    /// Whether it is held.
    pub held: bool,
    /// How many times it started: a new number is a new note.
    pub starts: u32,
    /// Its pitch: the note held, or the last one. `None` before its first
    /// note, and for a module that reads no pitch.
    pub pitch: Option<f32>,
}

/// Every voice, as the control thread reads them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VoiceCells {
    /// The voices, first to last.
    pub voices: Vec<VoiceCell>,
    /// Which of them go to the output.
    pub followed: Followed,
}

impl VoiceCells {
    /// The rows in `words`, which [`VoiceRows::write`] wrote. Words that are
    /// too few, or all 0 before the module has run, give no voices.
    pub fn read(words: &[u32]) -> Self {
        let &[count, followed, ref rows @ ..] = words else {
            return Self::default();
        };
        let voices: Vec<VoiceCell> = (rows.as_chunks::<EACH>().0.iter())
            .take((count as usize).min(MAX_VOICES))
            .map(|word| VoiceCell {
                held: word[1] & 1 == 1,
                starts: word[1] >> 1,
                pitch: Some(f32::from_bits(word[0])).filter(|pitch| pitch.is_finite()),
            })
            .collect();
        let followed = match followed {
            EVERY => Followed::Every,
            voice @ 1.. if voice as usize <= voices.len() => Followed::One(voice as usize - 1),
            _ => Followed::None,
        };
        Self { voices, followed }
    }

    /// How many voices are held.
    pub fn held(&self) -> usize {
        self.voices.iter().filter(|voice| voice.held).count()
    }
}

#[cfg(test)]
mod tests;
