//! Wavetable levels: what the engine reads for a slot with the `wavetable`
//! option (`docs/design/wavetables.md`, Data and types, rules 13 to 16 and
//! 22).
//!
//! The graph holds a table alone: the original audio, or the name of a
//! built-in table. Its levels are built off the audio thread into a
//! [`Levels`], and only the value that goes to the engine, a [`Wavetable`],
//! pairs the two. So the levels travel to the audio thread with the table
//! they belong to, and come back with it to be freed.

use super::SlotData;
use super::buffer::{Buffer, ConvertError};
use kudelma_dsp::wavetable::builtin::{Builtin, BuiltinBuilder};
use kudelma_dsp::wavetable::levels::{ALL_SAMPLES, FRAME, LevelBuilder, frame_samples};
use kudelma_dsp::wavetable::reader::TableView;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

/// Most frames a table plays.
const MOST_FRAMES: usize = crate::descriptor::MAX_TABLE_FRAMES;

/// The levels of every frame of one table.
pub struct Levels {
    /// The levels of each frame, one frame after another.
    samples: Box<[f32]>,
    /// The number of frames, at least 1.
    frames: usize,
    /// Whether each frame holds its own level 0. A table of frames of 2,048
    /// from a file does not: the file's samples are its level 0.
    resized: bool,
    /// Says which levels these are. No other build gets the same id.
    id: u64,
}

/// Names the levels by their size: they can be tens of megabytes.
impl std::fmt::Debug for Levels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Levels")
            .field("frames", &self.frames)
            .field("resized", &self.resized)
            .field("id", &self.id)
            .finish()
    }
}

/// Two builds are the same levels only when they are one build.
impl PartialEq for Levels {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// The id of the next build. 0 is never given.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl Levels {
    /// Levels from their samples, with a new id.
    fn of(samples: Box<[f32]>, frames: usize, resized: bool) -> Self {
        Self {
            samples,
            frames,
            resized,
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// The number of frames.
    pub fn frames(&self) -> usize {
        self.frames
    }

    /// Says which build these levels are. The reader ramps when it changes.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Memory the levels take, in bytes.
    pub fn bytes(&self) -> usize {
        self.samples.len() * size_of::<f32>()
    }

    /// The levels of the frames of `buffer` that are `frame_length` samples
    /// long: as many whole frames as fit, up to 256, from its first channel.
    /// Slow for a long table, so `stop` is asked before each frame whether to
    /// give up. Allocates: control thread only.
    ///
    /// # Errors
    ///
    /// Stopped, or out of memory. Audio shorter than one frame, which no slot
    /// takes, is out of memory too.
    pub fn build(buffer: &Buffer, frame_length: u32, stop: &dyn Fn() -> bool) -> Result<Self, ConvertError> {
        let length = frame_length as usize;
        let audio = buffer.channel(0);
        let frames = (audio.len() / length.max(1)).min(MOST_FRAMES);
        if frames == 0 || !(2..=65_536).contains(&length) {
            return Err(ConvertError::Memory);
        }
        let each = frame_samples(length);
        let mut samples = Vec::new();
        samples
            .try_reserve_exact(frames * each)
            .map_err(|_| ConvertError::Memory)?;
        samples.resize(frames * each, 0.0);
        let mut builder = LevelBuilder::new(length);
        for (frame, out) in audio.chunks_exact(length).zip(samples.chunks_exact_mut(each)) {
            if stop() {
                return Err(ConvertError::Stopped);
            }
            builder.build(frame, out);
        }
        Ok(Self::of(samples.into_boxed_slice(), frames, length != FRAME))
    }

    /// The levels of a built-in table. Allocates: control thread only. Pulse
    /// width takes about a second.
    pub fn builtin(table: Builtin) -> Self {
        let frames = table.frames();
        let mut samples = vec![0.0; frames * ALL_SAMPLES].into_boxed_slice();
        let mut builder = BuiltinBuilder::new();
        for (j, out) in samples.as_chunks_mut::<ALL_SAMPLES>().0.iter_mut().enumerate() {
            builder.build(table, j, out);
        }
        Self::of(samples, frames, true)
    }
}

/// The levels of each built-in table, once built. One build serves every
/// patch the process opens (rule 22).
static BUILTINS: [OnceLock<Arc<Levels>>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];

/// The cache entry of `table`.
fn builtin_cell(table: Builtin) -> &'static OnceLock<Arc<Levels>> {
    match table {
        Builtin::Basic => &BUILTINS[0],
        Builtin::Harmonics => &BUILTINS[1],
        Builtin::PulseWidth => &BUILTINS[2],
    }
}

/// The levels of `table`, when they are built. Never builds.
pub fn builtin_levels(table: Builtin) -> Option<Arc<Levels>> {
    builtin_cell(table).get().cloned()
}

/// The levels of `table`, built now if they are not yet. Allocates, and can
/// take a second: never on the audio thread, and not on a thread that must
/// answer the player at once.
pub fn cache_builtin(table: Builtin) -> Arc<Levels> {
    Arc::clone(builtin_cell(table).get_or_init(|| Arc::new(Levels::builtin(table))))
}

/// A table with its levels: the value the engine reads for a wavetable slot.
/// It is never in the graph, whose slot holds the table alone.
pub struct Wavetable {
    /// The table: [`SlotData::Buffer`] or [`SlotData::Builtin`].
    table: SlotData,
    /// The table's levels.
    levels: Arc<Levels>,
}

/// Names the table and its levels, not their samples.
impl std::fmt::Debug for Wavetable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wavetable")
            .field("table", &self.table)
            .field("levels", &self.levels)
            .finish()
    }
}

/// Two values are the same when they pair the same table with the same build.
impl PartialEq for Wavetable {
    fn eq(&self, other: &Self) -> bool {
        self.table == other.table && self.levels == other.levels
    }
}

impl Wavetable {
    /// `table` with `levels`, which were built from it.
    pub fn new(table: SlotData, levels: Arc<Levels>) -> Self {
        Self { table, levels }
    }

    /// The table: the audio, or a built-in table's name.
    pub fn table(&self) -> &SlotData {
        &self.table
    }

    /// The levels.
    pub fn levels(&self) -> &Arc<Levels> {
        &self.levels
    }

    /// The table as the reader takes it. `None` when the levels do not
    /// belong to the table, which [`Controller`](crate::Controller) never
    /// pairs.
    #[inline]
    pub fn view(&self) -> Option<TableView<'_>> {
        let levels = &self.levels;
        if levels.resized {
            return TableView::resized(&levels.samples, levels.id);
        }
        let audio = self.table.buffer()?.channel(0);
        let original = audio.get(..levels.frames * FRAME)?;
        TableView::stored(original, &levels.samples, levels.id)
    }
}

#[cfg(test)]
mod tests;
