//! A file with a whole crossing grid exposed, in the app: it opens, plays,
//! and saves as it was read (sub-patches.md, Exposing a whole crossing
//! grid).

use super::app_tests::app_of;
use crate::App;
use kudelma_core::{ModuleId, param};
use kudelma_modules::route::MATRIX;
use kudelma_patch::ModulePath;

/// A sub-patch holding a Matrix whose grid it exposes as Routing, with one
/// of the grid's values set on the instance.
pub(crate) const GRID: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Grid"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 3, kind: "core.route.matrix@1", position: Some((0.0, 0.0))),
            ],
            exposed: [
                Exposed(name: "Routing", module: 3, control: "crossings"),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", params: {"Routing in1_to_out2": 0.5}, subpatch: Some("voice"), position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.clock.transport@1", position: Some((0.0, 400.0))),
    ],
)"#;

/// [`GRID`] with a filter's cutoff beside the grid, on a designed panel
/// that has one knob for the cutoff and none for the grid, as a panel saved
/// before grids had widgets.
pub(crate) fn designed_grid() -> String {
    GRID.replace(
        r#"                PatchModule(id: 3, kind: "core.route.matrix@1", position: Some((0.0, 0.0))),"#,
        r#"                PatchModule(id: 3, kind: "core.route.matrix@1", position: Some((0.0, 0.0))),
                PatchModule(id: 4, kind: "core.filter.multimode@2", position: Some((0.0, 400.0))),"#,
    )
    .replace(
        r#"                Exposed(name: "Routing", module: 3, control: "crossings"),
            ],"#,
        r#"                Exposed(name: "Routing", module: 3, control: "crossings"),
                Exposed(name: "Cutoff", module: 4, param: "cutoff"),
            ],
            panel: Some(Panel(size: (6, 4), widgets: [Widget(kind: Knob, at: (3, 1), bind: "Cutoff")])),"#,
    )
}

/// A front panel that exposes a Matrix's grid as Routing, with one of the
/// grid's values set on the Matrix.
pub(crate) fn front_grid() -> String {
    r#"Patch(
    version: 1,
    metadata: Metadata(name: "Front grid"),
    modules: [
        PatchModule(id: 3, kind: "core.route.matrix@1", params: {"in1_to_out2": 0.5}, position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.clock.transport@1", position: Some((0.0, 400.0))),
    ],
    exposed: [
        Exposed(name: "Routing", module: 3, control: "crossings"),
    ],
)"#
    .to_string()
}

/// The Matrix inside the instance.
pub(super) fn matrix(app: &App) -> ModuleId {
    let path = ModulePath::top(1);
    app.session.hierarchy.id_at(&path, 3).expect("the Matrix")
}

/// The file opens, the instance's value plays on the Matrix, the tile
/// draws the whole grid as one widget, and the file saves its one grid
/// entry back.
#[test]
fn a_file_with_a_grid_opens_plays_and_saves_its_entry() {
    let app = app_of(GRID);
    let graph = app.session.controller.graph();
    let node = graph.node(matrix(&app)).expect("the Matrix plays");
    assert_eq!(node.params[param!(MATRIX, "in1_to_out2").index()], 0.5);
    let snapshot = app.ui_snapshot();
    let tile = snapshot.tiles.iter().find(|tile| tile.id == 1).expect("the tile");
    assert_eq!(
        tile.widgets.len(),
        1,
        "one widget for the grid: {:?}",
        tile.widgets.iter().map(|w| &w.label).collect::<Vec<_>>()
    );
    let saved = app.current_patch().to_ron().expect("the patch saves");
    assert_eq!(saved.matches(r#"control: "crossings""#).count(), 1, "{saved}");
    assert!(!saved.contains(r#"param: "in1_to_out2""#), "{saved}");
}

/// On the sub-patch tile, the grid's members are its value rows, named by
/// the grid and the crossing. Their Unexpose is off, so no member goes
/// alone and leaves the grid with a hole (sub-patches.md, Exposing a whole
/// crossing grid).
#[test]
fn a_members_unexpose_is_off_and_leaves_the_grid_whole() {
    use crate::inspector::{Inspector, exposure::PART_OF_GRID, ids};
    let mut ui = crate::ui_test::Ui::with_app(app_of(GRID));
    ui.resize(1400.0, 6000.0);
    ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![1])));
    let _ = ui.redraw();
    let Inspector::SubPatch(rows) = ui.app().inspector_model() else {
        panic!("the sub-patch's inspector");
    };
    assert_eq!(rows.params.len(), 32);
    // The tile draws the grid, so it needs no note.
    assert_eq!(rows.grid_note, None);
    let row = rows
        .params
        .iter()
        .find(|row| row.label == "Routing: In 1 to out 2")
        .expect("the row");
    assert_eq!(row.own.off, Some(PART_OF_GRID));
    let before = ui.app().session.hierarchy.surface_items(&ModulePath::top(1)).len();
    let unexpose = ids::expose(&row.row.ui, true);
    // The keys reach the off ×, and pressing it, or clicking it, changes
    // nothing.
    crate::surface::app_tests::press(&mut ui, &unexpose);
    ui.lay_out_panels();
    let _ = ui.click_at(&unexpose);
    let _ = ui.redraw();
    let after = ui.app().session.hierarchy.surface_items(&ModulePath::top(1)).len();
    assert_eq!(after, before, "the grid is whole");
}

/// Inside, a crossing the whole grid exposes shows its pin pressed and off,
/// with the reason.
#[test]
fn a_crossings_pin_inside_is_off_while_its_grid_is_exposed() {
    use crate::inspector::exposure::EXPOSED_WITH_GRID;
    let mut ui = crate::ui_test::Ui::with_app(app_of(GRID));
    ui.resize(1400.0, 6000.0);
    let matrix = matrix(ui.app());
    ui.app_mut().show_level(&ModulePath::top(1));
    ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![
        matrix.0,
    ])));
    let _ = ui.redraw();
    let rows = ui.app().inspector_model();
    let crate::inspector::Inspector::Module(module) = rows else {
        panic!("the Matrix's inspector");
    };
    let index = param!(MATRIX, "in1_to_out2").index();
    let row = module.params.iter().find(|p| p.index == index).expect("the row");
    let exposure = row.exposure.as_ref().expect("its pin");
    assert_eq!(exposure.name.as_deref(), Some("Routing in1_to_out2"), "pressed");
    assert_eq!(exposure.off, Some(EXPOSED_WITH_GRID));
}

/// The value In 1 to out 2 has on every Matrix in `app`, in id order.
fn levels(app: &App) -> Vec<f32> {
    let index = param!(MATRIX, "in1_to_out2").index();
    let graph = app.session.controller.graph();
    let matrices = graph.nodes().filter(|(_, node)| node.descriptor.id == MATRIX.id);
    matrices.map(|(_, node)| node.params[index]).collect()
}

/// Saves `app`, opens the saved file in a new app, and checks that it
/// writes `grids` grid entries and plays `values` on its Matrices.
fn saves_and_reopens(app: &App, grids: usize, values: &[f32]) {
    let saved = app.current_patch().to_ron().expect("the patch saves");
    assert_eq!(saved.matches(r#"control: "crossings""#).count(), grids, "{saved}");
    let again = app_of(&saved);
    assert_eq!(levels(&again), values, "{saved}");
    let resaved = again.current_patch().to_ron().expect("it saves again");
    assert_eq!(resaved, saved, "a saved file saves the same");
}

/// The edits a player can make on a tile with a whole grid keep the file
/// readable: each saves, opens again, and plays the same values.
#[test]
fn edits_on_a_tile_with_a_grid_save_and_open_again() {
    // Dissolve: the Matrix comes out with its value, and the grid goes.
    let mut app = app_of(GRID);
    let _ = app.send(crate::Message::DissolveSubPatch(1));
    saves_and_reopens(&app, 0, &[0.5]);
    // Undo brings the tile and its grid back.
    let _ = app.send(crate::Message::Undo);
    saves_and_reopens(&app, 1, &[0.5]);
    // Copy and paste: each tile has its own grid.
    let mut app = app_of(GRID);
    app.session.selection = std::collections::BTreeSet::from([1]);
    let text = app.copy().expect("the tile copies");
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    app.paste(
        kudelma_ui_core::Point::new(600.0, 0.0),
        kudelma_ui::ClipboardText::Text(text),
    );
    saves_and_reopens(&app, 2, &[0.5, 0.5]);
    // An assignment by a part's name goes with the copy.
    let sine = kudelma_modules::osc::OSCILLATOR.kind();
    let assigned = GRID
        .replace(
            "    modules: [\n",
            &format!("    modules: [\n        PatchModule(id: 5, kind: \"{sine}\", position: Some((0.0, 800.0))),\n"),
        )
        .replace(
            "    subpatches: {",
            "    modulation: [PatchModulation(source: (5, \"out\"), target: (1, \"Routing in1_to_out2\"), depth: 0.25)],\n    subpatches: {",
        );
    let mut app = app_of(&assigned);
    assert_eq!(app.session.controller.graph().assignments().count(), 1);
    app.session.selection = std::collections::BTreeSet::from([1, 5]);
    let text = app.copy().expect("the tiles copy");
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    app.paste(
        kudelma_ui_core::Point::new(600.0, 0.0),
        kudelma_ui::ClipboardText::Text(text),
    );
    assert_eq!(
        app.session.controller.graph().assignments().count(),
        2,
        "{}",
        app.alerts.status()
    );
    saves_and_reopens(&app, 2, &[0.5, 0.5]);
    // Make sub-patch around it: the grid stays inside, on the inner tile.
    let mut app = app_of(GRID);
    let _ = app.send(crate::Message::MakeSubPatch(1));
    saves_and_reopens(&app, 1, &[0.5]);
    // Make sub-patch on the Matrix inside: the grid goes one level in, and
    // the tile outside keeps its names and values.
    let mut app = app_of(GRID);
    let inner = matrix(&app);
    app.show_level(&ModulePath::top(1));
    let _ = app.send(crate::Message::MakeSubPatch(inner.0));
    let saved = app.current_patch().to_ron().expect("the patch saves");
    assert!(saved.contains(r#"control: "Routing")"#), "{saved}");
    assert!(saved.contains(r#""Routing in1_to_out2": 0.5"#), "{saved}");
    saves_and_reopens(&app, 1, &[0.5]);
    // Delete the Matrix inside: the whole grid goes with it, and Undo
    // brings it back.
    let mut app = app_of(GRID);
    let inner = matrix(&app);
    app.show_level(&ModulePath::top(1));
    let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Delete(vec![
        inner.0,
    ])));
    saves_and_reopens(&app, 0, &[]);
    let _ = app.send(crate::Message::Undo);
    saves_and_reopens(&app, 1, &[0.5]);
}

/// A whole grid on the patch's front panel: the file opens and plays, the
/// panel draws the grid as one widget, Unexpose is refused on a part, and
/// saving writes the one entry back.
#[test]
fn a_grid_on_the_front_panel_opens_and_saves_its_entry() {
    let top = &front_grid();
    let mut app = app_of(top);
    assert_eq!(levels(&app), [0.5]);
    let front = kudelma_patch::FRONT_PANEL;
    assert_eq!(app.session.hierarchy.exposed_items(front).count(), 32);
    assert_eq!(
        app.session.hierarchy.surface_map(front).len(),
        1,
        "one widget for the grid"
    );
    let root = ModulePath::root();
    assert!(!app.session.hierarchy.unexpose_name(&root, "Routing in1_to_out2"));
    saves_and_reopens(&app, 1, &[0.5]);
    // Make sub-patch: the grid goes inside, and the front panel shows it
    // again from the new tile.
    let mut made = app_of(top);
    let _ = made.send(crate::Message::MakeSubPatch(3));
    let saved = made.current_patch().to_ron().expect("the patch saves");
    assert!(
        saved.contains(r#"Exposed(name: "Routing", module: 3, control: "crossings")"#),
        "{saved}"
    );
    assert!(
        saved.contains(r#"Exposed(name: "Routing", module: 4, control: "Routing")"#),
        "{saved}"
    );
    saves_and_reopens(&made, 1, &[0.5]);
    // Deleting the Matrix takes the whole grid off the panel.
    let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Delete(vec![3])));
    assert_eq!(app.session.hierarchy.exposed_items(front).count(), 0);
    saves_and_reopens(&app, 0, &[]);
}

/// Dissolving a sub-patch whose grid the surface outside exposes again:
/// the grid outside then names the Matrix's own grid, and the file opens
/// again with its value.
#[test]
fn dissolving_inside_points_the_grid_outside_at_the_matrix() {
    let rack = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Rack"),
    subpatches: {
        "rack": SubPatch(
            metadata: Metadata(name: "Rack"),
            modules: [
                PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((0.0, 0.0))),
            ],
            exposed: [
                Exposed(name: "Mixer", module: 2, control: "Routing"),
            ],
        ),
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 3, kind: "core.route.matrix@1", position: Some((0.0, 0.0))),
            ],
            exposed: [
                Exposed(name: "Routing", module: 3, control: "crossings"),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", params: {"Mixer in1_to_out2": 0.25}, subpatch: Some("rack"), position: Some((0.0, 0.0))),
        PatchModule(id: 4, kind: "core.clock.transport@1", position: Some((0.0, 400.0))),
    ],
)"#;
    let mut app = app_of(rack);
    assert_eq!(levels(&app), [0.25]);
    let voice = app
        .session
        .hierarchy
        .id_at(&ModulePath::top(1), 2)
        .expect("the voice tile");
    app.show_level(&ModulePath::top(1));
    let _ = app.send(crate::Message::DissolveSubPatch(voice.0));
    let saved = app.current_patch().to_ron().expect("the patch saves");
    assert!(
        saved.contains(r#"Exposed(name: "Mixer", module: 3, control: "crossings")"#),
        "{saved}"
    );
    saves_and_reopens(&app, 1, &[0.25]);
}

/// Saves `app` and opens the file again: the grid stays one entry at
/// every level, no part is written alone, and the values that play are the
/// same. Returns the reopened app.
fn grid_kept(app: &App) -> App {
    let saved = app.current_patch().to_ron().expect("the patch saves");
    assert!(!saved.contains(r#"param: "in1_to_out2""#), "no part alone: {saved}");
    assert!(
        !saved.contains(r#"param: "Routing in1_to_out2""#),
        "no part alone: {saved}"
    );
    let again = app_of(&saved);
    assert_eq!(levels(&again), levels(app), "{saved}");
    assert_eq!(again.current_patch().to_ron().expect("it saves again"), saved);
    again
}

/// A layer or a select keeps a grid whole: the surface exposes the
/// member's grid, a second member keeps it, and going back to single
/// gives the module's grid again, each saved and opened again.
#[test]
fn a_layer_or_a_select_keeps_the_grid_whole() {
    use crate::modes::Message as Mode;
    use kudelma_patch::Mode as Kind;
    for kind in [Kind::Layer, Kind::Select] {
        let mut app = app_of(GRID);
        let _ = app.send(crate::Message::Mode(Mode::SetMode { tile: 1, mode: kind }));
        // A select's Member control is drawn, and the grid as one widget.
        let hierarchy = &app.session.hierarchy;
        let singles = hierarchy
            .exposed_items(ModuleId(1))
            .filter(|(_, e)| e.grid.is_none())
            .count();
        assert_eq!(
            hierarchy.surface_map(ModuleId(1)).len(),
            singles + 1,
            "{kind:?}: one widget for the grid"
        );
        let saved = app.current_patch().to_ron().expect("the patch saves");
        assert!(saved.contains(r#"control: "Routing")"#), "{kind:?}: {saved}");
        let _ = grid_kept(&app);
        let _ = app.send(crate::Message::Mode(Mode::AddMember(1)));
        assert_eq!(levels(&app).len(), 2, "{kind:?}: two members");
        let _ = grid_kept(&app);
        let mut back = app_of(GRID);
        let _ = back.send(crate::Message::Mode(Mode::SetMode { tile: 1, mode: kind }));
        let _ = back.send(crate::Message::Mode(Mode::SetMode {
            tile: 1,
            mode: Kind::Single,
        }));
        let saved = back.current_patch().to_ron().expect("the patch saves");
        assert!(
            saved.contains(r#"Exposed(name: "Routing", module: 3, control: "crossings")"#),
            "{kind:?}: {saved}"
        );
        assert_eq!(levels(&back), [0.5]);
        let _ = grid_kept(&back);
    }
}

/// Make sub-patch on a Matrix whose whole grid is exposed, with an
/// assignment from outside the selection to one crossing: the crossing is
/// exposed once, as a part of the grid moved inside, and the assignment
/// still sets it. The file saves and opens again.
#[test]
fn making_a_sub_patch_of_a_grids_matrix_with_an_assignment_exposes_each_crossing_once() {
    let sine = kudelma_modules::osc::OSCILLATOR.kind();
    let text = GRID.replace(
        r#"                PatchModule(id: 3, kind: "core.route.matrix@1", position: Some((0.0, 0.0))),"#,
        &format!(
            r#"                PatchModule(id: 3, kind: "core.route.matrix@1", position: Some((0.0, 0.0))),
                PatchModule(id: 4, kind: "{sine}", position: Some((0.0, 400.0))),
            ],
            modulation: [
                PatchModulation(source: (4, "out"), target: (3, "in1_to_out2"), depth: 0.25),"#
        ),
    );
    let mut app = app_of(&text);
    let inner = matrix(&app);
    app.show_level(&ModulePath::top(1));
    let _ = app.send(crate::Message::MakeSubPatch(inner.0));
    assert_eq!(
        app.ui_snapshot().undo.as_deref(),
        Some("make sub-patch"),
        "{}",
        app.alerts.status()
    );
    let saved = app.current_patch().to_ron().expect("the patch saves");
    assert_eq!(
        saved.matches(r#"param: "in1_to_out2""#).count(),
        0,
        "no single entry: {saved}"
    );
    assert!(
        saved.contains(r#""Routing in1_to_out2"), depth: 0.25"#),
        "by the part's name: {saved}"
    );
    let again = app_of(&saved);
    assert_eq!(levels(&again), [0.5], "{saved}");
    let graph = again.session.controller.graph();
    let (_, assignment) = graph.assignments().next().expect("the assignment");
    let matrix = graph.node(assignment.target).expect("its target");
    assert_eq!(matrix.descriptor.id, MATRIX.id);
    assert_eq!(assignment.param, param!(MATRIX, "in1_to_out2").index());
    assert_eq!(again.current_patch().to_ron().unwrap(), saved);
}

/// A grid beside a knob on a designed panel: the panel draws the knob at
/// its place and the grid as one widget, bound to the grid's name, with no
/// caption over its cells (panels.md, A crossing grid on a designed panel).
#[test]
fn a_designed_panel_draws_the_grid_as_one_widget_beside_its_own() {
    use kudelma_canvas::WidgetViewKind;
    let app = app_of(&designed_grid());
    let graph = app.session.controller.graph();
    let hierarchy = &app.session.hierarchy;
    let panel = crate::surface::surface_panel(graph, hierarchy, ModuleId(1));
    assert_eq!(panel.widgets.len(), 2, "the knob and the grid");
    let grid = (panel.widgets.iter())
        .find(|w| matches!(w.kind, WidgetViewKind::Crossings(_)))
        .expect("the grid");
    assert_eq!(grid.label, "");
    assert_eq!(grid.hover.title, "Routing");
    let knob = (panel.widgets.iter()).find(|w| w.label == "Cutoff").expect("the knob");
    assert_eq!((knob.x, knob.y), (3, 1));
    let saved = app.current_patch().to_ron().expect("the patch saves");
    assert!(
        saved.contains(r#"Widget(kind: Knob, at: (3, 1), bind: "Cutoff")"#),
        "{saved}"
    );
    assert_eq!(saved.matches(r#"Widget(kind: Crossings, "#).count(), 1, "{saved}");
    assert_eq!(saved.matches(r#"bind: "Routing""#).count(), 1, "{saved}");
}

/// Edit on a surface that lays itself out writes out the panel it shows:
/// the grid keeps its widget, at the place it was drawn (panels.md,
/// Arranging).
#[test]
fn edit_keeps_the_grid_where_it_was_drawn() {
    for (text, tile) in [(GRID.to_string(), 1), (front_grid(), kudelma_patch::FRONT_PANEL.0)] {
        let app = app_of(&text);
        let graph = app.session.controller.graph();
        let hierarchy = &app.session.hierarchy;
        let before = crate::surface::surface_panel(graph, hierarchy, ModuleId(tile));
        let level = hierarchy.surface_path(ModuleId(tile)).expect("the level").clone();
        let arranging = hierarchy.arranging(graph, &level).expect("the panel to arrange");
        let widget = arranging.panel().widget("Routing").expect("the grid's widget");
        assert_eq!(widget.kind, kudelma_patch::PanelKind::Crossings, "{tile}");
        let grid = before
            .widgets
            .iter()
            .find(|w| w.hover.title == "Routing")
            .expect("drawn");
        assert_eq!(widget.at, (i64::from(grid.x), i64::from(grid.y)), "{tile}");
        assert_eq!(arranging.panel().widgets.len(), before.widgets.len(), "{tile}");
    }
}

/// A grid a designed panel has no room for, because the panel is as tall
/// as a panel can be: the inspector says so, and what to do.
#[test]
fn a_grid_a_full_panel_has_no_room_for_has_its_note() {
    use crate::inspector::Inspector;
    let mut patch = kudelma_patch::Patch::from_ron(GRID).expect("the file");
    let voice = patch.subpatches.get_mut("voice").expect("the definition");
    let mut panel = kudelma_patch::DesignedPanel {
        size: (64, 255),
        ..kudelma_patch::DesignedPanel::default()
    };
    for (index, height) in [64, 64, 64, 63].into_iter().enumerate() {
        let name = format!("Scope {index}");
        panel.widgets.push(kudelma_patch::PanelWidget {
            at: (0, 64 * index as i64),
            size: Some((64, height)),
            bind: name.clone(),
            ..ron::from_str(r#"Widget(kind: Scope, bind: "Scope")"#).expect("a widget")
        });
        voice.exposed.push(kudelma_patch::Exposed {
            hover: None,
            name,
            module: 3,
            item: kudelma_patch::ItemRef::output("out1"),
            range: None,
            grid: None,
        });
    }
    voice.panel = Some(panel);
    let mut ui = crate::ui_test::Ui::with_app(app_of(&patch.to_ron().expect("the text")));
    ui.resize(1400.0, 6000.0);
    ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![1])));
    let _ = ui.redraw();
    let Inspector::SubPatch(rows) = ui.app().inspector_model() else {
        panic!("the sub-patch's inspector");
    };
    let note = "Routing is a crossing grid. The panel is as tall as a panel can be and has no room for it. \
                Move or remove widgets to make room, and the panel draws it.";
    assert_eq!(rows.grid_note.as_deref(), Some(note));
    let listener = crate::ui_test::announced::Listener::starts(&mut ui);
    assert_eq!(listener.name_of_value(note).as_deref(), Some(note));
}

/// A grid on a module this build does not have: the inspector says why
/// the tile does not draw it.
#[test]
fn a_grid_on_a_missing_module_has_its_note() {
    use crate::inspector::Inspector;
    let text = designed_grid().replace(&MATRIX.kind(), "acme.future.router@1");
    let mut ui = crate::ui_test::Ui::with_app(app_of(&text));
    ui.resize(1400.0, 6000.0);
    ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![1])));
    let _ = ui.redraw();
    let Inspector::SubPatch(rows) = ui.app().inspector_model() else {
        panic!("the sub-patch's inspector");
    };
    let note = "Routing is a crossing grid on a module this build does not have. \
                The tile does not draw it. Its values still play.";
    assert_eq!(rows.grid_note.as_deref(), Some(note));
}

/// The tile draws the grid as the Matrix's own tile does: the same view,
/// the same cells from the instance's values, and each cell's level and
/// mute move the instance's parameters (panel-widgets.md, Crossing grid,
/// Exposed on a surface).
#[test]
fn a_grid_on_a_surface_draws_and_plays_as_on_its_own_tile() {
    use crate::surface::{WidgetIndex, control_target};
    use kudelma_canvas::{ControlPart, WidgetViewKind};
    let app = app_of(GRID);
    let graph = app.session.controller.graph();
    let hierarchy = &app.session.hierarchy;
    let inner = graph.node(matrix(&app)).expect("the Matrix");
    let own = inner.descriptor.crossing_grid("crossings").expect("the grid");
    let panel = crate::surface::surface_panel(graph, hierarchy, ModuleId(1));
    assert_eq!(panel.widgets.len(), 1);
    let WidgetViewKind::Crossings(view) = &panel.widgets[0].kind else {
        panic!("a crossing grid: {:?}", panel.widgets[0].kind);
    };
    let mut drawn = crate::crossings::view(inner.descriptor, own);
    drawn.on_surface = true;
    assert_eq!(**view, drawn);
    // No caption over the cells: the name is the hover text's title.
    assert_eq!(panel.widgets[0].label, "");
    assert_eq!(panel.widgets[0].hover.title, "Routing");
    // Cell 1 is in 1 to out 2: its level and its mute.
    let level = control_target(graph, hierarchy, 1, WidgetIndex(0), ControlPart::Level(1)).expect("the level");
    assert_eq!((level.module, level.spec.name), (matrix(&app), "in1_to_out2"));
    let mute = control_target(graph, hierarchy, 1, WidgetIndex(0), ControlPart::Mute(1)).expect("the mute");
    assert_eq!(
        (mute.spec.name, mute.kind),
        ("mute_in1_to_out2", kudelma_core::WidgetKind::Toggle)
    );
    assert!(control_target(graph, hierarchy, 1, WidgetIndex(0), ControlPart::Main).is_none());
    // The cells show the instance's values, as the Matrix's own tile does.
    let shown = app
        .session
        .values
        .get(1, 0)
        .and_then(|v| v.crossings.clone())
        .expect("the cells");
    let expected = crate::crossings::value(inner.descriptor, inner, own, &mut |_, _| Default::default());
    assert_eq!(shown.cells[1].number, expected.cells[1].number);
    assert_eq!(shown.cells[1].position, expected.cells[1].position);
    assert_eq!(shown.cells.len(), 16);
}

/// A cell of the grid on the surface plays as on the Matrix's own tile:
/// setting its level and its mute moves the instance's values, and a reset
/// puts both back as one undo step.
#[test]
fn a_cell_on_the_surface_sets_and_resets_the_instances_values() {
    use kudelma_canvas::{CanvasEvent, ControlPart};
    let mut ui = crate::ui_test::Ui::with_app(app_of(GRID));
    let _ = ui.redraw();
    let set = |part, value| CanvasEvent::SetValue {
        module: 1,
        widget: 0,
        value,
        part,
    };
    let (level, mute) = (param!(MATRIX, "in1_to_out3"), param!(MATRIX, "mute_in1_to_out3"));
    let inner = |ui: &crate::ui_test::Ui, key: kudelma_core::ParamKey| {
        let graph = ui.app().session.controller.graph();
        graph.node(matrix(ui.app())).expect("the Matrix").params[key.index()]
    };
    ui.send(crate::Message::Canvas(set(ControlPart::Level(2), 0.25)));
    ui.send(crate::Message::Canvas(set(ControlPart::Mute(2), 1.0)));
    assert_eq!((inner(&ui, level), inner(&ui, mute)), (0.25, 1.0));
    let before = ui.app().session.edits.history.len();
    ui.send(crate::Message::Canvas(CanvasEvent::ResetControl {
        module: 1,
        widget: 0,
        part: ControlPart::Level(2),
    }));
    let default = |key: kudelma_core::ParamKey| MATRIX.params[key.index()].default;
    assert_eq!((inner(&ui, level), inner(&ui, mute)), (default(level), default(mute)));
    assert_eq!(ui.app().session.edits.history.len(), before + 1, "one undo step");
    let saved = ui.app().current_patch().to_ron().expect("the patch saves");
    assert_eq!(saved.matches(r#"control: "crossings""#).count(), 1, "{saved}");
}
