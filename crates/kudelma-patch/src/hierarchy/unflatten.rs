//! Writes the editor hierarchy back as a structured patch.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: the sub-patch hierarchy resolves the port and parameter names its files and edits hold (ADR-0080)"
)]

use super::slots::HeldPart;
use super::*;

/// What stands behind the entries of the top level's surface.
pub(super) struct Standing<'a> {
    hierarchy: &'a Hierarchy,
    graph: &'a Graph,
    skip: &'a BTreeSet<ModuleId>,
    /// What each sub-patch among them has on its surface.
    surfaces: HashMap<u32, HashSet<ItemRef>>,
}

impl Standing<'_> {
    /// True when the entry `exposed` stands for something.
    pub(super) fn has(&self, exposed: &Exposed) -> bool {
        if let Some(surface) = self.surfaces.get(&exposed.module) {
            return surface.contains(&exposed.item);
        }
        let member = ModulePath::top(exposed.module);
        if let Some(slot) = self.hierarchy.slots.get(&member) {
            return exposed.param().is_some_and(|param| slot.role.param(param).is_some());
        }
        let id = ModuleId(exposed.module);
        !self.skip.contains(&id)
            && self.hierarchy.path_of(id) == member
            && self.graph.node(id).is_some_and(|node| match &node.unknown {
                // What it has, only the file can say: nothing of it is lost.
                Some(_) => true,
                None => crate::flatten::descriptor_has(node.descriptor, &exposed.item),
            })
    }
}

impl Hierarchy {
    /// The patch as it would be saved: every level's modules, ports,
    /// instances, cables, assignments, and mappings in the level's ids,
    /// with `layout` giving each tile's position and size by flat id.
    /// The patch's own metadata is left for the caller.
    pub fn unflatten(&self, graph: &Graph, layout: impl Fn(u32) -> Layout) -> Patch {
        self.unflatten_with(graph, layout, Some(&self.implied), &BTreeSet::new())
    }

    /// [`Hierarchy::unflatten`], with or without the graph's own cables. Without
    /// them, the file holds only what the links say, so flattening it gives
    /// exactly the cables the links imply.
    pub(super) fn unflatten_with(
        &self,
        graph: &Graph,
        layout: impl Fn(u32) -> Layout,
        implied: Option<&BTreeSet<(End, End)>>,
        skip: &BTreeSet<ModuleId>,
    ) -> Patch {
        let leaving = self.leaving_paths();
        let mut levels: BTreeMap<ModulePath, Level> = BTreeMap::new();
        levels.entry(ModulePath::root()).or_default();
        for path in self.instances.keys() {
            levels.entry(path.clone()).or_default();
        }
        // What exists only while a slot fades is never written.
        let mut skip = skip.clone();
        skip.extend(self.transient_ids());
        let skip = &skip;

        // Modules, with the definition-side values of exposed parameters.
        for (id, node) in graph.nodes().filter(|(id, _)| !skip.contains(id)) {
            let path = self.path_of(id);
            let level = path.parent().unwrap_or_else(ModulePath::root);
            let mut module = ResolvedModule::from_node(id, node, layout(id.0)).write();
            module.id = path.last();
            if let Some(definition) = self.definition_at(&level) {
                for ((member, param), stored) in &definition.defaults {
                    if *member == module.id {
                        apply_stored(&mut module, param, stored);
                    }
                }
                // Exposed through a slot: the stored value is the part's,
                // under the part's own name.
                let lid = module.id;
                for (slot_path, slot) in self
                    .slots
                    .iter()
                    .filter(|(p, s)| p.parent().as_ref() == Some(&level) && s.part == Some(lid))
                {
                    for ((member, param), stored) in &definition.defaults {
                        // An optional role parameter the part lacks has no
                        // place on it: the exposure stays on the slot with
                        // nothing behind it until a part that has it is in.
                        let own = slot.own_param(param);
                        if *member == slot_path.last() && node.parameter_index(&own).is_some() {
                            apply_stored(&mut module, &own, stored);
                        }
                    }
                }
            }
            levels.entry(level).or_default().modules.push(module);
        }
        // Slots, with their held parts.
        for (path, slot) in &self.slots {
            let Some(level) = path.parent() else { continue };
            let Layout { position, size } = self.ids.get(path).map_or_else(Layout::default, |id| layout(id.0));
            levels.entry(level).or_default().modules.push(PatchModule {
                id: path.last(),
                kind: SLOT_KIND.to_string(),
                subpatch: None,
                slot: Some(Slot {
                    role: slot.role.kind(),
                    part: slot.part,
                    held: slot.held.clone(),
                    values: if slot.part.is_none() {
                        slot.values.clone()
                    } else {
                        BTreeMap::new()
                    },
                }),
                label: slot.label.clone(),
                params: BTreeMap::new(),
                position,
                size,
                ranges: BTreeMap::new(),
                data: Default::default(),
            });
        }
        // Ports.
        for (path, port) in &self.ports {
            let Some(level) = path.parent() else { continue };
            if leaving.covers(path) {
                continue;
            }
            let Layout { position, size } = self.ids.get(path).map_or_else(Layout::default, |id| layout(id.0));
            levels.entry(level).or_default().modules.push(PatchModule {
                id: path.last(),
                kind: port.direction.kind().to_string(),
                subpatch: None,
                slot: None,
                label: Some(port.name.clone()),
                params: BTreeMap::new(),
                position,
                size,
                ranges: BTreeMap::new(),
                data: Default::default(),
            });
        }
        // Instances, with their exposed values. One that is leaving a slot
        // is not written; its definition is stored whole instead.
        for (path, instance) in self.instances.iter() {
            let Some(level) = path.parent() else { continue };
            if leaving.covers(path) {
                continue;
            }
            let Layout { position, size } = self.ids.get(path).map_or_else(Layout::default, |id| layout(id.0));
            levels.entry(level.clone()).or_default().modules.push(PatchModule {
                id: path.last(),
                kind: SUBPATCH_KIND.to_string(),
                subpatch: Some(instance.key.clone()),
                slot: None,
                label: instance.label.clone(),
                params: self.instance_values(graph, path),
                position,
                size,
                ranges: BTreeMap::new(),
                data: Default::default(),
            });
        }
        // Cables: the graph's between two modules of one level, unless a
        // link implies them, then the links.
        for (from, to) in graph.cables().filter(|_| implied.is_some()) {
            if skip.contains(&from.module) || skip.contains(&to.module) {
                continue;
            }
            let (from_end, to_end) = cable_ends(graph, from, to);
            if implied.is_some_and(|implied| implied.contains(&(from_end.clone(), to_end.clone()))) {
                continue;
            }
            let (from_path, to_path) = (self.path_of(from.module), self.path_of(to.module));
            if from_path.parent() != to_path.parent() {
                // A cable across a boundary that no link made: the file has
                // no place for it (rule 4).
                continue;
            }
            let level = from_path.parent().unwrap_or_else(ModulePath::root);
            // A link into the same input wins (invariant 2): the graph's
            // cable is the one a sync replaces.
            if self.link_into(&level, &(to_path.last(), to_end.1.clone())).is_some() {
                continue;
            }
            levels.entry(level).or_default().cables.push(PatchCable {
                from: (from_path.last(), from_end.1),
                to: (to_path.last(), to_end.1),
            });
        }
        for link in &self.links {
            if leaving.covers(&link.level.child(0)) && !link.level.is_root() {
                continue;
            }
            levels.entry(link.level.clone()).or_default().cables.push(PatchCable {
                from: link.from.clone(),
                to: link.to.clone(),
            });
        }
        // Assignments: within a level as they are; across levels through
        // the exposed name or the output port they cross.
        // One from a swap fade is written from the new part's output behind
        // it, which is what finishing the fade makes it.
        for (_, assignment) in graph.assignments() {
            let Some(entry) = self.shown_assignment(graph, assignment, skip) else {
                continue;
            };
            levels.entry(entry.0).or_default().modulation.push(entry.1);
        }
        // Mappings live with their module; on a slot's part, through the
        // slot by the role's name.
        for (_, mapping) in graph.midi_mappings() {
            // A mapping on a select's Member is written on the instance.
            if let Some(Added::Member { instance }) = self.added.get(&mapping.target) {
                let Some(level) = instance.parent() else { continue };
                let target = (instance.last(), MEMBER_PARAM.to_string());
                levels
                    .entry(level)
                    .or_default()
                    .midi
                    .push(crate::midi_entry(mapping, target));
                continue;
            }
            if skip.contains(&mapping.target) {
                continue;
            }
            let path = self.path_of(mapping.target);
            let level = path.parent().unwrap_or_else(ModulePath::root);
            let param = crate::param_name(graph, mapping.target, mapping.param);
            let target = self.slot_end_for_param(&level, path.last(), &param);
            levels
                .entry(level)
                .or_default()
                .midi
                .push(crate::midi_entry(mapping, target));
        }

        let mut patch = Patch::new("");
        let top = levels.remove(&ModulePath::root()).unwrap_or_default();
        patch.modules = top.modules;
        patch.cables = top.cables;
        patch.modulation = top.modulation;
        patch.midi = top.midi;
        for (path, instance) in self.instances.iter() {
            if leaving.covers(path) {
                continue;
            }
            let Some(definition) = self.definitions.get(&instance.key) else {
                continue;
            };
            let level = levels.remove(path).unwrap_or_default();
            let mut written = SubPatch {
                metadata: definition.metadata.clone(),
                modules: level.modules,
                cables: level.cables,
                modulation: level.modulation,
                midi: level.midi,
                exposed: grids::close(&definition.exposed)
                    .into_iter()
                    .filter(|e| !Self::is_member_entry(e))
                    .collect(),
                panel: definition.panel.clone(),
                library: definition.library.clone(),
                roles: definition.roles.clone(),
                ..SubPatch::new("")
            };
            written.panel = self.with_held_widgets(Some(&instance.key), written.panel.take(), &written.exposed);
            definition.modes.write(&mut written);
            patch.subpatches.insert(instance.key.clone(), written);
        }
        // Definitions a slot holds but does not play, with what nests in
        // them, rekeyed where another definition has the key.
        for HeldPart { key, stored, renamed } in self.held_parts() {
            let mut root = stored.definition.clone();
            let mut nested = stored.nested.clone();
            crate::library::rename_keys(&mut root, &mut nested, &renamed);
            patch.subpatches.insert(key.clone(), root);
            patch.subpatches.append(&mut nested);
        }
        // The top level's surface, less what no longer stands behind it: an
        // entry names a top-level id, which is a flat id only while the
        // module is still at the top (collapsing keeps its id inside).
        let standing = self.standing(graph, &self.top.exposed, skip);
        let standing: Vec<Exposed> = (self.top.exposed.iter())
            .filter(|exposed| standing.has(exposed))
            .cloned()
            .collect();
        patch.exposed = grids::close(&standing);
        // The front panel goes with it: no widget for an entry just left out.
        patch.panel = self.with_held_widgets(None, self.top.panel.clone(), &patch.exposed);
        patch.group = self.top.group;
        if let Some(panel) = &mut patch.panel {
            let names: HashSet<&str> = patch.exposed.iter().map(|e| e.name.as_str()).collect();
            panel.widgets.retain(|w| names.contains(w.bind.as_str()));
        }
        patch.canonicalise();
        patch
    }

    /// What stands behind the entries of the top level in the patch without
    /// the modules of `skip`. A file can have any number of entries and a
    /// sub-patch any number of items, so what each sub-patch has is gathered
    /// once.
    pub(super) fn standing<'a>(
        &'a self,
        graph: &'a Graph,
        entries: &[Exposed],
        skip: &'a BTreeSet<ModuleId>,
    ) -> Standing<'a> {
        let mut surfaces = HashMap::new();
        for exposed in entries {
            if let Some(definition) = self.definition_at(&ModulePath::top(exposed.module)) {
                surfaces
                    .entry(exposed.module)
                    .or_insert_with(|| definition.exposed.iter().map(Exposed::outward).collect());
            }
        }
        Standing {
            hierarchy: self,
            graph,
            skip,
            surfaces,
        }
    }

    /// Assignments as a level shows and saves them, paired with their flat IDs and values.
    pub fn level_assignments<'a>(
        &'a self,
        graph: &'a Graph,
        level: &'a ModulePath,
    ) -> impl Iterator<
        Item = (
            kudelma_core::AssignmentId,
            &'a kudelma_core::Assignment,
            PatchModulation,
        ),
    > + 'a {
        let skip = self.transient_ids();
        graph.assignments().filter_map(move |(id, assignment)| {
            let (owner, shown) = self.shown_assignment(graph, assignment, &skip)?;
            (owner == *level).then_some((id, assignment, shown))
        })
    }

    /// Whether the flat endpoints can be written together at a visible patch level.
    pub fn can_save_assignment(&self, graph: &Graph, source: OutputRef, target: ModuleId, param: usize) -> bool {
        let (Some(source_node), Some(target_node)) = (graph.node(source.module), graph.node(target)) else {
            return false;
        };
        if source_node.output_name(source.port).is_none() || target_node.parameter_name(param).is_none() {
            return false;
        }
        let assignment = kudelma_core::Assignment {
            source,
            target,
            param,
            depth: 0.0,
            polarity: None,
            enabled: true,
        };
        self.shown_assignment(graph, &assignment, &self.transient_ids())
            .is_some()
    }

    /// Resolves the file's visible endpoints through slots, ports, and mode outputs.
    fn shown_assignment(
        &self,
        graph: &Graph,
        assignment: &kudelma_core::Assignment,
        skip: &BTreeSet<ModuleId>,
    ) -> Option<(ModulePath, PatchModulation)> {
        let mut assignment = *assignment;
        if let Some(source) = self.output_behind_fade(graph, assignment.source) {
            assignment.source = source;
        }
        let member_target = matches!(self.added.get(&assignment.target), Some(Added::Member { .. }));
        if skip.contains(&assignment.target) && !member_target {
            return None;
        }
        match self.added.get(&assignment.source.module) {
            Some(Added::Output { instance, port }) => {
                self.assignment_entry_at(graph, instance.clone(), port.clone(), &assignment)
            }
            _ if skip.contains(&assignment.source.module) => None,
            _ => self.assignment_entry(graph, &assignment),
        }
    }

    /// The `params` of the instance at `path`: the live value of each
    /// exposed parameter the outer level does not expose again, else the
    /// stored definition-side value.
    pub fn instance_values(&self, graph: &Graph, path: &ModulePath) -> BTreeMap<String, SavedValue> {
        let mut values = BTreeMap::new();
        let Some(definition) = self.definition_at(path) else {
            return values;
        };
        let outer = path.parent().and_then(|level| self.definition_at(&level));
        for exposed in &definition.exposed {
            let stored = outer.and_then(|outer| outer.defaults.get(&(path.last(), exposed.name.clone())));
            let value = match stored {
                Some(stored) => stored.value.clone(),
                None => self.exposed_saved(graph, path, exposed),
            };
            if let Some(value) = value {
                values.insert(exposed.name.clone(), value);
            }
        }
        // A select's Member value, from its Member module.
        if definition.modes.mode == Mode::Select
            && let Some(value) = self.member_value(graph, path)
        {
            values.insert(MEMBER_PARAM.to_string(), SavedValue::Number(value));
        }
        values
    }

    /// An assignment as its level writes it, or `None` when it crosses a
    /// boundary that no exposed parameter or port explains.
    fn assignment_entry(
        &self,
        graph: &Graph,
        assignment: &kudelma_core::Assignment,
    ) -> Option<(ModulePath, PatchModulation)> {
        let source_path = self.path_of(assignment.source.module);
        let output = crate::port_name(graph, assignment.source);
        self.assignment_entry_at(graph, source_path, output, assignment)
    }

    /// [`Hierarchy::assignment_entry`] with the source given as a tile's
    /// path and its output's name: a mode's added output stands for the
    /// instance's port (sub-patches.md, The modules the flattener adds).
    fn assignment_entry_at(
        &self,
        graph: &Graph,
        source_path: ModulePath,
        output: String,
        assignment: &kudelma_core::Assignment,
    ) -> Option<(ModulePath, PatchModulation)> {
        let target_path = self.path_of(assignment.target);
        let source_level = source_path.parent().unwrap_or_else(ModulePath::root);
        let target_level = target_path.parent().unwrap_or_else(ModulePath::root);
        let param = crate::param_name(graph, assignment.target, assignment.param);
        let (level, source, target) = if source_level == target_level {
            // On a slot's part, by the role's name through the slot.
            let source = self.slot_end_for_output(&source_level, source_path.last(), &output);
            let target = self.slot_end_for_param(&target_level, target_path.last(), &param);
            (source_level, source, target)
        } else if target_level.starts_with(&source_level) {
            // The target is inside an instance of the source's level.
            let instance = target_level.prefix(source_level.0.len() + 1);
            let name = self.exposed_name_for(&instance, &(assignment.target, param))?;
            let source = self.slot_end_for_output(&source_level, source_path.last(), &output);
            let target = self.slot_end_for_param(&source_level, instance.last(), &name);
            (source_level, source, target)
        } else if source_level.starts_with(&target_level) {
            // The source is inside an instance of the target's level.
            let instance = source_level.prefix(target_level.0.len() + 1);
            let port = self.port_for_output(graph, &instance, &(assignment.source.module, output))?;
            let target = self.slot_end_for_param(&target_level, target_path.last(), &param);
            let source = self.slot_end_for_output(&target_level, instance.last(), &port);
            (target_level, source, target)
        } else {
            return None;
        };
        Some((
            level,
            PatchModulation {
                source,
                target,
                depth: assignment.depth,
                polarity: assignment.polarity.map(PatchPolarity::from),
                enabled: assignment.enabled,
            },
        ))
    }

    /// The flat cables of `patch` that are cables between two modules of
    /// one level, in flat ids and names.
    pub(super) fn direct_cables(&self, patch: &Patch) -> BTreeSet<(End, End)> {
        let mut direct = BTreeSet::new();
        let mut levels: Vec<(ModulePath, &[PatchModule], &[PatchCable])> =
            vec![(ModulePath::root(), &patch.modules, &patch.cables)];
        for (path, instance) in self.instances.iter() {
            if let Some(definition) = patch.subpatches.get(&instance.key) {
                levels.push((path.clone(), &definition.modules, &definition.cables));
            }
        }
        for (level, modules, cables) in levels {
            let structural: BTreeSet<u32> = modules
                .iter()
                .filter(|m| {
                    m.is_instance()
                        || m.subpatch.is_some()
                        || m.is_slot()
                        || (!level.is_root() && (m.kind == INPUT_KIND || m.kind == OUTPUT_KIND))
                })
                .map(|m| m.id)
                .collect();
            for cable in cables {
                if structural.contains(&cable.from.0) || structural.contains(&cable.to.0) {
                    continue;
                }
                if let (Some(from), Some(to)) = (
                    self.ids.get(&level.child(cable.from.0)),
                    self.ids.get(&level.child(cable.to.0)),
                ) {
                    direct.insert(((from.0, cable.from.1.clone()), (to.0, cable.to.1.clone())));
                }
            }
        }
        direct
    }
}
