//! Copy, cut, paste, and duplicate (`docs/design/clipboard.md`).
//!
//! A [`Group`] is the tiles being copied, with the cables and assignments
//! that go with them: modules, and sub-patch tiles with their definitions
//! (`docs/design/sub-patches.md`, Copies and editing). Copy turns the
//! selection into a group and writes it as patch text. Paste reads patch
//! text back into a group. Duplicate takes a group straight from the
//! graph, so it can also keep the incoming cables and assignments, which
//! patch text cannot hold.
//!
//! Ids in a group only link its parts. A paste gives every tile a new id
//! from the hierarchy's table, inserts each sub-patch with a definition of
//! its own, and remaps the cables and assignments to the new ids. Ports
//! are named, not numbered, because a sub-patch tile's ports are its
//! definition's and a module's are its descriptor's.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names saved in a patch, a clipboard, or an undo step (ADR-0080)"
)]

use kudelma_canvas::GRID;
use kudelma_core::{
    AssignmentId, Controller, Graph, ModuleId, ModuleNames, Polarity, Registry, RoleDescriptor, SavedValue,
};
use kudelma_host_desktop::audio_file::Place;
use kudelma_host_desktop::audio_folder::{AudioStore, EncodedAudio};
use kudelma_patch::data::PatchData;
use kudelma_patch::{
    End, Hierarchy, INPUT_KIND, Layout, LoadWarning, ModulePath, OUTPUT_KIND, Patch, PatchCable, PatchError,
    PatchModulation, PatchModule, PatchPolarity, ResolveError, ResolveOptions, ResolvedModule, SUBPATCH_KIND, SubPatch,
    Tile,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod audio;
pub use audio::{Copied, CopiedAudio};

/// How far a duplicate lands from its original, right and down, in world
/// units: 2 grid units.
pub const DUPLICATE_OFFSET: f32 = 2.0 * GRID;

/// The status bar text when the clipboard holds nothing to paste.
pub const NOTHING_TO_PASTE: &str = "The clipboard holds no Kudelma modules";

/// The warning when the clipboard could not be read: the system refused,
/// or another app held it (ui-layer.md, section 8, rule 2).
pub const COULD_NOT_READ: &str = "Couldn't read the clipboard";

/// A trailing RON comment retains placeholder ports that have no copied link.
const PORTS_COMMENT: &str = "// Kudelma placeholder ports: ";

/// Why a value in the text does not fit, with the id its module has there, in
/// the words that loading a patch uses.
fn bad_value(module: u32, problem: String) -> String {
    PatchError::BadValue { module, problem }.to_string()
}

/// A trailing RON comment says that the copied tiles had audio, which the text
/// does not hold (clipboard.md, Audio).
const NO_AUDIO_COMMENT: &str = "// Kudelma: copied without audio";

/// Clipboard-only names kept even when their cables are outside the selection.
#[derive(Debug, Serialize, Deserialize)]
struct PlaceholderPorts {
    inputs: Vec<String>,
    outputs: Vec<String>,
    parameters: Vec<String>,
}

/// A sub-patch tile in a group: its definition is in the group's table.
#[derive(Clone, Debug)]
struct InstanceMember {
    /// Its id in the group.
    id: u32,
    /// Its definition's key in the group's table.
    key: String,
    /// The tile's own label, if the file gave one.
    label: Option<String>,
    /// Its exposed values, by exposed name.
    params: BTreeMap<String, SavedValue>,
    layout: Layout,
}

/// A slot and the hidden module or sub-patch that currently fills it.
#[derive(Clone, Debug)]
struct SlotMember {
    tile: PatchModule,
    part: Option<PatchModule>,
    role: &'static RoleDescriptor,
    layout: Layout,
}

impl SlotMember {
    /// The definitions needed by the current and held parts of this slot.
    fn definitions(&self, table: &BTreeMap<String, SubPatch>) -> BTreeMap<String, SubPatch> {
        let modules = std::iter::once(self.tile.clone()).chain(self.part.clone()).collect();
        let root = SubPatch {
            modules,
            ..SubPatch::new("")
        };
        kudelma_patch::reachable_keys(&root, table)
            .into_iter()
            .filter_map(|key| table.get(&key).map(|definition| (key, definition.clone())))
            .collect()
    }
}

/// One tile in a group.
#[derive(Clone, Debug)]
enum Member {
    /// A module, in the same resolved form a patch loads with, so the
    /// clipboard holds no name lookups of its own (#651).
    Module(Box<ResolvedModule>),
    /// A sub-patch tile.
    Instance(InstanceMember),
    /// A slot with its backing part, one visible tile.
    Slot(Box<SlotMember>),
}

impl Member {
    fn id(&self) -> u32 {
        match self {
            Self::Module(module) => module.id,
            Self::Instance(instance) => instance.id,
            Self::Slot(slot) => slot.tile.id,
        }
    }

    fn layout(&self) -> &Layout {
        match self {
            Self::Module(module) => &module.layout,
            Self::Instance(instance) => &instance.layout,
            Self::Slot(slot) => &slot.layout,
        }
    }

    fn layout_mut(&mut self) -> &mut Layout {
        match self {
            Self::Module(module) => &mut module.layout,
            Self::Instance(instance) => &mut instance.layout,
            Self::Slot(slot) => &mut slot.layout,
        }
    }
}

/// Where a cable or an assignment starts.
#[derive(Clone, Debug, PartialEq)]
enum Source {
    /// An output of a tile in the group: its id and the output's name.
    Inside(u32, String),
    /// An output outside the group, as the level names it: a module's, a
    /// sub-patch tile's, or a port tile's (duplicate only).
    Outside(End),
}

/// A cable into a tile of the group.
#[derive(Clone, Debug)]
struct Cable {
    from: Source,
    /// Tile id in the group, and input name.
    to: (u32, String),
}

/// A modulation assignment onto a parameter of the group: a module's, or
/// an exposed parameter of a sub-patch tile.
#[derive(Clone, Debug)]
struct Modulation {
    source: Source,
    /// Tile id in the group, and parameter or exposed name.
    target: (u32, String),
    depth: f32,
    polarity: Option<Polarity>,
    enabled: bool,
}

/// Tiles with the cables and assignments that go with them.
#[derive(Clone, Debug, Default)]
pub struct Group {
    /// In id order, which is the order new ids are given in (rule 2).
    members: Vec<Member>,
    /// The sub-patch definitions the tiles use, with the ones nested in
    /// them, by key (sub-patches.md, Copies and editing).
    definitions: BTreeMap<String, SubPatch>,
    cables: Vec<Cable>,
    /// In the order they are added back, which decides how assignments on
    /// one parameter are summed (rule 3).
    modulation: Vec<Modulation>,
    /// The patch-wide modules the text held, which a paste leaves out
    /// (sub-patches.md, rule 8), as the player knows them.
    left_out: Vec<String>,
    /// The modules whose audio the group does not hold, also inside
    /// sub-patch tiles and slots, each once: what Copy, Paste, and a saved
    /// group's save name or count (clipboard.md, Audio).
    lost_audio: Vec<LostAudio>,
    /// The pasted text said that its copy left audio out, without saying
    /// whose, or its audio could not be put back.
    copy_left_audio: bool,
    /// How many bytes of audio a copy keeps, when this one has more.
    past: Option<usize>,
    /// What the text held that did not fit its data slot, as the player reads
    /// it.
    issues: Option<LoadWarning>,
    /// The saved group's name, when the group came from a library file: the
    /// step and the status bar name it (sub-patches.md, Saved groups).
    name: Option<String>,
    /// What reading that file said, for the status bar.
    read: Vec<String>,
}

/// What a command did, for the status bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    /// The words.
    pub text: String,
    /// Whether something was left out, so it is a warning.
    pub warning: bool,
    /// Whether a screen reader speaks it: the insert of a saved group, a
    /// result the player waited on the browser for (sub-patches.md, Saved
    /// groups). A warning is always spoken.
    pub spoken: bool,
}

impl Done {
    /// Puts it on the status line.
    pub fn say(self, alerts: &mut crate::alerts::Alerts) {
        if self.warning {
            alerts.warn(self.text);
        } else if self.spoken {
            alerts.announce(self.text);
        } else {
            alerts.say(self.text);
        }
    }
}

/// What [`Group::add`] made.
pub struct Added {
    /// The new tiles' ids, in the group's order.
    pub ids: Vec<u32>,
    /// Assignments the sync gave new ids, as (old, new).
    pub renamed: Vec<(AssignmentId, AssignmentId)>,
    /// The panels of the group that were put right.
    pub notes: Vec<LoadWarning>,
}

/// True for a note that a panel was put right. A paste says no other: what
/// else the text holds that this build does not have is in view as it was
/// where it was copied.
pub(crate) fn is_panel_note(note: &LoadWarning) -> bool {
    matches!(note, LoadWarning::PanelRepaired { .. })
}

impl Group {
    /// True when the group holds a module that is not a sub-patch tile,
    /// which a layer or select level refuses (sub-patches.md, The editor
    /// for modes).
    pub fn has_modules(&self) -> bool {
        self.members.iter().any(|m| !matches!(m, Member::Instance(_)))
    }

    /// Includes the selected tiles' saved dimensions in a copied group.
    pub fn with_sizes(mut self, sizes: &BTreeMap<u32, (u8, u8)>) -> Self {
        for member in &mut self.members {
            let id = member.id();
            member.layout_mut().size = sizes.get(&id).copied();
        }
        self
    }

    /// Whether a group of the tiles on `level` takes the tile `id`: not a
    /// patch-wide module, also as a placeholder for one this build does not
    /// have (sub-patches.md, rule 8), and not a port tile.
    pub fn takes(graph: &Graph, registry: &Registry, hierarchy: &Hierarchy, level: &ModulePath, id: u32) -> bool {
        if hierarchy.level_of(ModuleId(id)) != *level {
            return false;
        }
        match hierarchy.tile(graph, ModuleId(id)) {
            Some(Tile::Module) => graph.node(ModuleId(id)).is_some_and(|node| {
                let kind = node
                    .unknown
                    .as_ref()
                    .map_or_else(|| node.descriptor.kind(), |unknown| unknown.kind.clone());
                !kudelma_patch::library::is_patch_wide(registry, &kind)
            }),
            Some(Tile::Instance(_) | Tile::Slot(_)) => true,
            Some(Tile::Port(..)) | None => false,
        }
    }

    /// Takes the selected tiles of `level` from the graph and the
    /// hierarchy, with their inside cables and assignments: modules, and
    /// sub-patch tiles with their definitions, as the file would write
    /// them. With `incoming`, cables and assignments from outside the
    /// selection into it come too (duplicate). Outgoing ones and MIDI
    /// mappings never do. The Transport is left out: a patch has exactly
    /// one, so a copy of it could never be added (clock.md). A port tile is
    /// left out too: the clipboard holds no ports.
    pub fn from_selection(
        graph: &Graph,
        registry: &Registry,
        hierarchy: &Hierarchy,
        level: &ModulePath,
        positions: &BTreeMap<u32, (f32, f32)>,
        selection: &BTreeSet<u32>,
        incoming: bool,
    ) -> Self {
        let selected: BTreeSet<u32> = selection
            .iter()
            .copied()
            .filter(|&id| Self::takes(graph, registry, hierarchy, level, id))
            .collect();
        let selected = &selected;
        let layout = |id: ModuleId| Layout {
            position: positions.get(&id.0).copied(),
            size: None,
        };

        // The level as the file writes it, for the sub-patch tiles.
        let written = hierarchy.unflatten(graph, |id| layout(ModuleId(id)));
        let (level_modules, level_modulation) =
            match hierarchy.key_at(level).and_then(|key| written.subpatches.get(key)) {
                Some(definition) => (&definition.modules, &definition.modulation),
                None => (&written.modules, &written.modulation),
            };
        let mut members: Vec<Member> = Vec::new();
        let mut definitions = BTreeMap::new();
        for (id, node) in graph.nodes().filter(|(id, _)| selected.contains(&id.0)) {
            members.push(Member::Module(Box::new(ResolvedModule::from_node(
                id,
                node,
                layout(id),
            ))));
        }
        for (id, tile) in hierarchy.structural_tiles(level) {
            if !selected.contains(&id.0) {
                continue;
            }
            let lid = hierarchy.path_of(id).last();
            let Some(module) = level_modules.iter().find(|m| m.id == lid) else {
                continue;
            };
            if let (Tile::Slot(_), Some(state), Some(mut slot)) = (&tile, hierarchy.slot(id), module.slot.clone()) {
                let part = slot.part.and_then(|lid| {
                    let mut part = level_modules.iter().find(|m| m.id == lid)?.clone();
                    part.id = hierarchy.id_at(level, lid)?.0;
                    Some(part)
                });
                slot.part = part.as_ref().map(|m| m.id);
                let member = SlotMember {
                    tile: PatchModule {
                        id: id.0,
                        slot: Some(slot),
                        ..module.clone()
                    },
                    part,
                    role: state.role,
                    layout: layout(id),
                };
                definitions.extend(member.definitions(&written.subpatches));
                members.push(Member::Slot(Box::new(member)));
                continue;
            }
            let Tile::Instance(key) = tile else { continue };
            members.push(Member::Instance(InstanceMember {
                id: id.0,
                key: key.clone(),
                label: module.label.clone(),
                params: module.params.clone(),
                layout: layout(id),
            }));
            if let Some(definition) = written.subpatches.get(&key) {
                for nested in kudelma_patch::reachable_keys(definition, &written.subpatches) {
                    if let Some(nested_definition) = written.subpatches.get(&nested) {
                        definitions.insert(nested, nested_definition.clone());
                    }
                }
                definitions.insert(key, definition.clone());
            }
        }
        members.sort_by_key(Member::id);

        // The cables the level shows, direct and through ports, in its ids.
        let flat = |lid: u32| hierarchy.id_at(level, lid);
        let source = |from: &End| -> Option<Source> {
            match flat(from.0) {
                Some(id) if selected.contains(&id.0) => Some(Source::Inside(id.0, from.1.clone())),
                _ => incoming.then(|| Source::Outside(from.clone())),
            }
        };
        let cables = hierarchy
            .level_cables(graph, level)
            .into_iter()
            .filter_map(|cable| {
                let to = flat(cable.to.0).filter(|id| selected.contains(&id.0))?;
                Some(Cable {
                    from: source(&cable.from)?,
                    to: (to.0, cable.to.1),
                })
            })
            .collect();

        // Use the same names as the patch writer, including the role names
        // chosen for the hidden part of a slot.
        let modulation = level_modulation
            .iter()
            .filter_map(|assignment| {
                let target = flat(assignment.target.0).filter(|id| selected.contains(&id.0))?;
                Some(Modulation {
                    target: (target.0, assignment.target.1.clone()),
                    source: source(&assignment.source)?,
                    depth: assignment.depth,
                    polarity: assignment.polarity.map(Polarity::from),
                    enabled: assignment.enabled,
                })
            })
            .collect();
        let mut group = Self {
            members,
            definitions,
            cables,
            modulation,
            left_out: Vec::new(),
            lost_audio: Vec::new(),
            copy_left_audio: false,
            past: None,
            issues: None,
            name: None,
            read: Vec::new(),
        };
        group.lost_audio = group.keep_audio(
            ResolvedModule::keep_loaded_audio,
            kudelma_patch::keep_loaded_audio,
            registry,
        );
        group
    }

    /// Takes audio out of the group: out of each module with `module`, and out
    /// of each module of a patch's lists with `list`. Returns the names of the
    /// modules it took audio from.
    fn keep_audio(
        &mut self,
        module: fn(&mut ResolvedModule) -> bool,
        list: fn(&mut [PatchModule]) -> bool,
        registry: &Registry,
    ) -> Vec<LostAudio> {
        let mut dropped = Vec::new();
        for (at, member) in self.members.iter_mut().enumerate() {
            match member {
                Member::Module(resolved) => {
                    if module(resolved) {
                        dropped.push(LostAudio {
                            place: (None, at, 0),
                            name: shown_name(resolved.label.as_deref(), resolved.descriptor.name),
                        });
                    }
                }
                Member::Slot(slot) => {
                    let tile = std::slice::from_mut(&mut slot.tile);
                    dropped.extend(take_named(tile, list, registry, |_| (None, at, 0)));
                    let part = slot.part.as_mut_slice();
                    dropped.extend(take_named(part, list, registry, |_| (None, at, 1)));
                }
                Member::Instance(_) => {}
            }
        }
        for (key, definition) in &mut self.definitions {
            let place = |index| (Some(key.clone()), index, 0);
            dropped.extend(take_named(&mut definition.modules, list, registry, place));
        }
        dropped
    }

    /// The group's audio, for a paste in this app. Audio past `most` bytes of
    /// memory is left out, all of it, and the group says so. The bytes in
    /// `encoded` count with their audio.
    pub fn take_audio(&mut self, most: usize, encoded: &EncodedAudio, registry: &Registry) -> Option<CopiedAudio> {
        let copied = CopiedAudio::of(&mut self.to_patch())?;
        if copied.bytes(encoded) <= most {
            return Some(copied);
        }
        // A module that lost audio not in memory already is said once.
        for lost in self.keep_audio(ResolvedModule::drop_audio, kudelma_patch::drop_audio, registry) {
            if !self.lost_audio.iter().any(|known| known.place == lost.place) {
                self.lost_audio.push(lost);
            }
        }
        self.past = Some(most);
        None
    }

    /// True when a tile had audio that the group does not hold
    /// (clipboard.md, Audio).
    fn without_audio(&self) -> bool {
        !self.lost_audio.is_empty() || self.copy_left_audio
    }

    /// What the group adds to the audio of a patch, for an engine at `rate`.
    /// `store` knows how large the files are. A built-in table that it plays
    /// has a place of its own, which may come twice: the patch counts it once.
    pub fn audio(&self, registry: &Registry, store: &AudioStore, rate: f32) -> Vec<Place> {
        let mut added = Vec::new();
        let mut tables = kudelma_host_desktop::audio_folder::Tables::default();
        let mut patch = Patch::new("");
        for member in &self.members {
            if let Member::Module(module) = member {
                for (spec, value) in module.descriptor.data.iter().zip(&module.data) {
                    if spec.buffer().is_some_and(|limits| limits.wavetable) {
                        tables.add(kudelma_core::Builtin::Basic);
                        if let kudelma_core::SlotData::Builtin(table) = value {
                            tables.add(*table);
                        }
                    }
                    let entry = PatchData::from_slot(value, spec);
                    added.extend(entry.and_then(|entry| store.place_added(&entry, spec.buffer(), rate)));
                }
            }
        }
        added.extend(tables.places());
        self.each_list(&mut |modules| patch.modules.extend_from_slice(modules));
        added.extend(store.places_added(patch, registry, rate));
        added
    }

    /// Calls `visit` with each list of modules that the group adds to a patch,
    /// beside its own modules: each tile gets definitions of its own.
    fn each_list(&self, visit: &mut dyn FnMut(&[PatchModule])) {
        for member in &self.members {
            match member {
                Member::Module(_) => {}
                Member::Slot(slot) => {
                    visit(std::slice::from_ref(&slot.tile));
                    visit(slot.part.as_slice());
                    for definition in slot.definitions(&self.definitions).values() {
                        visit(&definition.modules);
                    }
                }
                Member::Instance(instance) => {
                    let Some(definition) = self.definitions.get(&instance.key) else {
                        continue;
                    };
                    visit(&definition.modules);
                    for key in kudelma_patch::reachable_keys(definition, &self.definitions) {
                        if let Some(nested) = self.definitions.get(&key) {
                            visit(&nested.modules);
                        }
                    }
                }
            }
        }
    }

    /// Reads a group from patch text. MIDI mappings in it are ignored, and
    /// so are its patch-wide modules, which a paste leaves out with their
    /// cables (sub-patches.md, rule 8). Fails, with the text for the status
    /// bar, if the text is not a patch or refers to something that does
    /// not exist. `copied` is the audio of the last copy: the group gets it when
    /// this is the text of that copy.
    pub fn from_text(text: &str, registry: &Registry, copied: Option<&CopiedAudio>) -> Result<Self, String> {
        let mut patch = match Patch::from_ron(text) {
            Ok(patch) => patch,
            Err(error @ PatchError::TooNew { .. }) => return Err(format!("Cannot paste: {error}")),
            Err(_) => return Err(NOTHING_TO_PASTE.to_string()),
        };
        if patch.modules.is_empty() {
            return Err(NOTHING_TO_PASTE.to_string());
        }
        let ports = text
            .lines()
            .find_map(|line| line.strip_prefix(PORTS_COMMENT))
            .map(serde_json::from_str::<BTreeMap<u32, PlaceholderPorts>>)
            .transpose()
            .map_err(|_| "Cannot paste: invalid placeholder ports".to_string())?
            .unwrap_or_default();
        // The names in the text are of files next to another patch, or of ones
        // that another module owns.
        let mut lost_audio = take_named(&mut patch.modules, kudelma_patch::drop_audio, registry, |at| {
            (None, at, 0)
        });
        for (key, definition) in &mut patch.subpatches {
            let place = |at| (Some(key.clone()), at, 0);
            lost_audio.extend(take_named(
                &mut definition.modules,
                kudelma_patch::drop_audio,
                registry,
                place,
            ));
        }
        // The copy's own comment, and audio that cannot come back, do not
        // say whose audio it was.
        let mut copy_left_audio = text.lines().any(|line| line == NO_AUDIO_COMMENT);
        if let Some(token) = text.lines().find_map(|line| line.strip_prefix(audio::COMMENT)) {
            copy_left_audio |= !copied.is_some_and(|copied| copied.put_into(&mut patch, token));
        }
        let issues = patch.fit_data(registry);
        let (mut group, _) =
            Self::from_patch(&patch, registry, &ports).map_err(|why| format!("Cannot paste: {why}"))?;
        group.lost_audio = lost_audio;
        group.copy_left_audio = copy_left_audio;
        group.issues = LoadWarning::data(issues, false);
        Ok(group)
    }

    /// Reads a saved group from its library file, named `name`
    /// (sub-patches.md, Saved groups). Unlike [`Group::from_text`], its audio
    /// stays: the library read checked and loaded it. MIDI mappings and
    /// patch-wide modules are left out as a paste leaves them. Fails, with
    /// the reason, when the file refers to something that does not exist.
    pub fn from_library(
        mut patch: Patch,
        name: &str,
        notes: &[LoadWarning],
        registry: &Registry,
    ) -> Result<Self, String> {
        if patch.modules.is_empty() {
            return Err("it holds no modules".to_string());
        }
        let issues = patch.fit_data(registry);
        let (mut group, resolved) = Self::from_patch(&patch, registry, &BTreeMap::new())?;
        group.issues = LoadWarning::data(issues, false);
        group.name = Some(kudelma_patch::data::name::shown(name));
        // What reading the file said, then what loading its modules said,
        // such as a range that did not hold its value, as a library
        // sub-patch's insert says them.
        group.read = notes.iter().chain(&resolved).map(ToString::to_string).collect();
        Ok(group)
    }

    /// The group that `patch` holds, with what resolving its modules said.
    fn from_patch(
        patch: &Patch,
        registry: &Registry,
        ports: &BTreeMap<u32, PlaceholderPorts>,
    ) -> Result<(Self, Vec<LoadWarning>), String> {
        let (dropped, kept): (Vec<&PatchModule>, Vec<&PatchModule>) = patch
            .modules
            .iter()
            .partition(|m| kudelma_patch::library::is_patch_wide(registry, &m.kind));
        let dropped_ids: BTreeSet<u32> = dropped.iter().map(|m| m.id).collect();
        let left_out: Vec<String> = dropped
            .iter()
            .map(|m| {
                // "the Transport", "the Scale and Tuning module".
                registry.resolve(&m.kind).map_or_else(
                    |_| m.kind.clone(),
                    |d| {
                        if d.role.is_scale() {
                            format!("{} module", d.name)
                        } else {
                            d.name.to_string()
                        }
                    },
                )
            })
            .collect();
        if kept.is_empty() {
            let each = if left_out.len() == 1 { "one" } else { "one of each" };
            return Err(format!(
                "the copy held only the {}. A patch has {each}, at the top level.",
                left_out.join(" and the ")
            ));
        }
        let mut members = Vec::with_capacity(kept.len());
        let mut warnings = Vec::new();
        let mut ids = BTreeSet::new();
        let part_ids: BTreeSet<u32> = kept.iter().filter_map(|module| module.slot.as_ref()?.part).collect();
        for module in kept {
            if !ids.insert(module.id) {
                return Err(format!("two modules have id {}", module.id));
            }
            if part_ids.contains(&module.id) {
                continue;
            }
            if module.is_slot() {
                let slot = module
                    .slot
                    .as_ref()
                    .ok_or_else(|| format!("slot {} has no role", module.id))?;
                let role = registry.resolve_role(&slot.role).map_err(|error| error.to_string())?;
                let part = slot
                    .part
                    .map(|id| {
                        patch
                            .modules
                            .iter()
                            .find(|module| module.id == id && !module.is_slot())
                            .cloned()
                            .ok_or_else(|| format!("slot {} has no part {id}", module.id))
                    })
                    .transpose()?;
                members.push(Member::Slot(Box::new(SlotMember {
                    tile: module.clone(),
                    part,
                    role,
                    layout: Layout {
                        position: module.position,
                        size: module.size,
                    },
                })));
                continue;
            }
            if let Some(key) = &module.subpatch {
                let Some(definition) = patch.subpatches.get(key) else {
                    return Err(format!("there is no sub-patch `{key}`"));
                };
                // Refused here as a load refuses it, before anything is added.
                if definition.mode == kudelma_patch::Mode::Select
                    && let Some(value @ SavedValue::Choice(_)) = module.params.get(kudelma_patch::modes::MEMBER_PARAM)
                {
                    let problem = format!("`{}` takes a number, not {value}", kudelma_patch::modes::MEMBER_PARAM);
                    return Err(bad_value(module.id, problem));
                }
                members.push(Member::Instance(InstanceMember {
                    id: module.id,
                    key: key.clone(),
                    label: module.label.clone(),
                    params: module.params.clone(),
                    layout: Layout {
                        position: module.position,
                        size: module.size,
                    },
                }));
                continue;
            }
            let mut member = patch
                .resolve_module(module, registry, ResolveOptions::CLIPBOARD, &mut warnings)
                .map_err(|error| match error {
                    ResolveError::UnknownParam { module_name, param, .. } => {
                        format!("{module_name} has no parameter `{param}`")
                    }
                    ResolveError::Patch(error) => error.to_string(),
                })?;
            if let (Some(unknown), Some(saved)) = (&mut member.unknown, ports.get(&member.id)) {
                for (items, preserved) in [
                    (&mut unknown.inputs, &saved.inputs),
                    (&mut unknown.outputs, &saved.outputs),
                    (&mut unknown.parameters, &saved.parameters),
                ] {
                    let mut merged = preserved.clone();
                    for item in items.iter() {
                        if !merged.contains(item) {
                            merged.push(item.clone());
                        }
                    }
                    *items = merged;
                }
            }
            if member.unknown.as_ref().is_some_and(|unknown| unknown.inputs.len() > 64) {
                return Err("a placeholder cannot have more than 64 inputs".into());
            }
            members.push(Member::Module(Box::new(member)));
        }
        members.sort_by_key(Member::id);
        let group = Self {
            members,
            definitions: patch.subpatches.clone(),
            cables: Vec::new(),
            modulation: Vec::new(),
            left_out,
            lost_audio: Vec::new(),
            copy_left_audio: false,
            past: None,
            issues: None,
            name: None,
            read: Vec::new(),
        };
        let touches_dropped = |a: u32, b: u32| dropped_ids.contains(&a) || dropped_ids.contains(&b);
        let output = |(id, name): &(u32, String)| -> Result<Source, String> {
            if !group.has_output(*id, name) {
                return Err(format!("{} has no output `{name}`", group.name_of(*id)?));
            }
            Ok(Source::Inside(*id, name.clone()))
        };
        let cables = patch
            .cables
            .iter()
            .filter(|cable| !touches_dropped(cable.from.0, cable.to.0))
            .map(|cable| {
                if !group.has_input(cable.to.0, &cable.to.1) {
                    return Err(format!("{} has no input `{}`", group.name_of(cable.to.0)?, cable.to.1));
                }
                Ok(Cable {
                    from: output(&cable.from)?,
                    to: cable.to.clone(),
                })
            })
            .collect::<Result<_, String>>()?;
        let modulation = patch
            .modulation
            .iter()
            .filter(|a| !touches_dropped(a.source.0, a.target.0))
            .map(|assignment| {
                if !group.has_param(assignment.target.0, &assignment.target.1) {
                    return Err(format!(
                        "{} has no parameter `{}`",
                        group.name_of(assignment.target.0)?,
                        assignment.target.1
                    ));
                }
                Ok(Modulation {
                    source: output(&assignment.source)?,
                    target: assignment.target.clone(),
                    depth: assignment.depth,
                    polarity: assignment.polarity.map(Polarity::from),
                    enabled: assignment.enabled,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok((
            Self {
                cables,
                modulation,
                ..group
            },
            warnings,
        ))
    }

    /// The group as a patch: with a version and an empty name, holding the
    /// tiles, their definitions, the inside cables, and the inside assignments.
    /// Outside cables and assignments are left out. A saved group is this
    /// patch in a file (sub-patches.md, Saved groups).
    pub(crate) fn to_patch(&self) -> Patch {
        let mut patch = Patch::new("");
        patch.subpatches = self.definitions.clone();
        for member in &self.members {
            let mut module = match member {
                Member::Module(module) => module.write(),
                Member::Instance(instance) => PatchModule {
                    id: instance.id,
                    kind: SUBPATCH_KIND.to_string(),
                    subpatch: Some(instance.key.clone()),
                    slot: None,
                    label: instance.label.clone(),
                    params: instance.params.clone(),
                    position: instance.layout.position,
                    size: instance.layout.size,
                    ranges: BTreeMap::new(),
                    data: Default::default(),
                },
                Member::Slot(slot) => {
                    patch.modules.extend(slot.part.iter().cloned());
                    PatchModule {
                        position: slot.layout.position,
                        size: slot.layout.size,
                        ..slot.tile.clone()
                    }
                }
            };
            module.position = module.position.map(|(x, y)| (x.round(), y.round()));
            patch.modules.push(module);
        }
        for cable in &self.cables {
            if let Source::Inside(id, port) = &cable.from {
                patch.cables.push(PatchCable {
                    from: (*id, port.clone()),
                    to: cable.to.clone(),
                });
            }
        }
        for assignment in &self.modulation {
            if let Source::Inside(id, port) = &assignment.source {
                patch.modulation.push(PatchModulation {
                    source: (*id, port.clone()),
                    target: assignment.target.clone(),
                    depth: assignment.depth,
                    polarity: assignment.polarity.map(PatchPolarity::from),
                    enabled: assignment.enabled,
                });
            }
        }
        patch.canonicalise();
        patch
    }

    /// Writes the group as patch text, with the token of the `audio` that goes
    /// with it.
    pub fn to_text(&self, audio: Option<&CopiedAudio>) -> String {
        let mut text = self.to_patch().to_ron().expect("a group always serialises");
        let ports: BTreeMap<_, _> = self
            .members
            .iter()
            .filter_map(|member| match member {
                Member::Module(module) => module.unknown.as_ref().map(|unknown| {
                    (
                        module.id,
                        PlaceholderPorts {
                            inputs: unknown.inputs.clone(),
                            outputs: unknown.outputs.clone(),
                            parameters: unknown.parameters.clone(),
                        },
                    )
                }),
                Member::Instance(_) | Member::Slot(_) => None,
            })
            .collect();
        if !ports.is_empty() {
            text.push_str(PORTS_COMMENT);
            text.push_str(&serde_json::to_string(&ports).expect("placeholder names serialise"));
            text.push('\n');
        }
        if self.without_audio() {
            text.push_str(NO_AUDIO_COMMENT);
            text.push('\n');
        }
        if let Some(audio) = audio {
            text.push_str(&audio.line());
        }
        text
    }

    fn member(&self, id: u32) -> Option<&Member> {
        self.members.iter().find(|m| m.id() == id)
    }

    /// The name of a member, for a message: a module's, or a sub-patch's.
    fn name_of(&self, id: u32) -> Result<String, String> {
        match self.member(id) {
            Some(Member::Module(module)) => Ok(module.descriptor.name.to_string()),
            Some(Member::Instance(instance)) => Ok(self.definition_name(&instance.key)),
            Some(Member::Slot(slot)) => Ok(slot.role.name.to_string()),
            None => Err(format!("no module has id {id}")),
        }
    }

    /// The name of the definition `key`, or the key when it is missing.
    fn definition_name(&self, key: &str) -> String {
        self.definitions
            .get(key)
            .map_or_else(|| key.to_string(), |d| d.metadata.name.clone())
    }

    /// The names of a definition's ports facing one way, in the order its
    /// tile shows them: by module id.
    fn port_names(&self, key: &str, kind: &str) -> Vec<String> {
        let Some(definition) = self.definitions.get(key) else {
            return Vec::new();
        };
        let mut ports: Vec<&PatchModule> = definition.modules.iter().filter(|m| m.kind == kind).collect();
        ports.sort_by_key(|m| m.id);
        let fallback = if kind == INPUT_KIND { "in" } else { "out" };
        ports
            .iter()
            .map(|m| {
                m.label
                    .as_deref()
                    .filter(|label| !label.is_empty())
                    .unwrap_or(fallback)
                    .to_string()
            })
            .collect()
    }

    fn has_input(&self, id: u32, name: &str) -> bool {
        match self.member(id) {
            Some(Member::Module(module)) => module.input_index(name).is_some(),
            Some(Member::Instance(instance)) => self.port_names(&instance.key, INPUT_KIND).iter().any(|n| n == name),
            Some(Member::Slot(slot)) => slot.role.input(name).is_some(),
            None => false,
        }
    }

    fn has_output(&self, id: u32, name: &str) -> bool {
        match self.member(id) {
            Some(Member::Module(module)) => module.output_index(name).is_some(),
            Some(Member::Instance(instance)) => self.port_names(&instance.key, OUTPUT_KIND).iter().any(|n| n == name),
            Some(Member::Slot(slot)) => slot.role.output(name).is_some(),
            None => false,
        }
    }

    fn has_param(&self, id: u32, name: &str) -> bool {
        match self.member(id) {
            Some(Member::Module(module)) => module.parameter_index(name).is_some(),
            Some(Member::Instance(instance)) => self
                .definitions
                .get(&instance.key)
                .is_some_and(|d| d.exposed.iter().any(|e| e.gives_param(name))),
            Some(Member::Slot(slot)) => slot.role.param(name).is_some(),
            None => false,
        }
    }

    /// True when the group has no tiles.
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// The ids of the group's tiles in the patch they came from: what cut
    /// deletes, so a tile the clipboard left out stays.
    pub fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.members.iter().map(Member::id)
    }

    /// What lost audio that was not in memory, as a saved group's save says
    /// it, the way Copy does (clipboard.md, Audio): `Sampler without its
    /// audio` for one module, `2 modules without their audio` for more.
    /// `None` when nothing did.
    pub fn lost_audio(&self) -> Option<String> {
        let names: Vec<&str> = self.lost_audio.iter().map(|lost| lost.name.as_str()).collect();
        lost_audio_words(&names)
    }

    /// The name a saved group's file dialog starts from: for one tile its
    /// label when the player renamed it, otherwise what [`Group::describe`]
    /// says (sub-patches.md, Saved groups). `None` for several tiles.
    pub fn one_name(&self) -> Option<String> {
        let label = match self.members.as_slice() {
            [Member::Module(one)] => one.label.as_ref(),
            [Member::Instance(one)] => one.label.as_ref(),
            [Member::Slot(one)] => one.tile.label.as_ref(),
            _ => return None,
        };
        let label = label.filter(|label| !label.trim().is_empty()).cloned();
        Some(label.unwrap_or_else(|| self.describe()))
    }

    /// "Filter" for one module, "Voice" for one sub-patch, "3 modules" for
    /// more, for step names and the status bar. A saved group is its name.
    pub fn describe(&self) -> String {
        if let Some(name) = &self.name {
            return name.clone();
        }
        match self.members.as_slice() {
            [Member::Module(one)] => one.descriptor.name.to_string(),
            [Member::Instance(one)] => self.definition_name(&one.key),
            [Member::Slot(slot)] => slot.tile.label.clone().unwrap_or_else(|| slot.role.name.to_string()),
            all => format!("{} modules", all.len()),
        }
    }

    /// What a command did with the group, for the status bar: `Copied
    /// Filter`, or, as a warning, `Copied Wavetable without its audio`. When
    /// only some tiles lost audio it names or counts those after the tiles:
    /// `Copied 6 modules: Sampler without its audio` (clipboard.md, Audio).
    pub fn done(&self, done: &str) -> Done {
        let what = match &self.name {
            Some(name) => format!(
                "{}: {}",
                kudelma_patch::data::name::quoted(name),
                tiles(self.members.len())
            ),
            None => self.describe(),
        };
        // Every tile a module that lost its audio: the lost words say it all.
        let every = self.name.is_none()
            && self.lost_audio.len() == self.members.len()
            && self.members.iter().all(|member| matches!(member, Member::Module(_)));
        let left = self.copy_left_audio.then_some(COPY_LEFT_AUDIO);
        let mut text = match (self.lost_audio(), left) {
            (None, None) => format!("{done} {what}"),
            (Some(lost), None) if every => format!("{done} {lost}"),
            (Some(lost), None) => format!("{done} {what}: {lost}"),
            (None, Some(left)) => format!("{done} {what}: {left}"),
            (Some(lost), Some(left)) => format!("{done} {what}: {lost}; {left}"),
        };
        if let Some(most) = self.past {
            let most = most as u64 / kudelma_host_desktop::audio_file::MB;
            text.push_str(&format!(": it is more than {most} MB"));
        }
        Done {
            text,
            warning: self.without_audio(),
            spoken: self.name.is_some(),
        }
    }

    /// What the status bar says beside what was done: what was left out, and
    /// what was cut to fit.
    pub fn notes(&self) -> Vec<String> {
        self.left_out_note()
            .into_iter()
            .chain(self.issues.iter().map(ToString::to_string))
            .chain(self.read.iter().cloned())
            .collect()
    }

    /// The patch-wide modules a paste of this group leaves out, for the
    /// status bar: `The Transport was left out: a patch has one, at the top level.`
    /// Empty when the text had none.
    fn left_out_note(&self) -> Option<String> {
        if self.left_out.is_empty() {
            return None;
        }
        let names = self.left_out.join(" and the ");
        let verb = if self.left_out.len() == 1 { "was" } else { "were" };
        Some(format!(
            "The {names} {verb} left out: a patch has one, at the top level."
        ))
    }

    /// The top-left corner of the tiles that have a position.
    pub fn top_left(&self) -> Option<(f32, f32)> {
        self.members
            .iter()
            .filter_map(|m| m.layout().position)
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)))
    }

    /// Checks that the group can be added, before anything changes
    /// (rule 5). Module types and names were checked when the group was
    /// read, so what is left is room in the patch. Only normal modules take
    /// an engine slot, as in `undo::check`; a sub-patch takes one for each
    /// such module inside it, at every depth.
    pub fn check(&self, controller: &Controller) -> Result<(), String> {
        let registry = controller.registry();
        let takes_slot = |kind: &str| registry.resolve(kind).map_or(true, |d| d.role.factory().is_some());
        let count_definition = |key: &str| -> usize {
            let Some(definition) = self.definitions.get(key) else {
                return 0;
            };
            std::iter::once(definition)
                .chain(
                    kudelma_patch::library::live_definition_keys(definition, &self.definitions)
                        .iter()
                        .filter_map(|key| self.definitions.get(key)),
                )
                .flat_map(|definition| definition.modules.iter())
                .filter(|module| {
                    module.subpatch.is_none()
                        && !module.is_slot()
                        && module.kind != INPUT_KIND
                        && module.kind != OUTPUT_KIND
                })
                .filter(|module| takes_slot(&module.kind))
                .count()
        };
        let needed: usize = self
            .members
            .iter()
            .map(|member| match member {
                Member::Module(module) => usize::from(module.descriptor.role.factory().is_some()),
                Member::Instance(instance) => count_definition(&instance.key),
                Member::Slot(slot) => slot.part.as_ref().map_or(0, |part| match &part.subpatch {
                    Some(key) => count_definition(key),
                    None => usize::from(takes_slot(&part.kind)),
                }),
            })
            .sum();
        let free = controller.free_module_slots();
        if needed > free {
            return Err(format!(
                "the patch has room for {free} more {}",
                if free == 1 { "module" } else { "modules" }
            ));
        }
        Ok(())
    }

    /// The bytes of module data that the group adds to a patch file.
    pub fn data_len(&self) -> usize {
        let members = self.members.iter().map(|member| match member {
            Member::Module(module) => module.raw_data_len(),
            Member::Slot(_) | Member::Instance(_) => 0,
        });
        let mut len = members.sum();
        self.each_list(&mut |modules| len += kudelma_patch::data_len(modules));
        len
    }

    /// Adds the group at `level` with new ids, its top-left corner at
    /// `origin`, and makes the controller's cables follow (a sync). Returns
    /// the new ids. The caller commits. On an error, everything added is
    /// taken away again, so a paste is whole or nothing, and the caller
    /// drops `hierarchy`, a candidate. The caller commits then too: the
    /// slots of the removed modules come back only with a commit.
    pub fn add(
        &self,
        controller: &mut Controller,
        hierarchy: &mut Hierarchy,
        level: &ModulePath,
        positions: &mut BTreeMap<u32, (f32, f32)>,
        sizes: &mut BTreeMap<u32, (u8, u8)>,
        origin: (f32, f32),
    ) -> Result<Added, String> {
        let mut added = Vec::with_capacity(self.members.len());
        let mut modules = Vec::new();
        let mut tiles = Vec::new();
        let mut notes = Vec::new();
        controller.with_midi_mapping_rollback(|controller| {
            let result = self.add_into(
                controller,
                hierarchy,
                level,
                positions,
                sizes,
                origin,
                &mut added,
                &mut modules,
                &mut tiles,
                &mut notes,
            );
            match result {
                Ok(renamed) => Ok(Added {
                    ids: added,
                    renamed,
                    notes,
                }),
                Err(why) => {
                    for id in &modules {
                        let _ = controller.remove_module(*id);
                    }
                    for id in &tiles {
                        positions.remove(&id.0);
                        sizes.remove(&id.0);
                    }
                    Err(why)
                }
            }
        })
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the paste writes to each part of the app state it names, and to the lists the caller undoes"
    )]
    fn add_into(
        &self,
        controller: &mut Controller,
        hierarchy: &mut Hierarchy,
        level: &ModulePath,
        positions: &mut BTreeMap<u32, (f32, f32)>,
        sizes: &mut BTreeMap<u32, (u8, u8)>,
        origin: (f32, f32),
        added: &mut Vec<u32>,
        modules: &mut Vec<ModuleId>,
        tiles: &mut Vec<ModuleId>,
        notes: &mut Vec<LoadWarning>,
    ) -> Result<Vec<(AssignmentId, AssignmentId)>, String> {
        let top_left = self.top_left().unwrap_or((0.0, 0.0));
        // Tiles without a position go in a row below the others.
        let below = self
            .members
            .iter()
            .filter_map(|m| m.layout().position)
            .map(|p| p.1 - top_left.1 + 10.0 * GRID)
            .fold(0.0, f32::max);
        let mut unplaced = 0.0;
        let mut ids: BTreeMap<u32, ModuleId> = BTreeMap::new();
        hierarchy.adopt(controller.graph());
        for member in &self.members {
            let id = match member {
                Member::Module(module) => {
                    // Ids come from the hierarchy's table, at the shown level
                    // (ADR-0039, invariant 1).
                    let (_, id) = hierarchy.new_module(level).map_err(|e| e.to_string())?;
                    if let Some(unknown) = &module.unknown {
                        controller
                            .add_unknown_with_id(id, unknown.clone())
                            .map_err(|e| e.to_string())?;
                    } else {
                        controller
                            .add_module_with_id(id, module.descriptor)
                            .map_err(|e| e.to_string())?;
                    }
                    modules.push(id);
                    // Label, ranges, then values, as a patch loads.
                    module.apply_to(controller, id).map_err(|e| e.to_string())?;
                    id
                }
                Member::Slot(slot) => {
                    let inserted = hierarchy.insert_slot_copy(
                        controller,
                        level,
                        slot.tile.clone(),
                        slot.part.clone(),
                        slot.definitions(&self.definitions),
                    )?;
                    modules.extend(inserted.modules);
                    notes.extend(inserted.notes.into_iter().filter(is_panel_note));
                    for (inner, layout) in inserted.layouts {
                        if inner == inserted.instance {
                            continue;
                        }
                        tiles.push(inner);
                        if let Some(position) = layout.position {
                            positions.insert(inner.0, position);
                        }
                        if let Some(size) = layout.size {
                            sizes.insert(inner.0, size);
                        }
                    }
                    inserted.instance
                }
                Member::Instance(instance) => {
                    let Some(definition) = self.definitions.get(&instance.key) else {
                        return Err(format!("there is no sub-patch `{}`", instance.key));
                    };
                    // Its own definition, as a file inserted (sub-patches.md,
                    // Copies and editing): a copy of a linked tile follows the
                    // same file.
                    // A sub-patch with a mode goes in whole, its mode and
                    // members with it (sub-patches.md, How modes meet the
                    // rest); a patch file has no place for a mode.
                    let inserted = if definition.mode.is_single() {
                        let file = Patch::from_definition(definition, &self.definitions);
                        hierarchy.insert(controller, level, &file, definition.library.as_deref())
                    } else {
                        let nested = kudelma_patch::reachable_keys(definition, &self.definitions)
                            .into_iter()
                            .filter_map(|k| self.definitions.get(&k).map(|d| (k, d.clone())))
                            .collect();
                        hierarchy.insert_definition(
                            controller,
                            level,
                            definition.clone(),
                            nested,
                            None,
                            None,
                            Vec::new(),
                        )
                    }
                    .map_err(|e| e.to_string())?;
                    // A select's Member value is the instance's.
                    if let Some(value) = instance
                        .params
                        .get(kudelma_patch::modes::MEMBER_PARAM)
                        .and_then(SavedValue::number)
                        && let Some(member) = hierarchy.member_module(&hierarchy.path_of(inserted.instance))
                    {
                        controller
                            .set_param_named(member, kudelma_patch::modes::MEMBER_PARAM, value)
                            .map_err(|e| e.to_string())?;
                    }
                    modules.extend(inserted.modules.iter().copied());
                    notes.extend(inserted.notes.iter().filter(|note| is_panel_note(note)).cloned());
                    hierarchy.set_label(inserted.instance, instance.label.clone());
                    for (inner, layout) in &inserted.layouts {
                        tiles.push(*inner);
                        if let Some(position) = layout.position {
                            positions.insert(inner.0, position);
                        }
                        if let Some(size) = layout.size {
                            sizes.insert(inner.0, size);
                        }
                    }
                    // The exposed values are the instance's, clamped to the
                    // surface's range (flattening rules 3 and 12), a grid's by part.
                    hierarchy.open_held(controller.graph(), inserted.instance, instance.params.keys());
                    for (index, exposed) in hierarchy.exposed_items(inserted.instance) {
                        let Some(saved) = instance.params.get(&exposed.name) else {
                            continue;
                        };
                        let Some(target) = hierarchy.exposed_target(inserted.instance, index) else {
                            continue;
                        };
                        let node = controller.graph().node(target.module);
                        if node.is_some_and(|node| node.unknown.is_some()) {
                            // A placeholder keeps the value as the text has it
                            // (unknown-modules.md), held to a range as a load
                            // holds it.
                            let kept = match (saved.number(), target.range) {
                                (Some(value), Some((min, max))) => SavedValue::Number(value.clamp(min, max)),
                                _ => saved.clone(),
                            };
                            controller.set_unknown_param(target.module, &target.param, kept);
                            continue;
                        }
                        let spec = node.and_then(|node| {
                            let index = node.parameter_index(&target.param)?;
                            node.descriptor.params.get(index)
                        });
                        let spec = spec
                            .ok_or_else(|| format!("module {} has no parameter `{}`", target.module, target.param))?;
                        let value = spec
                            .read_saved(saved)
                            .map_err(|problem| bad_value(instance.id, problem))?;
                        let value = target.range.map_or(value, |(min, max)| value.clamp(min, max));
                        controller
                            .set_param_named(target.module, &target.param, value)
                            .map_err(|e| e.to_string())?;
                    }
                    inserted.instance
                }
            };
            tiles.push(id);
            added.push(id.0);
            ids.insert(member.id(), id);
            let place = match member.layout().position {
                Some(p) => (origin.0 + p.0 - top_left.0, origin.1 + p.1 - top_left.1),
                None => {
                    let place = (origin.0 + unplaced, origin.1 + below);
                    unplaced += kudelma_canvas::TILE_WIDTH + 4.0 * GRID;
                    place
                }
            };
            positions.insert(id.0, place);
            if let Some(size) = member.layout().size {
                sizes.insert(id.0, size);
            }
        }

        // Cables: between two modules, straight in the graph; with a
        // sub-patch tile or a port at either end, a boundary record the
        // sync turns into flat cables (ADR-0039, invariant 2). The ends are
        // worked out first, since connecting borrows both sides.
        let end_of = |source: &Source| -> End {
            match source {
                Source::Inside(id, name) => (hierarchy.path_of(ids[id]).last(), name.clone()),
                Source::Outside(end) => end.clone(),
            }
        };
        let module_at = |end: &End| -> Option<ModuleId> {
            hierarchy
                .id_at(level, end.0)
                .filter(|id| controller.graph().node(*id).is_some())
        };
        let cables: Vec<(Option<ModuleId>, End, ModuleId, End)> = self
            .cables
            .iter()
            .map(|cable| {
                let to = ids[&cable.to.0];
                let from = end_of(&cable.from);
                let to_end = (hierarchy.path_of(to).last(), cable.to.1.clone());
                (module_at(&from), from, to, to_end)
            })
            .collect();
        // Assignments: onto a module's parameter, or through a sub-patch
        // tile's exposed name to the inner parameter; from a module's
        // output, or from what stands behind a tile's or a port's output.
        let assignments: Vec<(ModuleId, String, ModuleId, String, &Modulation)> = self
            .modulation
            .iter()
            .filter_map(|assignment| {
                let target = ids[&assignment.target.0];
                let (module, param) = match controller.graph().node(target) {
                    Some(_) => (target, assignment.target.1.clone()),
                    None if hierarchy.slot(target).is_some() => {
                        hierarchy.slot_parameter(controller.graph(), target, &assignment.target.1)?
                    }
                    None => {
                        let index = hierarchy.exposed_index(target, &assignment.target.1)?;
                        let exposed = hierarchy.exposed_target(target, index)?;
                        (exposed.module, exposed.param)
                    }
                };
                let source = end_of(&assignment.source);
                let (from, output) = hierarchy.source_behind(controller.graph(), level, &source)?;
                Some((from, output, module, param, assignment))
            })
            .collect();
        for (from_module, from, to, to_end) in cables {
            match (from_module, controller.graph().node(to).is_some()) {
                (Some(from_module), true) => {
                    controller
                        .connect_named(from_module, &from.1, to, &to_end.1)
                        .map_err(|e| e.to_string())?;
                }
                _ => hierarchy.connect(level, from, to_end),
            }
        }
        for (from, output, module, param, assignment) in assignments {
            let id = controller
                .add_assignment_named(from, &output, module, &param, assignment.depth)
                .map_err(|e| e.to_string())?;
            if assignment.polarity.is_some() {
                controller
                    .set_assignment_polarity(id, assignment.polarity)
                    .map_err(|e| e.to_string())?;
            }
            if !assignment.enabled {
                controller
                    .set_assignment_enabled(id, false)
                    .map_err(|e| e.to_string())?;
            }
        }
        hierarchy.sync(controller).map_err(|e| e.to_string())
    }
}

/// "1 module", "3 modules": how many tiles a saved group holds, as the
/// status bar says it.
/// What a paste says when its text's copy left audio out, as that does not
/// say whose (clipboard.md, Audio).
const COPY_LEFT_AUDIO: &str = "the copy left some audio out";

/// What lost its audio, as Copy, Paste, and a saved group's save say it:
/// the module's name for one, `Sampler without its audio`, and otherwise
/// the count of only those that lost it, `2 modules without their audio`,
/// never the count of all tiles (clipboard.md, Audio). `None` for none.
pub(crate) fn lost_audio_words(names: &[&str]) -> Option<String> {
    match names {
        [] => None,
        [one] => Some(format!("{one} without its audio")),
        all => Some(format!("{} without their audio", tiles(all.len()))),
    }
}

/// A module whose audio a group does not hold.
#[derive(Debug, Clone, PartialEq, Default)]
struct LostAudio {
    /// Where it is, so a module is counted once: the definition it is in
    /// (`None` for a tile), its index there, and for a slot 0 for the tile
    /// and 1 for its part.
    place: (Option<String>, usize, u8),
    /// What the player calls it: its label, otherwise its module's name.
    name: String,
}

/// A module's name as the player knows it: its label when it has one,
/// otherwise its module's name, as [`Group::one_name`] says a tile.
fn shown_name(label: Option<&str>, module: &str) -> String {
    label
        .filter(|label| !label.trim().is_empty())
        .unwrap_or(module)
        .to_string()
}

/// Takes audio out of each of `modules` with `take`, and returns the
/// modules it took some from, each at the place `place` gives its index.
fn take_named(
    modules: &mut [PatchModule],
    take: fn(&mut [PatchModule]) -> bool,
    registry: &Registry,
    place: impl Fn(usize) -> (Option<String>, usize, u8),
) -> Vec<LostAudio> {
    let mut taken = Vec::new();
    for (at, one) in modules.iter_mut().enumerate() {
        if take(std::slice::from_mut(one)) {
            let module = registry.resolve(&one.kind).map_or("Unknown module", |d| d.name);
            taken.push(LostAudio {
                place: place(at),
                name: shown_name(one.label.as_deref(), module),
            });
        }
    }
    taken
}

pub(crate) fn tiles(count: usize) -> String {
    if count == 1 {
        "1 module".to_string()
    } else {
        format!("{count} modules")
    }
}

#[cfg(test)]
mod tests;
