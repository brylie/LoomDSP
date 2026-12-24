//! Modules: one group of [`Controller`]'s methods.

use super::*;

impl EngineParts {
    /// Installs the initial graph while both halves still belong to the caller.
    /// Modules and their voice and stereo copies travel through the normal queue
    /// in batches. No audio is rendered and the transport stays at its start.
    ///
    /// # Errors
    ///
    /// Returns the error if the graph exceeds the slot limit or cannot be committed.
    pub fn commit_initial(&mut self) -> Result<(), KudelmaError> {
        let next = &mut self.controller;
        if next.config.command_capacity == 0 {
            return Err(KudelmaError::QueueFull);
        }
        let copies = next.copy_plan().starting;
        if next.slots.free_count() < copies.len() {
            return Err(KudelmaError::TooManyModules(next.config.max_modules));
        }
        for (id, key) in copies {
            let (slot, fresh) = next.fresh_copy(id, key);
            next.slots.hold(slot, fresh);
        }
        while next.slots.waiting() > 0 {
            self.engine.apply_pending();
            next.send_waiting_modules(next.commands.slots());
        }
        self.engine.apply_pending();
        next.commit()?;
        self.engine.apply_pending();
        Ok(())
    }
}

/// # Modules
///
/// Adding and removing modules. A new module is held until the next
/// [`commit`](Controller::commit), so the values set before it are its first values.
impl Controller {
    /// The patch's Transport module ([`TRANSPORT_MODULE`](crate::TRANSPORT_MODULE)),
    /// if it has one.
    pub fn transport_module(&self) -> Option<ModuleId> {
        self.graph
            .nodes
            .iter()
            .find(|(_, node)| node.descriptor.role.is_transport())
            .map(|(&id, _)| id)
    }

    /// Starts a new engine with the same edited graph at another configuration.
    /// Module, assignment, and mapping IDs are kept. Module state starts
    /// fresh, transient parameters return to their defaults, and the
    /// transport starts at beat zero. External MIDI and probes are attached
    /// by the caller to the new engine.
    ///
    /// # Errors
    ///
    /// Returns the error if the new engine cannot hold or commit the graph.
    /// The original controller and its engine remain usable.
    pub fn rebuild(&self, config: EngineConfig) -> Result<EngineParts, KudelmaError> {
        let mut parts = self.stage_rebuild(config)?;
        parts.commit_initial()?;
        Ok(parts)
    }

    /// Copies the edited graph into a fresh controller with a silent engine.
    /// Call [`EngineParts::commit_initial`] to start the graph. An idle editor
    /// can keep both halves to correct edits that the first commit refuses.
    /// IDs and initial values follow [`Self::rebuild`].
    ///
    /// # Errors
    ///
    /// Returns the error if the new configuration cannot hold the base modules
    /// or their transport settings.
    pub fn stage_rebuild(&self, config: EngineConfig) -> Result<EngineParts, KudelmaError> {
        let mut parts = create_engine(self.registry.clone(), config);
        let next = &mut parts.controller;
        // The levels are the same at every rate: none is built again (rule 16).
        next.tables.clone_from(&self.tables);
        for (id, node) in self.graph.nodes() {
            next.add_descriptor(id, node.descriptor)?;
            let rebuilt = next.graph.nodes.get_mut(&id).expect("module was just added");
            rebuilt.unknown.clone_from(&node.unknown);
            rebuilt.label.clone_from(&node.label);
            rebuilt.ranges.clone_from(&node.ranges);
            rebuilt.limits.clone_from(&node.limits);
            rebuilt.params = node.descriptor.saved_values(&node.params);
            rebuilt.data.clone_from(&node.data);
            rebuilt.raw_data.clone_from(&node.raw_data);
            let data = next.engine_data(id);
            let rebuilt = &next.graph.nodes[&id];
            if let Some(fresh) = rebuilt.slot.and_then(|slot| next.slots.fresh_mut(slot)) {
                for (index, &value) in rebuilt.params.iter().enumerate() {
                    fresh.module.set_param(index, value);
                }
                fresh.data = data;
            }
        }
        next.graph.cables.clone_from(&self.graph.cables);
        next.graph.assignments.clone_from(&self.graph.assignments);
        next.graph.midi_mappings.clone_from(&self.graph.midi_mappings);
        // Pickup starts waiting in a fresh engine, as it does on patch load.
        for mapping in next.graph.midi_mappings.values_mut() {
            mapping.learned = false;
        }
        next.graph.midi_followers.clone_from(&self.graph.midi_followers);
        next.next_id = self.next_id;
        next.next_assignment = self.next_assignment;
        next.midi.keep_mapping_ids(&self.midi);
        let transport = self.transport();
        next.set_tempo(transport.tempo)?;
        parts.engine.apply_pending();
        next.set_time_signature(transport.time_signature)?;
        parts.engine.apply_pending();
        next.set_running(transport.running)?;
        parts.engine.apply_pending();

        Ok(parts)
    }

    /// Adds a module of type `descriptor`, which must be the descriptor this
    /// controller's registry holds under its ID (ADR-0080). Returns its new
    /// ID. Fails with [`KudelmaError::UnregisteredDescriptor`] for any other
    /// descriptor, and with [`KudelmaError::ModuleIdOutOfRange`] once the next
    /// free ID would pass [`ModuleId::MAX`].
    pub fn add_module(&mut self, descriptor: &'static ModuleDescriptor) -> Result<ModuleId, KudelmaError> {
        let id = ModuleId(self.next_id);
        self.add_module_with_id(id, descriptor)?;
        Ok(id)
    }

    /// Adds a module of type `descriptor` with a specific ID, for example
    /// when loading a patch. `descriptor` must be the one this controller's
    /// registry holds under its ID (ADR-0080), else
    /// [`KudelmaError::UnregisteredDescriptor`]. Fails with
    /// [`KudelmaError::ModuleIdOutOfRange`] for an ID above [`ModuleId::MAX`],
    /// and with [`KudelmaError::DuplicateModuleId`] for one already in use.
    pub fn add_module_with_id(
        &mut self,
        id: ModuleId,
        descriptor: &'static ModuleDescriptor,
    ) -> Result<(), KudelmaError> {
        #[expect(
            clippy::disallowed_methods,
            reason = "edge: the ID comes from the descriptor, not from outside (ADR-0080)"
        )]
        let registered = self.registry.get(descriptor.id);
        if !registered.is_some_and(|registered| std::ptr::eq(registered, descriptor)) {
            return Err(KudelmaError::UnregisteredDescriptor(descriptor.id));
        }
        self.add_descriptor(id, descriptor)
    }

    /// Adds a module by kind (`"id@version"` or `"id"`). Returns its new ID.
    /// Fails with [`KudelmaError::ModuleIdOutOfRange`] once the next free ID
    /// would pass [`ModuleId::MAX`].
    ///
    /// An edge (ADR-0080): for a kind that comes from outside the program,
    /// such as the control channel. Code names a module with
    /// [`add_module`](Self::add_module) and its descriptor.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the by-name API, for names read from a patch file (ADR-0080)"
    )]
    pub fn add_module_by_kind(&mut self, kind: &str) -> Result<ModuleId, KudelmaError> {
        let descriptor = self.registry.resolve(kind)?;
        let id = ModuleId(self.next_id);
        self.add_descriptor(id, descriptor)?;
        Ok(id)
    }

    /// Adds a module by kind with a specific ID, as
    /// [`add_module_with_id`](Self::add_module_with_id) does by descriptor.
    ///
    /// An edge (ADR-0080): for a kind read from a patch file.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the by-name API, for names read from a patch file (ADR-0080)"
    )]
    pub fn add_module_by_kind_with_id(&mut self, id: ModuleId, kind: &str) -> Result<(), KudelmaError> {
        let descriptor = self.registry.resolve(kind)?;
        self.add_descriptor(id, descriptor)
    }

    /// Adds an inert placeholder with owned metadata for a missing module.
    ///
    /// It is intended for patch loading; interactive connection rules are
    /// enforced by the editor. Inputs are limited to the engine's 64-bit
    /// cable mask, as for registered descriptors.
    pub fn add_unknown_with_id(&mut self, id: ModuleId, unknown: crate::UnknownModule) -> Result<(), KudelmaError> {
        unknown.check_inputs()?;
        self.add_descriptor(id, &crate::graph::UNKNOWN_DESCRIPTOR)?;
        self.graph.nodes.get_mut(&id).expect("inserted placeholder").unknown = Some(unknown);
        Ok(())
    }

    /// Adds a placeholder with the next available module ID.
    pub fn add_unknown(&mut self, unknown: crate::UnknownModule) -> Result<ModuleId, KudelmaError> {
        let id = ModuleId(self.next_id);
        self.add_unknown_with_id(id, unknown)?;
        Ok(id)
    }

    /// Keeps `value` as parameter `name` of the placeholder `id`, as a file
    /// that gave it would. Nothing reads it, so nothing is compiled.
    /// Returns false if the module is absent or is not a placeholder.
    pub fn set_unknown_param(&mut self, id: ModuleId, name: &str, value: crate::SavedValue) -> bool {
        let Some(unknown) = self.graph.nodes.get_mut(&id).and_then(|node| node.unknown.as_mut()) else {
            return false;
        };
        if !unknown.parameters.iter().any(|known| known == name) {
            unknown.parameters.push(name.to_string());
        }
        unknown.params.insert(name.to_string(), value);
        true
    }

    /// Sets a module's label. An empty label is stored as no label;
    /// any other is kept exactly as given, spaces included, so a file's
    /// label saves back unchanged (clipboard.md, rule 9). Every path that
    /// sets a label comes here: loading, paste, undo, and the inspector.
    /// The label is not part of the audio graph, so nothing is compiled.
    /// Returns false if the module is absent.
    pub fn set_label(&mut self, id: ModuleId, label: Option<String>) -> bool {
        let Some(node) = self.graph.nodes.get_mut(&id) else {
            return false;
        };
        node.label = label.filter(|label| !label.is_empty());
        true
    }

    /// Sets the level of the patch a module is on: the ids of the instances
    /// it is inside, empty at the top level. A named link joins a Send and
    /// a Receive of one scope only (ADR-0083), so a change on a Send or a
    /// Receive needs a commit. Returns false if the module is absent.
    pub fn set_scope(&mut self, id: ModuleId, scope: &[u32]) -> bool {
        let Some(node) = self.graph.nodes.get_mut(&id) else {
            return false;
        };
        if node.scope != scope {
            node.scope = scope.to_vec();
            if node.descriptor.role.link().is_some() {
                self.dirty = true;
            }
        }
        true
    }

    /// Why this patch would refuse a module of `descriptor`, whatever its
    /// ID: today only a second Transport, since a patch has exactly one
    /// (clock.md). Adding asks this, and so does the module browser, which
    /// leaves out what it refuses, so the list and adding never disagree
    /// (module-browser.md, Rows that cannot be added).
    pub fn refuses(&self, descriptor: &ModuleDescriptor) -> Option<KudelmaError> {
        if descriptor.role.is_transport() {
            return self.transport_module().map(KudelmaError::SecondTransport);
        }
        None
    }

    fn add_descriptor(&mut self, id: ModuleId, descriptor: &'static ModuleDescriptor) -> Result<(), KudelmaError> {
        if self.graph.nodes.contains_key(&id) {
            return Err(KudelmaError::DuplicateModuleId(id));
        }
        if id > ModuleId::MAX {
            return Err(KudelmaError::ModuleIdOutOfRange(id));
        }
        if let Some(why) = self.refuses(descriptor) {
            return Err(why);
        }
        self.collect_garbage();
        let slot = match descriptor.role.factory() {
            Some(factory) => {
                let slot = self
                    .slots
                    .take()
                    .ok_or(KudelmaError::TooManyModules(self.config.max_modules))?;
                let mut module = factory(&ModuleConfig {
                    sample_rate: self.config.sample_rate,
                    max_block: self.config.max_block,
                });
                for (index, param) in descriptor.params.iter().enumerate() {
                    module.set_param(index, param.default);
                }
                // Held until the commit, so the values set before it are
                // the module's first values, not a glide target.
                let fresh = Fresh {
                    module,
                    id: id.0,
                    displays: descriptor.displays.len() as u8,
                    latches: crate::display::Latches::of(descriptor.displays.iter().map(|d| d.kind)),
                    data: descriptor.data.iter().map(crate::SlotData::played_default).collect(),
                    readout: self.make_readout(id, descriptor),
                };
                self.slots.hold(slot, fresh);
                Some(slot)
            }
            None => None,
        };
        self.graph.nodes.insert(id, Node::new(descriptor, slot));
        // A built-in table whose levels are built plays at once. The place
        // is noted first, and the instance plays what was noted, so the
        // cache of built-in tables is read once: a build that ends between
        // two reads would leave the instance silent and its place unlisted.
        self.note_tables(id, false);
        self.play_noted_tables(id);
        self.next_id = self.next_id.max(id.0 + 1);
        self.mark_dirty();
        Ok(())
    }

    /// Removes a module, every cable touching it, every modulation assignment
    /// it is part of, and every probe on it.
    ///
    /// Refuses the Transport module: every patch has one (clock.md).
    pub fn remove_module(&mut self, id: ModuleId) -> Result<(), KudelmaError> {
        if self.transport_module() == Some(id) {
            return Err(KudelmaError::TransportCannotBeRemoved(id));
        }
        let node = self.graph.nodes.remove(&id).ok_or(KudelmaError::UnknownModule(id))?;
        self.graph
            .cables
            .retain(|to, from| to.module != id && from.module != id);
        self.graph
            .assignments
            .retain(|_, assignment| assignment.source.module != id && assignment.target != id);
        self.probes.remove_on(id);
        self.voice_watched.remove(&id);
        self.graph.midi_mappings.retain(|_, mapping| mapping.target != id);
        self.tables.retain(|&(module, _), _| module != id);
        self.readouts.remove(&id);
        if let Some(slot) = node.slot {
            self.slots.release(slot);
        }
        for copy in node.copy_slots.into_values() {
            self.slots.retire(copy);
        }
        self.mark_dirty();
        Ok(())
    }

    /// A read-out store for a module whose face names one, kept here and
    /// handed to the engine with the module (telemetry.md, Module
    /// read-outs). None for every other module.
    fn make_readout(&mut self, id: ModuleId, descriptor: &ModuleDescriptor) -> Option<Arc<crate::ReadoutStore>> {
        let words = descriptor.readout_words();
        if words == 0 {
            self.readouts.remove(&id);
            return None;
        }
        let store = Arc::new(crate::ReadoutStore::new(words));
        self.readouts.insert(id, Arc::clone(&store));
        Some(store)
    }

    /// How many more modules that run DSP the engine can take now. Undo
    /// checks this before it puts removed modules back. A removed module's
    /// slot counts only after the commit that follows its removal.
    pub fn free_module_slots(&self) -> usize {
        self.slots.free_count()
    }
}

/// The engine's module slots, as the controller sees them. Each slot holds
/// at most one module instance. A slot is free, held by a module added
/// since the last commit, used by the running schedule, or retiring: still
/// used by the running schedule, and freed once the next schedule swaps in.
pub(super) struct Slots {
    /// Free slots, taken from the end.
    free: Vec<usize>,
    /// Modules added since the last commit, by slot. They stay here, where
    /// their first values are set directly, until `commit` resets them and
    /// sends them to the engine (live patching spec, rule 7).
    fresh: BTreeMap<usize, Fresh>,
    /// Slots to free after the next swap, in the order they were retired.
    retiring: Vec<usize>,
    /// Slots no later schedule will use. They still need a remove command.
    detached: Vec<usize>,
}

impl Slots {
    /// `count` free slots, numbered from 0.
    pub(super) fn new(count: usize) -> Self {
        Self {
            free: (0..count).rev().collect(),
            fresh: BTreeMap::new(),
            retiring: Vec::new(),
            detached: Vec::new(),
        }
    }

    /// How many slots are free now. A retiring slot counts only after the
    /// swap that frees it.
    pub(super) fn free_count(&self) -> usize {
        self.free.len()
    }

    /// Takes a free slot.
    pub(super) fn take(&mut self) -> Option<usize> {
        self.free.pop()
    }

    /// Holds a new module in a slot just taken, until the next commit.
    pub(super) fn hold(&mut self, slot: usize, fresh: Fresh) {
        self.fresh.insert(slot, fresh);
    }

    /// True when the module in `slot` was not sent to the engine yet.
    pub(super) fn is_fresh(&self, slot: usize) -> bool {
        self.fresh.contains_key(&slot)
    }

    /// The module held in `slot`, if it has not been sent to the engine yet.
    pub(super) fn fresh_mut(&mut self, slot: usize) -> Option<&mut Fresh> {
        self.fresh.get_mut(&slot)
    }

    /// Gives back the slot of a removed module. A module never sent frees
    /// its slot at once: the engine has nothing to remove. One in the
    /// running schedule retires until the next swap.
    pub(super) fn release(&mut self, slot: usize) {
        if self.fresh.remove(&slot).is_some() {
            self.free.push(slot);
        } else {
            self.retire(slot);
        }
    }

    /// Frees `slot` after the next swap: the running schedule still uses it.
    pub(super) fn retire(&mut self, slot: usize) {
        self.retiring.push(slot);
    }

    /// How many new modules wait to be sent.
    pub(super) fn waiting(&self) -> usize {
        self.fresh.len()
    }

    /// The slots that retire at the next swap.
    pub(super) fn retiring(&self) -> &[usize] {
        &self.retiring
    }

    /// Takes up to `room` of the new modules, lowest slot first, to send.
    /// The rest stay held for the next commit.
    pub(super) fn send_fresh(&mut self, room: usize) -> Vec<(usize, Fresh)> {
        let sending: Vec<usize> = self.fresh.keys().copied().take(room).collect();
        sending
            .into_iter()
            .filter_map(|slot| self.fresh.remove(&slot).map(|fresh| (slot, fresh)))
            .collect()
    }

    /// Moves the retiring slots past the swap that last used them.
    pub(super) fn detach_retired(&mut self) {
        self.detached.append(&mut self.retiring);
    }

    /// Slots that can be removed without changing the sound.
    pub(super) fn detached(&self) -> &[usize] {
        &self.detached
    }

    /// Frees the slots whose remove commands are now in the queue.
    pub(super) fn free_detached(&mut self, sent: usize) {
        self.free.extend(self.detached.drain(..sent));
    }
}

#[cfg(test)]
mod tests;
