//! Cutting the data of a patch to the slots it is in, and what the player is
//! told about it (`docs/design/module-data.md`, In the patch file).

#![expect(
    clippy::disallowed_methods,
    reason = "edge: kudelma-patch works on the names a patch file saves (ADR-0080)"
)]

use super::{DataPlace, PatchData, name};
use crate::{Patch, PatchModule};
use kudelma_core::{Cut, DataKind, DataSlotSpec, Lane, Registry, SlotData};
use std::fmt;

/// What one slot did not get as the file has it.
#[derive(Debug, Clone, PartialEq)]
pub struct DataIssue {
    /// The module, as the player knows it.
    module: String,
    /// The slot's label, or its name when the module does not have it.
    slot: String,
    /// The sub-patch it is in, if it is in one.
    sub_patch: Option<String>,
    /// What is the matter.
    problem: Problem,
}

/// What is the matter with the data of a slot.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Problem {
    /// It had more than the slot holds.
    Cut(Cut),
    /// So many of its chords are unknown.
    Chords(usize),
    /// Its audio states a scale that audio cannot have.
    Scale,
    /// The slot has no place for it, so it is kept as text.
    NotShown {
        /// The slot holds audio.
        audio: bool,
    },
    /// It names an audio file, and the slot holds built-in tables only, so it
    /// is kept as text (`docs/design/module-data.md`, Built-in tables only).
    NoFiles,
}

impl DataIssue {
    /// Whether something was cut.
    pub fn is_cut(&self) -> bool {
        matches!(self.problem, Problem::Cut(_))
    }
}

/// `Envelope "Shape" in sub-patch "Voice": 3 steps were left out`.
impl fmt::Display for DataIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = name::shown;
        write!(f, "{} \"{}\"", shown(&self.module), shown(&self.slot))?;
        if let Some(sub_patch) = &self.sub_patch {
            write!(f, " in sub-patch \"{}\"", shown(sub_patch))?;
        }
        match self.problem {
            Problem::Cut(cut) => write!(f, ": {cut}"),
            Problem::Chords(1) => {
                f.write_str(": 1 chord is not known to this version and is played as a Continue step")
            }
            Problem::Chords(count) => write!(
                f,
                ": {count} chords are not known to this version and are played as Continue steps"
            ),
            Problem::Scale => f.write_str(": the scale of its audio is not valid, so it plays at scale 1"),
            Problem::NotShown { audio: false } => {
                f.write_str(": this version cannot show it, and drawing here replaces it")
            }
            Problem::NotShown { audio: true } => {
                f.write_str(": this version cannot read it, and loading audio here replaces it")
            }
            Problem::NoFiles => f.write_str(
                ": this version loads no audio file here until audio files can state their rights. \
                 It plays its built-in table, and saving keeps the file's name",
            ),
        }
    }
}

/// Most memory for the values of a patch, in bytes. Past it a value is kept as
/// its text, and read again by the module that plays it.
const MAX_VALUES: usize = 64 << 20;

/// How many chords in `value` this build does not know.
fn unknown_chords(value: &SlotData) -> usize {
    let SlotData::Pattern(pattern) = value else { return 0 };
    let chords = pattern.lanes().iter().flat_map(|lane| match lane {
        Lane::Chords(chords) => &chords[..],
        Lane::Steps(_) => &[],
    });
    chords.flatten().filter(|entry| entry.is_unknown()).count()
}

/// Cuts one entry to its slot, `spec` when the module has it, and says what is
/// the matter with it: that some is left out, and then what is there and not
/// known.
fn fit(entry: &mut PatchData, spec: Option<&DataSlotSpec>, room: &mut usize) -> [Option<Problem>; 2] {
    if let PatchData::Inline(inline) = entry {
        if !inline.saved {
            // Cut to the default before, or of a slot that no patch saves.
            return [None; 2];
        }
        let fitted = spec.and_then(|spec| {
            let (value, cut) = inline.value_and_cut();
            Some((value.fitted(spec)?, cut))
        });
        let cut = match fitted {
            Some((fitted, cut)) => {
                let cut = cut + fitted.cut;
                let chords = unknown_chords(&fitted.value);
                if fitted.value.is_empty() {
                    // The default, which no file holds.
                    inline.saved = false;
                    inline.forget_text();
                    inline.take_cut();
                } else {
                    inline.set(fitted.value, room);
                }
                return [
                    (!cut.is_nothing()).then_some(Problem::Cut(cut)),
                    (chords > 0).then_some(Problem::Chords(chords)),
                ];
            }
            // Text that is too long to keep is written as what was read of it.
            None => inline.take_cut(),
        };
        if !cut.is_nothing() {
            return [Some(Problem::Cut(cut)), None];
        }
    }
    let not_shown = spec.and_then(|spec| {
        let kept = !matches!(entry, PatchData::Refused(_)) && entry.slot_value(spec).is_none();
        let no_files = spec.buffer().is_some_and(|limits| !limits.files)
            && matches!(entry, PatchData::Buffer(buffer) if !buffer.file.is_empty() || buffer.audio.is_some());
        kept.then_some(if no_files {
            Problem::NoFiles
        } else {
            Problem::NotShown {
                audio: matches!(spec.kind, DataKind::Buffer(_)),
            }
        })
    });
    // Said once.
    let bad_scale = match entry {
        PatchData::Buffer(buffer) => std::mem::take(&mut buffer.bad_scale),
        _ => false,
    };
    [not_shown.or(bad_scale.then_some(Problem::Scale)), None]
}

impl Patch {
    /// Cuts each entry to what its slot holds, and says which lost something, or
    /// cannot be shown. What a slot has no place for, and what a module this build
    /// does not have holds, stays as it is. The ones that lost something come first.
    pub fn fit_data(&mut self, registry: &Registry) -> Vec<DataIssue> {
        self.fit_data_within(registry, MAX_VALUES)
    }

    /// Does what [`Patch::fit_data`] does, with `room` bytes for values.
    pub(super) fn fit_data_within(&mut self, registry: &Registry, mut room: usize) -> Vec<DataIssue> {
        if !self.has_data() {
            return Vec::new();
        }
        let mut found: Vec<(Option<String>, DataIssue)> = Vec::new();
        self.each_data(|place, module, entry| {
            let kind = place.held.as_ref().unwrap_or(&module.kind);
            let descriptor = registry.resolve(kind).ok();
            let spec = descriptor.and_then(|descriptor| Some(&descriptor.data[descriptor.data_index(&place.slot)?]));
            let problems = fit(entry, spec.filter(|spec| spec.saved), &mut room);
            found.extend(problems.into_iter().flatten().map(|problem| {
                let issue = DataIssue {
                    module: shown_module(place, module, descriptor.map(|descriptor| descriptor.name)),
                    slot: spec.map_or(&*place.slot, |spec| spec.label).to_string(),
                    sub_patch: None,
                    problem,
                };
                (place.definition.clone(), issue)
            }));
        });
        // Stable, so each group stays in the order of the file.
        found.sort_by_key(|(_, issue)| !issue.is_cut());
        let name = |key: &String| Some(self.subpatches.get(key)?.metadata.name.clone());
        let in_place = |(key, issue): (Option<String>, DataIssue)| DataIssue {
            sub_patch: key.as_ref().and_then(name),
            ..issue
        };
        found.into_iter().map(in_place).collect()
    }
}

/// The module that `place` is in, as the player knows it: by the label it was
/// given, or by the name of its kind.
fn shown_module(place: &DataPlace, module: &PatchModule, name: Option<&str>) -> String {
    let label = module.label.as_ref().filter(|_| place.held.is_none());
    let kind = place.held.as_ref().unwrap_or(&module.kind);
    label.map_or(name.unwrap_or(kind), |label| label).to_string()
}
