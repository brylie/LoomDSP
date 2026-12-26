//! Data slots: what a module keeps beyond its parameters (ADR-0032,
//! `docs/design/module-data.md`).

use crate::data::{CurvePoint, Note, Pattern, SlotData};
use kudelma_dsp::wavetable::builtin::Builtin;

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

/// The frame length a wavetable slot reads audio in when the audio states
/// none (`docs/design/wavetables.md`, In the patch file).
pub const WAVETABLE_FRAME: u32 = 2_048;

// Level 0 of a frame of this length is the frame as stored (rule 6), and the
// levels count for it below rests on that.
const _: () = assert!(WAVETABLE_FRAME as usize == kudelma_dsp::wavetable::levels::FRAME);

/// Why a wavetable slot cannot read `samples` samples in frames of `length`,
/// if it cannot (`docs/design/wavetables.md`, In the patch file: a stated
/// length). One cycle is the whole length, from 2 to 65,536 samples.
pub fn wavetable_length_problem(samples: usize, length: u32) -> Option<&'static str> {
    let one_cycle = length as usize == samples && (2..=65_536).contains(&length);
    if !one_cycle && !WAVETABLE_FRAME_LENGTHS.contains(&length) {
        return Some("its frame length is not one that this version reads");
    }
    if samples < length as usize {
        return Some("the audio is shorter than one frame");
    }
    None
}

/// The frame length a wavetable slot gives a file of `samples` samples that
/// the player loads: One cycle, the whole length, when it is shorter than
/// 2,048, or not a whole number of frames of 2,048 and at most 65,536
/// samples long. Otherwise 2,048 (`docs/design/wavetables.md`, Frame
/// length).
pub fn wavetable_default_length(samples: usize) -> u32 {
    let frame = WAVETABLE_FRAME as usize;
    if samples < frame || (!samples.is_multiple_of(frame) && samples <= 65_536) {
        samples as u32
    } else {
        WAVETABLE_FRAME
    }
}

/// The frame lengths the Frame length list offers for a file of `samples`
/// samples, in its order: One cycle, as `samples` itself, for 2 to 65,536
/// samples, then each of 256 to 4,096 that holds at least one frame and is
/// not the whole length, which One cycle already is
/// (`docs/design/wavetables.md`, Frame length).
pub fn wavetable_length_choices(samples: usize) -> Vec<u32> {
    let one_cycle = (2..=65_536).contains(&samples).then_some(samples as u32);
    let lengths = WAVETABLE_FRAME_LENGTHS
        .into_iter()
        .filter(|&length| (length as usize) < samples);
    one_cycle.into_iter().chain(lengths).collect()
}

/// How many frames of `length` a table of `samples` samples plays: the whole
/// ones that fit, up to [`MAX_TABLE_FRAMES`].
pub fn wavetable_frames(samples: usize, length: u32) -> usize {
    (samples / (length.max(1) as usize)).min(MAX_TABLE_FRAMES)
}

/// The samples of levels that a table of `samples` samples in frames of
/// `length` builds beside its original: for each frame, 11.06 frames of
/// 2,048, or 12.06 when the frame is not 2,048 long, as level 0 is then a
/// copy of its own (`docs/design/wavetables.md`, rules 6 and 26).
pub fn wavetable_level_samples(samples: usize, length: u32) -> usize {
    let each = if length == WAVETABLE_FRAME {
        kudelma_dsp::wavetable::levels::UPPER_SAMPLES
    } else {
        kudelma_dsp::wavetable::levels::ALL_SAMPLES
    };
    wavetable_frames(samples, length) * each
}

/// The samples of levels that a built-in table counts, once for the patch:
/// 12.06 frames of 2,048 for each of its frames, as it has no stored
/// original (`docs/design/wavetables.md`, rule 27).
pub fn builtin_level_samples(table: Builtin) -> usize {
    table.frames() * kudelma_dsp::wavetable::levels::ALL_SAMPLES
}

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
    /// The choices of a parameter under which the slot is shown, as
    /// [`crate::ParamOptions::shown_when`] is for a parameter (ADR-0030). Set
    /// with [`DataSlotSpec::shown_when`]. A hidden slot keeps what it holds,
    /// and its audio still counts.
    pub shown_when: Option<crate::ShownWhen>,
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
    /// Text the player types, such as a link's name. It is a label, never
    /// parsed or run.
    Text(TextSpec),
}

/// The most characters any text slot holds. A patch reader keeps no more.
pub const MAX_TEXT_CHARS: usize = 256;

/// The limits of a text slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSpec {
    /// The most characters it holds.
    pub max_chars: usize,
}

/// The options of a curve slot (`docs/design/panel-widgets.md`, Curve).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSpec {
    /// Whether the curve repeats, so it ends where it starts.
    pub wrap: bool,
    /// Whether the left half is the right one turned upside down around the
    /// centre.
    pub odd: bool,
    /// The heights the first and the last point are pinned at, from 0 to 1,
    /// until the player unpins them (panel-widgets.md, Curve, Pinned ends).
    /// `None` for a curve whose ends always move.
    pub pins: Option<[f32; 2]>,
    /// The points the module reads, such as a hold point.
    pub markers: &'static [CurveMarker],
}

/// A named point a module reads on a curve: its ID, which the patch file
/// keeps, and its label, which its flag on the curve and a screen reader
/// show (panel-widgets.md, Curve, Markers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurveMarker {
    /// The marker's ID in the patch file, such as `"loop_start"`.
    pub id: &'static str,
    /// What the player reads, such as "Loop start".
    pub label: &'static str,
    /// The flag it is drawn as, which says what it bounds.
    pub flag: MarkerFlag,
}

/// The shape of a marker's flag on a curve (panel-widgets.md, Curve,
/// Markers). *Why a shape:* two markers on one point share one stem, and
/// a pennant's direction says which side of a span it bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerFlag {
    /// A square flag: a point the module reads, such as a hold.
    Point,
    /// A pennant pointing right, into the span it starts: a loop start.
    Starts,
    /// A pennant pointing left, back into the span it ends: a loop end.
    Ends,
}

impl CurveMarker {
    /// A marker with this ID and label, drawn as a square flag.
    pub const fn new(id: &'static str, label: &'static str) -> Self {
        Self {
            id,
            label,
            flag: MarkerFlag::Point,
        }
    }

    /// This marker, drawn as a pennant pointing into the span it starts.
    pub const fn starts(self) -> Self {
        Self {
            flag: MarkerFlag::Starts,
            ..self
        }
    }

    /// This marker, drawn as a pennant pointing back into the span it ends.
    pub const fn ends(self) -> Self {
        Self {
            flag: MarkerFlag::Ends,
            ..self
        }
    }
}

impl CurveSpec {
    /// The marker with ID `id`, if the slot declares one.
    pub fn marker(&self, id: &str) -> Option<&CurveMarker> {
        self.markers.iter().find(|marker| marker.id == id)
    }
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
    /// Whether a player may load an audio file into the slot. A slot without
    /// files holds built-in tables only, so it needs the `wavetable` option.
    /// A shipped module's audio slot has none, until each audio file can
    /// state its rights (`docs/design/module-data.md`, Built-in tables only).
    pub files: bool,
}

/// The value of a data slot in a new module.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DataDefault {
    /// The kind's own empty value: silence, a straight curve, a pattern with
    /// nothing set, or no notes.
    Empty,
    /// A curve through these points.
    Curve(&'static [CurvePoint]),
    /// A curve through these points, with these markers set, each on the
    /// point of that number, counted from 0. The names must be among the
    /// slot's markers.
    MarkedCurve(&'static [CurvePoint], &'static [(&'static str, usize)]),
    /// A pattern with these steps on in each lane.
    Gates(&'static [&'static [usize]]),
    /// A pattern with these values in each lane, from its first step on, each
    /// 0 to 1. A step past the last one listed is at 0.
    Values(&'static [&'static [f32]]),
    /// These notes, in a slot of notes.
    Notes(&'static [Note]),
    /// A built-in table, in a slot with the `wavetable` option.
    Builtin(Builtin),
    /// This text, in a text slot.
    Text(&'static str),
}

impl DataSlotSpec {
    /// Shows the slot only while parameter `param` is one of `choices`
    /// (ADR-0030).
    pub const fn shown_when(mut self, param: &'static str, choices: &'static [u32]) -> Self {
        self.shown_when = Some(crate::ShownWhen::new(param, choices));
        self
    }

    /// The limits of the audio the slot holds, when it holds audio.
    pub fn buffer(&self) -> Option<&BufferSpec> {
        match &self.kind {
            DataKind::Buffer(limits) => Some(limits),
            DataKind::Curve(_) | DataKind::Pattern(_) | DataKind::Notes | DataKind::Tuning | DataKind::Text(_) => None,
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
            DataKind::Text(spec) if spec.max_chars == 0 || spec.max_chars > MAX_TEXT_CHARS => {
                Some("a text slot holds 1 to MAX_TEXT_CHARS characters")
            }
            DataKind::Text(_) => None,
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
        if !self.files && !self.wavetable {
            return Some("a buffer slot without files holds built-in tables, so it needs the wavetable option");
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
        let named_twice = |id: &str| self.markers.iter().filter(|other| other.id == id).count() > 1;
        if self
            .markers
            .iter()
            .any(|marker| marker.id.trim().is_empty() || named_twice(marker.id))
        {
            return Some("each marker of a curve slot needs a name of its own");
        }
        if self.markers.iter().any(|marker| marker.label.trim().is_empty()) {
            return Some("each marker of a curve slot needs a label");
        }
        if let Some(pins) = self.pins {
            if !pins.iter().all(|pin| (0.0..=1.0).contains(pin)) {
                return Some("a curve slot pins its ends from 0 to 1");
            }
            if self.wrap && pins[0] != pins[1] {
                return Some("a curve that repeats pins both its ends at one height");
            }
            if self.odd && pins[0] != 1.0 - pins[1] {
                return Some("a curve with odd symmetry pins its ends turned around the centre");
            }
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
