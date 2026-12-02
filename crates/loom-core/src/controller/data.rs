//! Module data: one group of [`Controller`]'s methods.

use super::*;
use crate::data::{SlotData, SlotSwap};

/// # Module data
///
/// Reading is [`Node::data`](crate::Node::data). Changes reach the engine at
/// its next buffer boundary, in every voice and stereo copy of the module at
/// once, with no recompile (`docs/design/module-data.md`).
impl Controller {
    /// Sets the data in slot `index` of `module`.
    ///
    /// # Errors
    ///
    /// Nothing changes, in the graph or in the engine, when the module or the
    /// slot does not exist, the value does not fit the slot, or the command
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
    pub fn set_data_all(&mut self, changes: Vec<(ModuleId, usize, SlotData)>) -> Result<(), LoomError> {
        for (module, index, data) in &changes {
            let node = self.node(*module)?;
            let spec = node.descriptor.data.get(*index).ok_or(LoomError::NoSuchData {
                module: *module,
                index: *index,
            })?;
            data.check(spec, *module, self.config.sample_rate)?;
        }
        self.collect_garbage();
        // The instances the engine already has. One still held for the next
        // commit takes its data with it, so it needs no command.
        let mut swaps = Vec::new();
        for (module, index, data) in &changes {
            let node = &self.graph.nodes[module];
            let instances = node.slot.into_iter().chain(node.copy_slots.values().copied());
            swaps.extend(
                instances
                    .filter(|&slot| !self.slots.is_fresh(slot))
                    .map(|slot| SlotSwap {
                        slot,
                        index: *index,
                        data: data.clone(),
                    }),
            );
        }
        if !swaps.is_empty() {
            self.send(Command::SwapData(swaps.into_boxed_slice()))?;
        }
        for (module, index, data) in changes {
            let node = self.graph.nodes.get_mut(&module).expect("checked above");
            for slot in node.slot.into_iter().chain(node.copy_slots.values().copied()) {
                if let Some(fresh) = self.slots.fresh_mut(slot) {
                    fresh.data[index] = data.clone();
                }
            }
            node.data[index] = data;
            self.data_revision = self.data_revision.wrapping_add(1);
        }
        Ok(())
    }

    /// A count that goes up with every data change. A view that draws data
    /// redraws when it moves; it says nothing about parameters or the graph.
    pub fn data_revision(&self) -> u64 {
        self.data_revision
    }
}
