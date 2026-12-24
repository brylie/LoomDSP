//! How much audio the undo history may keep in memory (undo.md, Memory).
//!
//! The history and the patch share their audio, so what counts is the audio
//! that only the history holds, each block of memory once. The table of it is
//! made from the steps each time, so a step that holds the same audio on both
//! sides, or 30 steps that hold it, count it once.

use super::{History, ModuleState, Pair, Step};
use kudelma_core::{AudioFile, Buffer, BufferSpec, Graph, ModuleDescriptor, ModuleId, RawData, Registry, SlotData};
use kudelma_host_desktop::audio_file::MB;
use kudelma_host_desktop::audio_folder::audio_limits;
use kudelma_patch::Hierarchy;
use kudelma_patch::data::{DataPlace, PatchData};
use kudelma_patch::hierarchy::HeldEntry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The most audio, in bytes, that only the history holds.
pub const AUDIO_LIMIT: usize = 256 * MB as usize;

/// A file with the audio of a buffer: the folder its patch is in, and its name
/// in that patch.
pub type FileOf<'a> = &'a dyn Fn(&Buffer) -> Option<(Arc<Path>, String)>;

/// How many bytes of encoded audio are held for a buffer.
pub type EncodedSize<'a> = &'a dyn Fn(&Buffer) -> usize;

/// The places of the held parts that have an audio, by its identity.
pub type HeldPlaces = BTreeMap<usize, BTreeSet<String>>;

/// The audio that the parts held in a patch have, with their places.
pub fn held_places(hierarchy: &Hierarchy) -> HeldPlaces {
    let mut places = HeldPlaces::new();
    hierarchy.clone().each_held_data(&mut |at, entry| {
        if let PatchData::Buffer(held) = entry
            && let Some(audio) = &held.audio
        {
            places.entry(audio.source_id()).or_default().insert(at.id.clone());
        }
    });
    places
}

/// What a step lost when audio was dropped for memory and no file has it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Lost {
    /// Undo would need it.
    undo: Option<Need>,
    /// Redo would need it.
    redo: Option<Need>,
}

/// What a step needs the audio for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    /// To change what a module plays.
    Change,
    /// For a module that comes back without it.
    Return,
}

/// Gets each data entry of a patch, where it is, and the limits of its slot.
type EachEntry<'a> = &'a mut dyn FnMut(&DataPlace, &PatchData, Option<&BufferSpec>);

/// Calls `visit` with each data entry of the module `id`, which has this `data` and
/// the `raw` data that this build does not know. A module that no patch has, such as
/// a fade, has none.
fn each_entry_of<'a>(
    hierarchy: &Hierarchy,
    id: ModuleId,
    descriptor: &ModuleDescriptor,
    data: impl Iterator<Item = &'a SlotData>,
    raw: &BTreeMap<String, RawData>,
    visit: EachEntry<'_>,
) {
    for (spec, value) in descriptor.data.iter().zip(data) {
        if let Some(entry) = PatchData::from_slot(value, spec)
            && let Some(place) = hierarchy.data_place(id, spec.name)
        {
            visit(&place, &entry, spec.buffer());
        }
    }
    for (slot, raw) in raw {
        if let Some(place) = hierarchy.data_place(id, slot) {
            visit(&place, &PatchData::from_raw(raw), None);
        }
    }
}

/// Calls `visit` with each data slot of a module.
fn each_slot(
    state: &mut ModuleState,
    mut visit: impl FnMut(&'static ModuleDescriptor, usize, &mut SlotData, &mut BTreeSet<usize>),
) {
    for (index, value) in state.data.iter_mut().enumerate() {
        visit(state.descriptor, index, value, &mut state.dropped);
    }
}

/// Both sides of a pair, where there is one.
fn both<T>(pair: &mut Pair<T>) -> impl Iterator<Item = &mut T> {
    pair.0.iter_mut().chain(pair.1.iter_mut())
}

impl Step {
    /// Lets go of what was made of the step's audio for a rate, and notes the audio it
    /// holds, once it is complete.
    pub(super) fn note_audio(&mut self) {
        self.each_buffer(&mut |buffer| {
            if buffer.is_converted() {
                *buffer = Arc::new(buffer.unconverted());
            }
        });
        let mut audio: Vec<Arc<Buffer>> = Vec::new();
        self.each_buffer(&mut |buffer| {
            if !audio.contains(buffer) {
                audio.push(Arc::clone(buffer));
            }
        });
        self.audio = audio;
    }

    /// Calls `visit` with all the audio the step holds, on both sides.
    fn each_buffer(&mut self, visit: &mut dyn FnMut(&mut Arc<Buffer>)) {
        for pair in self.modules.values_mut() {
            for state in both(pair) {
                each_slot(state, |_, _, value, _| {
                    if let SlotData::Buffer(buffer) = value {
                        visit(buffer);
                    }
                });
            }
        }
        if let Some((before, after)) = &mut self.hierarchy {
            for side in [before, after] {
                side.each_held_data(&mut |_, entry| {
                    if let PatchData::Buffer(held) = entry
                        && let Some(buffer) = &mut held.audio
                    {
                        visit(buffer);
                    }
                });
            }
        }
    }

    /// True when the step holds audio in memory.
    pub fn holds_audio(&self) -> bool {
        !self.audio.is_empty()
    }

    /// True when the step holds audio, or names a file with some.
    pub fn has_audio(&mut self) -> bool {
        let mut names = false;
        self.each_file(&mut |_, _| names = true);
        names || self.holds_audio()
    }

    /// Gives the held parts of the side the step goes to the audio that `hierarchy` has
    /// in the same places now, as it is converted there.
    pub fn keep_held(&mut self, forward: bool, hierarchy: &Hierarchy) {
        let Some((before, after)) = &mut self.hierarchy else {
            return;
        };
        let mut held = BTreeMap::new();
        hierarchy.each_held_entry(&mut |at, entry| {
            if let PatchData::Buffer(buffer) = entry
                && let Some(audio) = buffer.audio.as_ref().filter(|audio| audio.is_converted())
            {
                held.insert(at.id.clone(), Arc::clone(audio));
            }
        });
        if held.is_empty() {
            return;
        }
        let side = if forward { after } else { before };
        side.each_held_data(&mut |at, entry| {
            if let PatchData::Buffer(buffer) = entry
                && let Some(now) = held.get(&at.id)
                && buffer.audio.as_ref() == Some(now)
            {
                buffer.audio = Some(Arc::clone(now));
            }
        });
    }

    /// Calls `visit` with each data entry of the patch as the step will leave it,
    /// with where it is and the limits of its slot, when that is for audio and this
    /// build knows it. `graph` and `hierarchy` are the patch now. This is what
    /// [`super::apply_fills`], [`super::apply_removals`], and [`super::apply_rest`]
    /// do to it.
    pub fn each_entry_after(
        &self,
        forward: bool,
        graph: &Graph,
        hierarchy: &Hierarchy,
        registry: &Registry,
        visit: EachEntry<'_>,
    ) {
        let swapped = super::swapped_ids(self, forward);
        let after = match &self.hierarchy {
            Some((old, new)) => if forward { new } else { old }.clone(),
            None => hierarchy.clone(),
        };
        // Stack copies follow their first copy and are no place of their own.
        let mut skip = hierarchy.undo_skip_ids();
        skip.extend(after.undo_skip_ids());
        for (id, node) in graph.nodes().filter(|(id, _)| !skip.contains(id)) {
            let (have, want) = match self.modules.get(&id.0) {
                Some(pair) => super::sides(pair, forward),
                None => (&None, &None),
            };
            if have.is_some() && want.is_none() {
                continue;
            }
            let live = super::data_of(node);
            // A slot the step does not change stays as it is.
            let value = |index: usize| match (have, want) {
                (Some(have), Some(want)) if !swapped.contains(&id.0) && !want.changes_data(have, index) => &live[index],
                (_, Some(want)) => want.data.get(index).unwrap_or(&live[index]),
                (_, None) => &live[index],
            };
            let data = (0..live.len()).map(value);
            let raw = want.as_ref().map_or(&node.raw_data, |want| &want.raw_data);
            each_entry_of(&after, id, node.descriptor, data, raw, visit);
        }
        // The modules that come back.
        for (&id, pair) in &self.modules {
            let id = ModuleId(id);
            if graph.node(id).is_none()
                && let (_, Some(want)) = super::sides(pair, forward)
            {
                each_entry_of(&after, id, want.descriptor, want.data.iter(), &want.raw_data, visit);
            }
        }
        after.each_held_entry(&mut |HeldEntry { place, kind, .. }, entry| {
            visit(place, entry, audio_limits(registry, kind, &place.slot));
        });
    }

    /// Takes `audio` out of the step. `file` is where it still is on disk, if
    /// anywhere: then the step names it, and it loads again when it is needed.
    /// A held part at a place in `keep` keeps it.
    fn drop_audio(&mut self, audio: &Buffer, file: Option<&(Arc<Path>, String)>, keep: Option<&BTreeSet<String>>) {
        let held_in = |value: &SlotData| {
            let buffer = value.buffer().filter(|buffer| buffer.same_source(audio));
            buffer.map(Arc::clone)
        };
        let is_it = |value: Option<&SlotData>| value.and_then(held_in).is_some();
        let mut lost = Lost::default();
        for pair in self.modules.values_mut() {
            let slots = |state: &Option<ModuleState>| -> BTreeSet<usize> {
                let state = state.as_ref();
                let count = state.map_or(0, |state| state.data.len());
                (0..count)
                    .filter(|&index| is_it(state.and_then(|state| state.data.get(index))))
                    .collect()
            };
            let (before, after) = (slots(&pair.0), slots(&pair.1));
            if before.difference(&after).next().is_some() {
                lost.undo = Some(if pair.1.is_some() { Need::Change } else { Need::Return });
            }
            if after.difference(&before).next().is_some() {
                lost.redo = Some(if pair.0.is_some() { Need::Change } else { Need::Return });
            }
            for state in both(pair) {
                each_slot(state, |descriptor, index, value, dropped| {
                    let Some(held) = held_in(value) else { return };
                    let Some(limits) = descriptor.data[index].buffer() else {
                        return;
                    };
                    *value = match file {
                        Some((base, file)) => SlotData::File(Arc::new(AudioFile {
                            file: file.clone(),
                            // Its own, as its slices: one load may be cut in
                            // several ways.
                            frame_length: held.frame_length().or(limits.frame_length),
                            slices: held.source_slices().to_vec(),
                            scale: audio.source().scale(),
                            base: Some(Arc::clone(base)),
                        })),
                        None => {
                            dropped.insert(index);
                            SlotData::Empty
                        }
                    };
                });
            }
        }
        if let Some((before, after)) = &mut self.hierarchy {
            let mut places = [BTreeSet::new(), BTreeSet::new()];
            for (side, places) in [before, after].into_iter().zip(&mut places) {
                side.each_held_data(&mut |at, entry| {
                    let PatchData::Buffer(held) = entry else { return };
                    if !held.audio.as_ref().is_some_and(|buffer| buffer.same_source(audio))
                        || keep.is_some_and(|keep| keep.contains(&at.id))
                    {
                        return;
                    }
                    places.insert(at.id.clone());
                    held.take_audio();
                    if let Some((base, file)) = file {
                        entry.set_file_in(Arc::clone(base), file);
                    }
                });
            }
            let [before, after] = places;
            if !before.is_subset(&after) {
                lost.undo.get_or_insert(Need::Return);
            }
            if !after.is_subset(&before) {
                lost.redo.get_or_insert(Need::Return);
            }
        }
        self.audio.retain(|held| !held.same_source(audio));
        if file.is_none() {
            self.lost.undo = self.lost.undo.or(lost.undo);
            self.lost.redo = self.lost.redo.or(lost.redo);
        }
    }

    /// Takes `audio` out of the step because the patch has no room for it.
    /// `held` is the audio that the parts held in the patch have: they keep it. The step says nothing of
    /// memory then, as [`Self::lost_text`] does of audio dropped for it.
    pub fn leave_out(&mut self, audio: &Buffer, held: &HeldPlaces) {
        let lost = self.lost;
        self.drop_audio(audio, None, held.get(&audio.source_id()));
        self.lost = lost;
        self.note_audio();
    }

    /// Why going over the step does not bring everything back, as the status
    /// line and the hover text say it.
    pub fn lost_text(&self, forward: bool) -> Option<String> {
        let (need, verb, done) = if forward {
            (self.lost.redo?, "redoing", "redone")
        } else {
            (self.lost.undo?, "undoing", "undone")
        };
        let name = &self.name;
        Some(match need {
            Need::Change => format!("Undo memory is full: \"{name}\" can no longer be {done}"),
            Need::Return => format!("Undo memory is full: {verb} \"{name}\" will not bring back its audio"),
        })
    }

    /// The audio files the step names, on both sides.
    fn each_file(&mut self, visit: &mut dyn FnMut(&Path, &str)) {
        for pair in self.modules.values_mut() {
            for state in both(pair) {
                for file in state.data.iter().filter_map(SlotData::file) {
                    if let Some(base) = &file.base {
                        visit(base, &file.file);
                    }
                }
                for raw in state.raw_data.values() {
                    if let Some((file, Some(base))) = PatchData::from_raw(raw).file() {
                        visit(&base, &file);
                    }
                }
            }
        }
        if let Some((before, after)) = &mut self.hierarchy {
            for side in [before, after] {
                side.each_held_data(&mut |_, entry| {
                    if let Some((file, Some(base))) = entry.file() {
                        visit(&base, &file);
                    }
                });
            }
        }
    }
}

impl History {
    /// Counts the changes to the steps and the position, so the audio is
    /// looked at again only when it may have changed.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// Calls `visit` with all the audio of all steps.
    #[cfg(test)]
    pub fn each_audio(&mut self, visit: &mut dyn FnMut(&Arc<Buffer>)) {
        for step in &mut self.steps {
            step.each_buffer(&mut |buffer| visit(buffer));
        }
    }

    /// True when a step holds audio.
    pub fn holds_audio(&self) -> bool {
        self.steps.iter().any(|step| !step.audio.is_empty())
    }

    /// Drops audio from the steps until what only they hold is at most
    /// `limit` bytes. `live` is the audio of the patch, `encoded` says how much
    /// each buffer's encoded bytes add, and `file_of` finds the file that has a
    /// buffer's audio. The audio last needed longest ago goes
    /// first, and that of the newest step with audio stays whatever its size.
    /// Returns what to say of the steps that lost something.
    pub fn limit_audio(
        &mut self,
        live: &[Arc<Buffer>],
        limit: usize,
        encoded: EncodedSize<'_>,
        file_of: FileOf<'_>,
    ) -> Vec<String> {
        let mut texts = Vec::new();
        while let Some(audio) = self.over(live, limit, encoded) {
            let file = file_of(&audio);
            for (index, step) in self.steps.iter_mut().enumerate() {
                if step.audio.iter().any(|held| held.same_source(&audio)) {
                    let forward = index >= self.position;
                    let before = step.lost_text(forward);
                    step.drop_audio(&audio, file.as_ref(), None);
                    let after = step.lost_text(forward);
                    if after != before {
                        texts.extend(after);
                    }
                }
            }
        }
        texts
    }

    /// The audio to drop next, if the steps hold more than `limit` bytes that
    /// `live` does not.
    fn over(&self, live: &[Arc<Buffer>], limit: usize, encoded: EncodedSize<'_>) -> Option<Arc<Buffer>> {
        let sources: BTreeSet<usize> = live.iter().map(|buffer| buffer.source_id()).collect();
        let live: BTreeSet<usize> = live.iter().flat_map(|b| b.blocks()).map(|(id, _)| id).collect();
        let only_here = |buffer: &Buffer| buffer.blocks().any(|(id, _)| !live.contains(&id));
        let mut blocks = BTreeMap::new();
        // Each load that only the history holds, with the last step it is in.
        let mut last: BTreeMap<usize, (usize, &Arc<Buffer>)> = BTreeMap::new();
        for (index, step) in self.steps.iter().enumerate() {
            for buffer in step.audio.iter().filter(|buffer| only_here(buffer)) {
                blocks.extend(buffer.blocks().filter(|(id, _)| !live.contains(id)));
                last.insert(buffer.source_id(), (index, buffer));
            }
        }
        // A load that is live has its bytes there, though an old copy for another
        // rate is only here.
        let lone = last.iter().filter(|(source, _)| !sources.contains(source));
        let bytes: usize = lone.map(|(_, (_, buffer))| encoded(buffer)).sum();
        if blocks.values().sum::<usize>() + bytes <= limit {
            return None;
        }
        let newest = last.values().map(|(index, _)| *index).max()?;
        let oldest = last.values().min_by_key(|(index, _)| *index)?;
        (oldest.0 != newest).then(|| Arc::clone(oldest.1))
    }

    /// The audio that the steps hold in memory.
    pub fn audio(&self) -> impl Iterator<Item = &Arc<Buffer>> {
        self.steps.iter().flat_map(|step| &step.audio)
    }

    /// The audio files the steps name: a save leaves them in place, so a later
    /// undo finds them.
    pub fn audio_files(&mut self) -> BTreeSet<PathBuf> {
        let mut files = BTreeSet::new();
        for step in &mut self.steps {
            step.each_file(&mut |base, file| {
                files.insert(base.join(file));
            });
        }
        files
    }
}
