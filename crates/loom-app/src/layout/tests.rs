use super::*;
use loom_canvas::tile_size as canvas_tile_size;
use loom_core::{EngineConfig, create_engine};

/// Places the modules of a flat graph without a position, by the rules in
/// `docs/design/auto-placement.md`: [`auto_layout_levels`] over a flat
/// hierarchy, with no saved sizes.
pub fn auto_layout(controller: &Controller, positions: &mut BTreeMap<u32, (f32, f32)>) {
    let mut hierarchy = Hierarchy::flat();
    hierarchy.adopt(controller.graph());
    auto_layout_levels(controller, &hierarchy, &BTreeMap::new(), positions);
}

#[test]
fn places_every_module_without_overlap() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::default());
    generate(&mut parts.controller, still(22)).unwrap();
    let mut positions = BTreeMap::new();
    auto_layout(&parts.controller, &mut positions);
    assert_eq!(positions.len(), parts.controller.graph().len());
    let points: Vec<_> = positions.values().collect();
    for (i, a) in points.iter().enumerate() {
        for b in &points[i + 1..] {
            assert!(a != b, "two modules at {a:?}");
        }
    }
}

/// Whether the tile at `a` with size `sa` overlaps the one at `b`.
fn overlaps(a: (f32, f32), sa: loom_ui_core::Size, b: (f32, f32), sb: loom_ui_core::Size) -> bool {
    a.0 < b.0 + sb.width && b.0 < a.0 + sa.width && a.1 < b.1 + sb.height && b.1 < a.1 + sa.height
}

/// Asserts that no two tiles in the graph overlap.
fn assert_no_overlap(controller: &Controller, positions: &BTreeMap<u32, (f32, f32)>) {
    let tiles: Vec<_> = controller
        .graph()
        .nodes()
        .map(|(id, node)| {
            let d = node.descriptor;
            let size = canvas_tile_size(d.inputs.len(), d.outputs.len(), d.panel.width, d.panel.height);
            (id.0, positions[&id.0], size)
        })
        .collect();
    for (i, (ia, pa, sa)) in tiles.iter().enumerate() {
        for (ib, pb, sb) in &tiles[i + 1..] {
            assert!(!overlaps(*pa, *sa, *pb, *sb), "tiles {ia} and {ib} overlap");
        }
    }
}

#[test]
fn wide_panels_do_not_overlap_the_next_column() {
    let mut parts = create_engine(crate::registry(true), EngineConfig::default());
    let c = &mut parts.controller;
    let wide = c.add_module("test.panel").unwrap();
    let next = c.add_module("loom.math.multiply").unwrap();
    let after = c.add_module("loom.math.multiply").unwrap();
    c.connect_named(wide, "uni", next, "a").unwrap();
    c.connect_named(next, "out", after, "a").unwrap();
    c.commit().unwrap();
    let mut positions = BTreeMap::new();
    auto_layout(c, &mut positions);
    assert_no_overlap(c, &positions);
}

/// A new engine with the built-in modules.
fn engine() -> loom_core::EngineParts {
    create_engine(loom_modules::registry(), EngineConfig::default())
}

/// Places every module of the graph and returns the positions.
fn place(controller: &Controller) -> BTreeMap<u32, (f32, f32)> {
    let mut positions = BTreeMap::new();
    auto_layout(controller, &mut positions);
    positions
}

/// A chain sits on one row, each module one column right of the last
/// (rules 1 and 5).
#[test]
fn a_chain_sits_on_one_row() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let note = c.add_module("loom.io.midi-note").unwrap();
    let phase = c.add_module("loom.phase.generator").unwrap();
    let saw = c.add_module("loom.osc.saw").unwrap();
    let svf = c.add_module("loom.filter.multimode").unwrap();
    c.connect_named(note, "pitch", phase, "pitch").unwrap();
    c.connect_named(phase, "phase", saw, "phase").unwrap();
    c.connect_named(saw, "out", svf, "in").unwrap();
    c.commit().unwrap();
    let p = place(c);
    let chain = [note, phase, saw, svf].map(|id| p[&id.0]);
    assert!(chain.iter().all(|q| q.1 == chain[0].1), "{chain:?}");
    assert!(chain.windows(2).all(|w| w[0].0 < w[1].0), "{chain:?}");
}

/// A loop is opened where the signal enters it, even when the loop's
/// modules have lower IDs than the module feeding it (rule 2).
#[test]
fn a_loop_opens_where_the_signal_enters() {
    let mut parts = engine();
    let c = &mut parts.controller;
    // Made first, so they have the lowest IDs.
    let delay = c.add_module("loom.fx.delay-line").unwrap();
    let back = c.add_module("loom.route.one-sample-delay").unwrap();
    let add = c.add_module("loom.math.add").unwrap();
    let noise = c.add_module("loom.osc.noise").unwrap();
    c.connect_named(noise, "out", add, "a").unwrap();
    c.connect_named(add, "out", delay, "in").unwrap();
    c.connect_named(delay, "out", back, "in").unwrap();
    c.connect_named(back, "out", add, "b").unwrap();
    c.commit().unwrap();
    let p = place(c);
    let x = |id: ModuleId| p[&id.0].0;
    assert!(x(noise) < x(add), "the source comes first");
    assert!(x(add) < x(delay), "the loop starts where the noise enters");
    assert!(x(delay) < x(back), "only the return cable runs backwards");
}

/// The audio output goes in the last column, even when its source is
/// early in the patch (rule 3).
#[test]
fn the_audio_output_goes_last() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let note = c.add_module("loom.io.midi-note").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    let phase = c.add_module("loom.phase.generator").unwrap();
    let saw = c.add_module("loom.osc.saw").unwrap();
    c.connect_named(note, "gate", out, "in").unwrap();
    c.connect_named(note, "pitch", phase, "pitch").unwrap();
    c.connect_named(phase, "phase", saw, "phase").unwrap();
    c.commit().unwrap();
    let p = place(c);
    for id in [note, phase, saw] {
        assert!(p[&id.0].0 < p[&out.0].0, "module {} is right of the output", id.0);
    }
}

/// A tile sits beside the source that feeds it, not in ID order:
/// the target of the top source goes on top (rule 4).
#[test]
fn a_tile_sits_beside_its_source() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let upper = c.add_module("loom.math.constant").unwrap();
    let lower = c.add_module("loom.math.constant").unwrap();
    // The lower source's target has the lower ID.
    let from_lower = c.add_module("loom.math.multiply").unwrap();
    let from_upper = c.add_module("loom.math.multiply").unwrap();
    c.connect_named(lower, "out", from_lower, "a").unwrap();
    c.connect_named(upper, "out", from_upper, "a").unwrap();
    c.commit().unwrap();
    let p = place(c);
    assert!(p[&upper.0].1 < p[&lower.0].1);
    assert_eq!(p[&from_upper.0].1, p[&upper.0].1, "level with its source");
    assert!(p[&from_upper.0].1 < p[&from_lower.0].1, "no crossing cables");
}

/// Two tiles fed by the same source tie on rule 4's first key, so the
/// tiles they feed order them: the one whose target sits higher goes on
/// top, even with the higher ID, and the cables do not cross.
#[test]
fn tiles_that_tie_follow_their_targets() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let top = c.add_module("loom.math.constant").unwrap();
    let shared = c.add_module("loom.math.constant").unwrap();
    let bottom = c.add_module("loom.math.constant").unwrap();
    // Both fed by `shared` alone, so their sources tie.
    let to_low = c.add_module("loom.math.multiply").unwrap();
    let to_high = c.add_module("loom.math.multiply").unwrap();
    // One target is pulled down by `bottom`, the other up by `top`.
    let low = c.add_module("loom.math.multiply").unwrap();
    let high = c.add_module("loom.math.multiply").unwrap();
    c.connect_named(shared, "out", to_low, "a").unwrap();
    c.connect_named(shared, "out", to_high, "a").unwrap();
    c.connect_named(to_low, "out", low, "a").unwrap();
    c.connect_named(bottom, "out", low, "b").unwrap();
    c.connect_named(to_high, "out", high, "a").unwrap();
    c.connect_named(top, "out", high, "b").unwrap();
    c.commit().unwrap();
    let p = place(c);
    assert!(p[&high.0].1 < p[&low.0].1, "{p:?}");
    assert!(p[&to_high.0].1 < p[&to_low.0].1, "the tie follows the targets: {p:?}");
    assert_eq!(p[&to_high.0].1, p[&shared.0].1, "level with its source");
}

/// Targets only break ties: a tile whose source sits higher stays above,
/// even when its target sits lower than the other tile's (rule 4).
#[test]
fn targets_never_override_sources() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let top = c.add_module("loom.math.constant").unwrap();
    let upper = c.add_module("loom.math.constant").unwrap();
    let lower = c.add_module("loom.math.constant").unwrap();
    let bottom = c.add_module("loom.math.constant").unwrap();
    let from_upper = c.add_module("loom.math.multiply").unwrap();
    let from_lower = c.add_module("loom.math.multiply").unwrap();
    // The upper tile's target is pulled down, the lower one's up.
    let low = c.add_module("loom.math.multiply").unwrap();
    let high = c.add_module("loom.math.multiply").unwrap();
    c.connect_named(upper, "out", from_upper, "a").unwrap();
    c.connect_named(lower, "out", from_lower, "a").unwrap();
    c.connect_named(bottom, "out", low, "a").unwrap();
    c.connect_named(from_upper, "out", low, "b").unwrap();
    c.connect_named(top, "out", high, "a").unwrap();
    c.connect_named(from_lower, "out", high, "b").unwrap();
    c.commit().unwrap();
    let p = place(c);
    assert!(p[&high.0].1 < p[&low.0].1, "the targets pull the other way: {p:?}");
    assert!(p[&from_upper.0].1 < p[&from_lower.0].1, "the sources decide: {p:?}");
}

/// A tile with no cable out goes below the tiles that feed others in its
/// column, even with the lower ID: a Transport with no cables does not
/// push Note input's chain off the top row (rule 4).
#[test]
fn a_tile_with_no_target_goes_last() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let transport = c.add_module("loom.clock.transport").unwrap();
    let note = c.add_module("loom.io.midi-note").unwrap();
    let phase = c.add_module("loom.phase.generator").unwrap();
    let saw = c.add_module("loom.osc.saw").unwrap();
    c.connect_named(note, "pitch", phase, "pitch").unwrap();
    c.connect_named(phase, "phase", saw, "phase").unwrap();
    c.commit().unwrap();
    let p = place(c);
    assert!(transport.0 < note.0);
    assert_eq!(p[&note.0].1, 0.0, "the chain holds the top row: {p:?}");
    assert_eq!(p[&saw.0].1, 0.0, "{p:?}");
    assert!(p[&transport.0].1 > p[&note.0].1, "{p:?}");
}

/// In the modulation example placed afresh, the amp envelope, cabled to the
/// final Multiply, sits above the filter envelope, whose only target is an
/// assignment, not a cable (rule 4, #398's own case).
#[test]
fn the_amp_envelope_sits_beside_its_multiply() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/patches/modulation.ron");
    let mut parts = engine();
    crate::patch_file::load(&path)
        .unwrap()
        .load_into(&mut parts.controller)
        .unwrap();
    let graph = parts.controller.graph();
    let envelopes: Vec<ModuleId> = graph
        .nodes()
        .filter(|(_, node)| node.descriptor.id == "loom.mod.envelope")
        .map(|(id, _)| id)
        .collect();
    let cabled = |id: &ModuleId| graph.cables().any(|(from, _)| from.module == *id);
    let amp = *envelopes.iter().find(|id| cabled(id)).unwrap();
    let filter = *envelopes.iter().find(|id| !cabled(id)).unwrap();
    assert!(
        amp.0 > filter.0,
        "the amp envelope has the higher ID, so ID order alone puts it below"
    );
    let p = place(&parts.controller);
    assert!(p[&amp.0].1 < p[&filter.0].1, "{p:?}");
}

/// Modules that already have a position keep it, and new ones go
/// below them.
#[test]
fn placed_modules_stay_and_new_ones_go_below() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let a = c.add_module("loom.math.constant").unwrap();
    let b = c.add_module("loom.math.multiply").unwrap();
    c.connect_named(a, "out", b, "a").unwrap();
    c.commit().unwrap();
    let mut positions = BTreeMap::from([(a.0, (240.0, 480.0))]);
    auto_layout(c, &mut positions);
    assert_eq!(positions[&a.0], (240.0, 480.0));
    assert!(positions[&b.0].1 > 480.0, "{:?}", positions[&b.0]);
}

/// Every example patch is placed with no overlap and on the grid
/// (rule 6).
#[test]
fn example_patches_are_placed_cleanly() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/patches");
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "ron") {
            continue;
        }
        let mut parts = engine();
        crate::patch_file::load(&path)
            .unwrap()
            .load_into(&mut parts.controller)
            .unwrap();
        let positions = place(&parts.controller);
        assert_eq!(positions.len(), parts.controller.graph().len(), "{path:?}");
        assert_no_overlap(&parts.controller, &positions);
        for p in positions.values() {
            assert_eq!((p.0 % GRID, p.1 % GRID), (0.0, 0.0), "{path:?}: {p:?}");
        }
        checked += 1;
    }
    assert!(checked >= 5, "found {checked} example patches");
}

#[test]
fn generated_layout_has_no_overlap() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::default());
    generate(&mut parts.controller, still(40)).unwrap();
    let mut positions = BTreeMap::new();
    generated_layout(&parts.controller, &mut positions);
    assert_no_overlap(&parts.controller, &positions);
}

#[test]
fn generated_layout_is_on_the_grid() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::default());
    generate(&mut parts.controller, still(300)).unwrap();
    assert!(parts.controller.graph().len() >= 298);
    let mut positions = BTreeMap::new();
    generated_layout(&parts.controller, &mut positions);
    assert_eq!(positions.len(), parts.controller.graph().len());
    for p in positions.values() {
        assert_eq!(p.0 % GRID, 0.0);
        assert_eq!(p.1 % GRID, 0.0);
    }
}

/// `text` with every `, position: Some((x, y))` taken out.
fn without_positions(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(", position: Some((") {
        out.push_str(&rest[..at]);
        let end = rest[at..].find("))").expect("the position closes") + at + 2;
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// A level with no saved positions has every tile it draws placed by the
/// one flow rule, structural tiles included: its Patch input tiles, which
/// are sources, in the first column; its Patch output tile, a sink, in the
/// last; its slots by flow; none on another; and each slot's part at its
/// slot's place (auto-placement.md).
#[test]
fn a_level_places_its_port_tiles_and_slots_by_flow() {
    let dir = loom_test::TempDir::new("layout-levels");
    let path = dir.join("voice.ron");
    let text = include_str!("../../../../examples/patches/synth-voice.ron");
    std::fs::write(&path, without_positions(text)).unwrap();
    let mut args = crate::tests::app_args();
    args.patch = Some(path);
    let mut app = crate::App::new(args);
    // Inside the Synth voice instance: three Patch inputs, a Patch output,
    // and five slots.
    let instance = app
        .session
        .scene
        .modules()
        .iter()
        .find(|m| m.hover.name.as_deref() == Some(loom_patch::SUBPATCH_KIND))
        .map(|m| m.id)
        .expect("the instance");
    let level = app.session.hierarchy.path_of(ModuleId(instance));
    let _ = app.send(crate::Message::OpenLevel(level.clone()));
    let scene = &app.session.scene;
    let hierarchy = &app.session.hierarchy;
    let graph = app.session.controller.graph();
    let kind = |id: u32| hierarchy.tile(graph, ModuleId(id));
    let x_of = |pred: &dyn Fn(Option<Tile>) -> bool| -> Vec<f32> {
        scene
            .modules()
            .iter()
            .filter(|m| pred(kind(m.id)))
            .map(|m| m.position.x)
            .collect()
    };
    let inputs = x_of(&|t| matches!(t, Some(Tile::Port(Direction::Input, _))));
    let outputs = x_of(&|t| matches!(t, Some(Tile::Port(Direction::Output, _))));
    let slots = x_of(&|t| matches!(t, Some(Tile::Slot(_))));
    let rightmost = scene.modules().iter().map(|m| m.position.x).fold(0.0, f32::max);
    assert_eq!(inputs, [0.0; 3], "the Patch inputs start the flow");
    assert_eq!(outputs, [rightmost], "the Patch output ends it");
    assert_eq!(slots.len(), 5);
    assert!(slots.iter().all(|&x| x > 0.0 && x < rightmost), "{slots:?}");
    let tiles = scene.modules();
    for (i, a) in tiles.iter().enumerate() {
        for b in &tiles[i + 1..] {
            assert!(
                a.bounds().intersection(b.bounds()).is_none(),
                "{} overlaps {}",
                a.title,
                b.title
            );
        }
    }
    for m in tiles.iter().filter(|m| matches!(kind(m.id), Some(Tile::Slot(_)))) {
        let lid = hierarchy
            .slot(ModuleId(m.id))
            .and_then(|slot| slot.part)
            .expect("a part");
        let part = hierarchy.id_at(&level, lid).expect("the part's id");
        assert_eq!(app.session.positions.get(&part.0), Some(&(m.position.x, m.position.y)));
    }
}

/// The library places a dropped module's port tiles on the canvas's grid,
/// with the canvas's tile width: `loom-patch` repeats the two constants,
/// since it builds for the web, and they must stay equal.
#[test]
fn the_library_grid_is_the_canvas_grid() {
    assert_eq!(loom_patch::library::GRID, loom_canvas::GRID);
    assert_eq!(loom_patch::library::TILE_WIDTH, loom_canvas::TILE_WIDTH);
}

/// A generated patch of about `modules` modules whose faces do not move.
fn still(modules: usize) -> Generate {
    Generate { modules, moving: false }
}

/// `--moving` cables one LFO into every SVF's cutoff and puts a Spectrum
/// on every third voice's filter, in the free column of its row, so the
/// layout keeps every tile apart.
#[test]
fn a_moving_generated_patch_moves_every_filter_and_shows_spectra() {
    let mut parts = create_engine(loom_modules::registry(), EngineConfig::default());
    generate(
        &mut parts.controller,
        Generate {
            modules: 300,
            moving: true,
        },
    )
    .unwrap();
    let graph = parts.controller.graph();
    let of = |kind: &'static str| {
        graph
            .nodes()
            .filter(move |(_, node)| node.descriptor.id == kind)
            .map(|(id, _)| id)
            .collect::<Vec<_>>()
    };
    let lfo = *of("loom.mod.lfo").first().expect("an LFO");
    let filters = of("loom.filter.multimode");
    for svf in &filters {
        assert!(
            graph.cables().any(|(from, to)| from.module == lfo && to.module == *svf),
            "SVF {svf:?} is moved"
        );
    }
    let spectra = of("loom.display.spectrum");
    assert_eq!(spectra.len(), filters.len().div_ceil(SPECTRUM_EVERY));
    for spectrum in &spectra {
        assert!(
            graph
                .cables()
                .any(|(from, to)| to.module == *spectrum && filters.contains(&from.module))
        );
    }
    let mut positions = BTreeMap::new();
    generated_layout(&parts.controller, &mut positions);
    assert_eq!(positions.len(), graph.len(), "every tile placed");
    assert_no_overlap(&parts.controller, &positions);
}

/// The columns as rules 1 and 2 of auto-placement.md give them, worked out
/// the plain way: before each placement, scan every module left for the
/// lowest ID whose sources all have a column, or else the one with the most
/// sources placed. Slow on a large patch, so only a check for
/// [`columns_by_flow`].
fn plain_columns(sources: &Sources) -> BTreeMap<u32, usize> {
    let mut depth: BTreeMap<u32, usize> = BTreeMap::new();
    while depth.len() < sources.len() {
        let placed = |list: &[(usize, u32)]| list.iter().filter(|(_, s)| depth.contains_key(s)).count();
        let waiting = sources.iter().filter(|(id, _)| !depth.contains_key(id));
        let next = waiting
            .clone()
            .find(|(_, list)| placed(list) == list.len())
            .or_else(|| waiting.max_by_key(|(id, list)| (placed(list), Reverse(**id))))
            .map(|(id, _)| *id);
        let Some(id) = next else { break };
        let d = sources[&id]
            .iter()
            .filter_map(|(_, s)| depth.get(s))
            .map(|d| d + 1)
            .max()
            .unwrap_or(0);
        depth.insert(id, d);
    }
    depth
}

/// [`columns_by_flow`] gives the columns the plain scan gives, on random
/// graphs with chains, loops, cables to themselves, several cables from one
/// source, and sources that are not tiles.
#[test]
fn the_columns_agree_with_a_plain_scan() {
    let mut seed = 0x1234_5678_9ABC_DEF1_u64;
    let mut below = |most: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % most
    };
    for _ in 0..500 {
        let modules = 1 + below(30);
        let mut sources: Sources = (0..modules).map(|id| (id as u32 * 3, Vec::new())).collect();
        for port in 0..below(3 * modules + 1) {
            let to = below(modules) as u32 * 3;
            // Now and then a source that is not a tile.
            let from = below(modules + 2) as u32 * 3;
            sources.get_mut(&to).unwrap().push((port as usize, from));
        }
        assert_eq!(columns_by_flow(&sources), plain_columns(&sources), "{sources:?}");
    }
}
