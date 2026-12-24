//! MIDI mappings, learn, and inputs: one group of [`Controller`]'s methods.

use super::*;

/// # MIDI mappings, learn, and inputs
///
/// MIDI mappings and learn (`docs/design/midi-learn.md`), and the MIDI
/// inputs the engine listens to.
impl Controller {
    /// Runs an uncommitted edit, preserving existing MIDI mappings and
    /// their feedback state if the edit fails. The caller owns rollback of
    /// other graph changes. The edit must return before committing.
    pub fn with_midi_mapping_rollback<T, E>(&mut self, edit: impl FnOnce(&mut Self) -> Result<T, E>) -> Result<T, E> {
        let mappings = self.graph.midi_mappings.clone();
        let followers = self.graph.midi_followers.clone();
        let seen = self.midi.seen.clone();
        let edits = self.midi.edits.clone();
        let result = edit(self);
        if result.is_err() {
            self.graph.midi_mappings = mappings;
            self.graph.midi_followers = followers;
            self.midi.seen = seen;
            self.midi.edits = edits;
        }
        result
    }

    /// Maps a hardware control to a parameter, with the default options. See
    /// [`Controller::map_midi_with`].
    pub fn map_midi(
        &mut self,
        control: MidiControl,
        target: ModuleId,
        param: usize,
    ) -> Result<(MidiMappingId, Vec<MidiMapping>), KudelmaError> {
        self.map_midi_with(control, target, param, MidiMappingOptions::DEFAULT)
    }

    /// Maps a hardware control to a parameter. Takes effect on the next
    /// [`Controller::commit`].
    ///
    /// A parameter has one mapping, and so does a control, so this first
    /// removes any mapping on the parameter and any mapping on the control.
    /// Those are returned, at most two, so the UI can say what moved.
    /// Spec: `docs/design/midi-learn.md`.
    pub fn map_midi_with(
        &mut self,
        control: MidiControl,
        target: ModuleId,
        param: usize,
        options: MidiMappingOptions,
    ) -> Result<(MidiMappingId, Vec<MidiMapping>), KudelmaError> {
        if !control.is_valid() {
            return Err(KudelmaError::InvalidMidiControl(control));
        }
        options.check().map_err(KudelmaError::InvalidMidiOptions)?;
        self.check_target(target, param)?;
        let replaced: Vec<MidiMappingId> = self
            .graph
            .midi_mappings()
            .filter(|(_, mapping)| mapping.control == control || (mapping.target == target && mapping.param == param))
            .map(|(id, _)| id)
            .collect();
        let removed = replaced
            .into_iter()
            .filter_map(|id| {
                self.midi.forget(id);
                self.graph.midi_mappings.remove(&id)
            })
            .collect();
        let id = self.midi.new_mapping();
        self.graph.midi_mappings.insert(
            id,
            MidiMapping {
                control,
                target,
                param,
                options,
                learned: false,
            },
        );
        self.mark_dirty();
        Ok((id, removed))
    }

    /// Sets, for each mapped parameter, the parameters that take every value
    /// its mapping sets: the same parameter of each copy of a stacked
    /// sub-patch, which cannot have mappings of their own, since a control
    /// has one mapping (sub-patches.md, Copies in the editor; ADR-0040).
    /// Replaces what was set before. A follower of a parameter with no
    /// mapping does nothing. Takes effect on the next [`Controller::commit`].
    pub fn set_midi_followers(
        &mut self,
        followers: impl IntoIterator<Item = ((ModuleId, usize), Vec<(ModuleId, usize)>)>,
    ) -> Result<(), KudelmaError> {
        let mut wanted = BTreeMap::new();
        for ((module, param), list) in followers {
            self.check_param(module, param)?;
            for &(follower, index) in &list {
                self.check_param(follower, index)?;
            }
            if !list.is_empty() {
                wanted.insert((module, param), list);
            }
        }
        if wanted != self.graph.midi_followers {
            self.graph.midi_followers = wanted;
            self.mark_dirty();
        }
        Ok(())
    }

    /// Maps a hardware control to parameter `param` of `target`, by typed
    /// key (ADR-0080), with the default options.
    pub fn map_midi_param(
        &mut self,
        control: MidiControl,
        target: ModuleId,
        param: ParamKey,
    ) -> Result<(MidiMappingId, Vec<MidiMapping>), KudelmaError> {
        self.map_midi_param_with(control, target, param, MidiMappingOptions::DEFAULT)
    }

    /// Maps a hardware control to parameter `param` of `target`, by typed
    /// key (ADR-0080).
    pub fn map_midi_param_with(
        &mut self,
        control: MidiControl,
        target: ModuleId,
        param: ParamKey,
        options: MidiMappingOptions,
    ) -> Result<(MidiMappingId, Vec<MidiMapping>), KudelmaError> {
        let param = self.param(target, param)?;
        self.map_midi_with(control, target, param, options)
    }

    /// Maps a hardware control to a parameter by name, with the default
    /// options. An edge (ADR-0080); code uses
    /// [`map_midi_param`](Self::map_midi_param).
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the by-name API, for names read from a patch file (ADR-0080)"
    )]
    pub fn map_midi_named(
        &mut self,
        control: MidiControl,
        target: ModuleId,
        param: &str,
    ) -> Result<(MidiMappingId, Vec<MidiMapping>), KudelmaError> {
        self.map_midi_named_with(control, target, param, MidiMappingOptions::DEFAULT)
    }

    /// Maps a hardware control to a parameter by name.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the by-name API, for names read from a patch file (ADR-0080)"
    )]
    pub fn map_midi_named_with(
        &mut self,
        control: MidiControl,
        target: ModuleId,
        param: &str,
        options: MidiMappingOptions,
    ) -> Result<(MidiMappingId, Vec<MidiMapping>), KudelmaError> {
        let param = self.param_index(target, param)?;
        self.map_midi_with(control, target, param, options)
    }

    /// Changes the options of the mapping on a parameter, and returns its new
    /// id, or `None` if the parameter has no mapping. Takes effect on the next
    /// [`Controller::commit`].
    ///
    /// New options make a new mapping for the engine, so its state starts
    /// again and a Pickup waits (spec, Mapping modes).
    pub fn set_midi_options(
        &mut self,
        target: ModuleId,
        param: usize,
        options: MidiMappingOptions,
    ) -> Result<Option<MidiMappingId>, KudelmaError> {
        options.check().map_err(KudelmaError::InvalidMidiOptions)?;
        self.check_param(target, param)?;
        let Some((id, mapping)) = self.graph.midi_mapping_of(target, param) else {
            return Ok(None);
        };
        if mapping.options == options {
            return Ok(Some(id));
        }
        let mapping = MidiMapping {
            options,
            learned: false,
            ..*mapping
        };
        Ok(Some(self.renew_midi_mapping(id, mapping)))
    }

    /// Gives a mapping a new id, so the engine starts its state again.
    pub(super) fn renew_midi_mapping(&mut self, id: MidiMappingId, mapping: MidiMapping) -> MidiMappingId {
        self.midi.forget(id);
        self.graph.midi_mappings.remove(&id);
        let id = self.midi.new_mapping();
        self.graph.midi_mappings.insert(id, mapping);
        self.mark_dirty();
        id
    }

    /// Finishes MIDI learn: maps the control that moved to a parameter, and
    /// sets the parameter from that control change as the mapping's mode
    /// would, so the user hears at once that the link works. A control that
    /// was mapped elsewhere keeps its options, because they describe the
    /// hardware. A new control starts at the defaults. Commit afterwards.
    pub fn learn_midi(
        &mut self,
        seen: ControlChangeSeen,
        target: ModuleId,
        param: usize,
    ) -> Result<(MidiMappingId, Vec<MidiMapping>), KudelmaError> {
        let options = self
            .graph
            .midi_mapping_on(seen.control)
            .map_or(MidiMappingOptions::DEFAULT, |(_, mapping)| mapping.options);
        let result = self.map_midi_with(seen.control, target, param, options)?;
        if let Some(mapping) = self.graph.midi_mappings.get_mut(&result.0) {
            mapping.learned = true;
        }
        // The control spans the selected range (control-ranges.md, rule 4),
        // narrowed to an exposed range, as the engine will map it.
        let node = self.node(target)?;
        let spec = node.midi_spec(param).ok_or_else(|| KudelmaError::NoSuchParam {
            module: target,
            param: param.to_string(),
        })?;
        // The engine has no state for this mapping yet, so use the same steps
        // on a state that starts from the parameter's value, not waiting.
        let current = node.params[param];
        let mut state = ControlState::seeded(result.0, &spec, current, false);
        if let ControlOutcome::Set(value) = state.control_change(&options, &spec, seen.value) {
            self.set_param(target, param, value)?;
        }
        Ok(result)
    }

    /// The pickups that are waiting and whose hardware has moved, for the
    /// ghost marks. The UI decides how long a mark stays.
    pub fn midi_waiting(&self) -> Vec<MidiWaiting> {
        self.graph
            .midi_mappings()
            .filter_map(|(id, mapping)| {
                let entry = self.midi.feedback().read(mapping.control);
                if entry.id != id || !entry.waiting {
                    return None;
                }
                // The hardware stands for a place in the span MIDI sweeps,
                // which an exposed range narrows. Reported as a value, so
                // every control can place it on its own scale.
                let node = self.graph.nodes.get(&mapping.target)?;
                let swept = node.midi_spec(mapping.param)?;
                Some(MidiWaiting {
                    target: mapping.target,
                    param: mapping.param,
                    value: swept.denormalize(mapping.options.position(entry.value)),
                    sequence: entry.sequence,
                })
            })
            .collect()
    }

    /// Removes the MIDI mapping on a parameter, if there is one. Takes effect
    /// on the next [`Controller::commit`].
    pub fn unmap_midi(&mut self, target: ModuleId, param: usize) -> Result<Option<MidiMapping>, KudelmaError> {
        self.check_param(target, param)?;
        let Some((id, _)) = self.graph.midi_mapping_of(target, param) else {
            return Ok(None);
        };
        self.midi.forget(id);
        self.mark_dirty();
        Ok(self.graph.midi_mappings.remove(&id))
    }

    /// The last control change the engine received, from any device, for
    /// MIDI learn. `None` before the first one.
    pub fn last_control_change(&self) -> Option<ControlChangeSeen> {
        self.midi.feedback().last()
    }

    /// The last note on the engine received, or `None` before the first.
    /// Its serial is counted with control changes, so learning a panic
    /// trigger can take whichever came first after it started.
    pub fn last_note_on(&self) -> Option<crate::midi_map::NoteOnSeen> {
        self.midi.feedback().last_note()
    }

    /// A handle that reads the last control change from any thread.
    pub fn midi_reader(&self) -> MidiReader {
        MidiReader::new(self.midi.feedback().clone())
    }

    /// Copies the values MIDI mappings set in the engine into the graph, so
    /// the UI shows and saves what plays. Call it whenever the UI draws.
    /// Returns the parameters that changed.
    pub fn sync_midi(&mut self) -> Vec<(ModuleId, usize)> {
        self.midi.sync(&mut self.graph)
    }

    /// Starts tracking the notes held on MIDI input `input`. Call it before
    /// events stamped with `input` reach the engine; events from an input
    /// that is not open are dropped. Opening an input that is open releases
    /// its notes first. Tracking preserves the input's MPE configuration, including
    /// a rig snapshot installed before the first tracking command. Releasing an
    /// input clears its configuration. Spec: `docs/design/device-changes.md`, Held notes
    /// belong to an input.
    pub fn open_midi_input(&mut self, input: crate::MidiInputId) -> Result<(), KudelmaError> {
        check_input_id(input)?;
        self.midi_releases.open(input);
        self.send(Command::OpenInput {
            input,
            held: Box::default(),
        })
    }

    /// Stops tracking MIDI input `input`: the engine sends a note off for
    /// every note identity it held, and
    /// drops later events stamped with it. Call it when the input is closed
    /// or gone.
    pub fn release_midi_input(&mut self, input: crate::MidiInputId) -> Result<(), KudelmaError> {
        check_input_id(input)?;
        self.send(Command::ReleaseInput(input))
    }

    /// Sets the MIDI message that runs panic in the engine, or `None` for
    /// no trigger. The engine looks for it in its own MIDI path, so it
    /// works with no UI thread. The trigger belongs to the player's rig,
    /// so it is not part of the graph or the patch.
    pub fn set_panic_trigger(&mut self, trigger: Option<crate::PanicTrigger>) -> Result<(), KudelmaError> {
        self.send(Command::SetPanicTrigger(trigger))
    }
}

/// Refuses an untracked or out-of-range MIDI input id.
fn check_input_id(input: crate::MidiInputId) -> Result<(), KudelmaError> {
    if input.0 == 0 || input.0 >= crate::MAX_MIDI_INPUTS {
        return Err(KudelmaError::InvalidMidiInput(input.0));
    }
    Ok(())
}

/// What the controller knows about MIDI mappings beyond the graph: the
/// engine's feedback table, the last control change applied per mapping,
/// and screen edits the engine has not confirmed yet (MIDI learn, rules 2
/// and 3). Only this type touches that bookkeeping, so the order between
/// screen edits and control changes is kept in one place.
pub(super) struct MidiSync {
    /// What the engine's MIDI mappings did. Shared with the engine.
    feedback: Arc<MidiFeedback>,
    /// The last feedback sequence number applied, per mapping.
    seen: BTreeMap<MidiMappingId, u32>,
    /// Screen edits on mapped parameters that the engine has not confirmed
    /// yet: the token of the latest one, per mapping.
    edits: BTreeMap<MidiMappingId, u32>,
    /// The token the next screen edit gets. Never 0, which means none.
    next_edit: u32,
    /// The id the next mapping gets.
    next_mapping: u32,
}

impl MidiSync {
    /// No mappings yet, reading the engine's `feedback`.
    pub(super) fn new(feedback: Arc<MidiFeedback>) -> Self {
        Self {
            feedback,
            seen: BTreeMap::new(),
            edits: BTreeMap::new(),
            next_edit: 1,
            next_mapping: 1,
        }
    }

    /// What the engine's MIDI mappings did: the last control change and
    /// note, for learn.
    pub(super) fn feedback(&self) -> &Arc<MidiFeedback> {
        &self.feedback
    }

    /// A new mapping id.
    pub(super) fn new_mapping(&mut self) -> MidiMappingId {
        let id = MidiMappingId(self.next_mapping);
        self.next_mapping += 1;
        id
    }

    /// Keeps the mapping ID sequence when rebuilding an engine.
    pub(super) fn keep_mapping_ids(&mut self, previous: &Self) {
        self.next_mapping = previous.next_mapping;
    }

    /// Drops what is known about a mapping that is removed or replaced.
    pub(super) fn forget(&mut self, id: MidiMappingId) {
        self.seen.remove(&id);
        self.edits.remove(&id);
    }

    /// The token the next screen edit will carry. Read it to build the
    /// command, and call [`record_edit`](Self::record_edit) once the command
    /// is sent.
    pub(super) fn next_token(&self) -> u32 {
        self.next_edit
    }

    /// Notes that a screen edit on mapping `id` was sent with the token
    /// [`next_token`](Self::next_token) gave, and returns that token. Until
    /// the engine confirms it, [`sync`](Self::sync) ignores control changes
    /// on the mapping, because they came before the edit.
    pub(super) fn record_edit(&mut self, id: MidiMappingId) -> u32 {
        let token = self.next_edit;
        self.edits.insert(id, token);
        self.next_edit = self.next_edit.wrapping_add(1).max(1);
        token
    }

    /// The feedback sequence number the graph holds, per mapping, for the
    /// compiler. With a screen edit on its way, every control change so far
    /// is older than the graph's value.
    pub(super) fn synced(&self, graph: &Graph) -> BTreeMap<MidiMappingId, u32> {
        graph
            .midi_mappings()
            .filter_map(|(id, mapping)| {
                let entry = self.feedback.read(mapping.control);
                if self.edits.contains_key(&id) && entry.id == id {
                    Some((id, entry.sequence))
                } else {
                    self.seen.get(&id).map(|&sequence| (id, sequence))
                }
            })
            .collect()
    }

    /// Copies the values the engine's mappings set into `graph`. Returns the
    /// parameters that changed.
    pub(super) fn sync(&mut self, graph: &mut Graph) -> Vec<(ModuleId, usize)> {
        let mut changed = Vec::new();
        let mut updates = Vec::new();
        for (&id, mapping) in &graph.midi_mappings {
            let entry = self.feedback.read(mapping.control);
            let unseen = entry.id == id && self.seen.get(&id) != Some(&entry.sequence);
            let apply = match self.edits.get(&id) {
                // A screen edit is on its way to the engine. The graph has
                // its value already, and any control change read now came
                // before it, so wait.
                Some(&token) => {
                    let (applied, at) = self.feedback.read_edit(mapping.control);
                    if applied != token {
                        continue;
                    }
                    // The engine applied the edit. Only a control change it
                    // applied after the edit is new.
                    self.edits.remove(&id);
                    unseen && later(entry.sequence, at)
                }
                None => unseen,
            };
            if entry.id == id {
                self.seen.insert(id, entry.sequence);
            }
            // A waiting pickup set nothing in the engine, so a newer screen
            // edit in the graph must stay. Otherwise the graph takes exactly
            // what the engine set, and maps nothing itself.
            if apply && !entry.waiting {
                updates.push((mapping.target, mapping.param, self.feedback.result(mapping.control)));
            }
        }
        for (target, param, result) in updates {
            // The followers took the same value in the engine, so the graph
            // holds it for them too, and a commit before the next sync of
            // the copies compiles what plays (ADR-0040).
            let followers = graph.midi_followers(target, param).to_vec();
            if let Some(value) = graph.nodes.get_mut(&target).and_then(|node| node.params.get_mut(param)) {
                *value = result;
                changed.push((target, param));
            }
            for (follower, index) in followers {
                if let Some(value) = graph
                    .nodes
                    .get_mut(&follower)
                    .and_then(|node| node.params.get_mut(index))
                {
                    *value = result;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests;
