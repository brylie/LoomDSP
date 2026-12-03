//! Data slots: what a module keeps beyond its parameters (ADR-0032,
//! `docs/design/module-data.md`).

/// Most data slots one module can declare.
pub const MAX_DATA_SLOTS: usize = 8;

/// Most whole frames a buffer with a frame length holds
/// (`docs/design/panel-widgets.md`, Data kinds).
pub const MAX_TABLE_FRAMES: usize = 256;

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

/// What a data slot holds, with its limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DataKind {
    /// Audio, loaded from a file.
    Buffer(BufferSpec),
}

/// The limits of a buffer slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BufferSpec {
    /// 1 for mono, 2 for stereo.
    pub channels: usize,
    /// Longest audio the slot holds, in seconds. A slot with a frame length
    /// holds [`MAX_TABLE_FRAMES`] frames instead.
    pub max_seconds: f32,
    /// Samples in one frame, for a table such as a wavetable. The slot then
    /// holds whole frames only.
    pub frame_length: Option<u32>,
}

/// The value of a data slot in a new module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataDefault {
    /// The kind's own empty value: silence for a buffer.
    Empty,
}

impl DataSlotSpec {
    /// Why this slot cannot be registered, if it cannot.
    pub(crate) fn problem(&self) -> Option<&'static str> {
        if self.name.trim().is_empty() {
            return Some("a data slot needs a name");
        }
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
        if !self.name.bytes().all(plain) {
            return Some("a data slot's name holds only lowercase letters, digits, and _");
        }
        match self.kind {
            DataKind::Buffer(spec) => spec.problem(),
        }
    }
}

impl BufferSpec {
    /// Most frames the slot holds at `sample_rate`.
    pub fn max_frames(&self, sample_rate: f32) -> usize {
        match self.frame_length {
            Some(length) => MAX_TABLE_FRAMES * length as usize,
            None => (f64::from(self.max_seconds) * f64::from(sample_rate)).ceil() as usize,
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
        None
    }
}
