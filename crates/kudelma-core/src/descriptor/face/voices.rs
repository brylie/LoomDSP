//! What the voice cells draw: every voice a module sees, decoded from its
//! read-out (module-faces.md, The voice cells; telemetry.md, Module
//! read-outs).

use kudelma_dsp::voice::MAX_VOICES;

/// Which voices go to a module's output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Followed {
    /// None, or a module that follows none.
    #[default]
    None,
    /// The voice of this index, from 0.
    One(usize),
    /// All of them, added up.
    Sum,
    /// All of them, as their average.
    Average,
}

impl Followed {
    /// Whether voice `voice`, from 0, goes to the output.
    pub fn carries(self, voice: usize) -> bool {
        match self {
            Self::None => false,
            Self::One(chosen) => chosen == voice,
            Self::Sum | Self::Average => true,
        }
    }
}

/// One voice, as the control thread reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VoiceCell {
    /// Whether it is held.
    pub held: bool,
    /// How many times it started: a new number is a new note.
    pub starts: u32,
    /// Its pitch: the note held, or the last one. `None` before its first
    /// note, and for a module that reads no pitch.
    pub pitch: Option<f32>,
}

/// Every voice, as the control thread reads them: plain data, so the app
/// needs no module's word layout.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VoiceCells {
    /// How many voices there are.
    pub count: usize,
    /// The voices, first to last. Those from `count` on are empty.
    pub cells: [VoiceCell; MAX_VOICES],
    /// Which of them go to the output.
    pub followed: Followed,
}

impl VoiceCells {
    /// The voices there are.
    pub fn voices(&self) -> &[VoiceCell] {
        &self.cells[..self.count.min(MAX_VOICES)]
    }

    /// How many voices are held.
    pub fn held(&self) -> usize {
        self.voices().iter().filter(|voice| voice.held).count()
    }
}

/// What a face of voice cells takes from its module.
#[derive(Clone, Copy, Debug)]
pub struct VoicesDraw {
    /// How many 32-bit words its read-out has.
    pub words: usize,
    /// The voices in those words.
    pub read: fn(&[u32]) -> VoiceCells,
}
