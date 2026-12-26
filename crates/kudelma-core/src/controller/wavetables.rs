//! Wavetable levels: one group of [`Controller`]'s methods
//! (`docs/design/wavetables.md`, rules 13 to 16).

use super::*;
use crate::data::{ConvertError, Levels, SlotData, SlotSwap, Wavetable, cache_builtin};
use crate::descriptor::DataKind;
use kudelma_dsp::wavetable::builtin::Builtin;

/// What one build of levels is made from. Places whose tables have the same
/// key share one build (rule 13).
#[derive(Debug, Clone)]
pub enum TableKey {
    /// Audio in memory, cut into frames of `frame_length` samples. It holds
    /// the audio, so the key stays the same audio for as long as it lives.
    Audio {
        /// The audio.
        buffer: Arc<crate::data::Buffer>,
        /// Samples in one frame.
        frame_length: u32,
    },
    /// A built-in table.
    Builtin(Builtin),
}

/// Two keys are one build when they name the same audio, whatever its slice
/// points, in frames of the same length, or the same built-in table.
impl PartialEq for TableKey {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Audio { buffer, frame_length },
                Self::Audio {
                    buffer: other,
                    frame_length: other_length,
                },
            ) => buffer.same_source(other) && frame_length == other_length,
            (Self::Builtin(table), Self::Builtin(other)) => table == other,
            _ => false,
        }
    }
}

impl TableKey {
    /// The key of what a wavetable slot with `spec` holds. Audio that is not
    /// in memory, and an empty slot, play the slot's built-in table. Audio
    /// that states no frame length takes the slot's, which the registry
    /// makes every wavetable slot state.
    fn of(data: &SlotData, spec: &crate::DataSlotSpec) -> Self {
        match data {
            SlotData::Buffer(buffer) => Self::Audio {
                buffer: Arc::clone(buffer),
                frame_length: buffer
                    .frame_length()
                    .or_else(|| spec.buffer()?.frame_length)
                    .unwrap_or(kudelma_dsp::wavetable::levels::FRAME as u32),
            },
            SlotData::Builtin(table) => Self::Builtin(*table),
            _ => Self::Builtin(SlotData::default_table(spec)),
        }
    }

    /// The key of what a slot with `spec` holds, if it is a wavetable slot,
    /// or `None` for any other slot.
    pub fn for_slot(data: &SlotData, spec: &crate::DataSlotSpec) -> Option<Self> {
        is_wavetable(spec).then(|| Self::of(data, spec))
    }

    /// Builds the levels of this table. A built-in table is built once for
    /// the process, and later calls share that build. Slow: never on the
    /// audio thread, and `stop` is asked before each frame of audio whether
    /// to give up.
    ///
    /// # Errors
    ///
    /// Stopped, or out of memory.
    pub fn build(&self, stop: &dyn Fn() -> bool) -> Result<Arc<Levels>, ConvertError> {
        match self {
            Self::Audio { buffer, frame_length } => Levels::build(buffer, *frame_length, stop).map(Arc::new),
            Self::Builtin(table) => Ok(cache_builtin(*table)),
        }
    }
}

/// What the engine plays for one wavetable place, and the table it was made
/// from.
#[derive(Debug, Clone)]
pub(super) struct Playing {
    /// The table, or `None` when the place plays no levels yet: it was
    /// added before its built-in table was built, and plays its slot's
    /// default as it was then.
    key: Option<TableKey>,
    /// The engine value: a [`SlotData::Wavetable`], or what the slot's
    /// default was for a place with no key.
    value: SlotData,
}

/// A value to send to every instance of one module's data slot.
pub(super) struct EngineValue {
    /// The module.
    pub module: ModuleId,
    /// The data slot.
    pub index: usize,
    /// What the engine plays.
    pub value: SlotData,
    /// The table it plays, for a wavetable slot.
    pub key: Option<TableKey>,
}

/// # Wavetable levels
///
/// The graph holds a wavetable slot's table alone. Its levels are built off
/// the audio thread: [`Self::levels_to_build`] says which, [`TableKey::build`]
/// builds one, and [`Self::set_levels`] hands it to every place that plays
/// it. Until then each place plays the table it played before, or its
/// built-in table when it played none (rule 14).
impl Controller {
    /// Whether wavetable slot `index` of `module` holds a table that it does
    /// not play yet: its levels wait to be built, and the old table plays
    /// meanwhile (rule 14). False for any other slot.
    pub fn levels_wait(&self, module: ModuleId, index: usize) -> bool {
        let Some(key) = self.table_key(module, index) else {
            return false;
        };
        self.tables
            .get(&(module, index))
            .is_none_or(|playing| playing.key.as_ref() != Some(&key))
    }

    /// The table that wavetable slot `index` of `module` holds, or `None`
    /// for any other slot.
    pub fn table_key(&self, module: ModuleId, index: usize) -> Option<TableKey> {
        let node = self.graph.node(module)?;
        let (data, spec) = (node.data.get(index)?, node.descriptor.data.get(index)?);
        is_wavetable(spec).then(|| TableKey::of(data, spec))
    }

    /// The table that wavetable slot `index` of `module` plays now, with its
    /// levels: while a new table's levels wait, the one before it (rule 14).
    /// A picture of it reads what the sound reads. `None` for any other
    /// slot, and for one that plays nothing yet.
    pub fn playing_table(&self, module: ModuleId, index: usize) -> Option<&Wavetable> {
        match &self.tables.get(&(module, index))?.value {
            SlotData::Wavetable(table) => Some(table),
            _ => None,
        }
    }

    /// The tables that some wavetable slot holds and does not play yet, each
    /// once. A place is listed until the engine has its levels, so a build
    /// whose levels never reached it, as when the command queue was full, is
    /// asked for again.
    pub fn levels_to_build(&self) -> Vec<TableKey> {
        let mut keys: Vec<TableKey> = Vec::new();
        for (id, node) in self.graph.nodes() {
            for (index, (data, spec)) in node.data.iter().zip(node.descriptor.data).enumerate() {
                if !is_wavetable(spec) {
                    continue;
                }
                let key = TableKey::of(data, spec);
                if self
                    .tables
                    .get(&(id, index))
                    .is_some_and(|playing| playing.key.as_ref() == Some(&key))
                {
                    continue;
                }
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        keys
    }

    /// Plays `levels`, built from `key`, in every place that holds that
    /// table now. A place whose table changed since the build began does not
    /// hold it, so a build that a later change replaced changes nothing.
    ///
    /// # Errors
    ///
    /// Nothing changes when the command queue is full.
    pub fn set_levels(&mut self, key: &TableKey, levels: &Arc<Levels>) -> Result<(), KudelmaError> {
        let mut values = Vec::new();
        for (id, node) in self.graph.nodes() {
            for (index, (data, spec)) in node.data.iter().zip(node.descriptor.data).enumerate() {
                if !is_wavetable(spec) || TableKey::of(data, spec) != *key {
                    continue;
                }
                let table = match key {
                    TableKey::Audio { .. } => data.clone(),
                    TableKey::Builtin(table) => SlotData::Builtin(*table),
                };
                values.push(EngineValue {
                    module: id,
                    index,
                    value: SlotData::Wavetable(Arc::new(Wavetable::new(table, Arc::clone(levels)))),
                    key: Some(key.clone()),
                });
            }
        }
        self.collect_garbage();
        self.send_engine_values(values, None)
    }

    /// Builds the levels of every table that needs them, and plays them, for
    /// a host that does not run in real time, such as a render (rule 15). A
    /// table whose build fails keeps playing what it played.
    ///
    /// # Errors
    ///
    /// When the command queue is full.
    pub fn build_levels_now(&mut self) -> Result<(), KudelmaError> {
        for key in self.levels_to_build() {
            if let Ok(levels) = key.build(&|| false) {
                self.set_levels(&key, &levels)?;
            }
        }
        Ok(())
    }

    /// What the engine plays for `data` in slot `index` of `module`, or `None`
    /// for a wavetable whose levels are not built yet.
    pub(super) fn played(&self, module: ModuleId, index: usize, data: &SlotData) -> Option<SlotData> {
        let spec = &self.graph.nodes.get(&module)?.descriptor.data[index];
        if !is_wavetable(spec) {
            return Some(data.for_engine(spec, self.config.sample_rate));
        }
        match TableKey::of(data, spec) {
            TableKey::Builtin(table) => SlotData::builtin_wavetable(table),
            key => self
                .tables
                .values()
                .find(|playing| playing.key.as_ref() == Some(&key))
                .map(|playing| playing.value.clone()),
        }
    }

    /// What a new instance of `module` plays in slot `index`: its table, or
    /// while that is not built, the table the module plays now, or its
    /// built-in table.
    fn engine_value(&self, module: ModuleId, index: usize) -> SlotData {
        let node = &self.graph.nodes[&module];
        let data = &node.data[index];
        self.played(module, index, data)
            .or_else(|| self.tables.get(&(module, index)).map(|playing| playing.value.clone()))
            .unwrap_or_else(|| SlotData::played_default(&node.descriptor.data[index]))
    }

    /// The module data of `module`, as a new instance plays it. A wavetable
    /// place whose levels are built is noted as playing them.
    pub(super) fn engine_data(&mut self, module: ModuleId) -> Box<[SlotData]> {
        self.note_tables(module, true);
        let count = self.graph.nodes[&module].data.len();
        (0..count).map(|index| self.engine_value(module, index)).collect()
    }

    /// The module data of a new copy of `module`, such as a voice or a
    /// stereo side. A copy plays what the module's other instances play: a
    /// wavetable place plays the table noted for it, or its built-in table
    /// when none is noted, and is not noted again. So the place stays listed
    /// until [`Self::set_levels`] swaps every instance, and a copy never plays
    /// another table than its module (rule 14).
    pub(super) fn copy_data(&self, module: ModuleId) -> Box<[SlotData]> {
        let node = &self.graph.nodes[&module];
        let specs = node.descriptor.data.iter().enumerate();
        specs
            .map(|(index, spec)| {
                if !is_wavetable(spec) {
                    return self.engine_value(module, index);
                }
                self.tables
                    .get(&(module, index))
                    .map_or_else(|| SlotData::played_default(spec), |playing| playing.value.clone())
            })
            .collect()
    }

    /// Gives the instance of `module` that is still held for its first
    /// commit the value noted for each of its wavetable places.
    pub(super) fn play_noted_tables(&mut self, module: ModuleId) {
        let Some(slot) = self.graph.nodes[&module].slot else {
            return;
        };
        let noted: Vec<(usize, SlotData)> = self
            .tables
            .range((module, 0)..=(module, usize::MAX))
            .map(|(&(_, index), playing)| (index, playing.value.clone()))
            .collect();
        if let Some(fresh) = self.slots.fresh_mut(slot) {
            for (index, value) in noted {
                fresh.data[index] = value;
            }
        }
    }

    /// Notes what each wavetable place of `module` plays. A place whose
    /// levels are built is noted as playing them, so
    /// [`Self::levels_to_build`] does not list it. With `replace` false, a
    /// place already noted keeps its note: a new engine adds each module at
    /// its defaults before it takes the old engine's tables. A place with
    /// no levels and no note is noted with no key, as playing its slot's
    /// default as it is now, so a later copy plays that too, even once the
    /// built-in table is built.
    pub(super) fn note_tables(&mut self, module: ModuleId, replace: bool) {
        use std::collections::btree_map::Entry;
        let node = &self.graph.nodes[&module];
        let mut found = Vec::new();
        for (index, (data, spec)) in node.data.iter().zip(node.descriptor.data).enumerate() {
            let Some(key) = TableKey::for_slot(data, spec) else {
                continue;
            };
            let playing = match self.played(module, index, data) {
                Some(value) => Playing { key: Some(key), value },
                None => Playing {
                    key: None,
                    value: SlotData::played_default(spec),
                },
            };
            found.push((index, playing));
        }
        for (index, playing) in found {
            match self.tables.entry((module, index)) {
                Entry::Occupied(mut held) if replace && playing.key.is_some() => {
                    held.insert(playing);
                }
                Entry::Occupied(_) => {}
                Entry::Vacant(free) => {
                    free.insert(playing);
                }
            }
        }
    }

    /// Sends each value to every instance of its module: a swap to the ones
    /// the engine has, all in one command, and the data of the ones still
    /// waiting to be sent. A wavetable value becomes what its place plays.
    /// New scale `tables` for the patch's Scale and Tuning module go in the
    /// same command, so they change in the same buffer.
    ///
    /// # Errors
    ///
    /// Nothing changes when the command queue is full.
    pub(super) fn send_engine_values(
        &mut self,
        values: Vec<EngineValue>,
        tables: Option<Box<crate::ScaleTables>>,
    ) -> Result<(), KudelmaError> {
        let mut swaps = Vec::new();
        for value in &values {
            let node = &self.graph.nodes[&value.module];
            let instances = node.slot.into_iter().chain(node.copy_slots.values().copied());
            swaps.extend(
                instances
                    .filter(|&slot| !self.slots.is_fresh(slot))
                    .map(|slot| SlotSwap {
                        slot,
                        index: value.index,
                        data: value.value.clone(),
                    }),
            );
        }
        if !swaps.is_empty() || tables.is_some() {
            self.send(Command::SwapData {
                swaps: swaps.into_boxed_slice(),
                tables,
            })?;
        }
        for value in values {
            let node = &self.graph.nodes[&value.module];
            for slot in node.slot.into_iter().chain(node.copy_slots.values().copied()) {
                if let Some(fresh) = self.slots.fresh_mut(slot) {
                    fresh.data[value.index] = value.value.clone();
                }
            }
            if let Some(key) = value.key {
                let playing = Playing {
                    key: Some(key),
                    value: value.value,
                };
                self.tables.insert((value.module, value.index), playing);
            }
        }
        Ok(())
    }
}

/// Whether a slot with `spec` holds a wavetable.
fn is_wavetable(spec: &crate::DataSlotSpec) -> bool {
    matches!(spec.kind, DataKind::Buffer(limits) if limits.wavetable)
}
