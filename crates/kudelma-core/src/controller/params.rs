//! Parameters: one group of [`Controller`]'s methods.

use super::*;
use std::collections::BTreeSet;

/// # Parameters
///
/// Ordinary parameter values take effect at the next buffer without a
/// recompile. Graph-shaping values prepare and publish a new schedule on
/// the control thread, so its buffers and copies agree with the new value.
impl Controller {
    /// Sets several parameters of one module, or none of them.
    ///
    /// Takes effect at the next buffer. Each value is clamped. If the command
    /// queue cannot take every change, the graph is left as it was. A mode
    /// change that also clears a button's gate uses this, so a full queue
    /// cannot leave the mode on momentary and the gate high.
    pub fn set_params(&mut self, module: ModuleId, changes: &[(usize, f32)]) -> Result<(), KudelmaError> {
        let node = self
            .graph
            .nodes
            .get(&module)
            .ok_or(KudelmaError::UnknownModule(module))?;
        // A value whose bounds follow a choice is clamped at the choice this
        // group sets, so a load that sets both keeps the value (ADR-0095).
        let held = held_after(&node.params, changes.iter().copied());
        let mut clamped = Vec::with_capacity(changes.len());
        for &(index, value) in changes {
            // Clamped to the selected range (control-ranges.md, rule 8).
            let spec = node.spec_held(index, &held).ok_or_else(|| KudelmaError::NoSuchParam {
                module,
                param: index.to_string(),
            })?;
            clamped.push((index, spec.clamp(value)));
        }
        if clamped
            .iter()
            .any(|&(index, _)| node.spec(index).is_some_and(|spec| spec.options.shapes_graph))
        {
            return self.set_params_across(
                &clamped
                    .iter()
                    .map(|&(index, value)| (module, index, value))
                    .collect::<Vec<_>>(),
            );
        }
        // Mapped parameters carry an edit token, as in `set_param`.
        let mappings: Vec<_> = clamped
            .iter()
            .map(|&(index, _)| {
                self.graph
                    .midi_mapping_of(module, index)
                    .map(|(id, mapping)| (id, mapping.control))
            })
            .collect();
        if let Some(fresh) = node.slot.and_then(|slot| self.slots.fresh_mut(slot)) {
            // Not in the engine yet: no command, and no edit to order
            // against MIDI.
            for &(index, value) in &clamped {
                fresh.module.set_param(index, value);
            }
        } else if let Some(slot) = node.slot {
            // Check first, then send, then write the graph. A full queue
            // then changes nothing the engine and the graph could disagree on.
            if self.commands.slots() < clamped.len() {
                return Err(KudelmaError::QueueFull);
            }
            for (&(index, value), mapping) in clamped.iter().zip(&mappings) {
                // The push cannot fail (checked above), so the edit is
                // recorded before it.
                let edit = mapping.map(|(id, control)| (control, self.midi.record_edit(id)));
                let pushed = self
                    .commands
                    .push(Command::SetParam {
                        slot,
                        index,
                        value,
                        edit,
                    })
                    .is_ok();
                debug_assert!(pushed, "capacity was checked above");
            }
        }
        let node = self
            .graph
            .nodes
            .get_mut(&module)
            .expect("module was present before the commands were sent");
        for (index, value) in clamped {
            node.params[index] = value;
        }
        Ok(())
    }

    /// Sets a parameter by index. Takes effect at the next buffer.
    /// The value is clamped to the parameter's range.
    pub fn set_param(&mut self, module: ModuleId, index: usize, value: f32) -> Result<f32, KudelmaError> {
        if self
            .node(module)?
            .spec(index)
            .is_some_and(|spec| spec.options.shapes_graph)
        {
            self.set_params(module, &[(index, value)])?;
            return Ok(self.node(module)?.params[index]);
        }
        // On a mapped parameter, the edit carries a token, so `sync_midi`
        // can tell whether a control change came before or after it in the
        // engine (MIDI learn, rule 2).
        let mapping = self
            .graph
            .midi_mapping_of(module, index)
            .map(|(id, mapping)| (id, mapping.control));
        let node = self
            .graph
            .nodes
            .get_mut(&module)
            .ok_or(KudelmaError::UnknownModule(module))?;
        // Clamped to the selected range (control-ranges.md, rule 8).
        let spec = node.spec(index).ok_or_else(|| KudelmaError::NoSuchParam {
            module,
            param: index.to_string(),
        })?;
        let value = spec.clamp(value);
        if let Some(fresh) = node.slot.and_then(|slot| self.slots.fresh_mut(slot)) {
            // Not in the engine yet: no command, and no edit to order
            // against MIDI.
            fresh.module.set_param(index, value);
            node.params[index] = value;
            return Ok(value);
        }
        let edit = mapping.map(|(_, control)| (control, self.midi.next_token()));
        if let Some(slot) = node.slot
            && self
                .commands
                .push(Command::SetParam {
                    slot,
                    index,
                    value,
                    edit,
                })
                .is_err()
        {
            return Err(KudelmaError::QueueFull);
        }
        node.params[index] = value;
        if let Some((id, _)) = mapping {
            self.midi.record_edit(id);
        }
        Ok(value)
    }

    /// Sets parameters across modules as one transaction, or changes none.
    ///
    /// Values are clamped; the last entry for a target wins. A changed
    /// graph-shaping value prepares one schedule for the whole group. If
    /// structural values are unchanged, only ordinary commands are sent.
    /// Fresh modules and already-dirty graphs remain staged until `commit`;
    /// their initial parameters are applied before their first reset. Otherwise
    /// capacity errors leave all graph values and the running schedule intact.
    pub fn set_params_across(&mut self, changes: &[(ModuleId, usize, f32)]) -> Result<(), KudelmaError> {
        self.apply_param_changes(changes, false)
    }

    /// Applies a hierarchy edit's values and selected ranges as a group. Graph-shaping
    /// changes wait for the enclosing edit's commit. Each tuple names a module,
    /// parameter index, value, and optional range selection. A queue refusal
    /// restores every range.
    pub fn stage_settings(
        &mut self,
        changes: &[(ModuleId, usize, f32, Option<ParamRange>)],
    ) -> Result<(), KudelmaError> {
        self.apply_settings(changes, true)
    }

    /// Checks every paired range before applying the values against the new bounds.
    fn apply_settings(
        &mut self,
        changes: &[(ModuleId, usize, f32, Option<ParamRange>)],
        stage: bool,
    ) -> Result<(), KudelmaError> {
        let mut ranges = BTreeMap::new();
        let mut values = BTreeMap::new();
        for &(id, index, value, range) in changes {
            let node = self.node(id)?;
            let spec = node
                .descriptor
                .params
                .get(index)
                .ok_or_else(|| KudelmaError::NoSuchParam {
                    module: id,
                    param: index.to_string(),
                })?;
            values.insert((id, index), value);
            if let Some(range) = range {
                if spec.options.ranges.is_empty()
                    || !(spec.options.ranges.contains(&range) || range == ParamRange::new(spec.min, spec.max))
                {
                    return Err(KudelmaError::NoSuchRange {
                        module: id,
                        param: spec.name.to_string(),
                        range: range.to_string(),
                    });
                }
                ranges.insert((id, index), range);
                if let Some(partner) = node.descriptor.range_partner(index) {
                    ranges.insert((id, partner), range);
                    values.entry((id, partner)).or_insert(node.params[partner]);
                }
            }
        }
        let mut previous = Vec::new();
        for ((id, index), range) in ranges {
            let slot = &mut self.graph.nodes.get_mut(&id).expect("validated module").ranges[index];
            if *slot != Some(range) {
                previous.push((id, index, slot.replace(range)));
            }
        }
        // Each value is clamped at the choices the same group sets
        // (ADR-0095), as in `set_params`.
        let group = values.clone();
        let values: Vec<_> = values
            .into_iter()
            .filter_map(|((id, index), value)| {
                let node = &self.graph.nodes[&id];
                let held = held_after(
                    &node.params,
                    group
                        .iter()
                        .filter(|(key, _)| key.0 == id)
                        .map(|(key, &value)| (key.1, value)),
                );
                let value = node.spec_held(index, &held).expect("validated parameter").clamp(value);
                (value != node.params[index]).then_some((id, index, value))
            })
            .collect();
        if !values.is_empty()
            && let Err(error) = self.apply_param_changes(&values, stage)
        {
            for (id, index, range) in previous {
                self.graph.nodes.get_mut(&id).expect("validated module").ranges[index] = range;
            }
            return Err(error);
        }
        for (id, index, _) in previous {
            self.range_changed(id, index);
        }
        Ok(())
    }

    /// Sends ordinary edits together and plans a structural edit once.
    fn apply_param_changes(&mut self, changes: &[(ModuleId, usize, f32)], stage: bool) -> Result<(), KudelmaError> {
        let mut targets = BTreeMap::new();
        for &(module, index, value) in changes {
            // At the choices this group sets (ADR-0095), as in `set_params`.
            let node = self.node(module)?;
            let held = held_after(
                &node.params,
                changes
                    .iter()
                    .filter(|c| c.0 == module)
                    .map(|&(_, index, value)| (index, value)),
            );
            let spec = node.spec_held(index, &held).ok_or_else(|| KudelmaError::NoSuchParam {
                module,
                param: index.to_string(),
            })?;
            targets.insert((module, index), (spec.clamp(value), spec.options.shapes_graph));
        }
        // A value whose bounds follow a changed choice is clamped into the
        // new bounds, and a value inside them stays (ADR-0095, as
        // control-ranges.md rule 6 does for a range).
        let choices: Vec<(ModuleId, usize, f32)> = targets
            .iter()
            .filter(|(_, (_, structural))| *structural)
            .map(|(&(module, index), &(value, _))| (module, index, value))
            .collect();
        for (module, index, value) in choices {
            let node = self.node(module)?;
            let d = node.descriptor;
            let mut held = node.params.clone();
            held[index] = value;
            for dependent in 0..d.params.len() {
                #[expect(
                    clippy::disallowed_methods,
                    reason = "edge: a choice named by the descriptor's own bounds (ADR-0080, ADR-0095)"
                )]
                let follows = d.params[dependent]
                    .options
                    .bounds
                    .is_some_and(|bounds| d.param_index(bounds.param) == Some(index));
                if !follows || targets.contains_key(&(module, dependent)) {
                    continue;
                }
                let Some(spec) = d.spec_at(dependent, &held) else {
                    continue;
                };
                let clamped = spec.clamp(node.params[dependent]);
                if clamped.to_bits() != node.params[dependent].to_bits() {
                    targets.insert((module, dependent), (clamped, false));
                }
            }
        }
        // Reconcile older MIDI feedback before staging any screen values.
        // The immediate commit below must not import feedback a second time.
        self.collect_garbage();
        self.sync_midi();
        let fresh: BTreeSet<_> = targets
            .keys()
            .filter_map(|&(module, _)| {
                self.graph.nodes[&module]
                    .slot
                    .filter(|&slot| self.slots.fresh_mut(slot).is_some())
                    .map(|_| module)
            })
            .collect();
        let structural_changed = targets.iter().any(|(&(module, index), &(value, structural))| {
            structural && self.graph.nodes[&module].params[index] != value
        });
        let mut ordinary: BTreeMap<ModuleId, Vec<(usize, f32)>> = BTreeMap::new();
        for (&(module, index), &(value, structural)) in &targets {
            if !structural {
                ordinary.entry(module).or_default().push((index, value));
            }
        }
        let ordinary_commands: usize = ordinary
            .iter()
            .map(|(module, changes)| {
                if self.graph.nodes[module].slot.is_some() && !fresh.contains(module) {
                    changes.len()
                } else {
                    0
                }
            })
            .sum();
        let live_structural = targets.iter().any(|(&(module, _), &(_, structural))| {
            structural && self.graph.nodes[&module].slot.is_some() && !fresh.contains(&module)
        });
        let defer = structural_changed && (stage || self.dirty || !live_structural);
        if !structural_changed || defer {
            if self.commands.slots() < ordinary_commands {
                return Err(KudelmaError::QueueFull);
            }
            if defer {
                for (&(module, index), &(value, structural)) in &targets {
                    if structural {
                        self.graph.nodes.get_mut(&module).expect("validated module").params[index] = value;
                        if let Some(instance) = self.graph.nodes[&module]
                            .slot
                            .and_then(|slot| self.slots.fresh_mut(slot))
                        {
                            instance.module.set_param(index, value);
                        }
                    }
                }
                self.mark_dirty();
            }
            for (module, changes) in ordinary {
                self.set_params(module, &changes)?;
            }
            return Ok(());
        }
        let mut before = BTreeMap::new();
        for (&(module, index), &(value, _)) in &targets {
            let node = self.graph.nodes.get_mut(&module).expect("validated module");
            before.entry(module).or_insert_with(|| node.params.clone());
            node.params[index] = value;
        }
        let was_dirty = self.dirty;
        let plan = self.copy_plan();
        let starting = plan.starting.len();
        let stopping = plan.stopping.len();
        let needed = self.slots.waiting()
            + self.slots.detached().len()
            + starting
            + stopping
            + self.slots.retiring().len()
            + 1
            + ordinary_commands;
        let error = if self.slots.free_count() < starting {
            Some(KudelmaError::TooManyModules(self.config.max_modules))
        } else if self.commands.slots() < needed {
            Some(KudelmaError::QueueFull)
        } else {
            None
        };
        if let Some(error) = error {
            for (module, params) in before {
                self.graph.nodes.get_mut(&module).expect("validated module").params = params;
            }
            return Err(error);
        }
        // Fresh targets get every initial value before reset and insertion.
        for (&(module, index), &(value, _)) in &targets {
            if let Some(instance) = self.graph.nodes[&module]
                .slot
                .and_then(|slot| self.slots.fresh_mut(slot))
            {
                instance.module.set_param(index, value);
            }
        }
        self.dirty = true;
        if let Err(error) = self.commit_synced(Some(plan)) {
            for &(module, index) in targets.keys() {
                if let Some(instance) = self.graph.nodes[&module]
                    .slot
                    .and_then(|slot| self.slots.fresh_mut(slot))
                {
                    instance.module.set_param(index, before[&module][index]);
                }
            }
            for (module, params) in before {
                self.graph.nodes.get_mut(&module).expect("validated module").params = params;
            }
            self.dirty = was_dirty;
            return Err(error);
        }
        self.revision = self.revision.wrapping_add(1);
        for (module, changes) in ordinary {
            if !fresh.contains(&module) {
                self.set_params(module, &changes)?;
            }
        }
        Ok(())
    }

    /// Sets parameter `key` of `module` to `value`, by typed key
    /// (ADR-0080). Fails with [`KudelmaError::WrongModuleType`] when the key
    /// belongs to another module type. Returns the value set, as
    /// [`set_param`](Self::set_param) does.
    pub fn set(&mut self, module: ModuleId, key: ParamKey, value: f32) -> Result<f32, KudelmaError> {
        self.check_key(module, key.descriptor(), "parameter")?;
        self.set_param(module, key.index(), value)
    }

    /// Sets a parameter by name. An edge (ADR-0080): for names that come
    /// from outside the program. Code uses [`set`](Self::set).
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the by-name API, for names read from a patch file (ADR-0080)"
    )]
    pub fn set_param_named(&mut self, module: ModuleId, name: &str, value: f32) -> Result<f32, KudelmaError> {
        let index = self
            .node(module)?
            .descriptor
            .param_index(name)
            .ok_or_else(|| KudelmaError::NoSuchParam {
                module,
                param: name.to_string(),
            })?;
        self.set_param(module, index, value)
    }

    /// Selects the control range of parameter `index` (control-ranges.md).
    ///
    /// A smaller range clamps the value into it. A wider range keeps the
    /// value (rule 6). The knob, the inspector, MIDI, and modulation then
    /// span the range. `range` must be one the parameter offers, or its
    /// full range. Modulation and MIDI follow it after the next
    /// [`Controller::commit`], which puts the bounds into the schedule
    /// (rule 8). An error leaves the range and the value as they were.
    ///
    /// The two parameters of a range widget share one selected range, so
    /// this selects it for both (control-ranges.md, Ranges on a range widget).
    pub fn set_range(&mut self, module: ModuleId, index: usize, range: ParamRange) -> Result<(), KudelmaError> {
        let value = self
            .node(module)?
            .params
            .get(index)
            .copied()
            .ok_or_else(|| KudelmaError::NoSuchParam {
                module,
                param: index.to_string(),
            })?;
        self.apply_settings(&[(module, index, value, Some(range))], false)
    }

    /// A changed control range renews its hardware mapping at the next commit.
    fn range_changed(&mut self, module: ModuleId, index: usize) {
        if let Some((id, mapping)) = self.graph.midi_mapping_of(module, index) {
            let mapping = MidiMapping {
                learned: false,
                ..*mapping
            };
            self.renew_midi_mapping(id, mapping);
        }
        self.mark_dirty();
    }

    /// Sets the range MIDI sweeps on each listed parameter, and clears it on
    /// every other one: a sub-patch surface's exposed range (sub-patches.md,
    /// Exposing). A mapped control then covers the limit from one end of its
    /// travel to the other, inside the selected range (see
    /// [`Node::midi_spec`]). Knobs, values, and modulation are unchanged:
    /// the caller clamps values itself, as the surface does.
    ///
    /// A limit is cut to the parameter's own bounds and must stay a finite
    /// span. Each parameter whose limit changes has its MIDI mapping renewed,
    /// like a new selected range: the same value now sits at another place
    /// under the hardware, so the engine starts the mapping again and a
    /// Pickup waits. The engine follows at the next [`Controller::commit`],
    /// which compiles the new span into the schedule (control-ranges.md,
    /// rule 8). An error changes nothing.
    pub fn set_limits(
        &mut self,
        limits: impl IntoIterator<Item = (ModuleId, usize, ParamRange)>,
    ) -> Result<(), KudelmaError> {
        let mut wanted: BTreeMap<(ModuleId, usize), ParamRange> = BTreeMap::new();
        for (module, index, limit) in limits {
            let node = self.node(module)?;
            let spec = node
                .descriptor
                .params
                .get(index)
                .ok_or_else(|| KudelmaError::NoSuchParam {
                    module,
                    param: index.to_string(),
                })?;
            let cut = ParamRange::new(limit.min.max(spec.min), limit.max.min(spec.max));
            // The limit itself is checked too, because `f32::max` drops NaN.
            // Written so that NaN fails here.
            if !(limit.min.is_finite() && limit.max.is_finite() && limit.min < limit.max && cut.min < cut.max) {
                return Err(KudelmaError::InvalidLimit {
                    module,
                    param: spec.name.to_string(),
                    range: limit.to_string(),
                });
            }
            wanted.insert((module, index), cut);
        }
        let mut changed = Vec::new();
        for (&module, node) in &mut self.graph.nodes {
            for (index, slot) in node.limits.iter_mut().enumerate() {
                let limit = wanted.get(&(module, index)).copied();
                if *slot != limit {
                    *slot = limit;
                    changed.push((module, index));
                }
            }
        }
        for (module, index) in changed {
            self.mark_dirty();
            if let Some((id, mapping)) = self.graph.midi_mapping_of(module, index) {
                let mapping = MidiMapping {
                    learned: false,
                    ..*mapping
                };
                self.renew_midi_mapping(id, mapping);
            }
        }
        Ok(())
    }

    /// Clears a module's internal state.
    pub fn reset_module(&mut self, module: ModuleId) -> Result<(), KudelmaError> {
        if let Some(slot) = self.node(module)?.slot {
            if let Some(fresh) = self.slots.fresh_mut(slot) {
                fresh.module.reset();
                return Ok(());
            }
            self.commands
                .push(Command::ResetModule { slot })
                .map_err(|_| KudelmaError::QueueFull)?;
        }
        Ok(())
    }
}

/// A module's values with `changes` put in place, for clamping each change
/// at the choices the same group sets (ADR-0095). A change to a parameter
/// the module does not have is left out; the caller refuses it.
fn held_after(params: &[f32], changes: impl Iterator<Item = (usize, f32)>) -> Vec<f32> {
    let mut held = params.to_vec();
    for (index, value) in changes {
        if let Some(slot) = held.get_mut(index) {
            *slot = value;
        }
    }
    held
}
