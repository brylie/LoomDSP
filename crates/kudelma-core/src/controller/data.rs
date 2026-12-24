//! Module data: one group of [`Controller`]'s methods.

use super::wavetables::{EngineValue, TableKey};
use super::*;
use crate::data::{RawData, SlotData};
use crate::descriptor::{BufferSpec, DataKind};

/// # Module data
///
/// Reading is [`Node::data`](crate::Node::data). Changes reach the engine at
/// its next buffer boundary, in every voice and stereo copy of the module at
/// once, with no recompile (`docs/design/module-data.md`).
impl Controller {
    /// Sets the data in slot `index` of `module`. Audio at another sample rate
    /// than the engine's, and audio that is not in memory, are kept in the
    /// graph and are silent in the engine ([`Self::audio_to_convert`]).
    ///
    /// # Errors
    ///
    /// Nothing changes, in the graph or in the engine, when the module or the
    /// slot does not exist, the value does not fit the slot
    /// ([`SlotData::fitted`] makes one that does), or the command
    /// queue is full.
    pub fn set_data(&mut self, module: ModuleId, index: usize, data: SlotData) -> Result<(), KudelmaError> {
        self.set_data_all(vec![(module, index, data)])
    }

    /// Sets several data slots at once. They all take effect in one buffer,
    /// and a batch with one bad entry changes nothing.
    ///
    /// # Errors
    ///
    /// As [`Self::set_data`]. The queue needs room for one command, whatever
    /// the size of the batch.
    pub fn set_data_all(&mut self, mut changes: Vec<(ModuleId, usize, SlotData)>) -> Result<(), KudelmaError> {
        for (module, index, data) in &mut changes {
            let node = self.node(*module)?;
            let spec = node.descriptor.data.get(*index).ok_or(KudelmaError::NoSuchData {
                module: *module,
                index: *index,
            })?;
            data.check(spec, *module)?;
            // One value stands for the slot's default, however it was made.
            if let Some(fitted) = data.fitted(spec) {
                *data = fitted.value;
            }
        }
        self.collect_garbage();
        // A wavetable whose levels are not built yet sends nothing: the
        // engine keeps playing the table it has (wavetables.md, rule 14).
        let values = changes
            .iter()
            .filter_map(|(module, index, data)| {
                let value = self.played(*module, *index, data)?;
                let spec = &self.graph.nodes[module].descriptor.data[*index];
                Some(EngineValue {
                    module: *module,
                    index: *index,
                    value,
                    key: TableKey::for_slot(data, spec),
                })
            })
            .collect();
        let tables = self.scale_tables_after(&changes).map(Box::new);
        self.send_engine_values(values, tables)?;
        for (module, index, data) in changes {
            let node = self.graph.nodes.get_mut(&module).expect("checked above");
            // A link's name decides its cables, so the next commit compiles
            // (ADR-0083).
            if node.descriptor.role.link().is_some() && node.data[index] != data {
                self.dirty = true;
            }
            node.data[index] = data;
            self.data_revision = self.data_revision.wrapping_add(1);
        }
        Ok(())
    }

    /// The patch's new scale tables when `changes` edit the data of the
    /// Scale and Tuning module the patch uses, and the engine already runs
    /// it. A module the engine does not hold yet brings its tables with the
    /// next schedule (scale-and-tuning.md).
    fn scale_tables_after(&self, changes: &[(ModuleId, usize, SlotData)]) -> Option<crate::ScaleTables> {
        let id = self.graph.scale_module()?;
        let node = &self.graph.nodes[&id];
        let (_, build) = node.descriptor.role.scale()?;
        if !changes.iter().any(|(module, _, _)| *module == id) || node.slot.is_none_or(|slot| self.slots.is_fresh(slot))
        {
            return None;
        }
        let mut data = node.data.clone();
        for (_, index, value) in changes.iter().filter(|(module, _, _)| *module == id) {
            data[*index] = value.clone();
        }
        Some(build(&node.params, &data))
    }

    /// How many more commands the engine's queue has room for now.
    pub fn free_commands(&self) -> usize {
        self.commands.slots()
    }

    /// The slots whose audio is at another sample rate than the engine's, and
    /// so is silent until a converted buffer is set, with the limits to
    /// convert it for. A new engine at another rate starts with every slot
    /// here, and so can an undo that brings back older audio.
    pub fn audio_to_convert(&self) -> Vec<(ModuleId, usize, BufferSpec)> {
        let rate = self.config.sample_rate;
        self.graph
            .nodes()
            .flat_map(|(id, node)| {
                let slots = node.data.iter().zip(node.descriptor.data).enumerate();
                slots.filter_map(move |(index, (data, spec))| {
                    let DataKind::Buffer(limits) = spec.kind else {
                        return None;
                    };
                    let buffer = data.buffer()?;
                    (!buffer.plays_at(&limits, rate)).then_some((id, index, limits))
                })
            })
            .collect()
    }

    /// Keeps `raw` as the patch data of module `id` that this build does not
    /// know, to be written back as it is.
    pub fn set_raw_data(&mut self, id: ModuleId, raw: BTreeMap<String, RawData>) -> Result<(), KudelmaError> {
        self.graph
            .nodes
            .get_mut(&id)
            .ok_or(KudelmaError::UnknownModule(id))?
            .raw_data = raw;
        Ok(())
    }

    /// A count that goes up with every data change. A view that draws data
    /// redraws when it moves; it says nothing about parameters or the graph.
    pub fn data_revision(&self) -> u64 {
        self.data_revision
    }
}
