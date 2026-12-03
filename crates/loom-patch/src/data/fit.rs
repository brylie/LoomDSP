//! Cutting the data of a patch to the slots it is in, and what the player is
//! told about it (`docs/design/module-data.md`, In the patch file).

use super::{DataPlace, PatchData, name};
use crate::{Patch, PatchModule};
use loom_core::{ChordRoot, ChordShape, Cut, DataKind, DataSlotSpec, Lane, Registry, SlotData};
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
    /// The slot has no place for it, so it is kept as text.
    NotShown {
        /// The slot holds audio.
        audio: bool,
    },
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
            Problem::Chords(1) => f.write_str(": 1 chord is not known to this version and makes no sound"),
            Problem::Chords(count) => write!(f, ": {count} chords are not known to this version and make no sound"),
            Problem::NotShown { audio: false } => {
                f.write_str(": this version cannot show it, and drawing here replaces it")
            }
            Problem::NotShown { audio: true } => {
                f.write_str(": this version cannot read it, and loading audio here replaces it")
            }
        }
    }
}

/// How many chords in `value` this build does not know.
fn unknown_chords(value: &SlotData) -> usize {
    let SlotData::Pattern(pattern) = value else { return 0 };
    let chords = pattern.lanes().iter().flat_map(|lane| match lane {
        Lane::Chords(chords) => &chords[..],
        Lane::Steps(_) => &[],
    });
    let unknown = chords
        .flatten()
        .filter(|chord| matches!(chord.root, ChordRoot::Unknown(_)) || matches!(chord.shape, ChordShape::Unknown(_)));
    unknown.count()
}

/// Cuts one entry to its slot, `spec` when the module has it, and says what is
/// the matter with it.
fn fit(entry: &mut PatchData, spec: Option<&DataSlotSpec>) -> Option<Problem> {
    if let PatchData::Inline(inline) = entry {
        let cut = match spec.and_then(|spec| inline.value.fitted(spec)) {
            Some(fitted) => {
                let cut = std::mem::take(&mut inline.cut) + fitted.cut;
                if fitted.value.is_empty() {
                    // The default, which no file holds.
                    inline.saved = false;
                } else {
                    inline.value = fitted.value;
                }
                inline.text = None;
                if cut.is_nothing() {
                    let chords = unknown_chords(&inline.value);
                    return (chords > 0).then_some(Problem::Chords(chords));
                }
                cut
            }
            // Text that is too long to keep is written as what was read of it.
            None if inline.text.is_none() => std::mem::take(&mut inline.cut),
            None => Cut::default(),
        };
        if !cut.is_nothing() {
            return Some(Problem::Cut(cut));
        }
    }
    let spec = spec?;
    let kept = !matches!(entry, PatchData::Refused(_)) && entry.slot_value(spec).is_none();
    kept.then_some(Problem::NotShown {
        audio: matches!(spec.kind, DataKind::Buffer(_)),
    })
}

impl Patch {
    /// Cuts each entry to what its slot holds, and says which lost something, or
    /// cannot be shown. What a slot has no place for, and what a module this build
    /// does not have holds, stays as it is. The ones that lost something come first.
    pub fn fit_data(&mut self, registry: &Registry) -> Vec<DataIssue> {
        if !self.has_data() {
            return Vec::new();
        }
        let mut found: Vec<(Option<String>, DataIssue)> = Vec::new();
        self.each_data(|place, module, entry| {
            let kind = place.held.as_ref().unwrap_or(&module.kind);
            let descriptor = registry.resolve(kind).ok();
            let spec = descriptor.and_then(|descriptor| Some(&descriptor.data[descriptor.data_index(&place.slot)?]));
            let Some(problem) = fit(entry, spec.filter(|spec| spec.saved)) else {
                return;
            };
            let issue = DataIssue {
                module: shown_module(place, module, descriptor.map(|descriptor| descriptor.name)),
                slot: spec.map_or(&*place.slot, |spec| spec.label).to_string(),
                sub_patch: None,
                problem,
            };
            found.push((place.definition.clone(), issue));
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
