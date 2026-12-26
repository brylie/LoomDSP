//! Turning Key track on finds the note that plays a filter's sound, and
//! patches it into the filter's Pitch, in one undo step
//! (`docs/design/filters.md`, Key track).

use crate::App;
use kudelma_core::{Graph, InputRef, ModuleId, OutputRef, SignalType, Width};
use kudelma_modules::filter::key_track::{Tracks, is_on, tracks};
use kudelma_patch::hierarchy::{Direction, End};
use kudelma_patch::{Hierarchy, ModulePath, Tile};
use std::collections::{BTreeMap, BTreeSet};

/// What the status bar says when no single note is found.
pub(crate) const NO_NOTE: &str = "No note found: patch a pitch into Pitch.";

/// The name of the input that takes a note, on a module, a sub-patch, and a
/// slot. A player's own port may be spelled "Pitch".
const PITCH: &str = "pitch";

/// The cables of one level, as the player sees them.
struct Level<'a> {
    graph: &'a Graph,
    hierarchy: &'a Hierarchy,
    path: ModulePath,
    /// The output that feeds each input that has a cable.
    into: BTreeMap<End, End>,
}

impl<'a> Level<'a> {
    /// The level that `module` stands on.
    fn of(graph: &'a Graph, hierarchy: &'a Hierarchy, module: ModuleId) -> Self {
        let path = hierarchy.level_of(module);
        let cables = hierarchy.level_cables(graph, &path);
        Self {
            graph,
            hierarchy,
            path,
            into: cables.into_iter().map(|cable| (cable.to, cable.from)).collect(),
        }
    }

    /// The tile with the level id `lid`.
    fn tile(&self, lid: u32) -> Option<(ModuleId, Tile)> {
        let id = self.hierarchy.id_at(&self.path, lid)?;
        Some((id, self.hierarchy.tile(self.graph, id)?))
    }

    /// The module output behind `end`, through any sub-patch.
    fn output_behind(&self, end: &End) -> Option<OutputRef> {
        crate::patch_map::output_behind(self.graph, self.hierarchy, &self.path, end)
    }

    /// The kind of signal that `end` gives.
    fn signal(&self, end: &End) -> Option<SignalType> {
        let output = self.output_behind(end)?;
        let node = self.graph.node(output.module)?;
        Some(node.descriptor.outputs.get(output.port)?.signal)
    }

    /// True when `to`, an input of a tile, carries sound on through it: an
    /// audio input of a module, or any input of a sub-patch or a slot, where
    /// what feeds it is audio.
    fn carries_sound(&self, to: &End, from: &End) -> bool {
        let takes = match self.tile(to.0) {
            Some((id, Tile::Module)) => self.graph.node(id).is_some_and(|node| {
                node.descriptor
                    .inputs
                    .iter()
                    .any(|port| port.name == to.1 && port.signal == SignalType::Audio)
            }),
            Some(_) => true,
            None => false,
        };
        // A Patch input with nothing behind it gives no signal, and the
        // search still has to reach it.
        takes && self.signal(from).is_none_or(|signal| signal == SignalType::Audio)
    }

    /// The note that plays the sound `sound` takes in: what feeds the Pitch
    /// of the first tile up each path that has one with a cable. Where a
    /// path comes in from outside the sub-patch, the note is its own Pitch
    /// input. `None` for no note, and for two that differ.
    fn note_of(&self, sound: &End) -> Option<End> {
        let mut found = BTreeSet::new();
        let mut seen = BTreeSet::from([sound.0]);
        let mut from_outside = false;
        let mut work = vec![self.into.get(sound)?.0];
        while let Some(lid) = work.pop() {
            if !seen.insert(lid) {
                continue;
            }
            if let Some((_, Tile::Port(Direction::Input, _))) = self.tile(lid) {
                from_outside = true;
                continue;
            }
            let fed = || {
                self.into
                    .range((lid, String::new())..)
                    .take_while(move |(to, _)| to.0 == lid)
            };
            if let Some((_, note)) = fed().find(|(to, _)| to.1.eq_ignore_ascii_case(PITCH)) {
                found.insert(note.clone());
                continue;
            }
            let through = fed().filter(|(to, from)| self.carries_sound(to, from));
            work.extend(through.map(|(_, from)| from.0));
        }
        if from_outside {
            let tiles = self.hierarchy.structural_tiles(&self.path);
            let own = tiles.into_iter().find_map(|(id, tile)| match tile {
                Tile::Port(Direction::Input, name) if name.eq_ignore_ascii_case(PITCH) => {
                    Some((self.hierarchy.path_of(id).last(), "out".to_string()))
                }
                _ => None,
            });
            found.extend(own.filter(|end| self.output_behind(end).is_some()));
        }
        let mut found = found.into_iter();
        match (found.next(), found.next()) {
            (Some(note), None) if note.0 != sound.0 => Some(note),
            _ => None,
        }
    }
}

/// How `find` patches the note.
struct Patch {
    level: ModulePath,
    /// The note's output, in the level's ids.
    note: End,
    /// True when the note's cable now goes into Cutoff, and moves.
    from_cutoff: bool,
}

/// Where the note for `filter` is, by the rules of the spec: its cable in
/// Cutoff if that carries a pitch, or else the note of its sound. A note with
/// more voices than the sound has is none: the filter would play the whole
/// mix once for each voice.
fn find(
    graph: &Graph,
    hierarchy: &Hierarchy,
    width: &dyn Fn(OutputRef) -> Width,
    filter: ModuleId,
    at: Tracks,
) -> Option<Patch> {
    let level = Level::of(graph, hierarchy, filter);
    let inputs = graph.node(filter)?.descriptor.inputs;
    let lid = hierarchy.path_of(filter).last();
    let end = |input: usize| (lid, inputs[input].name.to_string());
    if let Some(note) = level.into.get(&end(at.cutoff))
        && level.signal(note) == Some(SignalType::Pitch)
    {
        return Some(Patch {
            note: note.clone(),
            level: level.path,
            from_cutoff: true,
        });
    }
    let sound = end(at.sound);
    let note = level.note_of(&sound)?;
    let voices = |end: &End| level.output_behind(end).map_or(1, |output| width(output).voices);
    if voices(&note) > voices(level.into.get(&sound)?) {
        return None;
    }
    Some(Patch {
        note,
        level: level.path,
        from_cutoff: false,
    })
}

/// True while the note on `node`'s Pitch moves its cutoff: Key track is on,
/// and a cable reaches Pitch.
pub(crate) fn is_tracking(graph: &Graph, id: ModuleId, node: &kudelma_core::Node) -> bool {
    tracks(node.descriptor).is_some_and(|at| {
        is_on(node.params[at.switch])
            && graph
                .source_of(InputRef {
                    module: id,
                    port: at.pitch,
                })
                .is_some()
    })
}

impl App {
    /// The parts of `module`'s key tracking, when `index` is its switch, it is
    /// off, and `value` turns it on.
    pub(crate) fn turns_key_track_on(&self, module: ModuleId, index: usize, value: f32) -> Option<Tracks> {
        let node = self.session.controller.graph().node(module)?;
        tracks(node.descriptor).filter(|at| at.switch == index && is_on(value) && !is_on(node.params[index]))
    }

    /// Patches the note into `filter`'s Pitch, before its switch goes on.
    /// Returns what the status bar says then, or `Err` when the switch must
    /// stay off. With a cable in Pitch there is nothing to do or say.
    pub(crate) fn patch_the_note(&mut self, filter: ModuleId, at: Tracks) -> Result<Option<String>, ()> {
        let (graph, hierarchy) = (self.session.controller.graph(), &self.session.hierarchy);
        let Some(node) = graph.node(filter) else { return Err(()) };
        let name = |input: usize| node.descriptor.inputs[input].name.to_string();
        let lid = hierarchy.path_of(filter).last();
        let (to, cutoff) = ((lid, name(at.pitch)), (lid, name(at.cutoff)));
        let level = hierarchy.level_of(filter);
        let pitch = InputRef {
            module: filter,
            port: at.pitch,
        };
        if graph.source_of(pitch).is_some() || hierarchy.has_link_into(&level, &to) {
            return Ok(None);
        }
        let report = self.session.controller.last_report();
        let Some(patch) = find(graph, hierarchy, &|output| report.width(output), filter, at) else {
            self.alerts.warn(NO_NOTE);
            return Err(());
        };
        let said = format!("Key track follows {}.", self.end_name(&patch.level, &patch.note));
        let direct = self.module_output(&patch.level, &patch.note);
        // The new cable first, so a refusal leaves the old one.
        let connected = match direct {
            Some(output) => match self.session.controller.connect(output, pitch) {
                Ok(_) => true,
                Err(error) => {
                    self.alerts.warn(error.to_string());
                    false
                }
            },
            None => self.change_hierarchy("connect", |h, _| {
                h.connect(&patch.level, patch.note.clone(), to);
                Ok(())
            }),
        };
        if !connected {
            return Err(());
        }
        if patch.from_cutoff {
            if self.session.hierarchy.has_link_into(&patch.level, &cutoff) {
                self.change_hierarchy("disconnect", |h, _| {
                    h.disconnect(&patch.level, &cutoff);
                    Ok(())
                });
            } else {
                let _ = self.session.controller.disconnect(InputRef {
                    module: filter,
                    port: at.cutoff,
                });
            }
        }
        if !self.commit() {
            return Err(());
        }
        Ok(Some(said))
    }

    /// Turns a filter's Key track on when the player has patched its Pitch by
    /// hand, inside that edit.
    pub(crate) fn note_patched(&mut self, module: u32, input: usize) {
        let id = ModuleId(module);
        let node = self.session.controller.graph().node(id);
        let Some(at) = node
            .and_then(|node| tracks(node.descriptor))
            .filter(|at| at.pitch == input)
        else {
            return;
        };
        if self.turns_key_track_on(id, at.switch, 1.0).is_some() {
            self.set_param(module, at.switch, 1.0);
        }
    }

    /// The module output `end` is on `level`, or `None` for a port, a
    /// sub-patch, or a slot.
    fn module_output(&self, level: &ModulePath, end: &End) -> Option<OutputRef> {
        let graph = self.session.controller.graph();
        let module = self.session.hierarchy.id_at(level, end.0)?;
        crate::patch_map::output_named(graph, module, &end.1)
    }

    /// An output's name for the status bar, as "MIDI Note #3: Pitch". A
    /// sub-patch's own input is "the Pitch input".
    fn end_name(&self, level: &ModulePath, end: &End) -> String {
        let (graph, hierarchy) = (self.session.controller.graph(), &self.session.hierarchy);
        let names = crate::modulation::Names::new(graph, hierarchy);
        if let Some(output) = self.module_output(level, end) {
            return names.source(output);
        }
        let Some(tile) = hierarchy.id_at(level, end.0) else {
            return end.1.clone();
        };
        match hierarchy.tile(graph, tile) {
            Some(Tile::Port(_, name)) => format!("the {name} input"),
            _ => names
                .structural_endpoint(level, tile, &end.1)
                .unwrap_or_else(|| end.1.clone()),
        }
    }

    /// What the switch at widget `index` of tile `tile` follows, in words,
    /// when it is a Key track that is on.
    pub(crate) fn follows_words(
        &self,
        tile: u32,
        index: usize,
        kind: &kudelma_canvas::WidgetViewKind,
    ) -> Option<String> {
        if !matches!(kind, kudelma_canvas::WidgetViewKind::Toggle { .. }) {
            return None;
        }
        let part = kudelma_canvas::ControlPart::Main;
        let target = self.control_target(tile, crate::surface::WidgetIndex(index), part)?;
        let node = self.session.controller.graph().node(target.module)?;
        tracks(node.descriptor).filter(|at| at.switch == target.index)?;
        Some(format!("follows {}", self.key_track_follows(target.module)?))
    }

    /// What `module`'s Key track follows while it is on, as "MIDI Note #3:
    /// Pitch", for a screen reader.
    pub(crate) fn key_track_follows(&self, module: ModuleId) -> Option<String> {
        let graph = self.session.controller.graph();
        let node = graph.node(module).filter(|node| is_tracking(graph, module, node))?;
        let at = tracks(node.descriptor)?;
        let level = Level::of(graph, &self.session.hierarchy, module);
        let to = (
            self.session.hierarchy.path_of(module).last(),
            node.descriptor.inputs[at.pitch].name.to_string(),
        );
        Some(self.end_name(&level.path, level.into.get(&to)?))
    }
}

#[cfg(test)]
mod tests;
