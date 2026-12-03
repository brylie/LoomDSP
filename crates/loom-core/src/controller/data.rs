//! Module data: one group of [`Controller`]'s methods.

use super::*;
use crate::data::{RawData, SlotData, SlotSwap};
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
    pub fn set_data(&mut self, module: ModuleId, index: usize, data: SlotData) -> Result<(), LoomError> {
        self.set_data_all(vec![(module, index, data)])
    }

    /// Sets several data slots at once. They all take effect in one buffer,
    /// and a batch with one bad entry changes nothing.
    ///
    /// # Errors
    ///
    /// As [`Self::set_data`]. The queue needs room for one command, whatever
    /// the size of the batch.
    pub fn set_data_all(&mut self, mut changes: Vec<(ModuleId, usize, SlotData)>) -> Result<(), LoomError> {
        for (module, index, data) in &mut changes {
            let node = self.node(*module)?;
            let spec = node.descriptor.data.get(*index).ok_or(LoomError::NoSuchData {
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
        // The instances the engine already has. One still held for the next
        // commit takes its data with it, so it needs no command.
        let mut swaps = Vec::new();
        for (module, index, data) in &changes {
            let node = &self.graph.nodes[module];
            let played = data.for_engine(&node.descriptor.data[*index], self.config.sample_rate);
            let instances = node.slot.into_iter().chain(node.copy_slots.values().copied());
            swaps.extend(
                instances
                    .filter(|&slot| !self.slots.is_fresh(slot))
                    .map(|slot| SlotSwap {
                        slot,
                        index: *index,
                        data: played.clone(),
                    }),
            );
        }
        if !swaps.is_empty() {
            self.send(Command::SwapData(swaps.into_boxed_slice()))?;
        }
        for (module, index, data) in changes {
            let node = self.graph.nodes.get_mut(&module).expect("checked above");
            let played = data.for_engine(&node.descriptor.data[index], self.config.sample_rate);
            for slot in node.slot.into_iter().chain(node.copy_slots.values().copied()) {
                if let Some(fresh) = self.slots.fresh_mut(slot) {
                    fresh.data[index] = played.clone();
                }
            }
            node.data[index] = data;
            self.data_revision = self.data_revision.wrapping_add(1);
        }
        Ok(())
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

    /// The module data of `node`, as the engine plays it.
    pub(super) fn engine_data(node: &Node, sample_rate: f32) -> Box<[SlotData]> {
        let slots = node.data.iter().zip(node.descriptor.data);
        slots.map(|(data, spec)| data.for_engine(spec, sample_rate)).collect()
    }

    /// Keeps `raw` as the patch data of module `id` that this build does not
    /// know, to be written back as it is.
    pub fn set_raw_data(&mut self, id: ModuleId, raw: BTreeMap<String, RawData>) -> Result<(), LoomError> {
        self.graph
            .nodes
            .get_mut(&id)
            .ok_or(LoomError::UnknownModule(id))?
            .raw_data = raw;
        Ok(())
    }

    /// A count that goes up with every data change. A view that draws data
    /// redraws when it moves; it says nothing about parameters or the graph.
    pub fn data_revision(&self) -> u64 {
        self.data_revision
    }
}
