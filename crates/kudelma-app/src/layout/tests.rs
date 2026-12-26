use super::*;
use kudelma_canvas::tile_size_of;
use kudelma_core::{EngineConfig, create_engine, input, output, param};
use kudelma_modules::{display, env, filter, io, lfo, math, midi, osc, phase, test_modules, time, transport};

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
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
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
fn overlaps(a: (f32, f32), sa: kudelma_ui_core::Size, b: (f32, f32), sb: kudelma_ui_core::Size) -> bool {
    a.0 < b.0 + sb.width && b.0 < a.0 + sa.width && a.1 < b.1 + sb.height && b.1 < a.1 + sa.height
}

/// Asserts that no two tiles in the graph overlap.
fn assert_no_overlap(controller: &Controller, positions: &BTreeMap<u32, (f32, f32)>) {
    let tiles: Vec<_> = controller
        .graph()
        .nodes()
        .map(|(id, node)| {
            let d = node.descriptor;
            let size = tile_size_of(
                d.inputs.len(),
                d.outputs.len(),
                (d.panel.width, d.panel.height),
                kudelma_canvas::beside_columns(d.panel.beside_ports, d.has_port_lamp(&[])),
            );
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
    let wide = c.add_module(&test_modules::PANEL).unwrap();
    let next = c.add_module(&math::MUL).unwrap();
    let after = c.add_module(&math::MUL).unwrap();
    c.connect_ports(wide, output!(test_modules::PANEL, "uni"), next, input!(math::MUL, "a"))
        .unwrap();
    c.connect_ports(next, output!(math::MUL, "out"), after, input!(math::MUL, "a"))
        .unwrap();
    c.commit().unwrap();
    let mut positions = BTreeMap::new();
    auto_layout(c, &mut positions);
    assert_no_overlap(c, &positions);
}

/// A new engine with the built-in modules.
fn engine() -> kudelma_core::EngineParts {
    create_engine(kudelma_modules::registry(), EngineConfig::default())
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
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    let phase = c.add_module(&phase::PHASE).unwrap();
    let saw = c.add_module(&osc::OSCILLATOR).unwrap();
    let svf = c.add_module(&filter::SVF).unwrap();
    c.connect_ports(
        note,
        output!(midi::NOTE_IN, "pitch"),
        phase,
        input!(phase::PHASE, "pitch"),
    )
    .unwrap();
    c.connect_ports(
        phase,
        output!(phase::PHASE, "phase"),
        saw,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
    c.connect_ports(saw, output!(osc::OSCILLATOR, "out"), svf, input!(filter::SVF, "in"))
        .unwrap();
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
    let delay = c.add_module(&time::DELAY).unwrap();
    let back = c.add_module(&io::UNIT_DELAY).unwrap();
    let add = c.add_module(&math::ADD).unwrap();
    let noise = c.add_module(&osc::NOISE).unwrap();
    c.connect_ports(noise, output!(osc::NOISE, "out"), add, input!(math::ADD, "a"))
        .unwrap();
    c.connect_ports(add, output!(math::ADD, "out"), delay, input!(time::DELAY, "in"))
        .unwrap();
    c.connect_ports(delay, output!(time::DELAY, "out"), back, input!(io::UNIT_DELAY, "in"))
        .unwrap();
    c.connect_ports(back, output!(io::UNIT_DELAY, "out"), add, input!(math::ADD, "b"))
        .unwrap();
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
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    let phase = c.add_module(&phase::PHASE).unwrap();
    let saw = c.add_module(&osc::OSCILLATOR).unwrap();
    c.connect_ports(note, output!(midi::NOTE_IN, "gate"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.connect_ports(
        note,
        output!(midi::NOTE_IN, "pitch"),
        phase,
        input!(phase::PHASE, "pitch"),
    )
    .unwrap();
    c.connect_ports(
        phase,
        output!(phase::PHASE, "phase"),
        saw,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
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
    let upper = c.add_module(&math::CONSTANT).unwrap();
    let lower = c.add_module(&math::CONSTANT).unwrap();
    // The lower source's target has the lower ID.
    let from_lower = c.add_module(&math::MUL).unwrap();
    let from_upper = c.add_module(&math::MUL).unwrap();
    c.connect_ports(
        lower,
        output!(math::CONSTANT, "out"),
        from_lower,
        input!(math::MUL, "a"),
    )
    .unwrap();
    c.connect_ports(
        upper,
        output!(math::CONSTANT, "out"),
        from_upper,
        input!(math::MUL, "a"),
    )
    .unwrap();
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
    let top = c.add_module(&math::CONSTANT).unwrap();
    let shared = c.add_module(&math::CONSTANT).unwrap();
    let bottom = c.add_module(&math::CONSTANT).unwrap();
    // Both fed by `shared` alone, so their sources tie.
    let to_low = c.add_module(&math::MUL).unwrap();
    let to_high = c.add_module(&math::MUL).unwrap();
    // One target is pulled down by `bottom`, the other up by `top`.
    let low = c.add_module(&math::MUL).unwrap();
    let high = c.add_module(&math::MUL).unwrap();
    c.connect_ports(shared, output!(math::CONSTANT, "out"), to_low, input!(math::MUL, "a"))
        .unwrap();
    c.connect_ports(shared, output!(math::CONSTANT, "out"), to_high, input!(math::MUL, "a"))
        .unwrap();
    c.connect_ports(to_low, output!(math::MUL, "out"), low, input!(math::MUL, "a"))
        .unwrap();
    c.connect_ports(bottom, output!(math::CONSTANT, "out"), low, input!(math::MUL, "b"))
        .unwrap();
    c.connect_ports(to_high, output!(math::MUL, "out"), high, input!(math::MUL, "a"))
        .unwrap();
    c.connect_ports(top, output!(math::CONSTANT, "out"), high, input!(math::MUL, "b"))
        .unwrap();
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
    let top = c.add_module(&math::CONSTANT).unwrap();
    let upper = c.add_module(&math::CONSTANT).unwrap();
    let lower = c.add_module(&math::CONSTANT).unwrap();
    let bottom = c.add_module(&math::CONSTANT).unwrap();
    let from_upper = c.add_module(&math::MUL).unwrap();
    let from_lower = c.add_module(&math::MUL).unwrap();
    // The upper tile's target is pulled down, the lower one's up.
    let low = c.add_module(&math::MUL).unwrap();
    let high = c.add_module(&math::MUL).unwrap();
    c.connect_ports(
        upper,
        output!(math::CONSTANT, "out"),
        from_upper,
        input!(math::MUL, "a"),
    )
    .unwrap();
    c.connect_ports(
        lower,
        output!(math::CONSTANT, "out"),
        from_lower,
        input!(math::MUL, "a"),
    )
    .unwrap();
    c.connect_ports(bottom, output!(math::CONSTANT, "out"), low, input!(math::MUL, "a"))
        .unwrap();
    c.connect_ports(from_upper, output!(math::MUL, "out"), low, input!(math::MUL, "b"))
        .unwrap();
    c.connect_ports(top, output!(math::CONSTANT, "out"), high, input!(math::MUL, "a"))
        .unwrap();
    c.connect_ports(from_lower, output!(math::MUL, "out"), high, input!(math::MUL, "b"))
        .unwrap();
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
    let transport = c.add_module(&transport::TRANSPORT).unwrap();
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    let phase = c.add_module(&phase::PHASE).unwrap();
    let saw = c.add_module(&osc::OSCILLATOR).unwrap();
    c.connect_ports(
        note,
        output!(midi::NOTE_IN, "pitch"),
        phase,
        input!(phase::PHASE, "pitch"),
    )
    .unwrap();
    c.connect_ports(
        phase,
        output!(phase::PHASE, "phase"),
        saw,
        input!(osc::OSCILLATOR, "phase"),
    )
    .unwrap();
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
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/modulation.ron");
    let mut parts = engine();
    crate::patch_file::load(&path)
        .unwrap()
        .load_into(&mut parts.controller)
        .unwrap();
    let graph = parts.controller.graph();
    let envelopes: Vec<ModuleId> = graph
        .nodes()
        .filter(|(_, node)| node.descriptor.id == env::ENVELOPE.id)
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
    let a = c.add_module(&math::CONSTANT).unwrap();
    let b = c.add_module(&math::MUL).unwrap();
    c.connect_ports(a, output!(math::CONSTANT, "out"), b, input!(math::MUL, "a"))
        .unwrap();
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
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut checked = 0;
    for entry in ["patch-library/patches", "examples/held"]
        .iter()
        .flat_map(|f| std::fs::read_dir(dir.join(f)).unwrap())
    {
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
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    generate(&mut parts.controller, still(40)).unwrap();
    let mut positions = BTreeMap::new();
    generated_layout(&parts.controller, &mut positions);
    assert_no_overlap(&parts.controller, &positions);
}

#[test]
fn generated_layout_is_on_the_grid() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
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
/// one flow rule, structural tiles included: its Sub-patch Input tiles, which
/// are sources, in the first column; its Sub-patch Output tile, a sink, in the
/// last; its slots by flow; none on another; and each slot's part at its
/// slot's place (auto-placement.md).
#[test]
fn a_level_places_its_port_tiles_and_slots_by_flow() {
    let dir = kudelma_test::TempDir::new("layout-levels");
    let path = dir.join("voice.ron");
    let text = include_str!("../../../../patch-library/patches/synth-voice.ron");
    std::fs::write(&path, without_positions(text)).unwrap();
    let mut args = crate::tests::app_args();
    args.patch = Some(path);
    let mut app = crate::App::new(args);
    // Inside the Synth voice instance: three Sub-patch Inputs, a Sub-patch Output,
    // and five slots.
    let instance = app
        .session
        .scene
        .modules()
        .iter()
        .find(|m| m.hover.name.as_deref() == Some(kudelma_patch::SUBPATCH_KIND))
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
    assert_eq!(inputs, [0.0; 3], "the Sub-patch Inputs start the flow");
    assert_eq!(outputs, [rightmost], "the Sub-patch Output ends it");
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
/// with the canvas's tile width: `kudelma-patch` repeats the two constants,
/// since it builds for the web, and they must stay equal.
#[test]
fn the_library_grid_is_the_canvas_grid() {
    assert_eq!(kudelma_patch::library::GRID, kudelma_canvas::GRID);
    assert_eq!(kudelma_patch::library::TILE_WIDTH, kudelma_canvas::TILE_WIDTH);
}

/// A generated patch of about `modules` modules whose faces do not move.
fn still(modules: usize) -> Generate {
    Generate { modules, moving: false }
}

/// `--moving` cables one LFO into every Multimode Filter's cutoff and puts a Spectrum
/// on every third voice's filter, in the free column of its row, so the
/// layout keeps every tile apart.
#[test]
fn a_moving_generated_patch_moves_every_filter_and_shows_spectra() {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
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
    let lfo = *of(lfo::LFO.id).first().expect("an LFO");
    let filters = of(filter::SVF.id);
    for svf in &filters {
        assert!(
            graph.cables().any(|(from, to)| from.module == lfo && to.module == *svf),
            "Multimode Filter {svf:?} is moved"
        );
    }
    let spectra = of(display::SPECTRUM.id);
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

/// The library's picture shows the patch the app does: for every patch in
/// the library, the same modules with the same names, and lines between the
/// same pairs (patch-library.md, The picture). A picture's name also says the
/// choice its icon shows, in brackets, which a tile's own list says.
#[test]
fn the_picture_has_the_modules_of_the_canvas() {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut checked = 0;
    for entry in ["patch-library/patches", "examples/held"]
        .iter()
        .flat_map(|f| std::fs::read_dir(folder.join(f)).unwrap())
    {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "ron") {
            continue;
        }
        let patch = kudelma_patch::Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let prepared = patch
            .prepare(kudelma_modules::registry(), EngineConfig::default(), None)
            .unwrap();
        let hierarchy = &prepared.hierarchy;
        let controller = &prepared.parts.controller;
        let (mut positions, sizes) = (BTreeMap::new(), BTreeMap::new());
        auto_layout_levels(controller, hierarchy, &sizes, &mut positions);
        let scene = crate::scene::build(controller, hierarchy, &ModulePath::root(), &positions, &sizes);

        let level = kudelma_picture::Level::new(&prepared);
        let mut shown: Vec<_> = scene.modules().iter().map(|m| (m.id, m.title.clone())).collect();
        shown.sort();
        let title = |tile: &kudelma_picture::LevelTile| match tile.icon.choice() {
            None => tile.title(),
            Some(choice) => {
                let whole = tile.title();
                let said = whole.strip_suffix(&format!(" ({choice})"));
                said.expect("the choice in brackets").to_owned()
            }
        };
        let drawn: Vec<_> = level.tiles.iter().map(|t| (t.id, title(t))).collect();
        assert_eq!(drawn, shown, "{}", path.display());

        let map = crate::patch_map::PatchMap::new(controller, hierarchy, &ModulePath::root(), &scene);
        let mut lines: Vec<_> = map
            .drawing
            .lines
            .iter()
            .map(|line| match line.kind {
                kudelma_canvas::MapLineKind::Signal(role) => (line.from, line.to, Some((role, line.stereo))),
                kudelma_canvas::MapLineKind::Assignment { .. } => (line.from, line.to, None),
            })
            .collect();
        let mut links: Vec<_> = level
            .links
            .iter()
            .map(|link| match link.kind {
                kudelma_picture::LinkKind::Cable { stereo } => (link.from, link.to, Some((link.signal, stereo))),
                kudelma_picture::LinkKind::Modulation { .. } => (link.from, link.to, None),
            })
            .collect();
        let key = |line: &(u32, u32, Option<_>)| (line.0, line.1, line.2.is_some());
        lines.sort_by_key(key);
        // The picture draws one line per modulated pair, the map one per
        // assignment.
        lines.dedup();
        links.sort_by_key(key);
        assert_eq!(links, lines, "{}", path.display());
        checked += 1;
    }
    assert!(checked > 0);
}

/// A module's own icon is found by its ID. Every module a player can add has
/// one, and every icon file names a module (ADR-0088). A slot role is no
/// module, so it has none.
#[test]
fn every_module_has_an_icon() {
    let registry = kudelma_modules::registry();
    let modules: std::collections::BTreeSet<&str> = registry
        .iter()
        .filter(|d| !registry.is_internal(d.id) && !d.id.starts_with("test."))
        .map(|d| d.id)
        .collect();
    let missing: Vec<_> = modules
        .iter()
        .filter(|id| kudelma_style::module_icon(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{} with no icon: {missing:?}", missing.len());
}

/// A module that has an icon for one choice has one for every choice of that
/// parameter, and every such file names a choice there is (ADR-0110).
#[test]
fn every_choice_of_a_module_with_choice_icons_has_one() {
    let registry = kudelma_modules::registry();
    let mut checked = 0;
    for (id, param, file, _) in kudelma_style::choice_icons() {
        let module = registry.iter().find(|d| d.id == id).expect("its module");
        let spec = module.params.iter().find(|spec| spec.name == param);
        let choices = spec.unwrap_or_else(|| panic!("{id} has no {param}")).options.choices;
        for choice in choices {
            assert!(
                kudelma_style::choice_icon(id, choice).is_some(),
                "{id} has no icon for {param} {choice}"
            );
        }
        let files = kudelma_style::choice_icons().filter(|(module, ..)| *module == id);
        assert_eq!(
            files.count(),
            choices.len(),
            "{id}.{param}-{file}.svg: a file with no choice"
        );
        checked += 1;
    }
    assert!(checked > 0);
}

/// A choice finds its icon by the name the player reads. A module whose ID
/// has a hyphen is a module and no choice, and a module with one icon has no
/// parameter that picks it.
#[test]
fn an_icon_is_found_by_its_choice() {
    use kudelma_style::{choice_icon, icon_param, module_icon};
    let id = osc::OSCILLATOR.id;
    assert_eq!(icon_param(id), Some(param!(osc::OSCILLATOR, "shape").name()));
    assert!(choice_icon(id, "Saw").is_some());
    assert_ne!(choice_icon(id, "Saw"), choice_icon(id, "Sine"));
    assert_eq!(choice_icon(id, "Noise"), None);
    assert!(module_icon(id).is_some(), "the plain icon stays");
    let one = io::AUDIO_OUT.id;
    assert!(one.contains('-') && module_icon(one).is_some(), "{one}");
    assert_eq!(icon_param(one), None);
    assert_eq!(choice_icon(one, "Saw"), None);
    assert!(kudelma_style::module_icon_ids().all(|id| !id.contains("shape-")));
}

/// Every icon file is named by a module, and no two icons look the same at
/// the size the picture draws them, except a choice's and its own module's.
#[test]
fn the_module_icons_are_modules_and_differ() {
    let registry = kudelma_modules::registry();
    let picture = kudelma_style::DARK.picture;
    let modules = kudelma_style::module_icon_ids().map(|id| (id.to_string(), kudelma_style::module_icon(id).unwrap()));
    let choices =
        kudelma_style::choice_icons().map(|(id, param, choice, icon)| (format!("{id}.{param}-{choice}"), icon));
    let mut covers: Vec<(String, Vec<u8>)> = Vec::new();
    for id in kudelma_style::module_icon_ids() {
        assert!(registry.iter().any(|d| d.id == id), "{id}.svg names no module");
    }
    for (id, (stroke, fill)) in modules.chain(choices) {
        let cover = kudelma_ui::paint::icon_coverage(
            kudelma_ui::paint::VectorIcon { stroke, fill },
            kudelma_style::Icons::GRID,
            picture.icon as u32,
            picture.icon_stroke,
            0,
        );
        assert!(cover.iter().any(|&pixel| pixel > 127), "{id} draws nothing");
        for (other, seen) in &covers {
            // A choice may keep its own module's icon: no picture shows a
            // module without its choice.
            if !id.starts_with(&format!("{other}.")) {
                assert_ne!(seen, &cover, "{id} looks like {other}");
            }
        }
        covers.push((id, cover));
    }
}

/// Phase Split's panel fills the height its outputs leave free beside them,
/// and the outputs alone still set the tile's height.
#[test]
fn phase_splits_well_takes_only_free_height() {
    let d = &kudelma_modules::phase::SPLIT;
    let height = |panel: u8| {
        tile_size_of(
            d.inputs.len(),
            d.outputs.len(),
            (d.panel.width, panel),
            kudelma_canvas::beside_columns(true, d.has_port_lamp(&[])),
        )
        .height
    };
    assert_eq!(height(d.panel.height), height(0), "the tile does not grow");
    assert!(height(d.panel.height + 1) > height(0), "no height is left over");
}
