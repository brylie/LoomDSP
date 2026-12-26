//! Automatic placement for modules without a saved position, and a
//! generator for large test patches.

use kudelma_canvas::{GRID, TILE_WIDTH, tile_size};
use kudelma_core::ModuleNames;
use kudelma_core::{Controller, KudelmaError, ModuleId, ModuleRole, Node, input, output, param};
use kudelma_modules::{display, filter, io, level, lfo, midi, osc, phase};
use kudelma_patch::placement::{PlacedTile, Sources, Spacing, place};
use kudelma_patch::{Direction, Hierarchy, ModulePath, Tile};
use kudelma_style::tile::{COLUMN_GAP, ROW_GAP};
use std::collections::BTreeMap;

/// The canvas's spacing, for [`place`].
const SPACING: Spacing = Spacing {
    column_gap: COLUMN_GAP,
    gap: ROW_GAP,
    min_width: TILE_WIDTH,
};

/// Size of a module's tile in world units.
fn size_of(node: &Node) -> kudelma_ui_core::Size {
    let d = node.descriptor;
    if node.unknown.is_some() {
        tile_size(node.input_count(), node.output_count(), 10, 4)
    } else {
        kudelma_canvas::tile_size_of(
            d.inputs.len(),
            d.outputs.len(),
            d.panel_size(&node.params),
            kudelma_canvas::beside_columns(d.panel.beside_ports, d.has_port_lamp(&node.params)),
        )
    }
}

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
                    .is_some_and(|node| matches!(node.descriptor.role, ModuleRole::AudioOutput(_))),
                _ => false,
            };
            let tiles: BTreeMap<u32, PlacedTile> = scene
                .modules()
                .iter()
                .map(|m| {
                    let size = m.bounds().size();
                    let tile = PlacedTile {
                        width: size.width,
                        height: size.height,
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
            place(&tiles, sources, SPACING, positions);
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

/// A generated test patch: about how many modules, and whether its faces
/// move (`--generate N --moving`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generate {
    /// About how many modules.
    pub modules: usize,
    /// True to cable one LFO into every Multimode Filter's cutoff input and put a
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
pub fn generate(controller: &mut Controller, Generate { modules: n, moving }: Generate) -> Result<(), KudelmaError> {
    let c = controller;
    let out = c.add_module(&io::AUDIO_OUT)?;
    let note = c.add_module(&midi::NOTE_IN)?;
    let mut made = 2;
    let mut voice = 0;
    let mut filters = Vec::new();
    while made + 4 <= n {
        let phase = c.add_module(&phase::PHASE)?;
        let saw = c.add_module(&osc::OSCILLATOR)?;
        c.set(saw, param!(osc::OSCILLATOR, "shape"), 2.0)?; // Saw
        let svf = c.add_module(&filter::SVF)?;
        let amp = c.add_module(&level::AMP)?;
        c.connect_ports(
            note,
            output!(midi::NOTE_IN, "pitch"),
            phase,
            input!(phase::PHASE, "pitch"),
        )?;
        c.connect_ports(
            phase,
            output!(phase::PHASE, "phase"),
            saw,
            input!(osc::OSCILLATOR, "phase"),
        )?;
        c.connect_ports(saw, output!(osc::OSCILLATOR, "out"), svf, input!(filter::SVF, "in"))?;
        c.connect_ports(svf, output!(filter::SVF, "low_pass"), amp, input!(level::AMP, "in"))?;
        filters.push(svf);
        c.connect_ports(note, output!(midi::NOTE_IN, "gate"), amp, input!(level::AMP, "level"))?;
        c.set(amp, param!(level::AMP, "gain"), if voice == 0 { 0.2 } else { 0.0 })?;
        if voice == 0 {
            c.connect_ports(amp, output!(level::AMP, "out"), out, input!(io::AUDIO_OUT, "in"))?;
        }
        made += 4;
        voice += 1;
    }
    // Last, so the voices keep their rows (`generated_layout`).
    if moving {
        let lfo = c.add_module(&lfo::LFO)?;
        for (v, svf) in filters.iter().enumerate() {
            c.connect_ports(lfo, output!(lfo::LFO, "out"), *svf, input!(filter::SVF, "cutoff"))?;
            // The gain after the filter silences it until a note plays, so
            // the Spectrum listens before it.
            if v % SPECTRUM_EVERY == 0 {
                let spectrum = c.add_module(&display::SPECTRUM)?;
                c.connect_ports(
                    *svf,
                    output!(filter::SVF, "low_pass"),
                    spectrum,
                    input!(display::SPECTRUM, "in"),
                )?;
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
            .node(kudelma_core::ModuleId(id))
            .is_some_and(|node| [lfo::LFO.id, display::SPECTRUM.id].contains(&node.descriptor.id))
    };
    let ids: Vec<u32> = graph.nodes().map(|(id, _)| id.0).filter(|id| !extra(*id)).collect();
    // One pitch for every row, tall enough for the tallest tile, and one
    // for every column, wide enough for the widest, so no two overlap.
    let sizes = || graph.nodes().map(|(_, node)| size_of(node));
    let tallest = sizes().map(|size| size.height).fold(0.0, f32::max);
    let row_height = tallest + ROW_GAP;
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
            kind if kind == lfo::LFO.id => {
                positions.insert(id.0, (0.0, 2.0 * row_height));
            }
            kind if kind == display::SPECTRUM.id => {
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
