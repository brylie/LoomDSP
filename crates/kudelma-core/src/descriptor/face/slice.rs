//! What a slice face draws: the sound a module caught and plays round, on a
//! time axis that steps with the slice's length (module-faces.md, The slice
//! form). The module publishes a [`SliceState`] as its read-out
//! (telemetry.md, Module read-outs).

use crate::Tempo;

/// The columns drawn before the slice's start, a quarter of the picture.
pub const SLICE_BEFORE: usize = 30;
/// The columns drawn from the slice's start on.
pub const SLICE_AFTER: usize = 90;
/// Every column of the picture.
pub const SLICE_COLUMNS: usize = SLICE_BEFORE + SLICE_AFTER;

/// The lengths of the axis after the slice's start, in seconds.
pub const SLICE_SCALES: [f32; 6] = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0];

/// The axis for a slice of `seconds`: the first of [`SLICE_SCALES`] that
/// holds it, or the last. The allowance keeps a length that rounds a hair
/// over a step on that step.
pub fn slice_scale(seconds: f32) -> f32 {
    let holds = |scale: &f32| seconds <= scale * 1.0001;
    let longest = SLICE_SCALES[SLICE_SCALES.len() - 1];
    SLICE_SCALES.into_iter().find(holds).unwrap_or(longest)
}

/// What the module does with the sound.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SliceMode {
    /// The sound passes. The picture shows the last of it.
    #[default]
    Listening,
    /// The first pass: the slice is being caught while it is heard.
    Catching,
    /// The slice goes round.
    Repeating,
}

/// The picture of a slice, as the module publishes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliceState {
    /// What the module does with the sound.
    pub mode: SliceMode,
    /// The axis after the slice's start, in seconds: one of
    /// [`SLICE_SCALES`]. It holds still while a slice is caught.
    pub scale: f32,
    /// How long one pass lasts now, in seconds.
    pub length: f32,
    /// Where the module reads the slice, in seconds from its start.
    pub head: f32,
    /// How fast it reads, from 1 down to 0 at a halt.
    pub speed: f32,
    /// True on a backward pass.
    pub backward: bool,
    /// The lowest and highest sample of each column, from -1 to 1:
    /// [`SLICE_BEFORE`] before the slice's start, then [`SLICE_AFTER`]
    /// from it on. A column with no sound is `[0, 0]`.
    pub columns: [[f32; 2]; SLICE_COLUMNS],
}

impl Default for SliceState {
    /// Nothing heard yet, at the shortest axis.
    fn default() -> Self {
        Self {
            mode: SliceMode::Listening,
            scale: SLICE_SCALES[0],
            length: 0.0,
            head: 0.0,
            speed: 1.0,
            backward: false,
            columns: [[0.0; 2]; SLICE_COLUMNS],
        }
    }
}

impl SliceState {
    /// The words before the columns.
    const HEADER: usize = 5;
    /// How many words its read-out has.
    pub const WORDS: usize = Self::HEADER + SLICE_COLUMNS;

    /// Writes the state into a read-out's words. It allocates nothing, so a
    /// module calls it on the audio thread.
    pub fn write(&self, words: &mut [u32]) {
        let mode = match self.mode {
            SliceMode::Listening => 0,
            SliceMode::Catching => 1,
            SliceMode::Repeating => 2,
        };
        let header = [
            mode | u32::from(self.backward) << 2,
            self.scale.to_bits(),
            self.length.to_bits(),
            self.head.to_bits(),
            self.speed.to_bits(),
        ];
        let columns = self.columns.iter().map(|&[low, high]| pack(low) | pack(high) << 16);
        for (word, value) in words.iter_mut().zip(header.into_iter().chain(columns)) {
            *word = value;
        }
    }

    /// Reads the state back from a read-out's words. A read-out the module
    /// has not written yet is all 0, and gives the default.
    pub fn read(words: &[u32]) -> Self {
        let mut state = Self::default();
        let number = |at: usize| words.get(at).map_or(0.0, |&word| f32::from_bits(word));
        let scale = number(1);
        if !SLICE_SCALES.contains(&scale) {
            return state;
        }
        state.backward = words[0] & 4 != 0;
        state.mode = match words[0] & 3 {
            1 => SliceMode::Catching,
            2 => SliceMode::Repeating,
            _ => SliceMode::Listening,
        };
        state.scale = scale;
        state.length = number(2);
        state.head = number(3);
        state.speed = number(4);
        for (column, &word) in state.columns.iter_mut().zip(&words[Self::HEADER..]) {
            *column = [unpack(word), unpack(word >> 16)];
        }
        state
    }
}

/// The largest whole number a packed sample takes.
const FULL: f32 = 32_767.0;

/// A sample from -1 to 1 as the low 16 bits of a word. A louder sample
/// packs as the edge, and one that is not a number as 0.
fn pack(sample: f32) -> u32 {
    u32::from((sample.clamp(-1.0, 1.0) * FULL).round() as i16 as u16)
}

/// The sample [`pack`] put in the low 16 bits of `word`.
fn unpack(word: u32) -> f32 {
    f32::from(word as u16 as i16) / FULL
}

/// What a slice face needs from its module (module-faces.md, The slice
/// form). Each handle is a time, and the picture is the read-out's
/// [`SliceState`].
#[derive(Debug, Clone, Copy)]
pub struct SliceDraw {
    /// How long the next slice will be, in seconds, by the module's
    /// parameters and the tempo.
    pub seconds: fn(&[f32], Tempo) -> f32,
    /// What a screen reader hears of how the slice goes round, by the
    /// module's parameters: "Repeats forwards."
    pub spoken: fn(&[f32]) -> &'static str,
    /// The display value that is 1 while the picture moves, so the app asks
    /// for frames only then.
    pub moving: &'static str,
}

impl PartialEq for SliceDraw {
    /// By the display it reads: a function address is not a stable identity
    /// across codegen units.
    fn eq(&self, other: &Self) -> bool {
        self.moving == other.moving
    }
}

#[cfg(test)]
mod tests;
