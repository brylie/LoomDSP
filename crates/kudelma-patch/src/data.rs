//! Module data in a patch file (ADR-0032, `docs/design/module-data.md`).
//!
//! Each [`PatchModule`] has a map from slot name to [`PatchData`]. Curves,
//! patterns, and notes are in the patch itself ([`Inline`]). Audio is in its own file, and
//! the patch names it. In memory an entry also carries the value itself, so
//! levels, held parts, and stack copies hand it on without reading it again.
//! What this build does not know is kept as the patch's own text.
//!
//! Nothing here opens a file. The host reads and writes audio
//! (`kudelma-host-desktop`), and goes through [`Patch::each_data`].

use crate::{LoadWarning, PartKey, Patch, PatchModule};
use kudelma_core::{AudioFile, Buffer, Builtin, DataKind, DataSlotSpec, RawData, Samples, Scale, SlotData};
use ron::value::RawValue;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Weak};

mod fit;
pub mod inline;
pub mod name;
pub use fit::DataIssue;
pub use inline::Inline;

/// Longest text of one entry this build does not know, in bytes.
pub const MAX_RAW_DATA: usize = 256 * 1024;

/// Longest text of all the entries of a patch that this build does not know,
/// in bytes. A patch file as a whole may be longer: `MAX_PATCH_BYTES` in
/// `kudelma-host-desktop`.
pub const MAX_ALL_RAW_DATA: usize = 4 * 1024 * 1024;

/// The data of one slot in a patch.
#[derive(Debug, Clone)]
pub enum PatchData {
    /// Audio in a file of its own.
    Buffer(PatchBuffer),
    /// A curve, a pattern, or notes.
    Inline(Inline),
    /// A built-in table, by its name, in a wavetable slot.
    Builtin {
        /// The table.
        table: Builtin,
        /// Whether the slot is written with the patch.
        saved: bool,
        /// The entry as the patch wrote it, comments too, kept for a slot
        /// that does not take it, as [`PatchBuffer::text`] is.
        text: Option<Arc<str>>,
    },
    /// Data this build does not know, as the patch's own text.
    Raw(RawData),
    /// Data that is not kept. It is never written.
    Refused(Refusal),
}

/// Audio in a patch: the file that holds it, and the audio itself once it is
/// in memory.
#[derive(Debug, Clone, Default)]
pub struct PatchBuffer {
    /// The file, relative to the patch: one folder, `/`, one file name. Empty
    /// for audio that is in memory and has no file yet.
    pub file: String,
    /// Samples in one frame, for a slot that holds frames.
    pub frame_length: Option<u32>,
    /// Slice points, in the file's frames.
    pub slices: Vec<usize>,
    /// What full scale in the file stands for. Audio in memory has its own.
    pub scale: Scale,
    /// Whether the patch states a scale that audio cannot have. Not written.
    pub bad_scale: bool,
    /// The audio, when it is in memory. Not written.
    pub audio: Option<Arc<Buffer>>,
    /// Which audio this was, once it is let go ([`Patch::let_go_of_audio`]).
    /// Not written.
    pub let_go: Option<Weak<Samples>>,
    /// The folder `file` is in when it is not the patch's own. Not written.
    pub base: Option<Arc<Path>>,
    /// Whether the slot is written with the patch. Not written itself.
    pub saved: bool,
    /// The entry as the patch had it, comments and spaces too, for a module
    /// that gets it back as it was. No part of what the entry says, so it is
    /// not compared.
    pub text: Option<Arc<str>>,
}

/// Two entries are equal when they hold the same data. The text an entry was
/// read from is not part of it, as the same data can be written in many ways.
impl PartialEq for PatchData {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Buffer(one), Self::Buffer(two)) => one == two,
            (Self::Inline(one), Self::Inline(two)) => one == two,
            (
                Self::Builtin { table, saved, .. },
                Self::Builtin {
                    table: other_table,
                    saved: other_saved,
                    ..
                },
            ) => (table, saved) == (other_table, other_saved),
            (Self::Raw(one), Self::Raw(two)) => one == two,
            (Self::Refused(one), Self::Refused(two)) => one == two,
            // One arm for each variant, so a new one must say how it compares.
            (Self::Buffer(_), _)
            | (Self::Inline(_), _)
            | (Self::Builtin { .. }, _)
            | (Self::Raw(_), _)
            | (Self::Refused(_), _) => false,
        }
    }
}

/// Two entries are equal when they hold the same audio, whatever rate the
/// engine plays it at: a new sample rate is no change to a patch.
impl PartialEq for PatchBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.identity() == other.identity()
            && (&self.file, self.frame_length, &self.slices, &self.base, self.saved)
                == (&other.file, other.frame_length, &other.slices, &other.base, other.saved)
            && self.scale() == other.scale()
    }
}

/// Why data in a patch is not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The name of its audio file could reach outside the patch's folder, or
    /// is not one every system accepts.
    FileName,
    /// It is longer than [`MAX_RAW_DATA`].
    TooLong,
    /// The patch holds more than [`MAX_ALL_RAW_DATA`] that this build does not
    /// know.
    TooMuch,
    /// Its text cannot be copied into another file as it is.
    Text,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FileName => "its audio file name is not allowed",
            Self::TooLong => "it is too long for this version to keep",
            Self::TooMuch => "the patch holds more than 4 MB of data that this version does not know",
            Self::Text => "this version cannot read it",
        })
    }
}

/// The frame length of a wavetable slot's file that states none
/// (`docs/design/wavetables.md`, In the patch file).
const WAVETABLE_FRAME: u32 = 2_048;

// The default of the patch format is the reader's frame, which plays a file's
// samples as its first level. The format keeps its own constant, as it must
// not change when the reader does.
const _: () = assert!(WAVETABLE_FRAME as usize == kudelma_dsp::wavetable::levels::FRAME);

/// Audio, or a built-in table, as RON writes it. An entry this build reads
/// has `file` or `builtin`, not both.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Written {
    Buffer {
        #[serde(default, skip_serializing_if = "Option::is_none", with = "plain_text")]
        file: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none", with = "plain_text")]
        builtin: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame_length: Option<u32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        slices: Vec<usize>,
        #[serde(default = "full_scale", skip_serializing_if = "is_full_scale")]
        scale: f32,
    },
}

/// Which of a written buffer's fields that belong to a file are there,
/// whatever their values. A built-in table's entry holds its name alone:
/// with any of them, even at its default, it is not an entry this build
/// can read (`docs/design/wavetables.md`, In the patch file).
#[derive(Deserialize)]
enum FileFields {
    Buffer {
        #[serde(default, deserialize_with = "is_there")]
        frame_length: bool,
        #[serde(default, deserialize_with = "is_there")]
        slices: bool,
        #[serde(default, deserialize_with = "is_there")]
        scale: bool,
    },
}

impl FileFields {
    /// Whether none of the fields is there.
    fn none(&self) -> bool {
        let Self::Buffer {
            frame_length,
            slices,
            scale,
        } = self;
        !(frame_length | slices | scale)
    }
}

/// True for a field that is there, whatever it holds.
fn is_there<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    serde::de::IgnoredAny::deserialize(deserializer).map(|_| true)
}

/// Text that is there or not, written as the text alone: `file: "a.flac"`,
/// not `file: Some("a.flac")`.
mod plain_text {
    use serde::{Deserialize, Deserializer, Serializer};

    /// Writes the text. A field without one is skipped, not written.
    #[expect(clippy::ref_option, reason = "serde's `with` passes a reference to the field")]
    pub(super) fn serialize<S: Serializer>(text: &Option<String>, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(text.as_deref().unwrap_or_default())
    }

    /// Reads the text of a field that is there.
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
        String::deserialize(deserializer).map(Some)
    }
}

/// The scale of an entry that states none.
fn full_scale() -> f32 {
    Scale::ONE.value()
}

/// Whether an entry need not state this scale.
fn is_full_scale(scale: &f32) -> bool {
    *scale == full_scale()
}

/// The file an entry of a later version names, whatever else it holds.
#[derive(Deserialize)]
enum Named {
    Buffer { file: String },
}

/// Parses `text` with the syntax a patch may turn on in its first line, which
/// the text of one entry does not repeat.
fn parse<T: for<'de> Deserialize<'de>>(text: &str) -> Option<T> {
    use ron::extensions::Extensions;
    let extended = ron::Options::default().with_default_extension(Extensions::IMPLICIT_SOME);
    ron::from_str(text).or_else(|_| extended.from_str(text)).ok()
}

impl PatchData {
    /// The entry that `text` is.
    pub fn from_text(text: &str) -> Self {
        Self::from_raw(&RawData {
            text: text.to_string(),
            base: None,
            known: false,
        })
    }

    /// The entry that `raw` is, in the folder it names.
    pub fn from_raw(raw: &RawData) -> Self {
        if let Some(entry) = Self::known(raw) {
            return entry;
        }
        let Ok(text) = RawValue::from_ron(&raw.text) else {
            return Self::Refused(Refusal::Text);
        };
        let raw = RawData {
            text: text.trim().get_ron().to_string(),
            base: raw.base.clone(),
            known: false,
        };
        if raw.text.len() > MAX_RAW_DATA {
            return Self::Refused(Refusal::TooLong);
        }
        match parse(&raw.text) {
            Some(Named::Buffer { file }) if name::check(&file).is_err() => Self::Refused(Refusal::FileName),
            _ => Self::Raw(raw),
        }
    }

    /// The entry that `raw` is, when this build knows its kind. For any other,
    /// no more than the name of its kind is looked at.
    fn known(raw: &RawData) -> Option<Self> {
        // The text to keep. A file does not repeat the line that allows other
        // syntax.
        let kept = |is_plain: fn(&str) -> bool| {
            let text = RawValue::from_ron(&raw.text).ok()?.trim().get_ron();
            (text.len() <= MAX_RAW_DATA && is_plain(text)).then_some(text)
        };
        match Self::buffer(raw) {
            Some(Self::Buffer(buffer)) => Some(Self::Buffer(PatchBuffer {
                text: kept(|text| ron::from_str::<Written>(text).is_ok()).map(Arc::from),
                ..buffer
            })),
            Some(Self::Builtin { table, saved, .. }) => Some(Self::Builtin {
                table,
                saved,
                text: kept(|text| ron::from_str::<Written>(text).is_ok()).map(Arc::from),
            }),
            Some(other) => Some(other),
            None => Inline::read(&raw.text, || kept(inline::is_plain)).map(Self::Inline),
        }
    }

    /// The audio that `raw` is, when it is some, without its text, or the
    /// built-in table it names. `None` for an entry with both a file and a
    /// table, with neither, or with a table this build does not know: such
    /// text is kept as it is.
    fn buffer(raw: &RawData) -> Option<Self> {
        let Written::Buffer {
            file,
            builtin,
            frame_length,
            slices,
            scale,
        } = parse(&raw.text)?;
        let file = match (file, builtin) {
            (Some(file), None) => file,
            (None, Some(id)) => {
                let plain = parse::<FileFields>(&raw.text).is_some_and(|fields| fields.none());
                return plain
                    .then(|| Builtin::from_id(&id))
                    .flatten()
                    .map(|table| Self::Builtin {
                        table,
                        saved: true,
                        text: None,
                    });
            }
            _ => return None,
        };
        if name::check(&file).is_err() {
            return Some(Self::Refused(Refusal::FileName));
        }
        let scale = Scale::from_value(scale);
        Some(Self::Buffer(PatchBuffer {
            file,
            frame_length,
            slices,
            scale: scale.unwrap_or_default(),
            bad_scale: scale.is_none(),
            audio: None,
            let_go: None,
            base: raw.base.clone(),
            saved: true,
            text: None,
        }))
    }

    /// The entry that `raw` is, when it was an entry of a patch before. It was
    /// checked then, and is not again: this runs after every edit.
    pub(crate) fn from_kept(raw: &RawData) -> Self {
        let text: Arc<str> = raw.text.as_str().into();
        if raw.known {
            return Self::Inline(Inline::from_text(text));
        }
        match Self::buffer(raw) {
            Some(Self::Buffer(buffer)) => Self::Buffer(PatchBuffer {
                text: Some(text),
                ..buffer
            }),
            Some(Self::Builtin { table, saved, .. }) => Self::Builtin {
                table,
                saved,
                text: Some(text),
            },
            Some(other) => other,
            None => Self::Raw(raw.clone()),
        }
    }

    /// This entry as text to keep in a module that does not know it, or
    /// `None` when there is nothing to keep.
    pub(crate) fn to_raw(&self) -> Option<RawData> {
        match self {
            Self::Buffer(buffer) if !buffer.file.is_empty() => Some(RawData {
                text: match &buffer.text {
                    Some(text) => text.to_string(),
                    None => ron::to_string(&buffer.written()).ok()?,
                },
                base: buffer.base.clone(),
                known: false,
            }),
            Self::Inline(inline) => Some(RawData {
                text: inline.written(),
                base: None,
                known: true,
            }),
            Self::Builtin { table, text, .. } => Some(RawData {
                text: match text {
                    Some(text) => text.to_string(),
                    None => ron::to_string(&builtin_written(*table)).ok()?,
                },
                base: None,
                known: false,
            }),
            Self::Raw(raw) => Some(raw.clone()),
            Self::Buffer(_) | Self::Refused(_) => None,
        }
    }

    /// The value of one slot, as an entry. `None` for a slot at its default.
    pub fn from_slot(value: &SlotData, spec: &DataSlotSpec) -> Option<Self> {
        let buffer = match value {
            // The engine's value is never in the graph.
            SlotData::Empty | SlotData::Wavetable(_) => return None,
            SlotData::Curve(_)
            | SlotData::Pattern(_)
            | SlotData::Notes(_)
            | SlotData::Tuning(_)
            | SlotData::Text(_) => {
                return Some(Self::Inline(Inline::new(value.clone(), spec.saved)));
            }
            SlotData::Builtin(table) => {
                return Some(Self::Builtin {
                    table: *table,
                    saved: spec.saved,
                    text: None,
                });
            }
            SlotData::Buffer(audio) => PatchBuffer {
                file: String::new(),
                frame_length: written_frame_length(audio.frame_length(), spec.buffer()?),
                slices: audio.source_slices().to_vec(),
                scale: audio.source().scale(),
                bad_scale: false,
                audio: Some(Arc::clone(audio)),
                let_go: None,
                base: None,
                saved: spec.saved,
                text: None,
            },
            SlotData::File(file) => PatchBuffer {
                file: file.file.clone(),
                frame_length: match spec.buffer() {
                    Some(limits) if limits.wavetable => written_frame_length(file.frame_length, limits),
                    _ => file.frame_length,
                },
                slices: file.slices.clone(),
                scale: file.scale,
                bad_scale: false,
                audio: None,
                let_go: None,
                base: file.base.clone(),
                saved: spec.saved,
                text: None,
            },
        };
        Some(Self::Buffer(buffer))
    }

    /// The value a slot takes from this entry, cut to fit it, or `None` when
    /// the slot has no place for it: it is of another kind, or it is from a file
    /// and the slot is never saved. Such an entry is kept as text, so a later
    /// version that does save the slot still finds it.
    pub(crate) fn slot_value(&self, spec: &DataSlotSpec) -> Option<SlotData> {
        if let Self::Inline(inline) = self {
            let takes = spec.saved || !inline.saved;
            return takes
                .then(|| inline.value().fitted(spec))
                .flatten()
                .map(|fitted| fitted.value);
        }
        if let Self::Builtin { table, saved, .. } = self {
            let takes = spec.saved || !saved;
            return takes
                .then(|| SlotData::Builtin(*table).fitted(spec))
                .flatten()
                .map(|fitted| fitted.value);
        }
        let (Self::Buffer(buffer), DataKind::Buffer(limits)) = (self, spec.kind) else {
            return None;
        };
        // A slot of built-in tables only takes no file: the entry is kept as
        // it is, and nothing reads the file (module-data.md, Built-in tables
        // only).
        if !limits.files && (!buffer.file.is_empty() || buffer.audio.is_some()) {
            return None;
        }
        Some(match &buffer.audio {
            Some(audio) if audio.misfit(&limits).is_none() => SlotData::Buffer(Arc::clone(audio)),
            _ if buffer.file.is_empty() => SlotData::Empty,
            _ if !spec.saved => return None,
            _ => SlotData::File(Arc::new(AudioFile {
                file: buffer.file.clone(),
                frame_length: if limits.wavetable {
                    Some(buffer.frame_length.unwrap_or(WAVETABLE_FRAME))
                } else {
                    buffer.frame_length
                },
                slices: buffer.slices.clone(),
                scale: buffer.scale,
                base: buffer.base.clone(),
            })),
        })
    }

    /// The file this entry names, and the folder it is in when that is not
    /// the patch's own.
    pub fn file(&self) -> Option<(String, Option<Arc<Path>>)> {
        match self {
            Self::Buffer(buffer) if !buffer.file.is_empty() => Some((buffer.file.clone(), buffer.base.clone())),
            Self::Raw(raw) => {
                let Named::Buffer { file } = parse(&raw.text)?;
                name::check(&file).is_ok().then(|| (file, raw.base.clone()))
            }
            Self::Buffer(_) | Self::Inline(_) | Self::Builtin { .. } | Self::Refused(_) => None,
        }
    }

    /// Whether this is audio: a buffer, or text of a later version that names
    /// an audio file.
    pub fn is_audio(&self) -> bool {
        matches!(self, Self::Buffer(_)) || self.file().is_some()
    }

    /// The bytes this entry takes of [`MAX_ALL_RAW_DATA`]: data that this build
    /// knows takes none.
    pub(crate) fn unknown_len(&self) -> usize {
        match self {
            Self::Raw(raw) => raw.text.len(),
            Self::Buffer(_) | Self::Inline(_) | Self::Builtin { .. } | Self::Refused(_) => 0,
        }
    }

    /// Names a file of the patch in `folder` ([`PatchData::set_file`]).
    pub fn set_file_in(&mut self, folder: Arc<Path>, file: &str) -> bool {
        let named = self.set_file(file);
        match self {
            Self::Buffer(buffer) if named => buffer.base = Some(folder),
            Self::Raw(raw) if named => raw.base = Some(folder),
            _ => {}
        }
        named
    }

    /// Names another file, in the patch's own folder. In text this build does
    /// not know, or keeps, only the name is changed. Returns false, with
    /// nothing changed, when this build does not know the text and the name is
    /// not in it exactly once, or the text would be longer than
    /// [`MAX_RAW_DATA`]. A buffer this build knows loses its text instead.
    pub fn set_file(&mut self, file: &str) -> bool {
        match self {
            Self::Buffer(buffer) => {
                let text = buffer.text.take();
                buffer.text = text.and_then(|text| renamed(&text, &buffer.file, file)).map(Arc::from);
                buffer.file = file.to_string();
                buffer.base = None;
                true
            }
            Self::Raw(raw) => {
                let Some(Named::Buffer { file: old }) = parse(&raw.text) else {
                    return false;
                };
                let Some(text) = renamed(&raw.text, &old, file) else {
                    return false;
                };
                raw.text = text;
                raw.base = None;
                true
            }
            Self::Inline(_) | Self::Builtin { .. } | Self::Refused(_) => false,
        }
    }

    /// Whether a patch file writes this entry: refused data, audio with no
    /// file, and slots that are never saved are left out.
    fn is_written(&self) -> bool {
        match self {
            Self::Buffer(buffer) => buffer.saved && !buffer.file.is_empty(),
            Self::Inline(inline) => inline.saved,
            Self::Builtin { saved, .. } => *saved,
            Self::Raw(_) => true,
            Self::Refused(_) => false,
        }
    }
}

/// `text` with the file name `new` in place of `old`, when `old` is there
/// exactly once, and the result is short enough to be read again.
fn renamed(text: &str, old: &str, new: &str) -> Option<String> {
    let (old, new) = (ron::to_string(old).ok()?, ron::to_string(new).ok()?);
    let renamed = (text.matches(&old).count() == 1).then(|| text.replace(&old, &new));
    renamed.filter(|text| text.len() <= MAX_RAW_DATA)
}

impl PatchBuffer {
    /// Which audio this entry holds, or held before it was let go. No other
    /// audio gets the same number while the entry exists.
    fn identity(&self) -> Option<usize> {
        let held = self.audio.as_ref().map(|audio| audio.source_id());
        held.or_else(|| self.let_go.as_ref().map(|was| was.as_ptr().addr()))
    }

    /// What full scale in the file stands for.
    fn scale(&self) -> Scale {
        self.audio.as_ref().map_or(self.scale, |audio| audio.source().scale())
    }

    /// Lets go of the audio, when it is in memory.
    pub fn take_audio(&mut self) -> Option<Arc<Buffer>> {
        self.scale = self.scale();
        self.audio.take()
    }

    /// As RON writes it.
    fn written(&self) -> Written {
        Written::Buffer {
            file: Some(self.file.clone()),
            builtin: None,
            frame_length: self.frame_length,
            slices: self.slices.clone(),
            scale: self.scale().value(),
        }
    }
}

/// A built-in table as RON writes it: its name alone.
fn builtin_written(table: Builtin) -> Written {
    Written::Buffer {
        file: None,
        builtin: Some(table.id().to_string()),
        frame_length: None,
        slices: Vec::new(),
        scale: full_scale(),
    }
}

/// The frame length a patch writes for audio with `frame_length` in a slot
/// with `limits`. A wavetable slot leaves out 2,048, which an entry that
/// states none reads as. Other slots write the slot's frame length, as
/// before.
fn written_frame_length(frame_length: Option<u32>, limits: &kudelma_core::BufferSpec) -> Option<u32> {
    if limits.wavetable {
        frame_length
            .or(limits.frame_length)
            .filter(|&length| length != WAVETABLE_FRAME)
    } else {
        limits.frame_length
    }
}

impl Serialize for PatchData {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::Error;
        match self {
            Self::Buffer(buffer) => buffer.written().serialize(serializer),
            Self::Builtin { table, .. } => builtin_written(*table).serialize(serializer),
            Self::Inline(inline) => RawValue::from_ron(&inline.written())
                .map_err(S::Error::custom)?
                .serialize(serializer),
            Self::Raw(raw) => RawValue::from_ron(&raw.text)
                .map_err(S::Error::custom)?
                .serialize(serializer),
            Self::Refused(_) => Err(S::Error::custom("refused data is never written")),
        }
    }
}

/// Keeps the text alone. [`Patch::from_ron`] reads the entries once it knows how
/// much text the whole patch has.
impl<'de> Deserialize<'de> for PatchData {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(deserializer)?;
        Ok(Self::Raw(RawData {
            text: raw.get_ron().trim().to_string(),
            base: None,
            known: false,
        }))
    }
}

/// Where one entry is in a patch. They are in the order in which a patch lists
/// them: the top level first, then each sub-patch by its key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DataPlace {
    /// The key of the sub-patch definition, or `None` at the top level.
    pub definition: Option<String>,
    /// The module's ID in its level.
    pub module: u32,
    /// The module kind, for a part a slot holds and does not play.
    pub held: Option<String>,
    /// The data slot's name.
    pub slot: String,
}

/// Audio that is in memory, and where a patch has it.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedAudio {
    /// The place.
    pub place: DataPlace,
    /// The kind of the module there.
    pub kind: String,
    /// The audio.
    pub audio: Arc<Buffer>,
    /// The frame length its entry states, as the patch writes it for the
    /// slot. Audio that states none of its own takes the slot's, which only
    /// the entry knows.
    pub frame_length: Option<u32>,
    /// Whether the slot is written with a patch.
    pub saved: bool,
}

/// Calls `visit` with each entry of one level's modules.
pub(crate) fn each_in(
    definition: Option<&str>,
    modules: &mut [PatchModule],
    visit: &mut dyn FnMut(&DataPlace, &PatchModule, &mut PatchData),
) {
    for module in modules {
        let place = |held: Option<&str>, slot: &str| DataPlace {
            definition: definition.map(str::to_string),
            module: module.id,
            held: held.map(str::to_string),
            slot: slot.to_string(),
        };
        let mut data = std::mem::take(&mut module.data);
        for (slot, entry) in &mut data {
            visit(&place(None, slot), module, entry);
        }
        module.data = data;
        let mut part = module.slot.take();
        for (key, held) in part.iter_mut().flat_map(|slot| &mut slot.held) {
            let PartKey::Module(kind) = key else { continue };
            for (slot, entry) in &mut held.data {
                visit(&place(Some(kind), slot), module, entry);
            }
        }
        module.slot = part;
    }
}

/// The name of the built-in table that `raw` names, when this build does not
/// know it, as `wobble` in `Buffer(builtin: "wobble")`. The slot plays its
/// default, and the text is kept (`docs/design/wavetables.md`, The patch
/// file).
pub fn unknown_table(raw: &RawData) -> Option<String> {
    let Written::Buffer { file, builtin, .. } = parse(&raw.text)?;
    let id = builtin.filter(|_| file.is_none())?;
    Builtin::from_id(&id).is_none().then_some(id)
}

/// The bytes of data that this build does not know in `modules`, and in the
/// parts their slots hold: what counts towards [`MAX_ALL_RAW_DATA`].
pub fn data_len(modules: &[PatchModule]) -> usize {
    entries_of(modules).map(PatchData::unknown_len).sum()
}

/// The audio in memory of `modules`, and of the parts their slots hold.
pub fn audio_of(modules: &[PatchModule]) -> impl Iterator<Item = &Arc<Buffer>> {
    entries_of(modules).filter_map(|entry| match entry {
        PatchData::Buffer(buffer) => buffer.audio.as_ref(),
        _ => None,
    })
}

/// The data of `modules`, and of the parts their slots hold.
pub(crate) fn entries_of(modules: &[PatchModule]) -> impl Iterator<Item = &PatchData> {
    modules.iter().flat_map(|module| {
        let held = module.slot.iter().flat_map(|slot| slot.held.values());
        module.data.values().chain(held.flat_map(|held| held.data.values()))
    })
}

/// Takes audio that is not in memory out of `modules` and of the parts their
/// slots hold, and the names of the files of the rest: a copy has no place for
/// them (clipboard.md, Audio). Other data stays. Returns true when some audio was
/// taken out.
pub fn keep_loaded_audio(modules: &mut [PatchModule]) -> bool {
    keep_data(modules, &|entry| match entry {
        PatchData::Buffer(buffer) if buffer.audio.is_some() => {
            buffer.file.clear();
            buffer.base = None;
            buffer.text = None;
            true
        }
        entry => !entry.is_audio(),
    })
}

/// Takes all audio out of `modules` and of the parts their slots hold. Returns
/// true when there was any.
pub fn drop_audio(modules: &mut [PatchModule]) -> bool {
    keep_data(modules, &|entry| !entry.is_audio())
}

/// Keeps the entries of `modules`, and of the parts their slots hold, that
/// `keep` says. Returns true when one was taken out.
fn keep_data(modules: &mut [PatchModule], keep: &dyn Fn(&mut PatchData) -> bool) -> bool {
    let mut dropped = false;
    let mut keep_in = |data: &mut BTreeMap<String, PatchData>| {
        let before = data.len();
        data.retain(|_, entry| keep(entry));
        dropped |= data.len() < before;
    };
    for module in modules {
        keep_in(&mut module.data);
        for held in module.slot.iter_mut().flat_map(|slot| slot.held.values_mut()) {
            keep_in(&mut held.data);
        }
    }
    dropped
}

impl Patch {
    /// Takes all audio out of the patch ([`drop_audio`]). Returns true when
    /// there was any.
    pub fn drop_audio(&mut self) -> bool {
        let definitions = self.subpatches.values_mut();
        definitions.fold(drop_audio(&mut self.modules), |dropped, definition| {
            drop_audio(&mut definition.modules) | dropped
        })
    }

    /// The audio the patch has in memory, and where it is.
    pub fn loaded_audio(&mut self) -> Vec<LoadedAudio> {
        let mut loaded = Vec::new();
        self.each_data(|place, module, entry| {
            if let PatchData::Buffer(PatchBuffer {
                audio: Some(audio),
                frame_length,
                saved,
                ..
            }) = entry
            {
                loaded.push(LoadedAudio {
                    place: place.clone(),
                    kind: module.kind.clone(),
                    audio: Arc::clone(audio),
                    frame_length: *frame_length,
                    saved: *saved,
                });
            }
        });
        loaded
    }

    /// Puts audio that is in memory back where [`Patch::loaded_audio`] found it.
    /// Returns false when a module is of another kind now, and gets none. A place
    /// that is not in the patch any more needs none.
    pub fn put_loaded_audio(&mut self, audio: &[LoadedAudio]) -> bool {
        let mut all = true;
        for LoadedAudio {
            place,
            kind,
            audio,
            frame_length,
            saved,
        } in audio
        {
            let modules = match &place.definition {
                Some(key) => self.subpatches.get_mut(key).map(|definition| &mut definition.modules),
                None => Some(&mut self.modules),
            };
            let is_it = |module: &&mut PatchModule| module.id == place.module;
            let Some(module) = modules.and_then(|modules| modules.iter_mut().find(is_it)) else {
                continue;
            };
            if module.kind != *kind {
                all = false;
                continue;
            }
            let data = match &place.held {
                Some(kind) => module.slot.as_mut().and_then(|slot| {
                    let held = slot.held.get_mut(&PartKey::Module(kind.clone()))?;
                    Some(&mut held.data)
                }),
                None => Some(&mut module.data),
            };
            let Some(data) = data else { continue };
            // The frame length the entry here states, or else the one the
            // copied entry stated. The module is of the same kind, so that is
            // what this slot writes for this audio.
            let frame_length = match data.get(&place.slot) {
                Some(PatchData::Buffer(entry)) => entry.frame_length,
                _ => *frame_length,
            };
            let buffer = PatchBuffer {
                frame_length,
                slices: audio.source_slices().to_vec(),
                audio: Some(Arc::clone(audio)),
                saved: *saved,
                ..PatchBuffer::default()
            };
            data.insert(place.slot.clone(), PatchData::Buffer(buffer));
        }
        all
    }

    /// This patch without its audio, to compare with later: it equals every
    /// patch that this one equals, and keeps no audio in memory.
    pub fn let_go_of_audio(mut self) -> Self {
        self.each_data(|_, _, entry| {
            if let PatchData::Buffer(buffer) = entry
                && let Some(audio) = buffer.take_audio()
            {
                buffer.let_go = Some(Arc::downgrade(audio.source()));
            }
        });
        self
    }

    /// Calls `visit` with every data entry: the modules, the parts slots hold,
    /// and every definition's, in the order the file lists them. `visit` gets
    /// where the entry is and the module it is in.
    pub fn each_data(&mut self, mut visit: impl FnMut(&DataPlace, &PatchModule, &mut PatchData)) {
        each_in(None, &mut self.modules, &mut visit);
        for (key, definition) in &mut self.subpatches {
            each_in(Some(key), &mut definition.modules, &mut visit);
        }
    }

    /// Whether a module, a part a slot holds, or a definition has audio. A
    /// patch file only names its audio files, so it is not whole alone.
    pub fn has_audio(&self) -> bool {
        std::iter::once(&self.modules)
            .chain(self.subpatches.values().map(|definition| &definition.modules))
            .any(|modules| entries_of(modules).any(PatchData::is_audio))
    }

    /// Whether the patch has any data entry.
    pub fn has_data(&self) -> bool {
        let level = |modules: &[PatchModule]| {
            modules.iter().any(|module| {
                let held = module.slot.iter().flat_map(|slot| slot.held.values());
                !module.data.is_empty() || held.into_iter().any(|held| !held.data.is_empty())
            })
        };
        level(&self.modules) || self.subpatches.values().any(|definition| level(&definition.modules))
    }

    /// A warning for each entry that is not kept.
    pub(crate) fn refused_data(&self) -> Vec<LoadWarning> {
        if !self.has_data() {
            return Vec::new();
        }
        let mut warnings = Vec::new();
        self.clone().each_data(|place, _, entry| {
            let PatchData::Refused(reason) = entry else { return };
            let warning = LoadWarning::DataNotKept {
                module: place.module,
                slot: place.slot.clone(),
                reason: *reason,
            };
            warnings.push(self.in_place(place, warning));
        });
        warnings
    }

    /// `warning` with the name of the sub-patch that `place` is in.
    fn in_place(&self, place: &DataPlace, warning: LoadWarning) -> LoadWarning {
        let definition = place.definition.as_ref().and_then(|key| self.subpatches.get(key));
        match definition {
            Some(definition) => LoadWarning::InSubPatch {
                name: definition.metadata.name.clone(),
                warning: Box::new(warning),
            },
            None => warning,
        }
    }

    /// Says that every audio file the patch names is in `folder`: for a patch
    /// read from another place than the open one, such as a library item.
    pub fn set_data_base(&mut self, folder: &Path) {
        let base: Arc<Path> = folder.into();
        self.each_data(|_, _, entry| match entry {
            PatchData::Buffer(buffer) => buffer.base = Some(Arc::clone(&base)),
            PatchData::Raw(raw) => raw.base = Some(Arc::clone(&base)),
            PatchData::Inline(_) | PatchData::Builtin { .. } | PatchData::Refused(_) => {}
        });
    }

    /// Reads each entry of a patch that was just parsed, with `read`. Data that
    /// this build knows is read first, and all of it. Of the rest, what is past
    /// [`MAX_ALL_RAW_DATA`] is refused, and not looked at: reading an entry goes
    /// over its text several times, and every save and every autosave writes all
    /// of it. The shortest entries go first.
    pub(crate) fn read_data(&mut self, read: impl Fn(&RawData) -> PatchData) {
        let mut lengths = Vec::new();
        self.each_data(|_, _, entry| {
            if let PatchData::Raw(raw) = entry
                && let Some(known) = PatchData::known(raw)
            {
                *entry = known;
            }
            lengths.push(entry.unknown_len());
        });
        let mut order: Vec<usize> = (0..lengths.len()).collect();
        order.sort_by_key(|&i| lengths[i]);
        let mut left = MAX_ALL_RAW_DATA;
        let mut fits = vec![false; lengths.len()];
        for i in order {
            let Some(rest) = left.checked_sub(lengths[i]) else {
                break;
            };
            left = rest;
            fits[i] = true;
        }
        let mut fits = fits.into_iter();
        self.each_data(|_, _, entry| {
            let fits = fits.next().unwrap_or(false);
            let PatchData::Raw(raw) = entry else { return };
            *entry = if fits {
                read(raw)
            } else {
                PatchData::Refused(Refusal::TooMuch)
            };
        });
    }

    /// The bytes of data in this patch that this build does not know, for what
    /// adds to a patch to stay within [`MAX_ALL_RAW_DATA`].
    pub fn data_len(&self) -> usize {
        let definitions = self.subpatches.values().map(|definition| &definition.modules);
        std::iter::once(&self.modules)
            .chain(definitions)
            .map(|modules| data_len(modules))
            .sum()
    }

    /// Takes out what a file does not write, and puts a short word in the
    /// place of each text that is written as it was read. The texts go back
    /// once the rest is laid out ([`put_back`]). `mark` makes the words differ
    /// from any other text in the patch.
    pub(crate) fn take_raw_data(&mut self, mark: usize) -> Vec<String> {
        let drop_unwritten = |modules: &mut [PatchModule]| {
            for module in modules {
                module.data.retain(|_, entry| entry.is_written());
                for held in module.slot.iter_mut().flat_map(|slot| slot.held.values_mut()) {
                    held.data.retain(|_, entry| entry.is_written());
                }
            }
        };
        drop_unwritten(&mut self.modules);
        for definition in self.subpatches.values_mut() {
            drop_unwritten(&mut definition.modules);
        }
        let mut taken = Vec::new();
        self.each_data(|_, _, entry| {
            let text = match entry {
                PatchData::Buffer(buffer) => buffer.text.as_ref().map(|text| text.to_string()),
                PatchData::Inline(inline) => Some(inline.written()),
                PatchData::Raw(raw) => Some(std::mem::take(&mut raw.text)),
                PatchData::Builtin { text, .. } => text.as_ref().map(|text| text.to_string()),
                PatchData::Refused(_) => None,
            };
            if let Some(text) = text {
                *entry = PatchData::Raw(RawData {
                    text: format!("{WORD}{mark}-{}\"", taken.len()),
                    base: None,
                    known: false,
                });
                taken.push(text);
            }
        });
        taken
    }
}

/// How each word that [`Patch::take_raw_data`] writes starts. The mark and the
/// text's number follow.
const WORD: &str = "\"kudelma-raw-data-";

/// Puts the texts [`Patch::take_raw_data`] took out back into `text`, in one
/// pass. `None` when a word is not there exactly once, because the patch holds
/// the same word itself.
pub(crate) fn put_back(text: &str, mark: usize, taken: &[String]) -> Option<String> {
    let start = format!("{WORD}{mark}-");
    let mut out = String::with_capacity(text.len() + taken.iter().map(String::len).sum::<usize>());
    let mut used = vec![false; taken.len()];
    let mut from = 0;
    for (at, _) in text.match_indices(&start) {
        let rest = &text[at + start.len()..];
        let digits = &rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())];
        let number: Option<usize> = digits.parse().ok();
        // Text of the patch that only looks like a word stays.
        let Some(number) = number.filter(|&number| {
            number < taken.len() && number.to_string() == digits && rest[digits.len()..].starts_with('"')
        }) else {
            continue;
        };
        if std::mem::replace(&mut used[number], true) {
            return None;
        }
        out.push_str(&text[from..at]);
        out.push_str(&taken[number]);
        from = at + start.len() + digits.len() + 1;
    }
    out.push_str(&text[from..]);
    used.into_iter().all(|used| used).then_some(out)
}

/// A mark that no text in `text` uses.
pub(crate) fn free_mark(text: &str) -> usize {
    let used: BTreeSet<usize> = text
        .match_indices(WORD)
        .filter_map(|(at, _)| text[at + WORD.len()..].split('-').next()?.parse().ok())
        .collect();
    (0..).find(|mark| !used.contains(mark)).unwrap_or(0)
}

#[cfg(test)]
mod tests;
