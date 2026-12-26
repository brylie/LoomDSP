//! Library items and linked sub-patches (`docs/design/sub-patches.md`,
//! Library and Linked library items; ADR-0031).
//!
//! A library item is an ordinary patch file. Made into a sub-patch
//! definition ([`SubPatch::from_patch`]), its Sub-patch Inputs and Outputs are
//! the ports, its `exposed` list is the surface, and its patch-wide modules
//! (the Transport, the Scale and Tuning module) are left out, each of their
//! cables turned into a port, as if they had been outside when the
//! sub-patch was collapsed (rule 8). The other way, [`Patch::from_definition`]
//! writes a definition as a file, for Save to library.
//!
//! A linked instance keeps the library path beside its own copy of the
//! definition, and takes a fresh copy from the library only when the patch
//! loads ([`Patch::refresh_linked`]). A definition that contains itself
//! through a chain of links is refused, naming the loop.
//!
//! Nothing here opens a file (AGENTS.md, hard rule 6). Linked items are read
//! through the [`Library`] trait: the desktop app reads its library folder,
//! a test passes a map, and the command line passes [`NoLibrary`].

#![expect(
    clippy::disallowed_methods,
    reason = "edge: kudelma-patch works on the names a patch file saves (ADR-0080)"
)]

use crate::flatten::port_name;
use crate::{
    DataIssue, Exposed, INPUT_KIND, ItemKind, ItemRef, LoadWarning, OUTPUT_KIND, Patch, PatchCable, PatchData,
    PatchModule, SubPatch, unique_name,
};
use kudelma_core::{ModuleDescriptor, Registry, SCALE_MODULE};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The canvas grid, in world units, as `kudelma_canvas::GRID`: the ports made
/// from a dropped module's cables are placed on it. Repeated here because
/// the UI crates are desktop only and this crate builds for the web; a test
/// in `kudelma-app` checks the two are equal.
pub const GRID: f32 = 20.0;
/// A tile's width in world units, as `kudelma_canvas::TILE_WIDTH`.
pub const TILE_WIDTH: f32 = 220.0;

/// Why a library item could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryError {
    /// There is no file at the path.
    Missing,
    /// The file is there but is not a patch this build loads.
    Unreadable(String),
    /// It was not read: a patch links too many items, or they are too large.
    NotRead,
}

/// Tells whether the audio file that a patch in a folder names is there and
/// whole.
pub type IsWholeAudio = dyn FnMut(&Path, &str) -> bool;

/// Tells whether a patch has room for the audio of a library item, the second, in
/// place of the first: its stored copy, without the nested definitions that others
/// use too.
pub type HasRoom = dyn FnMut(&mut Patch, &mut Patch) -> bool;

/// Where linked library items are read from (flattening rule 7). A path is
/// relative to the library folder, with `/` between its parts, as the
/// `library` field of a definition writes it.
pub trait Library {
    /// The patch file at `path`.
    fn read(&self, path: &str) -> Result<Patch, LibraryError>;

    /// [`Library::read`], when the file has at most `most` bytes of text, and else
    /// [`LibraryError::NotRead`]. Also how many bytes were read, when that is known.
    fn read_within(&self, path: &str, _most: u64) -> (Result<Patch, LibraryError>, u64) {
        (self.read(path), 0)
    }

    /// Tells whether an audio file, named by a patch in a folder, is there and
    /// whole. One check serves all of one refresh, so it can limit what it reads.
    /// Only what the library read is asked about.
    fn audio_check(&self) -> Box<IsWholeAudio> {
        Box::new(|_, _| true)
    }

    /// Tells whether the patch has room for an item in place of its stored copy. Asked
    /// in the order in which the patch lists the items, of those that the patch links
    /// itself and that have data.
    fn room(&self) -> Box<HasRoom> {
        Box::new(|_, _| true)
    }
}

/// A library with nothing in it: every linked instance keeps its stored copy.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoLibrary;

impl Library for NoLibrary {
    fn read(&self, _path: &str) -> Result<Patch, LibraryError> {
        Err(LibraryError::Missing)
    }
}

/// A library in memory, by path: for tests.
impl Library for BTreeMap<String, Patch> {
    fn read(&self, path: &str) -> Result<Patch, LibraryError> {
        self.get(path).cloned().ok_or(LibraryError::Missing)
    }
}

/// A patch-wide module left out of a definition made from a file, with the
/// ports made from its cables (sub-patches.md, Library).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    /// Which patch-wide module it was, by its role: `core.clock.transport` or
    /// `core.pitch.scale`, whatever the module's own ID and version.
    pub kind: String,
    /// The names of the ports made from its cables, inputs then outputs.
    pub ports: Vec<String>,
}

impl LeftOut {
    /// The note for the status bar, for the sub-patch called `name`:
    /// `Arp: its Transport was left out; connect its clock ports.`
    pub fn warning(&self, name: &str) -> LoadWarning {
        let (module, carries) = if self.kind == SCALE_MODULE {
            ("Scale and Tuning", "pitch")
        } else {
            ("Transport", "clock")
        };
        LoadWarning::PatchWideLeftOut {
            name: name.to_string(),
            module: module.to_string(),
            ports: (!self.ports.is_empty()).then_some(carries),
        }
    }
}

/// True for a module kind that lives only at the top level of a patch: the
/// Transport and the Scale and Tuning module (rule 8). The version is not
/// looked at, so a file from another build is still handled.
pub fn is_patch_wide(registry: &Registry, kind: &str) -> bool {
    registry.is_scale_kind(kind) || registry.is_transport_kind(kind)
}

impl SubPatch {
    /// Makes a definition from a patch file, as inserting it as a sub-patch
    /// does (sub-patches.md, Library). The file's modules, cables,
    /// assignments, mappings, and exposed list become the definition's,
    /// and its metadata is the sub-patch's own. Patch-wide modules are
    /// left out: each cable from one becomes a Sub-patch Input, named after the
    /// inner input it fed (several inputs fed from one output share it),
    /// and each cable into one becomes a Sub-patch Output; an assignment from
    /// one exposes its target, and an assignment into one gets a Patch
    /// output for its source, as collapsing does (points 1 to 4). Their
    /// MIDI mappings go. Of two cables into one input, which a flat file
    /// may hold, only the later comes along, as the file played it.
    /// `library` is the path the definition follows, or
    /// `None` for a copy. Nested definitions stay in `file.subpatches`,
    /// under their own keys.
    pub fn from_patch(file: &Patch, registry: &Registry, library: Option<&str>) -> (Self, Vec<LeftOut>) {
        let (dropped, kept): (Vec<&PatchModule>, Vec<&PatchModule>) =
            file.modules.iter().partition(|m| is_patch_wide(registry, &m.kind));
        let dropped_ids: BTreeSet<u32> = dropped.iter().map(|m| m.id).collect();
        let touches_dropped = |a: u32, b: u32| dropped_ids.contains(&a) || dropped_ids.contains(&b);
        // A flat file may list two cables into one input and keep the
        // later; a definition refuses that (flattening rule 17), so only
        // the later one comes along.
        let mut last_into: BTreeMap<&(u32, String), usize> = BTreeMap::new();
        for (i, cable) in file.cables.iter().enumerate() {
            last_into.insert(&cable.to, i);
        }
        let mut definition = SubPatch {
            metadata: file.metadata.clone(),
            modules: kept.iter().map(|m| (*m).clone()).collect(),
            cables: file
                .cables
                .iter()
                .enumerate()
                .filter(|(i, c)| last_into.get(&c.to) == Some(i) && !touches_dropped(c.from.0, c.to.0))
                .map(|(_, c)| c.clone())
                .collect(),
            modulation: file
                .modulation
                .iter()
                .filter(|a| !touches_dropped(a.source.0, a.target.0))
                .cloned()
                .collect(),
            midi: file
                .midi
                .iter()
                .filter(|m| !dropped_ids.contains(&m.target.0))
                .cloned()
                .collect(),
            // The patch the item goes into has these modules, not the item.
            exposed: file
                .exposed
                .iter()
                .filter(|e| !dropped_ids.contains(&e.module))
                .cloned()
                .collect(),
            panel: file.panel.clone(),
            library: library.map(str::to_string),
            roles: file.roles.clone(),
            ..SubPatch::new("")
        };
        if dropped.is_empty() {
            return (definition, Vec::new());
        }

        let mut ports = Ports::new(&kept, registry);
        let mut left_out = Vec::new();
        for module in dropped {
            let mut made = Vec::new();
            // Cables out of it feed inner inputs: one Sub-patch Input per output.
            let mut inputs: BTreeMap<String, u32> = BTreeMap::new();
            for (i, cable) in file.cables.iter().enumerate().filter(|(_, c)| c.from.0 == module.id) {
                if dropped_ids.contains(&cable.to.0) || last_into.get(&cable.to) != Some(&i) {
                    continue;
                }
                let port = *inputs.entry(cable.from.1.clone()).or_insert_with(|| {
                    let (id, name) = ports.add(&mut definition, Direction::Input, &cable.to);
                    made.push(name);
                    id
                });
                definition.cables.push(PatchCable {
                    from: (port, crate::subpatch::INPUT_OUT.to_string()),
                    to: cable.to.clone(),
                });
            }
            // Cables into it come from inner outputs: one Sub-patch Output per
            // inner output, fed by that output once, and shared with an
            // assignment from the same output.
            let mut outputs: BTreeMap<(u32, String), u32> = BTreeMap::new();
            let mut output_for = |source: &(u32, String), definition: &mut SubPatch, made: &mut Vec<String>| {
                *outputs.entry(source.clone()).or_insert_with(|| {
                    let (id, name) = ports.add(definition, Direction::Output, source);
                    made.push(name);
                    definition.cables.push(PatchCable {
                        from: source.clone(),
                        to: (id, crate::subpatch::OUTPUT_IN.to_string()),
                    });
                    id
                })
            };
            for cable in file.cables.iter().filter(|c| c.to.0 == module.id) {
                if dropped_ids.contains(&cable.from.0) {
                    continue;
                }
                output_for(&cable.from, &mut definition, &mut made);
            }
            for assignment in &file.modulation {
                if assignment.source.0 == module.id && !dropped_ids.contains(&assignment.target.0) {
                    // Collapsing point 4: the target is exposed, and the
                    // assignment waits for a source on the tile's level.
                    expose(&mut definition, registry, &assignment.target);
                } else if assignment.target.0 == module.id && !dropped_ids.contains(&assignment.source.0) {
                    output_for(&assignment.source, &mut definition, &mut made);
                }
            }
            // By role, so a Scale and Tuning module with another ID is
            // still named as one.
            let kind = if registry.is_scale_kind(&module.kind) {
                SCALE_MODULE
            } else {
                kudelma_core::TRANSPORT_MODULE
            };
            left_out.push(LeftOut {
                kind: kind.to_string(),
                ports: made,
            });
        }
        (definition, left_out)
    }
}

/// Which way a port made from a dropped module's cable faces.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Input,
    Output,
}

/// The ports of a definition being made from a file: the names taken on
/// each side, the next module id, and where new port tiles go.
struct Ports<'a> {
    registry: &'a Registry,
    input_names: BTreeSet<String>,
    output_names: BTreeSet<String>,
    next_id: u32,
    /// The bounds of the file's placed modules, if any has a position.
    bounds: Option<(f32, f32, f32, f32)>,
    /// How many ports each side has so far, for the column.
    inputs_made: usize,
    outputs_made: usize,
}

impl<'a> Ports<'a> {
    fn new(kept: &[&PatchModule], registry: &'a Registry) -> Self {
        let names = |kind: &str, fallback: &str| -> BTreeSet<String> {
            kept.iter()
                .filter(|m| m.kind == kind)
                .map(|m| port_name(m, fallback))
                .collect()
        };
        let inputs_made = kept.iter().filter(|m| m.kind == INPUT_KIND).count();
        let outputs_made = kept.iter().filter(|m| m.kind == OUTPUT_KIND).count();
        let bounds =
            kept.iter()
                .filter_map(|m| m.position)
                .fold(None, |bounds: Option<(f32, f32, f32, f32)>, (x, y)| {
                    Some(match bounds {
                        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                        None => (x, y, x, y),
                    })
                });
        Self {
            registry,
            input_names: names(INPUT_KIND, "in"),
            output_names: names(OUTPUT_KIND, "out"),
            next_id: kept.iter().map(|m| m.id).max().map_or(1, |max| max + 1),
            bounds,
            inputs_made,
            outputs_made,
        }
    }

    /// Adds a port named after the inner end `end` it stands for, made
    /// unique on its side. Returns its module id and name.
    fn add(&mut self, definition: &mut SubPatch, direction: Direction, end: &(u32, String)) -> (u32, String) {
        let label = inner_label(&definition.modules, self.registry, direction, end);
        let (taken, made, x) = match direction {
            Direction::Input => (
                &mut self.input_names,
                &mut self.inputs_made,
                self.bounds.map(|(x0, ..)| x0 - TILE_WIDTH - 4.0 * GRID),
            ),
            Direction::Output => (
                &mut self.output_names,
                &mut self.outputs_made,
                self.bounds.map(|(_, _, x1, _)| x1 + TILE_WIDTH + 4.0 * GRID),
            ),
        };
        let name = unique_name(&label, |name| taken.contains(name));
        taken.insert(name.clone());
        let position = x.map(|x| {
            let y = self.bounds.map_or(0.0, |(_, y0, ..)| y0) + *made as f32 * 6.0 * GRID;
            ((x / GRID).round() * GRID, (y / GRID).round() * GRID)
        });
        *made += 1;
        let id = self.next_id;
        self.next_id += 1;
        definition.modules.push(PatchModule {
            id,
            kind: match direction {
                Direction::Input => INPUT_KIND,
                Direction::Output => OUTPUT_KIND,
            }
            .to_string(),
            subpatch: None,
            slot: None,
            label: Some(name.clone()),
            params: BTreeMap::new(),
            position,
            size: None,
            ranges: BTreeMap::new(),
            data: Default::default(),
        });
        (id, name)
    }
}

/// The label a new port takes from the inner end it stands for (collapsing
/// point 3): a module's port label from the registry, a nested instance's
/// port name, or the port's own name when neither is known.
fn inner_label(modules: &[PatchModule], registry: &Registry, direction: Direction, end: &(u32, String)) -> String {
    let Some(module) = modules.iter().find(|m| m.id == end.0) else {
        return end.1.clone();
    };
    if module.subpatch.is_some() {
        return end.1.clone();
    }
    let Ok(descriptor) = registry.resolve(&module.kind) else {
        return end.1.clone();
    };
    let label = match direction {
        Direction::Input => descriptor
            .input_index(&end.1)
            .filter(|&i| i < descriptor.inputs.len())
            .map(|i| descriptor.input_label(i, &saved_params(module, descriptor))),
        Direction::Output => descriptor
            .output_index(&end.1)
            .and_then(|i| descriptor.outputs.get(i))
            .map(|spec| spec.label),
    };
    label.map_or_else(|| end.1.clone(), str::to_string)
}

/// The parameter values of `module` in the order of `descriptor`: the saved
/// value where it has one that fits, and the default otherwise.
fn saved_params(module: &PatchModule, descriptor: &ModuleDescriptor) -> Vec<f32> {
    descriptor
        .params
        .iter()
        .map(|spec| {
            let saved = module.params.get(spec.name);
            saved
                .and_then(|value| spec.read_saved(value).ok())
                .unwrap_or(spec.default)
        })
        .collect()
}

/// Exposes the parameter `target` of a module in `definition`, under its
/// label made unique, unless it is exposed already: alone, or as a part of
/// a crossing grid, which a single entry beside it would overlap.
fn expose(definition: &mut SubPatch, registry: &Registry, target: &(u32, String)) {
    let kind = |id: u32| definition.modules.iter().find(|m| m.id == id).map(|m| m.kind.as_str());
    let in_grid = |e: &Exposed| {
        e.is_control()
            && kind(e.module)
                .and_then(|k| registry.resolve(k).ok())
                .and_then(|d| d.crossing_grid(&e.item.name))
                .is_some_and(|grid| grid.params().any(|p| p == target.1))
    };
    if definition
        .exposed
        .iter()
        .any(|e| e.module == target.0 && (e.param() == Some(target.1.as_str()) || in_grid(e)))
    {
        return;
    }
    let label = definition
        .modules
        .iter()
        .find(|m| m.id == target.0)
        .filter(|m| m.subpatch.is_none())
        .and_then(|m| registry.resolve(&m.kind).ok())
        .and_then(|d| d.param_index(&target.1).map(|i| d.params[i].label.to_string()))
        .unwrap_or_else(|| target.1.clone());
    let name = unique_name(&label, |name| definition.exposed.iter().any(|e| e.name == name));
    definition.exposed.push(Exposed {
        hover: None,
        name,
        module: target.0,
        item: ItemRef::param(&target.1),
        range: None,
        grid: None,
    });
}

impl Patch {
    /// Writes a definition as a patch file, for Save to library: its
    /// modules, cables, assignments, mappings, and exposed list at the top
    /// level, its metadata as the file's, and the nested definitions it
    /// uses from `table`, under their keys. The definition's own `library`
    /// path is not a file's to keep.
    pub fn from_definition(definition: &SubPatch, table: &BTreeMap<String, SubPatch>) -> Self {
        let mut patch = Patch::new("");
        patch.metadata = definition.metadata.clone();
        patch.modules = definition.modules.clone();
        patch.cables = definition.cables.clone();
        patch.modulation = definition.modulation.clone();
        patch.midi = definition.midi.clone();
        patch.exposed = definition.exposed.clone();
        patch.panel = definition.panel.clone();
        patch.roles = definition.roles.clone();
        for key in reachable_keys(definition, table) {
            if let Some(nested) = table.get(&key) {
                patch.subpatches.insert(key, nested.clone());
            }
        }
        patch
    }

    /// Takes a fresh copy of every linked definition from `library`
    /// (sub-patches.md, Linked library items). A definition whose file
    /// differs from its stored copy is replaced, with its nested
    /// definitions; its instances keep their exposed values by exposed
    /// name, and everything that named a port or exposed name the file no
    /// longer has is dropped with a note. A file's own linked definitions
    /// are refreshed first, so a chain of links is followed to its end; a
    /// chain that comes back to a file already on it leaves that sub-patch
    /// its stored copy, with a note naming the loop. A file that is missing
    /// or does not load leaves the stored copy too (rule 5). Returns the
    /// notes: what was refreshed, what was left as it was, and what a
    /// refreshed file left out (rule 8).
    pub fn refresh_linked(&mut self, library: &dyn Library, registry: &Registry) -> Vec<LoadWarning> {
        let mut notes = Vec::new();
        let mut refreshed = Vec::new();
        let mut ask = Ask {
            library,
            registry,
            is_whole: library.audio_check(),
            has_room: library.room(),
            users: Users::of(self),
            not_read: Vec::new(),
        };
        refresh_table(self, &mut ask, &mut Vec::new(), &mut notes, &mut refreshed);
        notes.extend(LoadWarning::not_read(ask.not_read));
        if !refreshed.is_empty() {
            notes.push(LoadWarning::LibraryRefreshed { names: refreshed });
        }
        notes
    }

    /// True when a definition in this patch follows a library file.
    pub fn has_links(&self) -> bool {
        self.subpatches.values().any(|d| d.library.is_some())
    }
}

/// What one refresh asks.
struct Ask<'a> {
    library: &'a dyn Library,
    registry: &'a Registry,
    is_whole: Box<IsWholeAudio>,
    has_room: Box<HasRoom>,
    /// Who used what before the refresh.
    users: Users,
    /// The items that were not read, by their paths, with the name of each, in the order
    /// in which they were asked for.
    not_read: Vec<(String, String)>,
}

/// What a library file marked `group` is, which is why it does not refresh
/// or fill a sub-patch: it is modules to paste (sub-patches.md, Saved groups).
const GROUP_NOT_SUBPATCH: &str = "a saved group, not a sub-patch";

/// `{subject} is a saved group, not a sub-patch`: why a group file is
/// refused where a sub-patch is asked for. The refresh says it of `it`, a
/// swap of the quoted file.
pub fn group_refusal(subject: &str) -> String {
    format!("{subject} is {GROUP_NOT_SUBPATCH}")
}

/// Refreshes the linked definitions of `patch`'s table. `stack` holds the
/// library paths being read, outermost first, with the name each is known
/// by, for the loop check. `refreshed` collects the names of the
/// definitions whose copy was replaced.
fn refresh_table(
    patch: &mut Patch,
    ask: &mut Ask<'_>,
    stack: &mut Vec<(String, String)>,
    notes: &mut Vec<LoadWarning>,
    refreshed: &mut Vec<String>,
) {
    let Ask { library, registry, .. } = *ask;
    // Both are kept as the table changes. A patch can link an item very often, so no
    // step may look at all of it again.
    let mut users = Users::of(patch);
    let mut names = FreeNames::default();
    // What came in with an item was refreshed with it.
    let mut done: BTreeSet<String> = BTreeSet::new();
    let linked = patch.subpatches.iter().filter(|(_, d)| d.library.is_some());
    let linked: Vec<String> = linked.map(|(key, _)| key.clone()).collect();
    for key in linked {
        // The table changes under a replacement.
        let definition = patch.subpatches.get(&key).filter(|_| !done.contains(&key));
        let Some((path, name)) = definition.and_then(|d| Some((d.library.clone()?, d.metadata.name.clone()))) else {
            continue;
        };
        if let Some(start) = stack.iter().position(|(p, _)| *p == path) {
            let mut loop_path: Vec<String> = stack[start..].iter().map(|(_, n)| n.clone()).collect();
            loop_path.push(name.clone());
            // The file would contain itself through its links: this
            // sub-patch keeps its stored copy (rule 5).
            notes.push(LoadWarning::LibraryLoop { name, path: loop_path });
            continue;
        }
        let mut file = match library.read(&path) {
            Ok(file) => file,
            Err(LibraryError::Missing) => {
                notes.push(LoadWarning::LibraryMissing { name, path });
                continue;
            }
            Err(LibraryError::Unreadable(reason)) => {
                notes.push(LoadWarning::LibraryUnreadable { name, path, reason });
                continue;
            }
            Err(LibraryError::NotRead) => {
                ask.not_read.push((path, name));
                continue;
            }
        };
        // A saved group is modules to paste, never a sub-patch: the tile
        // keeps its stored copy and its ports (sub-patches.md, Saved groups).
        if file.group {
            let reason = group_refusal("it");
            notes.push(LoadWarning::LibraryUnreadable { name, path, reason });
            continue;
        }
        // The file's own links first, so what comes in is current, and a
        // link back to a file on the way in is a loop.
        stack.push((path.clone(), name.clone()));
        refresh_table(&mut file, ask, stack, notes, &mut Vec::new());
        stack.pop();
        // The stored copy has its audio; an item without its own would
        // lose it at the next save (module-data.md, Library items).
        if let Some(missing) = missing_audio(&mut file, &mut ask.is_whole) {
            let reason = format!("its audio {missing} is missing or damaged, or there is too much audio to check");
            notes.push(LoadWarning::LibraryUnreadable { name, path, reason });
            continue;
        }
        // An item that grew must not keep the patch from opening.
        let old = &patch.subpatches[&key];
        if stack.is_empty() && file.has_data() {
            // A definition that others used at the start is no part of a copy: any of
            // them may need it.
            let mut copy = Patch::from_definition(old, &BTreeMap::new());
            for nested in own_keys(old, &patch.subpatches, &ask.users) {
                copy.subpatches.extend(
                    patch
                        .subpatches
                        .get_key_value(&nested)
                        .map(|(k, d)| (k.clone(), d.clone())),
                );
            }
            if !(ask.has_room)(&mut copy, &mut file) {
                notes.push(LoadWarning::LibraryTooMuchAudio { name });
                continue;
            }
        }
        let cuts = cuts_of(&mut file, registry);
        let (mut fresh, left_out) = SubPatch::from_patch(&file, registry, Some(&path));
        // The stored copy was settled when the patch loaded, so the file's is
        // too before the two are compared.
        let repaired = fresh.settle_panel(&mut file.subpatches, registry);
        // Both as they play, or a file with more than its slots hold would be new
        // at every open.
        let new = fingerprint(&fresh, &file.subpatches);
        let stored = fingerprint(old, &patch.subpatches);
        let same = stored == new || fitted_fingerprint(patch, &key, registry) == new;
        if stored != new {
            notes.extend(LoadWarning::data(cuts, false));
        }
        // Audio has another name in every patch, and the same name can hold
        // other audio, so a copy with audio always takes the item's. Nothing
        // else changes, so there is nothing to say.
        if same && !file.has_data() {
            continue;
        }
        // The nested definitions that only the old copy uses go with it; the
        // fresh ones come in under keys the table does not use.
        let own = own_keys(old, &patch.subpatches, &users);
        users.remove(&key, old);
        for nested in own {
            if let Some(definition) = patch.subpatches.remove(&nested) {
                users.remove(&nested, &definition);
                names.freed(&nested);
            }
        }
        let mut nested = file.subpatches;
        rekey(&mut fresh, &mut nested, &mut names, |candidate| {
            candidate == key || patch.subpatches.contains_key(candidate)
        });
        for (nested_key, definition) in nested {
            done.insert(nested_key.clone());
            users.add(&nested_key, &definition);
            patch.subpatches.insert(nested_key, definition);
        }
        let fresh_name = fresh.metadata.name.clone();
        let surface = Surface::of(&fresh);
        users.add(&key, &fresh);
        patch.subpatches.insert(key.clone(), fresh);
        drop_stale_references(patch, &users, &key, &surface, &fresh_name, notes);
        if same {
            continue;
        }
        for dropped in &left_out {
            notes.push(dropped.warning(&fresh_name));
        }
        notes.extend(repaired);
        refreshed.push(fresh_name);
    }
}

/// Cuts the data of `file` to its slots, and says what was cut.
fn cuts_of(file: &mut Patch, registry: &Registry) -> Vec<DataIssue> {
    let mut issues = file.fit_data(registry);
    issues.retain(DataIssue::is_cut);
    issues
}

/// [`fingerprint`] of the definition `key`, with its data cut to its slots.
fn fitted_fingerprint(patch: &Patch, key: &str, registry: &Registry) -> String {
    let mut fitted = Patch::new("");
    let nested = reachable_keys(&patch.subpatches[key], &patch.subpatches);
    for key in nested.iter().map(String::as_str).chain([key]) {
        let definition = patch.subpatches[key].clone();
        fitted.subpatches.insert(key.to_string(), definition);
    }
    fitted.fit_data(registry);
    fingerprint(&fitted.subpatches[key], &fitted.subpatches)
}

/// The first audio file `file` names that the library has not, or not whole.
fn missing_audio(file: &mut Patch, is_whole: &mut IsWholeAudio) -> Option<String> {
    let mut missing = None;
    if file.has_data() {
        file.each_data(|_, _, entry| {
            if let Some((name, Some(base))) = entry.file()
                && missing.is_none()
                && !is_whole(&base, &name)
            {
                missing = Some(name);
            }
        });
    }
    missing
}

/// What a definition shows outside: its port names and its exposed names.
struct Surface {
    inputs: BTreeSet<String>,
    outputs: BTreeSet<String>,
    /// Each exposed name and its kind: a name that now stands for another
    /// kind of thing is gone for whoever used the old one.
    exposed: BTreeMap<String, ItemKind>,
}

impl Surface {
    /// True when `name` is an exposed parameter.
    fn has_param(&self, name: &str) -> bool {
        self.exposed.get(name) == Some(&ItemKind::Param)
    }

    fn of(definition: &SubPatch) -> Self {
        let ports = |kind: &str, fallback: &str| -> BTreeSet<String> {
            definition
                .modules
                .iter()
                .filter(|m| m.kind == kind)
                .map(|m| port_name(m, fallback))
                .collect()
        };
        Self {
            inputs: ports(INPUT_KIND, "in"),
            outputs: ports(OUTPUT_KIND, "out"),
            exposed: definition
                .exposed
                .iter()
                .map(|e| (e.name.clone(), e.item.kind))
                .collect(),
        }
    }
}

/// One level of a patch, for an edit that touches every level: the top,
/// or a definition by key.
struct LevelMut<'a> {
    key: Option<String>,
    modules: &'a mut Vec<PatchModule>,
    cables: &'a mut Vec<PatchCable>,
    modulation: &'a mut Vec<crate::PatchModulation>,
    midi: &'a mut Vec<crate::PatchMidiMapping>,
    exposed: &'a mut Vec<Exposed>,
    /// A definition's spreads. The top has none.
    spread: Option<&'a mut BTreeMap<String, f32>>,
}

impl LevelMut<'_> {
    /// Forgets the values and ranges of exposed names that are `gone` from the modules at
    /// `places`. Their numbers.
    fn drop_values(&mut self, places: &[usize], gone: &dyn Fn(&str) -> bool) -> BTreeSet<u32> {
        let mut numbers = BTreeSet::new();
        for &place in places {
            let Some(module) = self.modules.get_mut(place) else {
                continue;
            };
            module.params.retain(|name, _| !gone(name));
            module.ranges.retain(|name, _| !gone(name));
            numbers.insert(module.id);
        }
        numbers
    }

    /// Forgets the spreads of exposed names that went: a definition that
    /// spreads a name it does not expose does not load.
    fn drop_spreads(&mut self, gone: &BTreeSet<String>) {
        if let Some(spread) = &mut self.spread {
            spread.retain(|name, _| !gone.contains(name));
        }
    }
}

/// The level `key` of `patch`.
fn level_mut<'a>(patch: &'a mut Patch, key: &Level) -> Option<LevelMut<'a>> {
    let Some(name) = key else {
        return Some(LevelMut {
            key: None,
            modules: &mut patch.modules,
            cables: &mut patch.cables,
            modulation: &mut patch.modulation,
            midi: &mut patch.midi,
            exposed: &mut patch.exposed,
            spread: None,
        });
    };
    let definition = patch.subpatches.get_mut(name)?;
    Some(LevelMut {
        key: key.clone(),
        modules: &mut definition.modules,
        cables: &mut definition.cables,
        modulation: &mut definition.modulation,
        midi: &mut definition.midi,
        exposed: &mut definition.exposed,
        spread: Some(&mut definition.spread),
    })
}

/// What a note calls an exposed entry that went.
fn exposed_word(entry: &Exposed) -> &'static str {
    match entry.item.kind {
        ItemKind::Param => "exposed parameter",
        ItemKind::Display | ItemKind::Output => "exposed display",
        ItemKind::Control => "exposed grid",
    }
}

/// After the definition `key` was replaced from its library file: drops
/// everything, at every level, that names a port or an exposed parameter
/// the fresh definition no longer has (a cable, an assignment, a MIDI
/// mapping, an instance's value or range, an enclosing definition's
/// exposed entry, and the entries above that re-exposed it), with a note
/// for each. *Why:* the file says what the surface is now, and a patch
/// must still open (rule 5). `users` is of the patch as it is.
fn drop_stale_references(
    patch: &mut Patch,
    users: &Users,
    key: &str,
    surface: &Surface,
    name: &str,
    notes: &mut Vec<LoadWarning>,
) {
    let note = |item: &str, what: &'static str| LoadWarning::LinkDropped {
        name: name.to_string(),
        item: item.to_string(),
        what,
    };
    // Exposed names gone from an enclosing definition, by its key (or the
    // top), still to follow up the levels.
    let mut pending: Vec<(Option<String>, BTreeSet<String>)> = Vec::new();
    for (level, places) in users.levels(key) {
        step();
        let Some(mut level) = level_mut(patch, level).filter(|_| !places.is_empty()) else {
            continue;
        };
        let instances = level.drop_values(places, &|name| !surface.has_param(name));
        let stale_input = |end: &(u32, String)| instances.contains(&end.0) && !surface.inputs.contains(&end.1);
        let stale_output = |end: &(u32, String)| instances.contains(&end.0) && !surface.outputs.contains(&end.1);
        let stale_exposed = |end: &(u32, String)| instances.contains(&end.0) && !surface.has_param(&end.1);
        level.cables.retain(|cable| {
            let stale = stale_input(&cable.to) || stale_output(&cable.from);
            if stale {
                let item = if stale_input(&cable.to) {
                    &cable.to.1
                } else {
                    &cable.from.1
                };
                notes.push(note(item, "cable"));
            }
            !stale
        });
        level.modulation.retain(|assignment| {
            let stale = stale_exposed(&assignment.target) || stale_output(&assignment.source);
            if stale {
                let item = if stale_exposed(&assignment.target) {
                    &assignment.target.1
                } else {
                    &assignment.source.1
                };
                notes.push(note(item, "assignment"));
            }
            !stale
        });
        level.midi.retain(|mapping| {
            let stale = stale_exposed(&mapping.target);
            if stale {
                notes.push(note(&mapping.target.1, "MIDI mapping"));
            }
            !stale
        });
        let mut gone = BTreeSet::new();
        level.exposed.retain(|entry| {
            let stale =
                instances.contains(&entry.module) && surface.exposed.get(&entry.item.name) != Some(&entry.item.kind);
            if stale {
                notes.push(note(&entry.item.name, exposed_word(entry)));
                gone.insert(entry.name.clone());
            }
            !stale
        });
        level.drop_spreads(&gone);
        if !gone.is_empty() && level.key.is_some() {
            pending.push((level.key.clone(), gone));
        }
    }
    // An exposed name gone from a definition takes with it, on every
    // instance of that definition, the value, the assignments and
    // mappings onto it, and the enclosing entries that re-exposed it.
    while let Some((Some(outer_key), names)) = pending.pop() {
        for (level, places) in users.levels(&outer_key) {
            step();
            let Some(mut level) = level_mut(patch, level).filter(|_| !places.is_empty()) else {
                continue;
            };
            let instances = level.drop_values(places, &|name| names.contains(name));
            let stale = |end: &(u32, String)| instances.contains(&end.0) && names.contains(&end.1);
            level.modulation.retain(|a| {
                let goes = stale(&a.target);
                if goes {
                    notes.push(note(&a.target.1, "assignment"));
                }
                !goes
            });
            level.midi.retain(|m| {
                let goes = stale(&m.target);
                if goes {
                    notes.push(note(&m.target.1, "MIDI mapping"));
                }
                !goes
            });
            let mut gone = BTreeSet::new();
            level.exposed.retain(|entry| {
                let goes = instances.contains(&entry.module) && names.contains(&entry.item.name);
                if goes {
                    notes.push(note(&entry.item.name, exposed_word(entry)));
                    gone.insert(entry.name.clone());
                }
                !goes
            });
            level.drop_spreads(&gone);
            if !gone.is_empty() && level.key.is_some() {
                pending.push((level.key.clone(), gone));
            }
        }
    }
}

/// The definitions the patch carries at any depth, including held parts.
pub fn reachable_keys(root: &SubPatch, table: &BTreeMap<String, SubPatch>) -> Vec<String> {
    definition_keys(root, table, true)
}

/// The definitions instantiated at any depth, excluding held parts.
pub fn live_definition_keys(root: &SubPatch, table: &BTreeMap<String, SubPatch>) -> Vec<String> {
    definition_keys(root, table, false)
}

/// The definitions that a module names itself, with those of its held parts or without.
fn used_by(module: &PatchModule, include_held: bool) -> impl Iterator<Item = &String> {
    let slot = module.slot.iter().filter(move |_| include_held);
    let held = slot.flat_map(|slot| slot.held.keys()).filter_map(|key| match key {
        crate::PartKey::SubPatch(key) => Some(key),
        crate::PartKey::Module(_) => None,
    });
    module.subpatch.iter().chain(held)
}

/// The definitions that `modules` name themselves.
fn used_in(modules: &[PatchModule]) -> BTreeSet<&String> {
    modules.iter().flat_map(|module| used_by(module, true)).collect()
}

/// A level of a patch: a definition by its key, or the top.
type Level = Option<String>;

/// The levels of a patch that use each definition, with where its instances are among
/// the modules there. A held part is no instance.
#[derive(Debug, Default)]
struct Users(BTreeMap<String, BTreeMap<Level, Vec<usize>>>);

impl Users {
    /// Of `patch`.
    fn of(patch: &Patch) -> Self {
        let mut users = Self::default();
        users.note(None, &patch.modules);
        for (key, definition) in &patch.subpatches {
            users.add(key, definition);
        }
        users
    }

    /// Notes what `modules` use, at `level`.
    fn note(&mut self, level: Level, modules: &[PatchModule]) {
        step();
        for (index, module) in modules.iter().enumerate() {
            for key in used_by(module, true) {
                let levels = self.0.entry(key.clone()).or_default();
                let instances = levels.entry(level.clone()).or_default();
                if module.subpatch.as_ref() == Some(key) && instances.last() != Some(&index) {
                    instances.push(index);
                }
            }
        }
    }

    /// Notes what `definition` uses, which has `key`.
    fn add(&mut self, key: &str, definition: &SubPatch) {
        self.note(Some(key.to_string()), &definition.modules);
    }

    /// Forgets what `definition` used, which had `key`.
    fn remove(&mut self, key: &str, definition: &SubPatch) {
        step();
        let level = Some(key.to_string());
        for used in used_in(&definition.modules) {
            if let Some(levels) = self.0.get_mut(used) {
                levels.remove(&level);
            }
        }
    }

    /// The levels that use the definition `key`, the top first.
    fn levels(&self, key: &str) -> impl Iterator<Item = (&Level, &Vec<usize>)> {
        self.0.get(key).into_iter().flatten()
    }
}

/// Counts a level that a refresh looks at, for tests.
fn step() {
    #[cfg(test)]
    STEPS.with(|steps| steps.set(steps.get() + 1));
}

#[cfg(test)]
thread_local! {
    /// How many levels a refresh looked at.
    static STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Finds free names in a table, without trying again those that are taken.
#[derive(Debug, Default)]
pub(crate) struct FreeNames(BTreeMap<String, usize>);

impl FreeNames {
    /// [`unique_name`].
    fn unique(&mut self, base: &str, taken: impl Fn(&str) -> bool) -> String {
        if !taken(base) {
            return base.to_string();
        }
        let next = self.0.entry(base.to_string()).or_insert(2);
        loop {
            step();
            let name = format!("{base} {next}");
            if !taken(&name) {
                return name;
            }
            *next += 1;
        }
    }

    /// The name `key` is free again.
    fn freed(&mut self, key: &str) {
        if let Some((base, number)) = key.rsplit_once(' ')
            && let Ok(number) = number.parse::<usize>()
            && let Some(next) = self.0.get_mut(base)
            && number >= 2
        {
            *next = number.min(*next);
        }
    }
}

/// The nested definitions that only `root` uses, at any depth, and that so go with
/// it. `users` is of the patch they are in.
fn own_keys(root: &SubPatch, table: &BTreeMap<String, SubPatch>, users: &Users) -> Vec<String> {
    let mut found: BTreeMap<&String, usize> = BTreeMap::new();
    let mut own = Vec::new();
    let mut pending = vec![root];
    while let Some(definition) = pending.pop() {
        step();
        for key in used_in(&definition.modules) {
            let found = found.entry(key).or_default();
            *found += 1;
            if users.0.get(key).map(BTreeMap::len) == Some(*found)
                && let Some(nested) = table.get(key)
            {
                own.push(key.clone());
                pending.push(nested);
            }
        }
    }
    own
}

/// Walks the definition table, visiting a key at most once.
fn definition_keys(root: &SubPatch, table: &BTreeMap<String, SubPatch>, include_held: bool) -> Vec<String> {
    let mut found = Vec::new();
    let mut known = BTreeSet::new();
    let mut pending: Vec<&SubPatch> = vec![root];
    while let Some(definition) = pending.pop() {
        let mut instances: Vec<&PatchModule> = definition.modules.iter().collect();
        instances.sort_by_key(|m| m.id);
        // Depth first: the last pushed is visited next.
        for module in instances.iter().rev() {
            for key in used_by(module, include_held) {
                if let Some(nested) = table.get(key)
                    && known.insert(key)
                {
                    found.push(key.clone());
                    pending.push(nested);
                }
            }
        }
    }
    found
}

/// What a definition and everything nested in it hold, as text, with the
/// nested keys replaced by their place in the tree, so two copies of one
/// library file compare equal whatever keys their tables gave them. The names
/// of audio files are left out, since each patch has its own.
pub(crate) fn fingerprint(root: &SubPatch, table: &BTreeMap<String, SubPatch>) -> String {
    let mut file = Patch::from_definition(root, table);
    let keys = reachable_keys(root, table);
    let renamed: BTreeMap<String, String> = keys
        .iter()
        .enumerate()
        .map(|(i, key)| (key.clone(), format!("s{}", i + 1)))
        .collect();
    let table = std::mem::take(&mut file.subpatches);
    for (key, mut definition) in table {
        rename_module_keys(&mut definition.modules, &renamed);
        file.subpatches
            .insert(renamed.get(&key).cloned().unwrap_or(key), definition);
    }
    rename_module_keys(&mut file.modules, &renamed);
    file.each_data(|_, _, entry| {
        entry.set_file("a.audio/a.flac");
        match entry {
            PatchData::Buffer(buffer) => buffer.text = None,
            PatchData::Inline(inline) => inline.forget_text(),
            PatchData::Builtin { text, .. } => *text = None,
            PatchData::Raw(_) | PatchData::Refused(_) => {}
        }
    });
    file.to_ron().unwrap_or_default()
}

/// Gives every definition in `nested` a key that `taken` does not report
/// and no other entry has, renaming the references in `root` and in the
/// nested definitions to match.
pub(crate) fn rekey(
    root: &mut SubPatch,
    nested: &mut BTreeMap<String, SubPatch>,
    names: &mut FreeNames,
    taken: impl Fn(&str) -> bool,
) {
    let renamed = new_keys(nested, names, taken);
    rename_keys(root, nested, &renamed);
}

/// The new key of each definition in `nested` whose key `taken` reports: one that it
/// does not report, and that no other entry has.
pub(crate) fn new_keys(
    nested: &BTreeMap<String, SubPatch>,
    names: &mut FreeNames,
    taken: impl Fn(&str) -> bool,
) -> BTreeMap<String, String> {
    let mut renamed: BTreeMap<String, String> = BTreeMap::new();
    let mut new: BTreeSet<String> = BTreeSet::new();
    for key in nested.keys() {
        if taken(key) {
            let name = names.unique(key, |candidate| {
                taken(candidate) || nested.contains_key(candidate) || new.contains(candidate)
            });
            new.insert(name.clone());
            renamed.insert(key.clone(), name);
        }
    }
    renamed
}

/// Gives the definitions in `nested` the keys in `renamed`, and the references in
/// `root` and in the nested definitions too.
pub(crate) fn rename_keys(
    root: &mut SubPatch,
    nested: &mut BTreeMap<String, SubPatch>,
    renamed: &BTreeMap<String, String>,
) {
    if renamed.is_empty() {
        return;
    }
    rename_module_keys(&mut root.modules, renamed);
    let table = std::mem::take(nested);
    for (key, mut definition) in table {
        rename_module_keys(&mut definition.modules, renamed);
        nested.insert(renamed.get(&key).cloned().unwrap_or(key), definition);
    }
}

/// Remaps live and held sub-patch references into the destination table.
fn rename_module_keys(modules: &mut [PatchModule], renamed: &BTreeMap<String, String>) {
    for module in modules {
        if let Some(key) = &mut module.subpatch
            && let Some(new) = renamed.get(key)
        {
            *key = new.clone();
        }
        if let Some(slot) = &mut module.slot {
            slot.held = std::mem::take(&mut slot.held)
                .into_iter()
                .map(|(part, held)| {
                    let part = match part {
                        crate::PartKey::SubPatch(key) => {
                            crate::PartKey::SubPatch(renamed.get(&key).cloned().unwrap_or(key))
                        }
                        module => module,
                    };
                    (part, held)
                })
                .collect();
        }
    }
}

#[cfg(test)]
mod port_label_tests;
#[cfg(test)]
mod tests;
