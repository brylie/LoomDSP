//! Undo and redo (`docs/design/undo.md`).
//!
//! An edit is recorded by comparing the patch before and after it. The
//! difference is a [`Step`]: only the modules, cables, assignments, and MIDI
//! mappings that changed, each with its old and new value. Undo applies the
//! old side, redo the new side, through the same [`Controller`] methods an
//! edit uses. Nothing here runs on the audio thread.
//!
//! Why compare states: one user action can touch several things (a delete
//! takes cables, assignments, and mappings with it). A difference holds all
//! of them in one step, with no per-edit inverse to keep in step with the
//! controller.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names saved in a patch, a clipboard, or an undo step (ADR-0080)"
)]

use kudelma_canvas::CanvasEvent;
use kudelma_core::{
    Assignment, AssignmentId, Buffer, ButtonMode, Controller, InputRef, KudelmaError, MidiControl, MidiMappingOptions,
    ModuleDescriptor, ModuleId, Node, OutputRef, ParamRange, RawData, SlotData,
};
use kudelma_patch::{Hierarchy, ModulePath};
use std::collections::{BTreeMap, BTreeSet};

mod audio;

pub use audio::{AUDIO_LIMIT, held_places};

/// What a mapping is, leaving out its session id: the control and its options.
type MidiLink = (MidiControl, MidiMappingOptions);

/// Where a tile that is not a module (an instance or a port) sits: its
/// position and its saved size.
type TileLayout = (Option<(f32, f32)>, Option<(u8, u8)>);

/// The history keeps this many steps. The oldest is dropped first.
pub const LIMIT: usize = 200;

/// One module as the patch holds it.
#[derive(Clone)]
pub struct ModuleState {
    descriptor: &'static ModuleDescriptor,
    /// Owned data for an unavailable module.
    unknown: Option<kudelma_core::UnknownModule>,
    /// The user's label, for every module (clipboard.md, rule 9).
    label: Option<String>,
    params: Vec<f32>,
    /// The selected control range of each parameter (control-ranges.md).
    ranges: Vec<Option<ParamRange>>,
    /// The data of each slot (module-data.md). Audio is shared, not copied.
    data: Vec<SlotData>,
    /// The slots whose audio was dropped for memory, and is in no file: what
    /// they held is not known any more.
    dropped: BTreeSet<usize>,
    /// Data this build does not know.
    raw_data: BTreeMap<String, RawData>,
    position: Option<(f32, f32)>,
    /// Optional tile dimensions in grid units.
    size: Option<(u8, u8)>,
    /// The engine slots the module took when the step was recorded: 1 for
    /// one that runs DSP, plus its stereo and voice copies
    /// (`Controller::slots_of`). A module put back counts this many
    /// (sub-patches.md, The module limit). Not part of what the module is,
    /// so a step never records a module only because its width changed.
    slots: usize,
}

impl ModuleState {
    /// Whether going from `have` to this state, of the same module, changes
    /// what its data slot `index` holds.
    fn changes_data(&self, have: &Self, index: usize) -> bool {
        // Dropped for memory: not known any more, so the slot stays as it is.
        // After a step that left a slot so, the slot may hold anything.
        !self.dropped.contains(&index)
            && (have.dropped.contains(&index) || self.data.get(index) != have.data.get(index))
    }
}

impl PartialEq for ModuleState {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.descriptor, other.descriptor)
            && self.unknown == other.unknown
            && self.label == other.label
            && self.params == other.params
            && self.ranges == other.ranges
            && self.data == other.data
            && self.raw_data == other.raw_data
            && self.position == other.position
            && self.size == other.size
    }
}

/// The data of each slot of `node`.
fn data_of(node: &Node) -> Vec<SlotData> {
    (0..node.descriptor.data.len())
        .filter_map(|index| node.data(index).cloned())
        .collect()
}

/// What the patch holds that undo covers.
#[derive(Clone, PartialEq, Default)]
pub struct Snapshot {
    modules: BTreeMap<u32, ModuleState>,
    cables: BTreeMap<InputRef, OutputRef>,
    assignments: BTreeMap<AssignmentId, Assignment>,
    /// The control mapped to each parameter and its options, by module and
    /// parameter. Mapping IDs are left out: no step refers to them.
    midi: BTreeMap<(u32, usize), MidiLink>,
    /// The sub-patch hierarchy (ADR-0039): collapsing and dissolving change
    /// only this.
    hierarchy: Hierarchy,
    /// Where the instance and port tiles sit, by flat id.
    layouts: BTreeMap<u32, TileLayout>,
    /// The level the canvas showed when the snapshot was taken, which is
    /// the level an edit is made on.
    level: ModulePath,
}

impl Snapshot {
    /// Reads a flat patch with no saved sizes: for tests and for replaying
    /// a graph into a new engine.
    #[cfg(test)]
    pub fn take(controller: &Controller, positions: &BTreeMap<u32, (f32, f32)>) -> Self {
        Self::take_with_sizes(controller, positions, &BTreeMap::new())
    }

    /// Reads a flat patch and its saved tile dimensions.
    #[cfg(test)]
    pub fn take_with_sizes(
        controller: &Controller,
        positions: &BTreeMap<u32, (f32, f32)>,
        sizes: &BTreeMap<u32, (u8, u8)>,
    ) -> Self {
        let mut hierarchy = Hierarchy::flat();
        hierarchy.adopt(controller.graph());
        Self::take_full(controller, &hierarchy, &ModulePath::root(), positions, sizes)
    }

    /// Reads the patch: the graph, the hierarchy, and where every tile
    /// sits, with `level` the one the canvas shows.
    pub fn take_full(
        controller: &Controller,
        hierarchy: &Hierarchy,
        level: &ModulePath,
        positions: &BTreeMap<u32, (f32, f32)>,
        sizes: &BTreeMap<u32, (u8, u8)>,
    ) -> Self {
        let graph = controller.graph();
        let layouts = positions
            .keys()
            .chain(sizes.keys())
            .filter(|id| graph.node(ModuleId(**id)).is_none())
            .map(|&id| (id, (positions.get(&id).copied(), sizes.get(&id).copied())))
            .collect();
        // What exists only while a slot fades is no part of the patch
        // (sub-patches.md, How a swap crossfades), so a step never adds or
        // removes it; the hierarchy is kept without the fade.
        let transient = hierarchy.undo_skip_ids();
        let mut without_fades = hierarchy.clone();
        without_fades.carry_fading_from(&Hierarchy::flat());
        Self {
            hierarchy: without_fades,
            layouts,
            level: level.clone(),
            modules: graph
                .nodes()
                .filter(|(id, _)| !transient.contains(id))
                .map(|(id, node)| {
                    (
                        id.0,
                        ModuleState {
                            descriptor: node.descriptor,
                            unknown: node.unknown.clone(),
                            label: node.label.clone(),
                            // A transient value is a live gesture, not an
                            // edit, so undo sees it at its default
                            // (transient-params.md).
                            params: node.descriptor.saved_values(&node.params),
                            ranges: (0..node.params.len()).map(|index| node.range(index)).collect(),
                            data: data_of(node),
                            dropped: BTreeSet::new(),
                            raw_data: node.raw_data.clone(),
                            position: positions.get(&id.0).copied(),
                            size: sizes.get(&id.0).copied(),
                            slots: controller.slots_of(id),
                        },
                    )
                })
                .collect(),
            cables: graph
                .cables()
                .filter(|(from, to)| !transient.contains(&from.module) && !transient.contains(&to.module))
                .map(|(from, to)| (to, from))
                .collect(),
            // One from a swap fade is recorded from the new part's output
            // behind it, as the file writes it.
            assignments: graph
                .assignments()
                .map(|(id, a)| {
                    let mut a = *a;
                    if let Some(source) = hierarchy.output_behind_fade(graph, a.source) {
                        a.source = source;
                    }
                    (id, a)
                })
                .filter(|(_, a)| !transient.contains(&a.source.module) && !transient.contains(&a.target))
                .collect(),
            midi: graph
                .midi_mappings()
                .filter(|(_, m)| !transient.contains(&m.target))
                .map(|(_, m)| ((m.target.0, m.param), (m.control, m.options)))
                .collect(),
        }
    }
}

type Pair<T> = (Option<T>, Option<T>);

/// An exposed item that a step renamed. What the player has on it, such as
/// the focus, goes by its name, so the app moves that along with the step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renamed {
    /// The sub-patch on whose surface it is, or the root for the front panel.
    pub level: ModulePath,
    /// Its name before.
    pub from: String,
    /// Its name after.
    pub to: String,
}

impl Renamed {
    /// The name it has before the step runs, and the one it has then.
    pub fn sides(&self, forward: bool) -> (&str, &str) {
        if forward {
            (&self.from, &self.to)
        } else {
            (&self.to, &self.from)
        }
    }
}

/// What a pair goes from and to: new values going forward (redo), old ones
/// going back (undo).
fn sides<T>(pair: &Pair<T>, forward: bool) -> (&Option<T>, &Option<T>) {
    if forward {
        (&pair.0, &pair.1)
    } else {
        (&pair.1, &pair.0)
    }
}

/// One undo step: what changed, as (before, after) pairs.
#[derive(Clone)]
pub struct Step {
    name: String,
    modules: BTreeMap<u32, Pair<ModuleState>>,
    cables: BTreeMap<InputRef, Pair<OutputRef>>,
    assignments: BTreeMap<AssignmentId, Pair<Assignment>>,
    midi: BTreeMap<(u32, usize), Pair<MidiLink>>,
    /// The hierarchy before and after, when it changed.
    hierarchy: Option<(Hierarchy, Hierarchy)>,
    /// Instance and port tiles that moved, appeared, or went.
    layouts: BTreeMap<u32, Pair<TileLayout>>,
    /// Tiles whose level changed: the members of a collapse or a dissolve.
    moved: BTreeSet<u32>,
    /// The level the edit was made on, which undo and redo show
    /// (sub-patches.md, Undo across levels).
    level: ModulePath,
    /// The exposed items that it renamed, in order.
    renamed: Vec<Renamed>,
    /// The audio the step holds, each load once.
    audio: Vec<std::sync::Arc<Buffer>>,
    /// What was dropped for memory that the step needs.
    lost: audio::Lost,
}

impl Step {
    /// What the step did, for the toolbar and the status bar.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Gives the step the name of the command that made it, such as
    /// "paste Filter", in place of the name read from what changed.
    pub fn rename(&mut self, name: String) {
        self.name = name;
    }

    /// Says which exposed items the step renamed, in order.
    pub fn note_renamed(&mut self, renamed: Vec<Renamed>) {
        self.renamed = renamed;
    }

    /// The names that the step changes when it runs this way, in order: the
    /// surface's level, the name there is, and the name it has then.
    pub fn renames(&self, forward: bool) -> Vec<(&ModulePath, &str, &str)> {
        let mut renames: Vec<_> = (self.renamed.iter())
            .map(|renamed| {
                let (from, to) = renamed.sides(forward);
                (&renamed.level, from, to)
            })
            .collect();
        if !forward {
            renames.reverse();
        }
        renames
    }

    /// The tiles the step touched: modules whose state changed, instance
    /// and port tiles that moved, and tiles that changed level.
    pub fn touched_modules(&self) -> impl Iterator<Item = u32> + '_ {
        self.modules
            .keys()
            .chain(self.layouts.keys())
            .chain(self.moved.iter())
            .copied()
    }

    /// The level the edit was made on.
    pub fn level(&self) -> &ModulePath {
        &self.level
    }
}

/// True if a canvas event is an edit, and so becomes a step. Views,
/// selection, and the transport are not edits. A momentary button hold is
/// a performance action, not an edit (undo.md, What is not undoable), so
/// only a button in toggle mode makes a step.
pub fn is_edit(controller: &Controller, hierarchy: &kudelma_patch::Hierarchy, event: &CanvasEvent) -> bool {
    match *event {
        CanvasEvent::Move { .. }
        | CanvasEvent::Resize { .. }
        | CanvasEvent::Connect { .. }
        | CanvasEvent::Disconnect(_)
        | CanvasEvent::Assign { .. }
        | CanvasEvent::AssignDrop { .. }
        | CanvasEvent::DragDepth { .. }
        | CanvasEvent::Delete(_)
        | CanvasEvent::SetControl { .. }
        | CanvasEvent::SetValue { .. }
        | CanvasEvent::TypedValue { .. }
        | CanvasEvent::TypedPart { .. }
        | CanvasEvent::ResetControl { .. }
        // Up and Down change a Keys widget's octave, one undo step each. Its
        // keys are gestures and make none (panel-widgets.md, Keys).
        | CanvasEvent::KeysOctave { .. } => true,
        // Space flips the Transport's Run toggle, an edit like a click.
        CanvasEvent::ToggleRun => controller.transport_module().is_some(),
        CanvasEvent::ButtonPressed { module, widget }
        | CanvasEvent::ButtonReleased { module, widget }
        | CanvasEvent::ButtonArrow { module, widget, .. } => {
            !is_momentary_button(controller, hierarchy, module, widget)
        }
        _ => false,
    }
}

/// True if the button's stored mode is momentary.
fn is_momentary_button(
    controller: &Controller,
    hierarchy: &kudelma_patch::Hierarchy,
    module: u32,
    widget: usize,
) -> bool {
    let graph = controller.graph();
    crate::surface::control_target(
        graph,
        hierarchy,
        module,
        crate::surface::WidgetIndex(widget),
        kudelma_canvas::ControlPart::Main,
    )
    .is_some_and(|target| {
        let kudelma_core::WidgetKind::Button { mode, .. } = target.kind else {
            return false;
        };
        graph
            .node(target.module)
            .and_then(|n| n.descriptor.button_mode_for(mode, &n.params))
            == Some(ButtonMode::Momentary)
    })
}

/// Compares the patch before and after an edit. `touched` lists the
/// parameters the app set itself. A parameter with a MIDI mapping may also
/// move by hardware, and that is not an edit (undo.md, Mapped parameters), so
/// a change on a mapped parameter counts only if it is in `touched`.
/// Returns `None` when the edit changed nothing.
pub fn diff(before: &Snapshot, after: &Snapshot, touched: &BTreeSet<(u32, usize)>) -> Option<Step> {
    let mapped = |module: u32, index: usize| {
        before.midi.contains_key(&(module, index)) || after.midi.contains_key(&(module, index))
    };
    let mut step = Step {
        name: String::new(),
        modules: BTreeMap::new(),
        cables: BTreeMap::new(),
        assignments: BTreeMap::new(),
        midi: BTreeMap::new(),
        hierarchy: (before.hierarchy != after.hierarchy).then(|| (before.hierarchy.clone(), after.hierarchy.clone())),
        layouts: BTreeMap::new(),
        moved: BTreeSet::new(),
        level: before.level.clone(),
        renamed: Vec::new(),
        audio: Vec::new(),
        lost: audio::Lost::default(),
    };
    for id in before
        .layouts
        .keys()
        .chain(after.layouts.keys())
        .collect::<BTreeSet<_>>()
    {
        let (old, new) = (before.layouts.get(id), after.layouts.get(id));
        if old != new {
            step.layouts.insert(*id, (old.copied(), new.copied()));
        }
    }
    if step.hierarchy.is_some() {
        // A tile whose path changed moved to another level.
        for (path, id) in before.hierarchy.ids().paths() {
            if after.hierarchy.ids().path_of(id).is_some_and(|now| now != path) {
                step.moved.insert(id.0);
            }
        }
    }
    for id in before
        .modules
        .keys()
        .chain(after.modules.keys())
        .collect::<BTreeSet<_>>()
    {
        let old = before.modules.get(id);
        let mut new = after.modules.get(id).cloned();
        if let (Some(old), Some(new)) = (old, new.as_mut()) {
            for index in 0..new.params.len().min(old.params.len()) {
                if mapped(*id, index) && !touched.contains(&(*id, index)) {
                    new.params[index] = old.params[index];
                }
            }
        }
        if old != new.as_ref() {
            step.modules.insert(*id, (old.cloned(), new));
        }
    }
    for input in before.cables.keys().chain(after.cables.keys()).collect::<BTreeSet<_>>() {
        let (old, new) = (before.cables.get(input), after.cables.get(input));
        if old != new {
            step.cables.insert(*input, (old.copied(), new.copied()));
        }
    }
    for id in before
        .assignments
        .keys()
        .chain(after.assignments.keys())
        .collect::<BTreeSet<_>>()
    {
        let (old, new) = (before.assignments.get(id), after.assignments.get(id));
        if old != new {
            step.assignments.insert(*id, (old.copied(), new.copied()));
        }
    }
    for key in before.midi.keys().chain(after.midi.keys()).collect::<BTreeSet<_>>() {
        let (old, new) = (before.midi.get(key), after.midi.get(key));
        if old != new {
            step.midi.insert(*key, (old.copied(), new.copied()));
        }
    }
    if step.modules.is_empty()
        && step.cables.is_empty()
        && step.assignments.is_empty()
        && step.midi.is_empty()
        && step.hierarchy.is_none()
        && step.layouts.is_empty()
    {
        return None;
    }
    step.name = name(&step, &after.hierarchy);
    Some(step)
}

/// Names a step in the words the user sees on screen.
fn name(step: &Step, hierarchy: &Hierarchy) -> String {
    let count = |n: usize, one: String, noun: &str| if n == 1 { one } else { format!("{n} {noun}") };
    if step.modules.is_empty() && step.cables.is_empty() && step.assignments.is_empty() && step.midi.is_empty() {
        // Only tiles moved, or only the hierarchy changed. A command that
        // changes the hierarchy names its own step.
        if step.hierarchy.is_some() {
            return "change sub-patch".to_string();
        }
        let first = step
            .layouts
            .keys()
            .next()
            .and_then(|id| hierarchy.tile_name(ModuleId(*id)));
        return format!(
            "move {}",
            count(step.layouts.len(), first.unwrap_or_else(|| "tile".to_string()), "tiles")
        );
    }
    let added: Vec<&ModuleState> = step
        .modules
        .values()
        .filter_map(|(o, n)| o.is_none().then_some(n.as_ref()).flatten())
        .collect();
    let removed: Vec<&ModuleState> = step
        .modules
        .values()
        .filter_map(|(o, n)| n.is_none().then_some(o.as_ref()).flatten())
        .collect();
    if !removed.is_empty() {
        return format!(
            "delete {}",
            count(removed.len(), removed[0].descriptor.name.to_string(), "modules")
        );
    }
    if !added.is_empty() {
        return format!(
            "add {}",
            count(added.len(), added[0].descriptor.name.to_string(), "modules")
        );
    }
    if let Some((control, _)) = step.midi.values().find_map(|(_, new)| *new) {
        // The control left another parameter: the mapping moved.
        if step
            .midi
            .values()
            .any(|(old, new)| old.is_some_and(|(left, _)| left == control) && new.is_none())
        {
            return "move MIDI mapping".to_string();
        }
        // The same control on the same parameter: only its options changed.
        if step
            .midi
            .values()
            .any(|(old, new)| matches!((old, new), (Some((a, _)), Some((b, _))) if a == b))
        {
            return "change MIDI mapping".to_string();
        }
        return format!("learn {control}");
    }
    if !step.midi.is_empty() {
        return "remove MIDI mapping".to_string();
    }
    if !step.cables.is_empty() {
        let added = step.cables.values().filter(|(_, n)| n.is_some()).count();
        let removed = step.cables.values().filter(|(o, _)| o.is_some()).count();
        return match (added, removed) {
            (0, _) => "remove cable".to_string(),
            (_, 0) => "connect cable".to_string(),
            (1, 1) if step.cables.len() == 2 => "move cable".to_string(),
            _ => "connect cable".to_string(),
        };
    }
    if !step.assignments.is_empty() {
        return match step.assignments.values().next() {
            Some((None, _)) => "add modulation",
            Some((_, None)) => "remove modulation",
            _ => "change modulation",
        }
        .to_string();
    }
    if let Some((_, Some(module))) = step.modules.values().find(|(old, new)| {
        old.as_ref()
            .zip(new.as_ref())
            .is_some_and(|(old, new)| old.size != new.size)
    }) {
        return format!("resize {}", module.descriptor.name);
    }
    if let Some((_, Some(module))) = step.modules.values().find(|(old, new)| {
        old.as_ref()
            .zip(new.as_ref())
            .is_some_and(|(old, new)| old.label != new.label)
    }) {
        return if module.unknown.is_some() {
            "label unknown module".to_string()
        } else {
            format!("label {}", module.descriptor.name)
        };
    }
    // A new range, with or without the value it clamped.
    for (old, new) in step.modules.values() {
        if let (Some(old), Some(new)) = (old, new)
            && let Some(index) = (0..new.ranges.len()).find(|&i| old.ranges.get(i) != new.ranges.get(i))
        {
            return format!(
                "change {} {} range",
                new.descriptor.name, new.descriptor.params[index].label
            );
        }
    }
    // The first data slot that changed, in the module's own order.
    for (old, new) in step.modules.values() {
        if let (Some(old), Some(new)) = (old, new)
            && let Some(index) = (0..new.data.len()).find(|&index| new.changes_data(old, index))
        {
            let (name, spec) = (new.descriptor.name, &new.descriptor.data[index]);
            // A wavetable slot: a built-in table, or the same audio in new
            // frames, is no file loaded (wavetables.md, In the inspector).
            if spec.buffer().is_some_and(|limits| limits.wavetable) {
                match (old.data.get(index), new.data.get(index)) {
                    (_, Some(SlotData::Builtin(_))) => return format!("change table of {name}"),
                    (Some(SlotData::Buffer(old)), Some(SlotData::Buffer(new))) if old.same_source(new) => {
                        return format!("change frame length of {name}");
                    }
                    _ => {}
                }
            }
            return match spec.buffer() {
                Some(_) => format!("load audio file into {name}"),
                None => format!("change {name} {}", spec.label),
            };
        }
    }
    let moved: Vec<&ModuleState> = step
        .modules
        .values()
        .filter(|(o, n)| o.as_ref().zip(n.as_ref()).is_some_and(|(o, n)| o.params == n.params))
        .filter_map(|(o, _)| o.as_ref())
        .collect();
    if moved.len() == step.modules.len() {
        return format!(
            "move {}",
            count(moved.len(), moved[0].descriptor.name.to_string(), "modules")
        );
    }
    let mut changes = Vec::new();
    for (old, new) in step.modules.values() {
        if let (Some(old), Some(new)) = (old, new) {
            for (index, (a, b)) in old.params.iter().zip(&new.params).enumerate() {
                if a != b {
                    changes.push((new.descriptor, index));
                }
            }
        }
    }
    match changes.as_slice() {
        [(descriptor, index)] => format!("change {} {}", descriptor.name, descriptor.params[*index].label),
        [(descriptor, _), rest @ ..] if rest.iter().all(|(d, _)| std::ptr::eq(*d, *descriptor)) => {
            format!("change {} settings", descriptor.name)
        }
        _ => format!("change {} parameters", changes.len()),
    }
}

/// The step that takes the patch from `now` back to `then`, with every
/// parameter counted, mapped or not: what takes back the rest of a step
/// refused part-way (sub-patches.md, The module limit).
pub(crate) fn back_to(now: &Snapshot, then: &Snapshot) -> Option<Step> {
    let touched = now
        .modules
        .iter()
        .chain(&then.modules)
        .flat_map(|(id, m)| (0..m.params.len()).map(move |index| (*id, index)))
        .collect();
    diff(now, then, &touched)
}

/// The slots a step swaps, from the side it leaves to the side it goes to:
/// each slot on both sides whose part differs, with the part it holds now
/// and the part it takes, by level id. A slot that appears or goes (Make
/// slot, Dissolve slot) is a plain hierarchy change, not a swap.
fn swaps(step: &Step, forward: bool) -> Vec<(ModuleId, Option<u32>, Option<u32>)> {
    let Some((before, after)) = &step.hierarchy else {
        return Vec::new();
    };
    let (from, to) = if forward { (before, after) } else { (after, before) };
    to.slots_differing_from(from)
        .into_iter()
        .filter_map(|slot| Some((slot, from.slot(slot)?.part, to.slot(slot)?.part)))
        .collect()
}

/// True when the step swaps a slot's part ([`apply_fills`] and
/// [`apply_removals`] have something to do).
pub(crate) fn swaps_a_slot(step: &Step, forward: bool) -> bool {
    !swaps(step, forward).is_empty()
}

/// Every flat id at or under the part of a slot the step swaps, on either
/// side: what the swap itself adds and removes, so the rest of the step,
/// and its count of room, leave them alone. [`check`], [`apply_fills`],
/// [`apply_removals`], and [`apply_rest`] all take them from here, so they
/// never disagree, and copy 0's part is never counted twice.
pub(crate) fn swapped_ids(step: &Step, forward: bool) -> BTreeSet<u32> {
    let mut ids = BTreeSet::new();
    let Some((before, after)) = &step.hierarchy else {
        return ids;
    };
    let (from, to) = if forward { (before, after) } else { (after, before) };
    // Every flat id at or under a part's path: a sub-patch part brings its
    // inner modules.
    let under = |side: &Hierarchy, path: &ModulePath| -> Vec<u32> {
        side.ids()
            .paths()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(_, id)| id.0)
            .collect()
    };
    for (slot, have, want) in swaps(step, forward) {
        let level = to.level_of(slot);
        if let Some(lid) = have {
            ids.extend(under(from, &level.child(lid)));
        }
        if let Some(lid) = want {
            ids.extend(under(to, &level.child(lid)));
        }
    }
    ids
}

/// Checks that a step can be applied, before anything changes (undo.md,
/// rule 10). A refusal leaves the patch and the history as they were. A
/// slot the step swaps must still be in `hierarchy`, the live one. The
/// modules the step puts back outside its swapped slots must fit the
/// engine's free slots, each counted at the width it had when the step was
/// recorded. Returns that count: the room the rest of the step needs, which
/// `App::step` keeps free when it measures the swaps (sub-patches.md, The
/// module limit).
pub fn check(step: &Step, forward: bool, controller: &Controller, hierarchy: &Hierarchy) -> Result<usize, String> {
    let swaps = swaps(step, forward);
    if swaps.iter().any(|(slot, _, _)| hierarchy.slot(*slot).is_none()) {
        return Err(kudelma_patch::hierarchy::SLOT_GONE_TEXT.to_string());
    }
    let swapped = swapped_ids(step, forward);
    let mut needed: usize = 0;
    for (id, pair) in &step.modules {
        let (have, want) = sides(pair, forward);
        if let (None, Some(state)) = (have, want) {
            if state.unknown.is_none() && controller.registry().resolve(&state.descriptor.kind()).is_err() {
                return Err(format!("{} is no longer available", state.descriptor.name));
            }
            if state.descriptor.role.factory().is_some() && !swapped.contains(id) {
                needed = needed.saturating_add(state.slots.max(1));
            }
        }
    }
    if needed > controller.free_module_slots() {
        return Err(no_room_text(step, forward, controller, hierarchy));
    }
    if commands_needed(step, forward, &swapped, hierarchy) > controller.free_commands() {
        return Err(BUSY.to_string());
    }
    Ok(needed)
}

/// Why an edit or a step of Undo that must be whole is refused, where the
/// engine's queue has no room for all of it.
pub(crate) const BUSY: &str = "the audio engine is still busy with earlier edits. Try again";

/// The most commands one side of a step sends before it is committed: one for
/// each value or range it changes in a module that stays, and one for all of
/// its audio. The stack copies of those modules follow in the sync that comes
/// after: one more for each value in each copy, and one for all their audio.
/// Modules that come back take their values with them.
fn commands_needed(step: &Step, forward: bool, swapped: &BTreeSet<u32>, hierarchy: &Hierarchy) -> usize {
    let mut values = 0;
    let (mut data, mut copied_data) = (0, 0);
    for (id, pair) in &step.modules {
        let (Some(have), Some(want)) = sides(pair, forward) else {
            continue;
        };
        if swapped.contains(id) {
            continue;
        }
        let changed = |index: &usize| {
            have.params.get(*index) != want.params.get(*index) || have.ranges.get(*index) != want.ranges.get(*index)
        };
        let copies = hierarchy.copies_of(ModuleId(*id)).len();
        values += (0..want.params.len()).filter(changed).count() * (1 + copies);
        if (0..want.data.len()).any(|index| want.changes_data(have, index)) {
            data = 1;
            copied_data |= usize::from(copies > 0);
        }
    }
    values + data + copied_data
}

/// Why `step` is refused at the module limit: the limit's text, with the
/// Copies hint when a slot the step swaps is inside a stack
/// (sub-patches.md, The module limit).
pub(crate) fn no_room_text(step: &Step, forward: bool, controller: &Controller, hierarchy: &Hierarchy) -> String {
    let stack = swaps(step, forward)
        .into_iter()
        .find_map(|(slot, _, _)| hierarchy.stack_holding(slot));
    kudelma_patch::hierarchy::too_many_modules_text(controller.config().max_modules, stack.as_deref())
}

/// Applies one side of a step to a flat patch: the new values going
/// forward (redo), the old ones going back (undo). The caller commits
/// afterwards.
#[cfg(test)]
pub fn apply(
    step: &Step,
    forward: bool,
    controller: &mut Controller,
    positions: &mut BTreeMap<u32, (f32, f32)>,
) -> Result<(), KudelmaError> {
    let mut hierarchy = Hierarchy::flat();
    hierarchy.adopt(controller.graph());
    apply_full(
        step,
        forward,
        controller,
        &mut hierarchy,
        positions,
        &mut BTreeMap::new(),
        &|_| kudelma_patch::Layout::default(),
    )
    .map_err(KudelmaError::InvalidKind)
}

/// Applies a step: the hierarchy side first, then the graph, then where
/// the instance and port tiles sit. A slot whose part the step changes is
/// swapped, with its crossfade, rather than having one part removed and
/// the other added (sub-patches.md, Slots: undo of a swap fades too);
/// `layout` gives tile layouts for a sub-patch part that is stored. The
/// caller syncs the hierarchy and commits afterwards. `App::step` drives
/// the same parts with a measure between them.
#[cfg(test)]
pub fn apply_full(
    step: &Step,
    forward: bool,
    controller: &mut Controller,
    hierarchy: &mut Hierarchy,
    positions: &mut BTreeMap<u32, (f32, f32)>,
    sizes: &mut BTreeMap<u32, (u8, u8)>,
    layout: &dyn Fn(u32) -> kudelma_patch::Layout,
) -> Result<(), String> {
    apply_fills(step, forward, controller, hierarchy, layout).map_err(|error| error.to_string())?;
    let removals = apply_removals(step, forward, controller, hierarchy, layout)?;
    for id in removals.gone {
        let _ = controller.remove_module(id);
    }
    let swapped = swapped_ids(step, forward);
    apply_rest(step, forward, controller, hierarchy, positions, sizes, &swapped, None).map_err(|e| e.to_string())
}

/// What the removals of a step did ([`apply_removals`]).
#[derive(Default)]
pub(crate) struct Removals {
    /// The slots they emptied.
    pub slots: Vec<ModuleId>,
    /// The modules that go with no fade. The caller leaves them out of its
    /// sync and removes them once the step is sure to go through.
    pub gone: Vec<ModuleId>,
}

/// Swaps every slot the step fills, at the id the target side had: a swap
/// into an empty slot or between two parts. Each adds a part, so each must
/// fit the module limit; `App::step` measures them before any removal runs
/// (sub-patches.md, The module limit).
pub(crate) fn apply_fills(
    step: &Step,
    forward: bool,
    controller: &mut Controller,
    hierarchy: &mut Hierarchy,
    layout: &dyn Fn(u32) -> kudelma_patch::Layout,
) -> Result<(), kudelma_patch::PatchError> {
    let Some((before, after)) = &step.hierarchy else {
        return Ok(());
    };
    let to = if forward { after } else { before };
    for (slot, _, want) in swaps(step, forward) {
        let Some(lid) = want else { continue };
        let path = to.level_of(slot).child(lid);
        let Some(id) = to.ids().get(&path) else {
            continue;
        };
        hierarchy.take_ids(to, &path);
        let state = step
            .modules
            .get(&id.0)
            .and_then(|pair| if forward { pair.1.as_ref() } else { pair.0.as_ref() });
        match state {
            Some(state) => {
                hierarchy.swap_to_module_at(controller, layout, slot, &state.descriptor.kind(), Some(lid))?;
                // Its values and ranges, as the step's side had them.
                controller.set_label(id, state.label.clone());
                for (index, range) in state.ranges.iter().enumerate() {
                    if let Some(range) = *range {
                        controller.set_range(id, index, range)?;
                    }
                }
                let changes: Vec<(usize, f32)> = state.params.iter().copied().enumerate().collect();
                controller.set_params(id, &changes)?;
                controller.set_raw_data(id, state.raw_data.clone())?;
                // What the part had while it was held stays, as it is converted.
                let held = controller.graph().node(id).map(data_of).unwrap_or_default();
                let data = state.data.iter().cloned().enumerate();
                let changed = data.filter(|(index, value)| held.get(*index) != Some(value));
                controller.set_data_all(changed.map(|(index, data)| (id, index, data)).collect())?;
            }
            None => {
                // A sub-patch part: held whole in the live hierarchy, put
                // back at the level id it had, so its inner modules take
                // their old flat ids.
                let key = to
                    .key_at(&path)
                    .ok_or_else(|| {
                        kudelma_patch::PatchError::SlotEdit(
                            "the step's part is neither a module nor a sub-patch".to_string(),
                        )
                    })?
                    .to_string();
                hierarchy.swap_to_held_subpatch_at(controller, layout, slot, &key, Some(lid))?;
            }
        }
    }
    Ok(())
}

/// Empties every slot the step empties, as Remove part does: a thru slot
/// fades the part out to its thru signal, in every stack copy, and any
/// other lets it go now (sub-patches.md, Empty slots). Nothing is removed
/// from the controller here: the modules that go are returned.
pub(crate) fn apply_removals(
    step: &Step,
    forward: bool,
    controller: &mut Controller,
    hierarchy: &mut Hierarchy,
    layout: &dyn Fn(u32) -> kudelma_patch::Layout,
) -> Result<Removals, String> {
    let mut removals = Removals::default();
    for (slot, have, want) in swaps(step, forward) {
        if have.is_none() || want.is_some() {
            continue;
        }
        let emptied = hierarchy.swap_to_empty(controller, layout, slot)?;
        removals.slots.push(slot);
        removals.gone.extend(emptied.gone);
    }
    Ok(removals)
}

/// The step's graph side, with `swapped` (the parts of swapped slots)
/// left alone, and the hierarchy restored to the step's side with the
/// swaps' fades carried over. With `deferred`, a module the step removes
/// is put there instead of being removed, so a step refused after this can
/// still be taken back; the caller syncs without it and removes it.
#[expect(
    clippy::too_many_arguments,
    reason = "an undo step writes to each part of the app state it names"
)]
pub(crate) fn apply_rest(
    step: &Step,
    forward: bool,
    controller: &mut Controller,
    hierarchy: &mut Hierarchy,
    positions: &mut BTreeMap<u32, (f32, f32)>,
    sizes: &mut BTreeMap<u32, (u8, u8)>,
    swapped: &BTreeSet<u32>,
    mut deferred: Option<&mut Vec<ModuleId>>,
) -> Result<(), KudelmaError> {
    let touches_swapped = |assignment: &Assignment| {
        swapped.contains(&assignment.source.module.0) || swapped.contains(&assignment.target.0)
    };

    if let Some((before, after)) = &step.hierarchy {
        let mut target = if forward { after.clone() } else { before.clone() };
        target.carry_fading_from(hierarchy);
        hierarchy.restore(&target);
    }
    for (&id, pair) in &step.layouts {
        let (_, want) = sides(pair, forward);
        match want {
            Some((position, size)) => {
                match position {
                    Some(position) => positions.insert(id, *position),
                    None => positions.remove(&id),
                };
                match size {
                    Some(size) => sizes.insert(id, *size),
                    None => sizes.remove(&id),
                };
            }
            None => {
                positions.remove(&id);
                sizes.remove(&id);
            }
        }
    }

    // Take away what must not exist afterwards, then add what must.
    for (&(module, param), pair) in &step.midi {
        if swapped.contains(&module) {
            continue;
        }
        let (have, want) = sides(pair, forward);
        if have.is_some() && have != want {
            controller.unmap_midi(ModuleId(module), param)?;
        }
    }
    for (&id, pair) in &step.assignments {
        if pair.0.as_ref().is_some_and(touches_swapped) || pair.1.as_ref().is_some_and(touches_swapped) {
            continue;
        }
        let (have, want) = sides(pair, forward);
        if have.is_some() && have != want {
            controller.remove_assignment(id)?;
        }
    }
    for (&input, pair) in &step.cables {
        if swapped.contains(&input.module.0)
            || pair.0.is_some_and(|o| swapped.contains(&o.module.0))
            || pair.1.is_some_and(|o| swapped.contains(&o.module.0))
        {
            continue;
        }
        let (have, want) = sides(pair, forward);
        if have.is_some() && have != want {
            controller.disconnect(input)?;
        }
    }
    for (&id, pair) in &step.modules {
        if swapped.contains(&id) {
            continue;
        }
        if let (Some(_), None) = sides(pair, forward) {
            match deferred.as_deref_mut() {
                Some(deferred) => deferred.push(ModuleId(id)),
                None => {
                    controller.remove_module(ModuleId(id))?;
                }
            }
            positions.remove(&id);
            sizes.remove(&id);
        }
    }
    let mut data = Vec::new();
    for (&id, pair) in &step.modules {
        if swapped.contains(&id) {
            continue;
        }
        let (have, want) = sides(pair, forward);
        let Some(state) = want else { continue };
        // As for values: only what the step changed, and everything in a
        // module that comes back.
        for (index, value) in state.data.iter().enumerate() {
            let changes = match have {
                Some(have) => state.changes_data(have, index),
                None => *value != SlotData::Empty,
            };
            if changes {
                data.push((ModuleId(id), index, value.clone()));
            }
        }
        if have.is_none() {
            if let Some(unknown) = &state.unknown {
                controller.add_unknown_with_id(ModuleId(id), unknown.clone())?;
            } else {
                controller.add_module_with_id(ModuleId(id), state.descriptor)?;
            }
        }
        controller.set_label(ModuleId(id), state.label.clone());
        // Ranges before values, so a range never clamps a value the step
        // sets.
        for (index, range) in state.ranges.iter().enumerate() {
            let current = controller.graph().node(ModuleId(id)).and_then(|n| n.range(index));
            if let Some(range) = *range
                && current != Some(range)
            {
                controller.set_range(ModuleId(id), index, range)?;
            }
        }
        let current = controller.graph().node(ModuleId(id)).map(|node| node.params.clone());
        // For a module that is already there, replay only what the step
        // changed. A mapped parameter the hardware moved since is not the
        // step's to set (undo.md, Mapped parameters). A module that comes
        // back gets every value.
        let changes: Vec<(usize, f32)> = state
            .params
            .iter()
            .enumerate()
            .filter(|&(index, &value)| {
                have.as_ref()
                    .is_none_or(|other| other.params.get(index) != Some(&value))
                    && current.as_ref().is_none_or(|c| c.get(index) != Some(&value))
            })
            .map(|(index, &value)| (index, value))
            .collect();
        if !changes.is_empty() {
            controller.set_params(ModuleId(id), &changes)?;
        }
        if have.as_ref().is_none_or(|have| have.raw_data != state.raw_data) {
            controller.set_raw_data(ModuleId(id), state.raw_data.clone())?;
        }
        match state.position {
            Some(position) => positions.insert(id, position),
            None => positions.remove(&id),
        };
        match state.size {
            Some(size) => sizes.insert(id, size),
            None => sizes.remove(&id),
        };
    }
    // In one command, so it all takes effect in one buffer.
    controller.set_data_all(data)?;
    for (&input, pair) in &step.cables {
        if swapped.contains(&input.module.0)
            || pair.0.is_some_and(|o| swapped.contains(&o.module.0))
            || pair.1.is_some_and(|o| swapped.contains(&o.module.0))
        {
            continue;
        }
        let (have, want) = sides(pair, forward);
        if let Some(output) = want
            && have != want
        {
            controller.connect(*output, input)?;
        }
    }
    for (&id, pair) in &step.assignments {
        let (have, want) = sides(pair, forward);
        let on_swapped = pair.0.as_ref().is_some_and(touches_swapped) || pair.1.as_ref().is_some_and(touches_swapped);
        if on_swapped {
            // The swap moved what it could by role name, keeping the id;
            // what it removed, because only the leaving part had the
            // parameter, comes back here with the part (sub-patches.md,
            // Slots: undo brings it back).
            if let Some(assignment) = want
                && controller.graph().assignment(id).is_none()
            {
                controller.restore_assignment(id, *assignment)?;
            }
            continue;
        }
        if let Some(assignment) = want
            && have != want
        {
            controller.restore_assignment(id, *assignment)?;
        }
    }
    for (&(module, param), pair) in &step.midi {
        let (have, want) = sides(pair, forward);
        if swapped.contains(&module) {
            if let Some((control, options)) = want
                && controller.graph().midi_mapping_of(ModuleId(module), param).is_none()
            {
                controller.map_midi_with(*control, ModuleId(module), param, *options)?;
            }
            continue;
        }
        if let Some((control, options)) = want
            && have != want
        {
            controller.map_midi_with(*control, ModuleId(module), param, *options)?;
        }
    }
    Ok(())
}

/// The steps, and where the user is in them.
#[derive(Default)]
pub struct History {
    steps: Vec<Step>,
    /// Steps before this can be undone; steps from here can be redone.
    position: usize,
    /// The position at the last save, if the history can still reach it.
    saved: Option<usize>,
    /// True when a step was applied without all its audio. A position may then
    /// stand for a patch with the audio and for one without it.
    short: bool,
    /// Counts the changes to the steps and the position.
    changes: u64,
}

impl History {
    /// Adds a step after the current one. Steps that could be redone are
    /// dropped (rule 9), and the oldest goes when the history is full.
    pub fn push(&mut self, mut step: Step) {
        step.note_audio();
        self.changes += 1;
        // The saved state is lost if it was among the steps that could be
        // redone: they are dropped now.
        if self.saved.is_some_and(|saved| saved > self.position) {
            self.saved = None;
        }
        self.steps.truncate(self.position);
        self.steps.push(step);
        if self.steps.len() > LIMIT {
            self.steps.remove(0);
            // Everything moved down one place. A saved state before the first
            // kept step cannot be reached again.
            self.saved = self.saved.and_then(|saved| saved.checked_sub(1));
        }
        self.position = self.steps.len();
    }

    /// The step undo would take back.
    pub fn undo_step(&self) -> Option<&Step> {
        self.position.checked_sub(1).and_then(|i| self.steps.get(i))
    }

    /// The step redo would replay.
    pub fn redo_step(&self) -> Option<&Step> {
        self.steps.get(self.position)
    }

    /// Moves back over the step undo took back.
    pub fn undone(&mut self) {
        self.move_to(self.position.saturating_sub(1));
    }

    /// Moves forward over the step redo replayed.
    pub fn redone(&mut self) {
        self.move_to((self.position + 1).min(self.steps.len()));
    }

    /// Moves to a position. It tells the saved patch only while every step
    /// brought back all its audio.
    fn move_to(&mut self, position: usize) {
        self.position = position;
        self.changes += 1;
        if self.short {
            self.saved = None;
        }
    }

    /// Forgets everything. The saved state is forgotten too: with no steps
    /// to compare, the patch counts as changed (`docs/design/files.md`).
    pub fn clear(&mut self) {
        self.steps.clear();
        self.position = 0;
        self.saved = None;
        self.short = false;
    }

    /// Notes that a step was undone or redone without all its audio: from here
    /// on, going over a step leaves the saved patch for good.
    pub fn applied_short(&mut self) {
        self.short = true;
    }

    /// Notes that the patch is not the saved one, as audio was lost.
    pub fn forget_saved(&mut self) {
        self.saved = None;
    }

    /// Notes that the patch as it is now is on disk.
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.position);
    }

    /// Notes that the patch as it is now is not what is on disk, whatever is
    /// undone.
    pub fn mark_changed(&mut self) {
        self.saved = None;
    }

    /// True when the patch is the one last saved: nothing was done since, or
    /// everything done since was undone.
    pub fn is_saved(&self) -> bool {
        self.saved == Some(self.position)
    }

    /// How many steps are kept.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.steps.len()
    }
}

#[cfg(test)]
mod tests;
