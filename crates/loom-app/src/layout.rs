//! Automatic placement for modules without a saved position, and a
//! generator for large test patches.

use loom_canvas::{GRID, TILE_WIDTH, tile_size};
use loom_core::ModuleNames;
use loom_core::{Controller, LoomError, ModuleId, ModuleRole, Node};
use loom_patch::{Direction, Hierarchy, ModulePath, Tile};
use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BTreeSet};

/// Horizontal gap between layout columns, for cables.
const COLUMN_GAP: f32 = 4.0 * GRID;
/// Vertical gap between tiles in a column.
const GAP: f32 = 2.0 * GRID;

/// Size of a module's tile in world units.
fn size_of(node: &Node) -> loom_ui_core::Size {
    let d = node.descriptor;
    if node.unknown.is_some() {
        tile_size(node.input_count(), node.output_count(), 10, 4)
    } else {
        let panel = crate::scene::panel_for(d, &node.params);
        tile_size(d.inputs.len(), d.outputs.len(), panel.width, panel.height)
    }
}

/// Left edge of each column: every column is as wide as its widest tile,
/// plus a gap for cables, so tiles in neighbouring columns never overlap.
/// Columns without a tile are `TILE_WIDTH` wide.
fn column_starts(widths: &[f32]) -> Vec<f32> {
    let mut x = 0.0;
    widths
        .iter()
        .map(|w| {
            let start = x;
            x += w + COLUMN_GAP;
            start
        })
        .collect()
}

/// Each module's sources, as `(input index, source module)` in input
/// order. Cables from a module to itself are left out.
type Sources = BTreeMap<u32, Vec<(usize, u32)>>;

/// Places every tile without a position, at every level of `hierarchy`, by
/// the rules in `docs/design/auto-placement.md`: the modules a level shows
/// and its structural tiles alike, its sub-patch instances, its Patch
/// input and output port tiles, and its slots. Each level is laid out on
/// its own, from the tiles and cables it draws, so a port-in tile, a
/// source, lands in the first column and a port-out tile, a sink, in the
/// last. A slot's part, which no level draws, takes its slot's place.
///
/// A level whose tiles all have positions is left as it is, and its scene
/// is not built.
pub fn auto_layout_levels(
    controller: &Controller,
    hierarchy: &Hierarchy,
    sizes: &BTreeMap<u32, (u8, u8)>,
    positions: &mut BTreeMap<u32, (f32, f32)>,
) {
    let graph = controller.graph();
    let hidden = hierarchy.hidden();
    let mut levels = vec![ModulePath::root()];
    while let Some(level) = levels.pop() {
        let structural = hierarchy.structural_tiles(&level);
        levels.extend(
            structural
                .iter()
                .filter(|(_, tile)| matches!(tile, Tile::Instance(_)))
                .map(|(id, _)| hierarchy.path_of(*id)),
        );
        let shown = graph
            .nodes()
            .map(|(id, _)| id)
            .filter(|id| hierarchy.level_of(*id) == level && !hidden.contains(*id))
            .chain(
                structural
                    .iter()
                    .filter(|(id, tile)| !matches!(tile, Tile::Module) && !hidden.contains(*id))
                    .map(|(id, _)| *id),
            );
        if !shown.into_iter().all(|id| positions.contains_key(&id.0)) {
            let scene = crate::scene::build(controller, hierarchy, &level, positions, sizes);
            let sink = |id: u32| match hidden.tile(graph, ModuleId(id)) {
                Some(Tile::Port(Direction::Output, _)) => true,
                Some(Tile::Module) => graph
                    .node(ModuleId(id))
                    .is_some_and(|node| matches!(node.descriptor.role, ModuleRole::AudioOutput)),
                _ => false,
            };
            let tiles: BTreeMap<u32, LayoutTile> = scene
                .modules()
                .iter()
                .map(|m| {
                    let tile = LayoutTile {
                        size: m.bounds().size(),
                        sink: sink(m.id),
                    };
                    (m.id, tile)
                })
                .collect();
            let mut sources: Sources = tiles.keys().map(|&id| (id, Vec::new())).collect();
            for cable in scene.cables() {
                if cable.from.0 != cable.to.0
                    && tiles.contains_key(&cable.from.0)
                    && let Some(list) = sources.get_mut(&cable.to.0)
                {
                    list.push((cable.to.1, cable.from.0));
                }
            }
            place(&tiles, sources, positions);
        }
        // A slot's part shares its slot's place, as the files keep it.
        for (id, tile) in &structural {
            let part = hierarchy
                .slot(*id)
                .filter(|_| matches!(tile, Tile::Slot(_)))
                .and_then(|slot| slot.part)
                .and_then(|lid| hierarchy.id_at(&level, lid));
            if let (Some(part), Some(&at)) = (part, positions.get(&id.0)) {
                positions.entry(part.0).or_insert(at);
            }
        }
    }
}

/// A tile as the auto layout places it: its size, and whether it is a
/// sink that goes in the last column (rule 3).
struct LayoutTile {
    /// Its size in world units.
    size: loom_ui_core::Size,
    /// An audio output or a level's Patch output tile.
    sink: bool,
}

/// Places the tiles of one level that have no position, given each
/// tile's sources as `(input index, source tile)` (rules 1 to 5).
///
/// Columns run left to right by signal flow ([`columns_by_flow`]), and
/// sinks go in the last one. Each column is as wide as its widest tile
/// (even tiles that already have a position count), so a wide panel
/// never overlaps the next column. Within a column, tiles are sorted by the
/// average height of their placed sources, then, on a tie, of the targets
/// a first pass gave them, and each one lines up with its
/// main source (the one feeding its first connected input) when there is
/// room. New tiles go below the level's tiles that already have positions,
/// so nothing overlaps.
fn place(tiles: &BTreeMap<u32, LayoutTile>, mut sources: Sources, positions: &mut BTreeMap<u32, (f32, f32)>) {
    for list in sources.values_mut() {
        list.sort_unstable();
    }
    let mut depth = columns_by_flow(&sources);

    // Rule 3: sinks go in the last column, one right of everything else.
    let is_sink = |id: u32| tiles.get(&id).is_some_and(|tile| tile.sink);
    let last = depth
        .iter()
        .filter(|(id, _)| !is_sink(**id))
        .map(|(_, d)| d + 1)
        .max()
        .unwrap_or(0);
    for (id, d) in depth.iter_mut() {
        if is_sink(*id) {
            *d = last;
        }
    }

    let columns = depth.values().max().map_or(0, |d| d + 1);
    let mut widths = vec![TILE_WIDTH; columns];
    let mut by_column: Vec<Vec<u32>> = vec![Vec::new(); columns];
    for (&id, tile) in tiles {
        let column = depth.get(&id).copied().unwrap_or(0);
        widths[column] = widths[column].max(tile.size.width);
        if !positions.contains_key(&id) {
            by_column[column].push(id);
        }
    }
    let starts = column_starts(&widths);

    // Below every placed tile of the level, by its own height: a tile is
    // many grid units tall, more with many ports.
    let top = tiles
        .iter()
        .filter_map(|(id, tile)| positions.get(id).map(|p| p.1 + tile.size.height + GAP))
        .fold(0.0, f32::max);
    let fill = |positions: &mut BTreeMap<u32, (f32, f32)>, targets: &BTreeMap<u32, f32>| {
        for (column, ids) in by_column.iter().enumerate() {
            // Rule 4: near the tiles that feed it, then, among tiles that
            // tie, near the tiles it feeds. Tiles with no placed source
            // come last.
            let mut keyed: Vec<(Option<f32>, Option<f32>, u32)> = ids
                .iter()
                .map(|&id| (mean_source_y(&sources[&id], positions), targets.get(&id).copied(), id))
                .collect();
            keyed.sort_by(|(a, a_to, a_id), (b, b_to, b_id)| {
                by_height(*a, *b).then(by_height(*a_to, *b_to)).then(a_id.cmp(b_id))
            });
            let mut next_y = top;
            for (_, _, id) in keyed {
                // Rule 5: level with the main source, or lower if a tile
                // above is in the way.
                let main = sources[&id].iter().find_map(|(_, s)| positions.get(s)).map(|p| p.1);
                let y = main.map_or(next_y, |y| y.max(next_y));
                positions.insert(id, (starts[column], y));
                next_y = y + tiles[&id].size.height + GAP;
            }
        }
    };
    // A first pass places every new tile by its sources alone. Where two
    // tiles of a column tie, a second pass orders them by the average
    // height their targets had in the first pass (rule 4).
    fill(positions, &BTreeMap::new());
    let targets = mean_target_ys(&sources, positions, by_column.iter().flatten().copied());
    for id in by_column.iter().flatten() {
        positions.remove(id);
    }
    fill(positions, &targets);
}

/// Orders two average heights: the one nearer the top first, and a
/// missing one last.
fn by_height(a: Option<f32>, b: Option<f32>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => a.total_cmp(&b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// The average top of each tile's targets that have a position, for the
/// tiles in `ids` that feed at least one. A target is a tile with a cable
/// from the tile.
fn mean_target_ys(
    sources: &Sources,
    positions: &BTreeMap<u32, (f32, f32)>,
    ids: impl Iterator<Item = u32>,
) -> BTreeMap<u32, f32> {
    let mut sums: BTreeMap<u32, (f32, usize)> = ids.map(|id| (id, (0.0, 0))).collect();
    for (target, list) in sources {
        let Some(&(_, y)) = positions.get(target) else {
            continue;
        };
        let mut seen: Vec<u32> = list.iter().map(|(_, s)| *s).collect();
        seen.sort_unstable();
        seen.dedup();
        for source in seen {
            if let Some((sum, n)) = sums.get_mut(&source) {
                *sum += y;
                *n += 1;
            }
        }
    }
    sums.into_iter()
        .filter(|(_, (_, n))| *n > 0)
        .map(|(id, (sum, n))| (id, sum / n as f32))
        .collect()
}

/// The column of every module: one right of its furthest-right source,
/// and 0 for a module with no sources (rule 1).
///
/// A module is given its column once all of its sources have one. When
/// every module left is waiting on a feedback loop, the next one is the
/// module with the most sources already placed, lowest ID on a tie, so the
/// loop is opened where the signal enters it (rule 2).
fn columns_by_flow(sources: &Sources) -> BTreeMap<u32, usize> {
    // How many of each module's sources have a column, which modules each
    // source feeds, and the modules whose sources all have one. A placement
    // then updates only the modules it feeds, so a long chain is placed in
    // one pass rather than one scan of every module for each.
    let mut placed: BTreeMap<u32, usize> = sources.keys().map(|&id| (id, 0)).collect();
    let mut feeds: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (&id, list) in sources {
        for &(_, source) in list {
            feeds.entry(source).or_default().push(id);
        }
    }
    let mut ready: BTreeSet<u32> = sources
        .iter()
        .filter(|(_, list)| list.is_empty())
        .map(|(&id, _)| id)
        .collect();
    let mut depth: BTreeMap<u32, usize> = BTreeMap::new();
    while depth.len() < sources.len() {
        let next = ready.pop_first().or_else(|| {
            sources
                .keys()
                .filter(|id| !depth.contains_key(id))
                .max_by_key(|id| (placed[id], Reverse(**id)))
                .copied()
        });
        let Some(id) = next else {
            break;
        };
        let d = sources[&id]
            .iter()
            .filter_map(|(_, s)| depth.get(s))
            .map(|d| d + 1)
            .max()
            .unwrap_or(0);
        depth.insert(id, d);
        for consumer in feeds.get(&id).into_iter().flatten() {
            if depth.contains_key(consumer) {
                continue;
            }
            let count = placed.get_mut(consumer).expect("every consumer has sources");
            *count += 1;
            if *count == sources[consumer].len() {
                ready.insert(*consumer);
            }
        }
    }
    depth
}

/// The average top of the sources in `list` that already have a position,
/// or `None` if none has.
fn mean_source_y(list: &[(usize, u32)], positions: &BTreeMap<u32, (f32, f32)>) -> Option<f32> {
    let ys: Vec<f32> = list.iter().filter_map(|(_, s)| positions.get(s)).map(|p| p.1).collect();
    (!ys.is_empty()).then(|| ys.iter().sum::<f32>() / ys.len() as f32)
}

/// A generated test patch: about how many modules, and whether its faces
/// move (`--generate N --moving`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generate {
    /// About how many modules.
    pub modules: usize,
    /// True to cable one LFO into every SVF's cutoff input and put a
    /// Spectrum on every third voice's filter, so the faces' bands and
    /// many moving faces move, for the frame budget's measurement
    /// (module-faces.md, rule 5).
    pub moving: bool,
}

/// With `--moving`, a Spectrum listens to every this many voices' filter,
/// so many faces move at once for the frame budget's measurement.
pub const SPECTRUM_EVERY: usize = 3;

/// Builds about `n` modules in voices of four after a note and an output:
/// phase, saw, filter, Amplifier. Only the first voice is audible. For
/// performance tests. With `moving`, an LFO moves every filter's cutoff,
/// and a Spectrum listens to every [`SPECTRUM_EVERY`]th voice's filter,
/// whose output sounds with no note.
pub fn generate(controller: &mut Controller, Generate { modules: n, moving }: Generate) -> Result<(), LoomError> {
    let c = controller;
    let out = c.add_module("loom.io.audio-out")?;
    let note = c.add_module("loom.io.midi-note")?;
    let mut made = 2;
    let mut voice = 0;
    let mut filters = Vec::new();
    while made + 4 <= n {
        let phase = c.add_module("loom.phase.generator")?;
        let saw = c.add_module("loom.osc.saw")?;
        let svf = c.add_module("loom.filter.multimode")?;
        let amp = c.add_module("loom.level.amplifier")?;
        c.connect_named(note, "pitch", phase, "pitch")?;
        c.connect_named(phase, "phase", saw, "phase")?;
        c.connect_named(saw, "out", svf, "in")?;
        c.connect_named(svf, "low_pass", amp, "in")?;
        filters.push(svf);
        c.connect_named(note, "gate", amp, "level")?;
        c.set_param_named(amp, "gain", if voice == 0 { 0.2 } else { 0.0 })?;
        if voice == 0 {
            c.connect_named(amp, "out", out, "in")?;
        }
        made += 4;
        voice += 1;
    }
    // Last, so the voices keep their rows (`generated_layout`).
    if moving {
        let lfo = c.add_module("loom.mod.lfo")?;
        for (v, svf) in filters.iter().enumerate() {
            c.connect_named(lfo, "out", *svf, "cutoff")?;
            // The gain after the filter silences it until a note plays, so
            // the Spectrum listens before it.
            if v % SPECTRUM_EVERY == 0 {
                let spectrum = c.add_module("loom.display.spectrum")?;
                c.connect_named(*svf, "low_pass", spectrum, "in")?;
            }
        }
    }
    c.commit()?;
    Ok(())
}

/// Places voices of a generated patch in a grid of rows, one voice per row,
/// wrapping into blocks so the patch is roughly as wide as it is tall. With
/// `--moving`, the LFO sits under the note, and each Spectrum in the free
/// fifth column of its filter's row.
pub fn generated_layout(controller: &Controller, positions: &mut BTreeMap<u32, (f32, f32)>) {
    let graph = controller.graph();
    let extra = |id: u32| {
        graph
            .node(loom_core::ModuleId(id))
            .is_some_and(|node| matches!(node.descriptor.id, "loom.mod.lfo" | "loom.display.spectrum"))
    };
    let ids: Vec<u32> = graph.nodes().map(|(id, _)| id.0).filter(|id| !extra(*id)).collect();
    // One pitch for every row, tall enough for the tallest tile, and one
    // for every column, wide enough for the widest, so no two overlap.
    let sizes = || graph.nodes().map(|(_, node)| size_of(node));
    let tallest = sizes().map(|size| size.height).fold(0.0, f32::max);
    let row_height = tallest + GAP;
    let widest = sizes().map(|size| size.width).fold(TILE_WIDTH, f32::max);
    let column = widest + COLUMN_GAP;
    // The first two modules (output and note) sit on the left, and the
    // LFO under them.
    for (i, id) in ids.iter().take(2).enumerate() {
        positions.insert(*id, (0.0, i as f32 * row_height));
    }
    let voices: Vec<&[u32]> = ids[2.min(ids.len())..].chunks(4).collect();
    let per_block = ((voices.len() as f32).sqrt() * 1.6).ceil().max(1.0) as usize;
    let at = |v: usize, j: usize| {
        let (block, row) = (v / per_block, v % per_block);
        let x = column * (1.5 + (block * 5 + j) as f32);
        ((x / GRID).round() * GRID, row as f32 * row_height)
    };
    for (v, voice) in voices.iter().enumerate() {
        for (j, id) in voice.iter().enumerate() {
            positions.insert(*id, at(v, j));
        }
    }
    for (id, node) in graph.nodes() {
        match node.descriptor.id {
            "loom.mod.lfo" => {
                positions.insert(id.0, (0.0, 2.0 * row_height));
            }
            "loom.display.spectrum" => {
                // Beside the filter it listens to.
                let filter = graph
                    .cables()
                    .find(|(_, to)| to.module == id)
                    .map(|(from, _)| from.module.0);
                if let Some(v) = voices
                    .iter()
                    .position(|voice| filter.is_some_and(|f| voice.contains(&f)))
                {
                    positions.insert(id.0, at(v, 4));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
