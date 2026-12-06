//! Data slots: what a module keeps beyond its parameters (ADR-0032,
//! `docs/design/module-data.md`).

use crate::data::{CurvePoint, Pattern, SlotData};
use loom_dsp::wavetable::builtin::Builtin;

/// Most data slots one module can declare.
pub const MAX_DATA_SLOTS: usize = 8;

/// Most whole frames a buffer with a frame length holds
/// (`docs/design/panel-widgets.md`, Data kinds).
pub const MAX_TABLE_FRAMES: usize = 256;

/// Most samples a wavetable slot keeps of a file: 256 frames of 4,096
/// (`docs/design/wavetables.md`, Frame length).
pub const MAX_WAVETABLE_SAMPLES: usize = MAX_TABLE_FRAMES * 4_096;

/// The frame lengths a wavetable slot can state as its default, and audio in
/// one as its own, besides its whole length (`docs/design/wavetables.md`,
/// Frame length).
pub(crate) const WAVETABLE_FRAME_LENGTHS: [u32; 5] = [256, 512, 1_024, 2_048, 4_096];

/// Longest buffer a module can declare, in seconds.
pub const MAX_BUFFER_SECONDS: f32 = 1800.0;

/// One data slot: a value of one [`DataKind`] that a module declares by
/// name, next to its parameters.
#[derive(Debug, Clone, Copy)]
pub struct DataSlotSpec {
    /// Stable ID within the module, such as `"table"`: lowercase letters,
    /// digits, and `_`. Patch files use it.
    pub name: &'static str,
    /// Short text the user sees.
    pub label: &'static str,
    /// One sentence that says what the data does.
    pub description: &'static str,
    /// What the slot holds.
    pub kind: DataKind,
    /// Whether the slot is written with the patch.
    pub saved: bool,
    /// What the slot holds in a new module. A slot that still has it is not
    /// written to the patch.
    pub default: DataDefault,
}

/// Most markers a curve slot can declare.
pub const MAX_MARKERS: usize = 8;

/// What a data slot holds, with its limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DataKind {
    /// Audio, loaded from a file.
    Buffer(BufferSpec),
    /// A drawn curve.
    Curve(CurveSpec),
    /// Lanes of steps.
    Pattern(PatternSpec),
    /// A clip of notes.
    Notes,
    /// A tuning imported from a Scala file.
    Tuning,
}

/// The options of a curve slot (`docs/design/panel-widgets.md`, Curve).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurveSpec {
    /// Whether the curve repeats, so it ends where it starts.
    pub wrap: bool,
    /// Whether the left half is the right one turned upside down around the
    /// centre.
    pub odd: bool,
    /// The names of the points the module reads, such as `"hold"`.
    pub markers: &'static [&'static str],
}

/// The limits of a pattern slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatternSpec {
    /// What each lane holds.
    pub lanes: &'static [LaneKind],
    /// Steps in each lane. How many of them play is a parameter of the module.
    pub steps: usize,
    /// Whether steps have a chance, a repeat, and an accent.
    pub attributes: bool,
}

/// What one lane of a pattern slot holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneKind {
    /// Steps that are on or off.
    Gates,
    /// Values from 0 to 1.
    Values,
    /// Both, apart from each other. The module says which of them play.
    Both,
    /// Chords.
    Chords,
}

/// The limits of a buffer slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BufferSpec {
    /// 1 for mono, 2 for stereo.
    pub channels: usize,
    /// Longest audio the slot holds, in seconds. A slot with a frame length
    /// holds [`MAX_TABLE_FRAMES`] frames instead.
    pub max_seconds: f32,
    /// Samples in one frame, for a table such as a wavetable. A slot without
    /// the `wavetable` option then holds whole frames only. In a wavetable
    /// slot, it is the frame length of audio that states none.
    pub frame_length: Option<u32>,
    /// Whether the slot holds a wavetable: a frame length for each file,
    /// levels built from each frame, and the built-in tables
    /// (`docs/design/wavetables.md`, Data and types).
    pub wavetable: bool,
}

/// The value of a data slot in a new module.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DataDefault {
    /// The kind's own empty value: silence, a straight curve, a pattern with
    /// nothing set, or no notes.
    Empty,
    /// A curve through these points.
    Curve(&'static [CurvePoint]),
    /// A pattern with these steps on in each lane.
    Gates(&'static [&'static [usize]]),
    /// A built-in table, in a slot with the `wavetable` option.
    Builtin(Builtin),
}

impl DataSlotSpec {
    /// The limits of the audio the slot holds, when it holds audio.
    pub fn buffer(&self) -> Option<&BufferSpec> {
        match &self.kind {
            DataKind::Buffer(limits) => Some(limits),
            DataKind::Curve(_) | DataKind::Pattern(_) | DataKind::Notes | DataKind::Tuning => None,
        }
    }

    /// Why this slot cannot be registered, if it cannot.
    pub(crate) fn problem(&self) -> Option<&'static str> {
        if self.name.trim().is_empty() {
            return Some("a data slot needs a name");
        }
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
        if !self.name.bytes().all(plain) {
            return Some("a data slot's name holds only lowercase letters, digits, and _");
        }
        let problem = match self.kind {
            DataKind::Buffer(spec) => spec.problem(),
            DataKind::Curve(spec) => spec.problem(),
            DataKind::Pattern(spec) => spec.problem(),
            DataKind::Notes | DataKind::Tuning => None,
        };
        problem.or_else(|| SlotData::default_problem(self))
    }
}

impl BufferSpec {
    /// Most frames the slot holds at `sample_rate`. A wavetable slot holds
    /// [`MAX_WAVETABLE_SAMPLES`] whatever its frame length, so a later change
    /// of frame length finds every sample it needs.
    pub fn max_frames(&self, sample_rate: f32) -> usize {
        match self.frame_length {
            _ if self.wavetable => MAX_WAVETABLE_SAMPLES,
            Some(length) => MAX_TABLE_FRAMES * length as usize,
            None => (f64::from(self.max_seconds) * f64::from(sample_rate)).ceil() as usize,
        }
    }

    /// How many of `frames` frames at `sample_rate` the slot keeps: the start,
    /// in whole frames for a slot with a frame length. A wavetable slot keeps
    /// its audio whole, as only the build of its levels cuts it to frames.
    pub fn kept_frames(&self, frames: usize, sample_rate: f32) -> usize {
        let kept = frames.min(self.max_frames(sample_rate));
        match self.frame_length {
            Some(length) if !self.wavetable => kept - kept % length as usize,
            _ => kept,
        }
    }

    /// Why the limits make no sense, if they do not.
    fn problem(&self) -> Option<&'static str> {
        if !(1..=2).contains(&self.channels) {
            return Some("a buffer slot holds 1 or 2 channels");
        }
        if !(self.max_seconds > 0.0 && self.max_seconds <= MAX_BUFFER_SECONDS) {
            return Some("a buffer slot needs a maximum length above 0, up to 30 minutes");
        }
        if self.frame_length.is_some_and(|length| !(2..=65_536).contains(&length)) {
            return Some("a buffer slot's frame length must be 2 to 65536 samples");
        }
        if self.wavetable && self.channels != 1 {
            return Some("a wavetable slot is mono");
        }
        if self.wavetable
            && !self
                .frame_length
                .is_some_and(|length| WAVETABLE_FRAME_LENGTHS.contains(&length))
        {
            return Some("a wavetable slot's frame length must be 256, 512, 1024, 2048, or 4096 samples");
        }
        None
    }
}

impl CurveSpec {
    /// Why the options make no sense, if they do not.
    fn problem(&self) -> Option<&'static str> {
        if self.markers.len() > MAX_MARKERS {
            return Some("a curve slot has at most 8 markers");
        }
        let named_twice = |name: &&str| self.markers.iter().filter(|other| *other == name).count() > 1;
        if self
            .markers
            .iter()
            .any(|name| name.trim().is_empty() || named_twice(name))
        {
            return Some("each marker of a curve slot needs a name of its own");
        }
        None
    }
}

impl PatternSpec {
    /// Why the limits make no sense, if they do not.
    fn problem(&self) -> Option<&'static str> {
        if !(1..=Pattern::MAX_LANES).contains(&self.lanes.len()) {
            return Some("a pattern slot has 1 to 8 lanes");
        }
        if !(1..=Pattern::MAX_STEPS).contains(&self.steps) {
            return Some("a pattern slot has 1 to 64 steps");
        }
        None
    }
}
