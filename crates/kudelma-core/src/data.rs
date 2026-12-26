//! Module data: the values of data slots (ADR-0032,
//! `docs/design/module-data.md`).
//!
//! Data is built on the control thread and shared by [`Arc`]. The engine
//! holds it next to each module instance, not inside it, and lends it to the
//! module through [`PortIo`](crate::PortIo). So the module never owns data
//! that it could free on the audio thread, and every copy of a module reads
//! one allocation. A changed value is swapped in at a buffer boundary and the
//! old one goes back to the control thread to be freed.

use crate::descriptor::{DataDefault, DataKind, DataSlotSpec};
use crate::error::KudelmaError;
use crate::graph::ModuleId;
use kudelma_dsp::wavetable::builtin::Builtin;
use std::path::Path;
use std::sync::Arc;

mod buffer;
mod curve;
mod cut;
mod notes;
mod pattern;
mod scale;
mod tuning;
mod wavetable;
pub use buffer::{Buffer, Cleaned, ConvertError, Samples};
pub use curve::{Curve, CurvePoint};
pub use cut::Cut;
pub use notes::{Note, NoteEvent, NotePlayer, Notes, Playing};
pub use pattern::{Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern, Step};
pub use scale::Scale;
pub use tuning::{ImportedTuning, TuningRefused};
pub use wavetable::{Levels, Wavetable, builtin_levels, cache_builtin};

/// The value of one data slot.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum SlotData {
    /// The slot's default ([`DataSlotSpec::default`]).
    #[default]
    Empty,
    /// Audio.
    Buffer(Arc<Buffer>),
    /// Audio the patch names that is not in memory: it is still being read,
    /// or it could not be. Silent. A save writes the name back.
    File(Arc<AudioFile>),
    /// A curve.
    Curve(Arc<Curve>),
    /// Lanes of steps.
    Pattern(Arc<Pattern>),
    /// A clip of notes.
    Notes(Arc<Notes>),
    /// A built-in table, chosen in a slot with the `wavetable` option. It
    /// holds the table's name only: its levels are built apart
    /// (`docs/design/wavetables.md`, Data and types).
    Builtin(Builtin),
    /// A tuning imported from a Scala file. The engine never reads it: the
    /// Scale and Tuning module's tables carry its tuning there.
    Tuning(Arc<ImportedTuning>),
    /// A table with its levels, as the engine reads it. Never in the graph:
    /// [`crate::Controller`] makes it for the engine.
    Wavetable(Arc<Wavetable>),
    /// Text the player typed, such as a link's name. It is a label: the
    /// engine never gets it, and nothing parses or runs it.
    Text(Arc<str>),
}

/// A value made to fit a slot.
#[derive(Debug, Clone, PartialEq)]
pub struct Fitted {
    /// The value. It shares the memory of the one it was made from when that
    /// fitted as it was.
    pub value: SlotData,
    /// What did not fit.
    pub cut: Cut,
}

/// Audio a patch names by its file.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioFile {
    /// The file, relative to the patch: one folder name, `/`, one file name.
    pub file: String,
    /// The frame length the file was written with, if the slot has one.
    pub frame_length: Option<u32>,
    /// Slice points, in the file's frames.
    pub slices: Vec<usize>,
    /// What full scale in the file stands for.
    pub scale: Scale,
    /// The folder `file` is in when it is not the open patch's own, such as
    /// a library folder. Never saved.
    pub base: Option<Arc<Path>>,
}

/// Data in a patch that this build, or its module, does not know, as the
/// patch's own text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawData {
    /// The text, with nothing around it.
    pub text: String,
    /// The folder a file it names is in when that is not the open patch's
    /// own. Never saved.
    pub base: Option<Arc<Path>>,
    /// Whether this build knows the kind, and the module has no place for it.
    /// Such text is not counted as unknown data.
    pub known: bool,
}

impl SlotData {
    /// True when the slot still holds its default, which no patch writes.
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    /// The audio, when the slot holds some.
    pub fn buffer(&self) -> Option<&Arc<Buffer>> {
        match self {
            Self::Buffer(buffer) => Some(buffer),
            _ => None,
        }
    }

    /// The audio file, when its audio is not in memory.
    pub fn file(&self) -> Option<&Arc<AudioFile>> {
        match self {
            Self::File(file) => Some(file),
            _ => None,
        }
    }

    /// The imported tuning, when the slot holds one.
    pub fn tuning(&self) -> Option<&Arc<ImportedTuning>> {
        match self {
            Self::Tuning(tuning) => Some(tuning),
            _ => None,
        }
    }

    /// The text, when the slot holds some.
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// True for audio, in memory or not.
    pub fn is_audio(&self) -> bool {
        matches!(self, Self::Buffer(_) | Self::File(_))
    }

    /// This value as a slot with `spec` holds it: cut to fit, and
    /// [`SlotData::Empty`] when it is the slot's default. `None` when the slot
    /// holds another kind, or audio that does not fit. Control thread only, as
    /// it allocates.
    pub fn fitted(&self, spec: &DataSlotSpec) -> Option<Fitted> {
        let (value, cut) = match (self, spec.kind) {
            (Self::Empty, _) | (Self::Notes(_), DataKind::Notes) => (self.clone(), Cut::default()),
            (Self::File(_), DataKind::Buffer(limits)) if limits.files => (self.clone(), Cut::default()),
            (Self::Buffer(buffer), DataKind::Buffer(limits)) if buffer.misfit(&limits).is_none() => {
                (self.clone(), Cut::default())
            }
            (Self::Builtin(_), DataKind::Buffer(limits)) if limits.wavetable => (self.clone(), Cut::default()),
            // An imported tuning was checked when it was made.
            (Self::Tuning(_), DataKind::Tuning) => (self.clone(), Cut::default()),
            (Self::Curve(curve), DataKind::Curve(_)) if curve.is_short() => (
                Self::Empty,
                Cut {
                    short: true,
                    ..Cut::default()
                },
            ),
            (Self::Curve(curve), DataKind::Curve(options)) => match curve.fitted(&options) {
                Some((curve, cut)) => (Self::Curve(Arc::new(curve)), cut),
                None => (self.clone(), Cut::default()),
            },
            (Self::Text(text), DataKind::Text(limits)) => match text.char_indices().nth(limits.max_chars) {
                Some((end, _)) => (
                    Self::Text(Arc::from(&text[..end])),
                    Cut {
                        characters: text[end..].chars().count(),
                        ..Cut::default()
                    },
                ),
                None => (self.clone(), Cut::default()),
            },
            (Self::Pattern(pattern), DataKind::Pattern(limits)) if pattern.has_lanes_of(&limits) => {
                match pattern.fitted(&limits) {
                    Some((pattern, cut)) => (Self::Pattern(Arc::new(pattern)), cut),
                    None => (self.clone(), Cut::default()),
                }
            }
            _ => return None,
        };
        let value = if value == Self::default_of(spec) {
            Self::Empty
        } else {
            value
        };
        Some(Fitted { value, cut })
    }

    /// The default of a slot with `spec`, as a value. [`SlotData::Empty`] for
    /// silence. A wavetable slot's own empty value is Basic, which an empty
    /// slot plays.
    fn default_of(spec: &DataSlotSpec) -> Self {
        match (spec.default, spec.kind) {
            (DataDefault::Curve(points), _) => Self::Curve(Arc::new(Curve::new(points.to_vec(), []).0)),
            (DataDefault::MarkedCurve(points, markers), _) => {
                Self::Curve(Arc::new(Curve::new(points.to_vec(), owned_markers(markers)).0))
            }
            (DataDefault::Gates(lanes), _) => Self::Pattern(Arc::new(Pattern::gates(lanes))),
            (DataDefault::Values(lanes), _) => Self::Pattern(Arc::new(Pattern::values(lanes))),
            (DataDefault::Notes(notes), _) => Self::Notes(Arc::new(Notes::new(notes.to_vec()).0)),
            (DataDefault::Builtin(table), _) => Self::Builtin(table),
            (DataDefault::Text(text), _) => Self::Text(Arc::from(text)),
            (DataDefault::Empty, DataKind::Buffer(limits)) if limits.wavetable => Self::Builtin(Builtin::Basic),
            (DataDefault::Empty, DataKind::Curve(_)) => Self::Curve(Arc::default()),
            (DataDefault::Empty, DataKind::Pattern(_)) => Self::Pattern(Arc::default()),
            (DataDefault::Empty, DataKind::Notes) => Self::Notes(Arc::default()),
            (DataDefault::Empty, DataKind::Text(_)) => Self::Text(Arc::from("")),
            (DataDefault::Empty, DataKind::Buffer(_) | DataKind::Tuning) => Self::Empty,
        }
    }

    /// Why the default of `spec` cannot be registered, if it cannot.
    pub(crate) fn default_problem(spec: &DataSlotSpec) -> Option<&'static str> {
        let made = match spec.default {
            DataDefault::Builtin(_) if !spec.buffer().is_some_and(|limits| limits.wavetable) => {
                return Some("a built-in table is the default only of a wavetable slot");
            }
            DataDefault::Text(_) if !matches!(spec.kind, DataKind::Text(_)) => {
                return Some("a text default is the default only of a text slot");
            }
            DataDefault::Empty | DataDefault::Builtin(_) | DataDefault::Text(_) => true,
            DataDefault::Curve(points) => Curve::new(points.to_vec(), []).1.is_nothing(),
            DataDefault::MarkedCurve(points, markers) => {
                Curve::new(points.to_vec(), owned_markers(markers)).1.is_nothing()
            }
            DataDefault::Notes(notes) => Notes::new(notes.to_vec()).1.is_nothing(),
            DataDefault::Gates(lanes) => {
                let fits = |on: &&[usize]| on.iter().all(|&step| step < Pattern::MAX_STEPS);
                lanes.len() <= Pattern::MAX_LANES && lanes.iter().all(fits)
            }
            DataDefault::Values(lanes) => {
                let fits = |values: &&[f32]| {
                    values.len() <= Pattern::MAX_STEPS && values.iter().all(|value| (0.0..=1.0).contains(value))
                };
                lanes.len() <= Pattern::MAX_LANES && lanes.iter().all(fits)
            }
        };
        let fits = made
            && Self::default_of(spec)
                .fitted(spec)
                .is_some_and(|fitted| fitted.cut.is_nothing());
        (!fits).then_some("a data slot's default must fit the slot")
    }

    /// Checks that the value fits `spec`.
    pub(crate) fn check(&self, spec: &DataSlotSpec, module: ModuleId) -> Result<(), KudelmaError> {
        let reason = match (self, spec.kind) {
            (Self::Empty, _) => None,
            (Self::File(_), DataKind::Buffer(limits)) => {
                (!limits.files).then_some("the slot plays built-in tables only")
            }
            (Self::Wavetable(_), _) => Some("a table with its levels is for the engine only"),
            (Self::Buffer(buffer), DataKind::Buffer(limits)) => buffer.misfit(&limits),
            _ => match self.fitted(spec) {
                None => Some("the slot holds another kind of data"),
                Some(fitted) => (!fitted.cut.is_nothing()).then_some("it does not fit the slot"),
            },
        };
        reason.map_or(Ok(()), |reason| {
            Err(KudelmaError::DataDoesNotFit {
                module,
                slot: spec.name.to_string(),
                reason,
            })
        })
    }

    /// What an engine at `sample_rate` plays for this value: audio when it is
    /// in memory at that rate, other data of the slot's kind as it is, else the slot's
    /// default. A wavetable slot plays a table with its levels, which only
    /// [`crate::Controller`] pairs: here it gets its default.
    pub(crate) fn for_engine(&self, spec: &DataSlotSpec, sample_rate: f32) -> Self {
        match (self, spec.kind) {
            (Self::Buffer(buffer), DataKind::Buffer(limits))
                if !limits.wavetable && buffer.plays_at(&limits, sample_rate) =>
            {
                self.clone()
            }
            (Self::Curve(_), DataKind::Curve(_))
            | (Self::Pattern(_), DataKind::Pattern(_))
            | (Self::Notes(_), DataKind::Notes) => self.clone(),
            // The module reads its tuning through the scale tables, which
            // the controller builds from the graph's value.
            (Self::Tuning(_), DataKind::Tuning) => Self::Empty,
            // Text is a label: the engine never gets it.
            (Self::Text(_) | Self::Empty, DataKind::Text(_)) => Self::Empty,
            _ => Self::played_default(spec),
        }
    }

    /// What an engine plays for a slot at its default. [`SlotData::Empty`] for
    /// the kind's own empty value, which the module reads without memory. A
    /// wavetable slot plays its built-in table, or nothing while that table's
    /// levels are not built. Control thread only, as it allocates.
    pub fn played_default(spec: &DataSlotSpec) -> Self {
        match (spec.default, spec.kind) {
            (_, DataKind::Buffer(limits)) if limits.wavetable => {
                let table = Self::default_table(spec);
                Self::builtin_wavetable(table).unwrap_or(Self::Empty)
            }
            // Text is a label: the engine never gets it.
            (_, DataKind::Text(_)) => Self::Empty,
            (DataDefault::Empty, _) => Self::Empty,
            _ => Self::default_of(spec),
        }
    }

    /// The built-in table a wavetable slot holds at its default.
    pub(crate) fn default_table(spec: &DataSlotSpec) -> Builtin {
        match spec.default {
            DataDefault::Builtin(table) => table,
            _ => Builtin::Basic,
        }
    }

    /// What the engine plays for built-in `table`, once its levels are built.
    /// Control thread only, as it allocates.
    pub(crate) fn builtin_wavetable(table: Builtin) -> Option<Self> {
        let levels = builtin_levels(table)?;
        Some(Self::Wavetable(Arc::new(Wavetable::new(Self::Builtin(table), levels))))
    }
}

/// A default curve's markers as a curve takes them. Control thread only, as
/// it allocates.
fn owned_markers(markers: &[(&str, usize)]) -> Vec<(String, usize)> {
    markers.iter().map(|&(name, point)| (name.to_string(), point)).collect()
}

/// One slot of one engine instance, to change. The engine swaps the value in
/// place, so the same allocation carries the old values back.
#[derive(Debug)]
pub(crate) struct SlotSwap {
    /// The engine slot of the instance.
    pub slot: usize,
    /// The data slot's index in the module's descriptor.
    pub index: usize,
    /// The new value, then the old one.
    pub data: SlotData,
}

#[cfg(test)]
mod tests;
